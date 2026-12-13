<div align="center">
  <img src="obscat.png" alt="Obscat Logo" width="200">
  
  <h1>Obscat</h1>
  <p><strong>Fast, lightweight, zero-build container engine manager built with Rust.</strong></p>

<p align="center">
  <img src="https://img.shields.io/badge/Rust-000000?logo=rust&logoColor=white" alt="Rust" />
  <img src="https://img.shields.io/badge/License-GNU_General_Public_License_v3.0-5A0E3B" alt="License" />
</p>
</div>

## Description

**Obscat container engine manager** fast, lightweight, zero build, and high-performance to create container and deployment can make 10+ container in one command on your system.

Built with rust and integrated libcontainer backend, Deployment mode with zero-build with the OverlayFS system.

---

## Key Features

* **OCI Standard Compliant** – Full compatibility with Open Container Initiative (OCI) images and runtimes.
* **Image manager** – Manage your own base images for use in multiple containers with docker-hub repository.
* **Resource Efficient** – Minimal CPU and memory footprint compared to traditional container daemons.
* **Zero build with deployment mode** –  Register your deployment folder to make more than 1 instance container in one command without build anything.

---

## Getting Started

### Prerequisites
* we supported linux only with Architecture for now
* aarch64-gnu, x86_64-gnu

### Installation

You can install `Obscat container engine` instantly using our automated setup script. Run the following command in your terminal:

```bash
curl -fsSL https://raw.githubusercontent.com/xlients112/obscat/main/install.sh | sh
```

---

***BINARY***
* obscat
* obscatd

---

## Documentation

Full documentation, CLI references, manifest specifications, and ready-to-use TOML examples are available in the **[`docs/`](./docs/README.md)** directory:

* **[Full Use Guide](./docs/README.md)**

---

### Benchmark
#### Deployment Performance

| Metric | Result |
|---|---:|
| Containers Deployed | 11 Containers |
| Deployment Time (Wall Clock) | **1.101 seconds** |
| CLI Peak RAM Usage | 6.00 MB |
| Command Execution Status | Success |

#### Daemon Resource Consumption

| Condition | CPU Usage | RAM Usage |
|---|---:|---:|
| Before Deployment (Idle) | 0.0% | 5.68 MB |
| During Deployment (Peak) | 0.00% | 5.79 MB |
| After Deployment (Running) | 0.0% | 5.79 MB |

#### Memory Overhead

| Metric | Result |
|---|---:|
| Idle RAM | 5.68 MB |
| Running RAM | 5.79 MB |
| RAM Increase | **+0.11 MB** |

**See full benchmark:** [Benchmark](https://github.com/xlients112/obscat/tree/main/benchmark)

---

## Contributing

Contributions are welcome! Whether it is reporting a bug, proposing new features, or submitting a pull request, your help makes `obscat` better.

---

## License

Distributed under the **GNU General-Public-License V3.0 LICENSE**. See `LICENSE` for more information.
