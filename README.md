<div align="center">
  <img src="obscat.png" alt="Obscat Logo" width="200">
  
  <h1>Obscat</h1>
  <p><strong>Fast, lightweight, zero-build OCI container engine manager.</strong></p>

  <p align="center">
    <img src="https://img.shields.io/badge/Rust-000000?logo=rust&logoColor=white" alt="Rust" />
    <img src="https://img.shields.io/badge/License-GNU_General_Public_License_v3.0-5A0E3B" alt="License" />
  </p>
</div>

---

## Why Obscat?

Traditional container workflows force you to write manifest like Dockerfile, build intermediate image layers, and run heavy background daemons just to deploy local or multi-service applications, And you require learning the basic syntax of a Dockerfile or manifest file, Obscat? It’s just a standard TOML file that’s easy to understand, with interactive fields.

**Obscat** eliminates the build step entirely:
* **Zero-Build Deployment:** Mount application directories directly onto shared base images via Linux **OverlayFS**—deploy 10+ isolated containers in ~1.1 seconds without building images.
* **Ultra-Low Footprint:** Written in Rust with an embedded **`libcontainer`** backend, `obscatd` consumes under **6 MB of RAM** at runtime.
* **Portable Static Binaries:** Supports both `glibc` (`gnu`) and static `musl` targets across `x86_64` and `aarch64`—running smoothly from cloud servers to minimal Alpine and embedded root filesystems.
* **Built-in Isolation & Networking:** Includes automatic Linux bridge networking (`xsvd0`), port forwarding, `cgroups` resource limits (`mem`, `cpu`, `pids`), and interactive TTY access (`obscat sneak`).

---

## Key Features

* **OCI Standard Compliant** — Full compatibility with Open Container Initiative (OCI) base images and runtime specifications.
* **Built-in Image Manager** — Pull and manage reusable base images directly from Docker Hub or snapshot running containers into new base images.
* **Single & Multi-Service Manifests** — Declarative `obscat.toml` configuration supporting both standalone containers and multi-service deployments.
* **Interactive TTY (`sneak`)** — Attach a full pseudo-terminal shell directly into any running container over local gRPC streaming.

---

## Getting Started

### Supported Platforms

Obscat supports **Linux** across the following targets:
* `x86_64-linux-gnu` & `x86_64-linux-musl`
* `aarch64-linux-gnu` & `aarch64-linux-musl`

### Installation

Install both **`obscat`** (CLI) and **`obscatd`** (daemon) automatically using the setup script (automatically detects architecture, `gnu`/`musl`, and installs required networking utilities):

```bash
curl -fsSL https://raw.githubusercontent.com/xlients112/obscat/main/install.sh | sh
```

Start and verify the daemon:

```bash
sudo obscat daemon-start
sudo obscat daemon-check
sudo obscat version
```

---

## Documentation

Full guides, CLI references, manifest specifications, and ready-to-use TOML examples are organized in the **[`docs/`](./docs/README.md)** directory:

* **[Documentation Index](./docs/README.md)**
* **[Installation & Setup](./docs/installation.md)**
* **[Quickstart Guide](./docs/quickstart.md)**
* **[CLI Reference](./docs/cli-reference.md)**
* **[Manifest Specification (`obscat.toml`)](./docs/manifest-guide.md)**
* **[Architecture & Internals](./docs/architecture.md)**
* **[Ready-to-Use Examples](./docs/examples/)**

---

## Benchmark Summary

Measured on a 2.0 GHz VPS (`6.8.0` kernel) deploying 11 containers simultaneously:

| Metric | Result |
| :--- | ---: |
| **Deployment Time (11 Containers)** | **1.101 seconds** |
| **Daemon Idle RAM** | **5.68 MB** |
| **Daemon Running RAM (Peak)** | **5.79 MB** (+0.11 MB overhead) |
| **CLI Peak RAM Usage** | **6.00 MB** |

See full methodology and test scripts in **[`benchmark/`](./benchmark)**.

---

## Contributing

Contributions are welcome! Whether reporting bugs, proposing features, or submitting pull requests, feel free to open an issue or PR.

---

## License

Distributed under the **GNU General Public License v3.0**. See [`LICENSE`](./LICENSE) for more information.
