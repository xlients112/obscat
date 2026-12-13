# Obscat Documentation

Welcome to the official documentation for **Obscat** — a fast, lightweight, zero-build OCI container engine manager written in Rust with an integrated `libcontainer` backend and OverlayFS deployment engine.

---

## Documentation Index

| Section | File | Description |
| :--- | :--- | :--- |
| **Installation & Setup** | [`installation.md`](./installation.md) | System prerequisites, supported architectures (`x86_64`, `aarch64` GNU/musl), automated installation, and daemon initialization (`obscatd`). |
| **Quickstart Guide** | [`quickstart.md`](./quickstart.md) | Step-by-step walkthrough to start the daemon, pull base images, and run your first container in under 2 minutes. |
| **CLI Reference** | [`cli-reference.md`](./cli-reference.md) | Complete command reference for `obscat` (`image`, `create`, `deploy`, `undeploy`, `sneak`, `list`, `state`, `delete`). |
| **Manifest Specification** | [`manifest-guide.md`](./manifest-guide.md) | Detailed schema reference for `obscat.toml` across Single Container and Multi-Service Deployment modes, including networking and resource limits. |
| **Architecture & Internals** | [`architecture.md`](./architecture.md) | How `obscat` CLI communicates with `obscatd` over Unix Domain Sockets (gRPC), OverlayFS zero-build layering, cgroups v2, and network namespaces. |
| **Manifest Examples** | [`examples/`](./examples/) | Ready-to-use `obscat.toml` templates for single containers, multi-service deployments, custom networking, and cgroup resource limits. |

---

## Recommended Reading Path

1. **New to Obscat?** Start with **[Installation & Setup](./installation.md)** and follow the **[Quickstart Guide](./quickstart.md)**.
2. **Deploying Applications?** Read the **[Manifest Specification](./manifest-guide.md)** and copy a template from **[`examples/`](./examples/)**.
3. **Managing Running Containers?** Check the **[CLI Reference](./cli-reference.md)** (including interactive TTY access via `obscat sneak`).

---

## Planned Directory Layout (`docs/`)

To keep the documentation modular and easy to maintain, organize the `docs/` folder using the following structure:

```text
docs/
├── README.md              # Documentation hub & navigation index (this file)
├── installation.md        # Prerequisites, install script, musl/minimal rootfs notes
├── quickstart.md          # End-to-end first container & deployment tutorial
├── cli-reference.md       # All CLI flags, arguments, and usage examples
├── manifest-guide.md      # Full TOML reference (package, container, service, env, resources)
├── architecture.md        # gRPC UDS, libcontainer, OverlayFS, and bridge networking (xsvd0)
└── examples/
      ├── README.md
      ├── single-container/
      │   ├── obscat.toml
      │   └── index.html
      └── multi-service-deployment/
          ├── obscat.toml
          └── service/
              ├── web/
              │   └── index.html
              └── worker/
                  └── run.sh
```

---

## Additional Resources

* **Main Repository:** [xlients112/obscat](https://github.com/xlients112/obscat)
* **Performance Benchmarks:** [`../benchmark`](../benchmark)
* **License:** [GNU General Public License v3.0](../LICENSE)
