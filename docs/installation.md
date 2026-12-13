# Installation & Setup

This guide covers system requirements, supported architectures, automated and manual installation methods, and daemon setup for **Obscat** (`obscat` CLI and `obscatd` daemon).

---

## System Prerequisites

Obscat runs natively on Linux and relies directly on kernel isolation primitives (`namespaces`, `cgroups`, and `OverlayFS`).

### Operating System & Kernel Requirements
* **OS:** Linux (Debian, Ubuntu, Alpine Linux, Arch, Fedora, or minimal rootfs / User-Mode Linux environments).
* **Privileges:** use `sudo` to use `obscatd` and execute container lifecycle operations (`mount`, `unshare`, network namespace setup, and `cgroups` management).
* **Kernel Features Required:**
  * `CONFIG_OVERLAY_FS` (OverlayFS support for zero-build image layering)
  * `CONFIG_CGROUPS` & `CONFIG_CGROUP_PIDS` / `CONFIG_MEMCG` / `CONFIG_CFS_BANDWIDTH` (cgroups v2 or v1 for resource limits)
  * `CONFIG_NAMESPACES` (`pid`, `net`, `ipc`, `uts`, `mnt`)
  * `CONFIG_VETH` & `CONFIG_BRIDGE` (for bridge networking `xsvd0` and port forwarding)

### Supported Architectures

| Architecture | libc Target | Status | Notes |
| :--- | :--- | :--- | :--- |
| **`x86_64`** | `x86_64-unknown-linux-gnu` | Supported | Standard glibc Linux distributions |
| **`x86_64`** | `x86_64-unknown-linux-musl` | Supported | Static binary for Alpine / minimal rootfs |
| **`aarch64` (ARM64)** | `aarch64-unknown-linux-gnu` | Supported | ARM64 servers, SBCs, and Debian/Ubuntu ARM64 |
| **`aarch64` (ARM64)** | `aarch64-unknown-linux-musl` | Supported | Static binary for Alpine ARM64 / UML / embedded Linux |

---

## Option 1: Automated Installation (Recommended)

You can install both `obscat` and `obscatd` directly using the official installation script:

```bash
curl -fsSL https://raw.githubusercontent.com/xlients112/obscat/refs/heads/main/install.sh | sh
```

The installer will automatically:
1. Detect your CPU architecture (`x86_64` or `aarch64`).
2. Download the precompiled `obscat` (CLI) and `obscatd` (daemon) binaries.
3. Install both binaries into `/usr/local/bin/` with executable permissions (`chmod +x`).
4. Prepare base runtime directories (`/var/lib/obscatd`, `/var/log/obscatd`, `/run/netns`).

---

## Option 2: Building from Source

If you want to compile Obscat yourself or target a static `musl` environment:

### 1. Build Dependencies
Ensure you have the Rust toolchain (`cargo` / `rustc`) and Protocol Buffers compiler (`protobuf-compiler` / `protoc`) installed:

```bash
# Debian / Ubuntu
sudo apt update && sudo apt install -y build-essential protobuf-compiler

# Alpine Linux
apk add build-base protobuf-dev rust cargo
```

### 2. Clone and Compile

**For standard `gnu` targets:**
```bash
git clone https://github.com
cd obscat
cargo build --release
```

**For static `musl` targets (using `cargo-zigbuild`):**
```bash
rustup target add aarch64-unknown-linux-musl # or x86_64-unknown-linux-musl
cargo install cargo-zigbuild
cargo zigbuild --release --target aarch64-unknown-linux-musl
```

### 3. Install Binaries
Copy the compiled binaries to your system PATH:

```bash
sudo cp target/release/obscat /usr/local/bin/
sudo cp target/release/obscatd /usr/local/bin/
sudo chmod +x /usr/local/bin/obscat /usr/local/bin/obscatd
```
*(If building for a specific `--target`, copy from `target/<target-triple>/release/`).*

---

## Starting & Verifying the Daemon

Obscat uses a client-server architecture communicating locally over a **Unix Domain Socket** (`/run/obscatd.sock`):
* **`obscatd`**: Background daemon managing `libcontainer`, OverlayFS mounts, bridge networking (`xsvd0`), and container state reconciliation.
* **`obscat`**: Lightweight CLI client used to send commands to `obscatd`.

### 1. Start the Daemon
Start `obscatd` via the CLI helper or directly as root:

```bash
sudo obscat daemon-start
```
*(Alternatively, run `sudo obscatd &` in minimal environments without a service manager).*

### 2. Verify Daemon & CLI Status
Check that the CLI can communicate with `obscatd` over the Unix Domain Socket:

```bash
obscat daemon-check
obscat version
```

---

## Notes for Minimal Rootfs & Alpine Linux (Non-systemd)

On distributions without `systemd` (such as **Alpine Linux** with OpenRC or **User-Mode Linux**), `/sys/fs/cgroup` may not be mounted automatically at boot.

* `obscatd` automatically checks `/proc/mounts` on startup and mounts `cgroup2` on `/sys/fs/cgroup` (falling back to `tmpfs` cgroup v1 if the kernel does not advertise `cgroup2`).
* If you run `obscatd` in a custom init script, ensure `/sys` and `/proc` are mounted before starting `obscatd`.
* Daemon logs are written to `/var/log/obscatd/obscatd.log`.

---

## Next Steps

* Continue to the **[Quickstart Guide](./quickstart.md)** to pull an image and deploy your first container.
* Explore the **[Manifest Specification](./manifest-guide.md)** to configure `obscat.toml`.
