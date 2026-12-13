use std::{
    collections::{HashMap, HashSet},
    hash::{DefaultHasher, Hash, Hasher},
    sync::{Mutex, OnceLock},
};

use crate::{internal_proto::NetworkConfig, runtime::db::get_ip_and_port_by_id};
use tokio::process::Command;

fn short_veth_id(container_id: &str) -> String {
    let mut hasher = DefaultHasher::new();
    container_id.hash(&mut hasher);

    format!("{:06x}", hasher.finish() & 0xFFFFFF)
}

#[derive(Default)]
struct IpamState {
    // Menyimpan mapping container_id -> ip_address agar konsisten di semua tahap
    assigned: HashMap<String, String>,
    // Menyimpan semua IP yang sedang aktif agar tidak pernah dobel
    used_ips: HashSet<String>,
}

fn ipam() -> &'static Mutex<IpamState> {
    static IPAM: OnceLock<Mutex<IpamState>> = OnceLock::new();
    IPAM.get_or_init(|| Mutex::new(IpamState::default()))
}

pub fn allocated_ip(container_id: &str, request_ip: &str) -> String {
    let mut state = ipam().lock().unwrap_or_else(|e| e.into_inner());

    // 1. Jika container_id ini sudah pernah dapat IP di siklus deploy ini, kembalikan IP yang sama
    if let Some(existing_ip) = state.assigned.get(container_id) {
        return existing_ip.clone();
    }

    // 2. Jika user meminta IP statis tertentu
    let req = request_ip.trim();
    if !req.is_empty() {
        state.used_ips.insert(req.to_string());
        state
            .assigned
            .insert(container_id.to_string(), req.to_string());
        return req.to_string();
    }

    // 3. Alokasi otomatis dari subnet /16 dengan pengecekan anti-bentrok
    let mut hasher = DefaultHasher::new();
    container_id.hash(&mut hasher);
    let mut hash = hasher.finish();

    loop {
        let octet3 = ((hash >> 8) % 255) as u8;
        let octet4 = ((hash & 0xFF) % 253 + 2) as u8;
        let candidate = format!("172.19.{}.{}", octet3, octet4);

        if !state.used_ips.contains(&candidate) {
            state.used_ips.insert(candidate.clone());
            state
                .assigned
                .insert(container_id.to_string(), candidate.clone());
            return candidate;
        }

        // Jika IP sudah dipakai container lain, geser hash dan cari slot kosong berikutnya
        hash = hash.wrapping_add(1);
    }
}

// Panggil fungsi ini saat container dihapus (undeploy / rollback)
pub fn release_ip(container_id: &str) {
    let mut state = ipam().lock().unwrap_or_else(|e| e.into_inner());
    if let Some(ip) = state.assigned.remove(container_id) {
        state.used_ips.remove(&ip);
    }
}

pub async fn init_global_bridge() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    println!("Checking global bridge (xsvd0)...");

    let check_bridge = Command::new("ip")
        .args(["link", "show", "xsvd0"])
        .output()
        .await?;

    if !check_bridge.status.success() {
        println!("Global bridge (xsvd0) is already active and ready to use.");
        Command::new("ip")
            .args(["link", "add", "xsvd0", "type", "bridge"])
            .output()
            .await?;

        Command::new("ip")
            .args(["addr", "add", "172.19.0.1/16", "dev", "xsvd0"])
            .output()
            .await?;

        Command::new("ip")
            .args(["link", "set", "xsvd0", "up"])
            .output()
            .await?;
    }

    println!("Global bridge not found. Creating new xsvd0...");
    if let Err(e) = std::fs::write("/proc/sys/net/ipv4/ip_forward", "1") {
        eprintln!(
            "Warning: Failed to create IP Forwarding (you must have root access): {}",
            e
        );
    }

    let check_nat = Command::new("iptables")
        .args([
            "-t",
            "nat",
            "-C",
            "POSTROUTING",
            "-s",
            "172.19.0.0/16",
            "!",
            "-o",
            "xsvd0",
            "-j",
            "MASQUERADE",
        ])
        .output()
        .await?;

    if !check_nat.status.success() {
        Command::new("iptables")
            .args([
                "-t",
                "nat",
                "-A",
                "POSTROUTING",
                "-s",
                "172.19.0.0/16",
                "!",
                "-o",
                "xsvd0",
                "-j",
                "MASQUERADE",
            ])
            .output()
            .await?;
    }

    let _ = std::fs::write("/proc/sys/net/ipv4/conf/all/route_localnet", "1");

    let check_local_nat = Command::new("iptables")
        .args([
            "-t",
            "nat",
            "-C",
            "POSTROUTING",
            "-s",
            "127.0.0.1",
            "-d",
            "172.19.0.0/16",
            "-j",
            "MASQUERADE",
        ])
        .output()
        .await?;

    if !check_local_nat.status.success() {
        Command::new("iptables")
            .args([
                "-t",
                "nat",
                "-A",
                "POSTROUTING",
                "-s",
                "127.0.0.1",
                "-d",
                "172.19.0.0/16",
                "-j",
                "MASQUERADE",
            ])
            .output()
            .await?;
    }

    println!("Global bridge (xsvd0) is active at 172.19.0.1/16");
    Ok(())
}

pub async fn network_config_setup(
    container_id: &str,
    config: &NetworkConfig,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    if config.mode != "bridge" {
        return Ok(());
    }

    let vid = short_veth_id(container_id);
    let veth_host = format!("vh_{}", vid);
    let veth_container = format!("vc_{}", vid);

    tokio::fs::create_dir_all("/var/run/netns").await?;
    let _ = Command::new("ip")
        .args(["netns", "delete", container_id])
        .output()
        .await;
    Command::new("ip")
        .args(["netns", "add", container_id])
        .output()
        .await?;

    let _ = Command::new("ip")
        .args(["link", "delete", &veth_host])
        .output()
        .await;

    let out = Command::new("ip")
        .args([
            "link",
            "add",
            &veth_host,
            "type",
            "veth",
            "peer",
            "name",
            &veth_container,
        ])
        .output()
        .await?;

    if !out.status.success() {
        return Err(format!(
            "Failed to create veth: {}",
            String::from_utf8_lossy(&out.stderr)
        )
        .into());
    }

    Command::new("ip")
        .args(["link", "set", &veth_host, "master", "xsvd0"])
        .output()
        .await?;

    Command::new("ip")
        .args(["link", "set", &veth_host, "up"])
        .output()
        .await?;

    if !config.port.trim().is_empty() {
        let container_ip = allocated_ip(container_id, &config.ip_addres);
        setup_port_forwarding(&container_ip, &config.port).await?;
    }

    Ok(())
}

pub async fn connect_container_network(
    container_id: &str,
    pid: i32,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let vid = short_veth_id(container_id);
    let veth_container = format!("vc_{}", vid);
    let pid_str = pid.to_string();
    let container_ip = allocated_ip(container_id, "");

    let out_move = Command::new("ip")
        .args(["link", "set", &veth_container, "netns", &pid_str])
        .output()
        .await?;

    if !out_move.status.success() {
        return Err(format!(
            "Failed to overide {} to netns {}: {}",
            veth_container,
            pid_str,
            String::from_utf8_lossy(&out_move.stderr)
        )
        .into());
    }

    Command::new("nsenter")
        .args(["-t", &pid_str, "-n", "ip", "link", "set", "lo", "up"])
        .output()
        .await?;

    Command::new("nsenter")
        .args([
            "-t",
            &pid_str,
            "-n",
            "ip",
            "link",
            "set",
            &veth_container,
            "name",
            "eth0",
        ])
        .output()
        .await?;

    Command::new("nsenter")
        .args(["-t", &pid_str, "-n", "ip", "link", "set", "eth0", "up"])
        .output()
        .await?;

    let cidr_ip = format!("{}/16", container_ip);
    Command::new("nsenter")
        .args([
            "-t", &pid_str, "-n", "ip", "addr", "add", &cidr_ip, "dev", "eth0",
        ])
        .output()
        .await?;

    Command::new("nsenter")
        .args([
            "-t",
            &pid_str,
            "-n",
            "ip",
            "route",
            "add",
            "default",
            "via",
            "172.19.0.1",
        ])
        .output()
        .await?;

    println!(
        "Container network '{}' active with IP: {}",
        container_id, container_ip
    );
    Ok(())
}

pub async fn setup_port_forwarding(
    container_ip: &str,
    port_mapping: &str,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let parts: Vec<&str> = port_mapping.split(':').collect();

    let (bind_ip, host_port, container_port) = match parts.len() {
        3 => (parts[0], parts[1], parts[2]),
        2 => ("0.0.0.0", parts[0], parts[1]),
        _ => return Err("Format port must be like host_port:container_port or host_ip:host_port:container_port (example: 8080:80)".into()),
    };

    let dest = format!("{}:{}", container_ip, container_port);
    let dport_arg = format!("--dport");

    let mut prerouting_args = vec!["-t", "nat", "-A", "PREROUTING", "-p", "tcp"];
    if bind_ip != "0.0.0.0" {
        prerouting_args.extend_from_slice(&["-d", bind_ip]);
    }
    prerouting_args.extend_from_slice(&[
        &dport_arg,
        host_port,
        "-j",
        "DNAT",
        "--to-destination",
        &dest,
    ]);
    Command::new("iptables")
        .args(&prerouting_args)
        .output()
        .await?;

    Command::new("iptables")
        .args([
            "-t",
            "filter",
            "-A",
            "FORWARD",
            "-p",
            "tcp",
            "-d",
            container_ip,
            "--dport",
            container_port,
            "-j",
            "ACCEPT",
        ])
        .output()
        .await?;

    Command::new("iptables")
        .args([
            "-t",
            "nat",
            "-A",
            "OUTPUT",
            "-p",
            "tcp",
            "-d",
            "127.0.0.1",
            "--dport",
            host_port,
            "-j",
            "DNAT",
            "--to-destination",
            &dest,
        ])
        .output()
        .await?;

    println!("Port forwarding active: :{} -> {}", host_port, dest);
    Ok(())
}

pub async fn clean_network(
    container_id: &str,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    if let Ok(Some((_, port_mapping))) = get_ip_and_port_by_id(container_id) {
        if !port_mapping.trim().is_empty() {
            let container_ip = allocated_ip(container_id, "");
            let _ = cleanup_port_forwarding(&container_ip, &port_mapping).await;
        }
    }

    let vid = short_veth_id(container_id);
    let veth_host = format!("vh_{}", vid);
    println!("Cleanup network for container veth: {}", veth_host);

    let check = Command::new("ip")
        .args(["link", "show", &veth_host])
        .output()
        .await?;

    if check.status.success() {
        Command::new("ip")
            .arg("link")
            .arg("delete")
            .arg(&veth_host)
            .output()
            .await?;
        println!("interface netwok {} has been deleted from host", veth_host);
    }

    let netns_check = Command::new("ip").args(["netns", "list"]).output().await?;

    if String::from_utf8_lossy(&netns_check.stdout).contains(container_id) {
        let netns = Command::new("ip")
            .args(["netns", "delete", container_id])
            .output()
            .await?;

        if netns.status.success() {
            println!("network namespace {} has been deleted.", container_id);
        }
    }

    release_ip(container_id);
    Ok(())
}

pub async fn cleanup_port_forwarding(
    container_ip: &str,
    port_mapping: &str,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let parts: Vec<&str> = port_mapping.split(':').collect();

    let (bind_ip, host_port, container_port) = match parts.len() {
        3 => (parts[0], parts[1], parts[2]),
        2 => ("0.0.0.0", parts[0], parts[1]),
        _ => return Err("Port format is not valid".into()),
    };

    let dest = format!("{}:{}", container_ip, container_port);

    let mut prerouting_args = vec!["-t", "nat", "-D", "PREROUTING", "-p", "tcp"];
    if bind_ip != "0.0.0.0" {
        prerouting_args.extend_from_slice(&["-d", bind_ip]);
    };
    prerouting_args.extend_from_slice(&[
        "--dport",
        host_port,
        "-j",
        "DNAT",
        "--to-destination",
        &dest,
    ]);

    Command::new("iptables")
        .args(&prerouting_args)
        .output()
        .await?;

    Command::new("iptables")
        .args([
            "-t",
            "filter",
            "-D",
            "FORWARD",
            "-p",
            "tcp",
            "-d",
            container_ip,
            "--dport",
            container_port,
            "-j",
            "ACCEPT",
        ])
        .output()
        .await?;

    Command::new("iptables")
        .args([
            "-t",
            "nat",
            "-D",
            "OUTPUT",
            "-p",
            "tcp",
            "-d",
            "127.0.0.1",
            "--dport",
            host_port,
            "-j",
            "DNAT",
            "--to-destination",
            &dest,
        ])
        .output()
        .await?;

    println!("Port forwarding cleaned: :{} -> {}", host_port, dest);
    Ok(())
}
