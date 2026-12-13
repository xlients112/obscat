# Architecture & Internals

**Obscat** is designed around a split client-daemon architecture written in Rust, prioritizing low memory overhead (~5.7 MB idle daemon RAM), fast startup times, and zero-build application deployments.

---

## High-Level Architecture

```text
┌──────────────────────┐       gRPC over UDS        ┌──────────────────────────────────────────┐
│     obscat (CLI)     │ ─────────────────────────► │             obscatd (Daemon)             │
│                      │   /run/obscatd.sock        │                                          │
│ • clap CLI parser    │ ◄───────────────────────── │ • Tonic gRPC Server                      │
│ • Raw-mode PTY proxy │   Unary & BiDi Streaming   │ • Integrated libcontainer / liboci-cli   │
└──────────────────────┘                            │ • OverlayFS & Bundle Lifecycle Manager   │
                                                    │ • Bridge Network (xsvd0) & Port Forward  │
                                                    │ • State Reconciliation Engine            │
                                                    └────────────────────┬─────────────────────┘
                                                                         │
                                                                         ▼
                                                    ┌──────────────────────────────────────────┐
                                                    │              Linux Kernel                │
                                                    │ • Namespaces (pid, net, mnt, uts, ipc)   │
                                                    │ • cgroups v2 (/sys/fs/cgroup)            │
                                                    │ • OverlayFS (lower/upper/work/rootfs)    │
                                                    │ • veth pairs & netns (/run/netns)        │
                                                    └──────────────────────────────────────────┘
```

---

## 1. Client-Daemon Communication (gRPC over UDS)

Obscat separates user interaction from privileged container execution:

* **`obscat` (Thin CLI Client):** Parses TOML manifests (`obscat.toml`) and CLI arguments using `clap`, then forwards requests over a local **Unix Domain Socket** (`/run/obscatd.sock`).
* **`obscatd` (Privileged Daemon):** Listens on `/run/obscatd.sock` via `tonic` (`UnixListenerStream`), ensuring zero TCP port exposure and minimal IPC latency.
* **Interactive TTY Streaming (`sneak`):** Uses a **gRPC bidirectional stream** paired with `SCM_RIGHTS` file descriptor passing (`passfd`). When `obscat sneak` runs:
  1. `obscatd` binds a temporary console socket and instructs `libcontainer` to allocate a pseudo-terminal (`tty: true, detach: true`).
  2. `obscatd` receives the PTY master file descriptor, duplicates it via `libc::dup` into independent async reader and writer descriptors (preventing read/write lock contention), and bridges raw bytes over gRPC.
  3. The CLI switches the local host terminal into raw mode (`crossterm`) so control keys (`Ctrl+C`, `Tab`, arrow keys) pass directly into the container shell.

---

## 2. Integrated OCI Runtime (`libcontainer`)

Rather than shelling out to external CLI binaries for every container operation, `obscatd` embeds **`libcontainer`** and **`liboci-cli`** directly:

* Generates compliant OCI runtime specifications (`config.json`) per container bundle.
* Configures isolated Linux namespaces (`pid`, `network`, `ipc`, `uts`, `mount`) and sets the container hostname to match its generated `container_id`.
* Applies default Linux capabilities (`CAP_NET_BIND_SERVICE`, `CAP_SETUID`, `CAP_SETGID`, `CAP_CHOWN`, etc.) while keeping containers isolated.
* Automatically initializes `/sys/fs/cgroup` (`cgroup2` with `tmpfs` fallback) and `/run/netns` at daemon startup so Obscat operates reliably even on minimal root filesystems without `systemd`.

---

## 3. Zero-Build OverlayFS Storage Model

Traditional container workflows require building and pushing a new image layer whenever application code changes. Obscat eliminates this step in Deployment and Single Container modes using **OverlayFS**:

```text
/var/lib/obscatd/
├── images/
│   └── <image_name_tag>/rootfs/       # Read-only base layer (lowerdir)
└── bundles/
    └── <container_id>/
        ├── config.json                # Generated OCI runtime spec
        ├── upper/                     # Container writable layer (upperdir)
        ├── work/                      # Kernel OverlayFS work directory (workdir)
        └── rootfs/                    # Merged mount point seen by container
```

1. **Base Image Layer (`lowerdir`):** Extracted OCI image layers stored once under `/var/lib/obscatd/images/` and shared across any number of containers.
2. **Copy-on-Write Layer (`upperdir`):** Isolates runtime writes per container instance.
3. **Direct Application Injection:** Application source directories are copied or mounted directly into the container's target `destination` path prior to container startup, enabling sub-second multi-container deployments.

---

## 4. Networking (`xsvd0` Bridge & Namespaces)

On startup, `obscatd` provisions a global Linux bridge interface named **`xsvd0`** (`172.19.0.1/16`):

1. **Network Namespace Isolation:** Each container gets a dedicated network namespace registered under `/run/netns/<container_id>`.
2. **`veth` Pair Wiring:** `obscatd` creates a virtual Ethernet (`veth`) pair, attaches one end (`vh_<hash>`) to the `xsvd0` bridge on the host, and moves the peer interface into the container's network namespace.
3. **IP Allocation & Port Forwarding:** Assigns either a user-defined static IP (`ip_address`) or an available IP from `172.19.0.0/16`, and configures host-to-container port forwarding rules (`<host_port>:<container_port>`).

---

## 5. Cgroup Resource Enforcement

When `[container.resources]` or `[service.<name>.resources]` is specified in `obscat.toml`, `obscatd` populates `/linux/resources` inside `config.json`:

* **Memory (`memory.max` / `memory.swap.max`):** Converts human-readable units (`256M`, `1.5GB`, `512KiB`) into exact byte limits.
* **CPU (`cpu.max`):** Translates fractional core values (`0.5`, `1.0`, `2.0`) into CFS bandwidth quotas (`quota = cpu * 100,000µs`, `period = 100,000µs`).
* **PIDs (`pids.max`):** Caps maximum concurrent tasks inside the container cgroup to prevent fork bombs.

---

## 6. State Reconciliation

Whenever `obscatd` starts or restarts, its **Reconciliation Engine** scans existing runtime states and `obscat.lock` snapshots:

* Compares expected container states against live `libcontainer` process states.
* Automatically restarts containers whose actual state has drifted (e.g., after an unexpected daemon restart) using the frozen manifest stored in `obscat.lock`.
* Cleans up stale network namespaces, `veth` interfaces, and OverlayFS mounts during `delete` or `undeploy` operations.

---

## Next Steps

* **[Manifest Examples](./examples/)** — Copy ready-to-use `obscat.toml` templates into your workspace.
* **[Back to Documentation Index](./README.md)**
