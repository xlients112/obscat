use std::process::Command;

use tokio::fs;

use crate::utils::{BUNDLE_PATH, IMAGES_PATH, LOGS_PATH, PID_FILE, RUN_ROOT, YOUKI_ROOT};
use crate::{log_error, log_info};

pub async fn init_system() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    //init root runtime
    fs::create_dir_all(RUN_ROOT).await?;
    let pid = std::process::id();
    tokio::fs::write(PID_FILE, pid.to_string()).await?;
    // init youki runtime
    fs::create_dir_all(YOUKI_ROOT).await?;

    // init bundle global path
    fs::create_dir_all(BUNDLE_PATH).await?;

    // init logs path
    fs::create_dir_all(LOGS_PATH).await?;
    // images path
    fs::create_dir_all(IMAGES_PATH).await?;
    Ok(())
}
pub async fn ensure_runtime_mounts() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    std::fs::create_dir_all("/run/netns")?;
    std::fs::create_dir_all("/sys/fs/cgroup")?;

    let mounts = std::fs::read_to_string("/proc/mounts").unwrap_or_default();
    let is_cgroup_mounted = mounts.lines().any(|line| {
        let parts: Vec<&str> = line.split_whitespace().collect();
        parts.get(1) == Some(&"/sys/fs/cgroup")
    });

    if !is_cgroup_mounted {
        log_info!("Mounting cgroup2 on /sys/fs/cgroup");
        let status = Command::new("mount")
            .args(["-t", "cgroup2", "none", "/sys/fs/cgroup"])
            .status()?;

        if !status.success() {
            return Err(log_error!("Failed to mount cgroup2 on /sys/fs/cgroup").into());
        }
    }

    Ok(())
}
