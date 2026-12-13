# Manifest Specification (`obscat.toml`)

Obscat uses declarative TOML manifests (`obscat.toml`) to configure container workloads, OverlayFS application mounts, networking, environment variables, and cgroup resource limits.

There are two manifest modes depending on your workflow:
1. **Single Container Mode** (`[package]` + `[container]`) — Used with `sudo obscat create` and `sudo obscat delete`.
2. **Multi-Service Deployment Mode** (`[package]` + `[service.<name>]`) — Used with `sudo obscat deploy` and `sudo obscat undeploy`.

---

## 1. `[package]` Section (Required in Both Modes)

Defines project metadata and serves as the prefix for generated container and deployment IDs.

| Field | Type | Required | Description |
| :--- | :--- | :--- | :--- |
| `name` | `String` | **Yes** | Project or deployment name. In Deployment mode, this should match your deployment directory name. |
| `version` | `String` | **Yes** | Semantic version of your workload (e.g., `"0.1.0"`). |

```toml
[package]
name = "my-app"
version = "0.1.0"
```

---

## 2. Single Container Mode (`[container]`)

Used when managing a single standalone container inside a project directory.

### Schema Reference (`ContainerConfig`)

| Field | Type | Required | Default | Description |
| :--- | :--- | :--- | :--- | :--- |
| `image` | `String` | **Yes** | — | Base image name and tag installed locally (e.g., `"alpine:latest"`). |
| `command` | `Vec<String>` | **Yes** | — | Entrypoint command and arguments executed inside the container. |
| `source` | `PathBuf` | No | `""` (empty) | Host path to your application files (e.g., `"."` or `"./dist"`). |
| `destination` | `String` | No | `""` (empty) | Target mount path inside the container rootfs (e.g., `"/app"`). |
| `workdir` | `Option<String>` | No | `None` | Working directory inside the container when `command` starts. |
| `ports` | `Option<String>` | No | `None` | Host-to-container port forwarding mapping (`"<host_port>:<container_port>"`, e.g., `"8080:80"`). |
| `network_mode` | `Option<String>` | No | `None` | Network driver mode (e.g., `"bridge"`). Defaults to the global `xsvd0` bridge if omitted. |
| `ip_address` | `Option<String>` | No | `None` | Static IPv4 address assigned inside the `172.19.0.0/16` subnet (e.g., `"172.19.0.50"`). |
| `env` | `HashMap<String, String>` | No | `{}` | Key-value environment variables injected via `[container.env]`. |
| `resources` | `Option<ResourceConfig>` | No | `None` | Optional cgroup resource limits defined under `[container.resources]`. |

### Complete Single Container Example

```toml
[package]
name = "web-api"
version = "0.1.0"

[container]
image = "alpine:latest"
source = "."
destination = "/app"
command = ["/bin/sh", "-c", "httpd -f -p 80 -h /app"]
workdir = "/app"
ports = "8080:80"
network_mode = "bridge"
ip_address = "172.19.0.25"

[container.env]
APP_ENV = "production"
PORT = "80"

[container.resources]
mem = "256M"
cpu = 0.5
pids = 128
```

---

## 3. Multi-Service Deployment Mode (`[service.<name>]`)

Used in deployment workspaces to launch and manage multiple isolated containers simultaneously without building intermediate images.

### Directory Convention

```text
my-deployment/
├── obscat.toml              # Deployment manifest
└── service/
    ├── frontend/            # Source files for [service.frontend]
    └── backend/             # Source files for [service.backend]
```

### Schema Reference (`ServiceConfig`)

Each service is defined under `[service.<service_name>]` (stored in a `HashMap<String, ServiceConfig>`):

| Field | Type | Required | Default | Description |
| :--- | :--- | :--- | :--- | :--- |
| `image` | `String` | **Yes** | — | Base image name and tag installed locally. |
| `command` | `Vec<String>` | **Yes** | — | Command and arguments executed inside the service container. |
| `source` | `Option<String>` | No | `None` | Custom host path to service files. If omitted, defaults to `./service/<service_name>`. |
| `destination` | `String` | No | `""` (empty) | Target path inside the container rootfs where source files are copied/mounted. |
| `workdir` | `Option<String>` | No | `None` | Working directory inside the container. |
| `ports` | `Option<String>` | No | `None` | Port forwarding rule (`"<host_port>:<container_port>"`, e.g., `"8080:80"`). |
| `network_mode` | `Option<String>` | No | `None` | Network mode (defaults to the `xsvd0` bridge network). |
| `ip_address` | `Option<String>` | No | `None` | Static IPv4 address for this service container. |
| `env` | `HashMap<String, String>` | No | `{}` | Environment variables defined under `[service.<name>.env]`. |
| `resources` | `Option<ResourceConfig>` | No | `None` | Optional cgroup limits defined under `[service.<name>.resources]`. |

### Complete Multi-Service Deployment Example

```toml
[package]
name = "satrio"
version = "0.1.0"

[service.web]
image = "arm64v8/busybox:latest"
destination = "/www"
command = ["/bin/httpd", "-f", "-p", "80", "-h", "/www"]
workdir = "/www"
ports = "8080:80"

[service.web.env]
APP_ENV = "production"

[service.web.resources]
mem = "512M"
cpu = 1.0
pids = 200

[service.worker]
image = "arm64v8/busybox:latest"
command = ["sh", "-c", "while true; do sleep 3600; done"]

[service.worker.resources]
mem = "128M"
cpu = 0.25
pids = 64
```

---

## 4. Resource Limits (`[*.resources]`)

Resource limits are optional and enforced directly by the Linux kernel via **cgroups** (`/sys/fs/cgroup`) in the generated OCI runtime specification (`config.json`).

### Schema Reference (`ResourceConfig`)

| Field | Type | Required | Description |
| :--- | :--- | :--- | :--- |
| `mem` | `Option<String>` | No | Maximum RAM allocation (also sets swap limit to prevent swap spillover). |
| `cpu` | `Option<f64>` | No | CPU core quota using CFS bandwidth control (`quota = cpu * 100000µs`). |
| `pids` | `Option<i64>` | No | Maximum number of concurrent processes/threads inside the container (prevents fork bombs). |

### Supported `mem` Formats (Case-Insensitive)

| Unit Suffix | Multiplier | Examples |
| :--- | :--- | :--- |
| *(none)* or `B` | `1` byte | `"268435456"`, `"1048576B"` |
| `K`, `KB`, `Ki`, `KiB` | `1024` bytes | `"512K"`, `"512KB"`, `"512KiB"` |
| `M`, `MB`, `Mi`, `MiB` | `1024²` bytes | `"256M"`, `"256MB"`, `"256MiB"` |
| `G`, `GB`, `Gi`, `GiB` | `1024³` bytes | `"1G"`, `"1GB"`, `"1.5GB"`, `"2 GiB"` |

### Supported `cpu` Formats

* `"0.25"` — 25% of 1 CPU core (`25,000µs` per `100,000µs` period)
* `"0.5"` — 50% of 1 CPU core (`50,000µs` per `100,000µs` period)
* `"1.0"` — 1 full CPU core (`100,000µs` per `100,000µs` period)
* `"2.0"` — 2 full CPU cores (`200,000µs` per `100,000µs` period)

---

## 5. Generated Lockfiles (`obscat.lock`)

When `sudo obscat create` or `sudo obscat deploy` runs, Obscat writes a lockfile (`obscat.lock`) recording active container IDs and a frozen snapshot of your manifest (`frozen_manifest`).

* **Single Container Lock (`ManifestLock`):** Stores `container_id`, `active_containers`, and `frozen_manifest`.
* **Deployment Lock (`ManifestLock`):** Stores `deployment_id`, `active_containers`, and `frozen_manifest`.

**Do not manually edit `obscat.lock` while containers are running.** `obscatd` relies on this file for:
1. Automatic state reconciliation and container restarts when `obscatd` boots.
2. Clean teardown of OverlayFS mounts, network namespaces, and bundles during `sudo obscat delete` or `sudo obscat undeploy`.

---

## Next Steps

* **[Manifest Examples](./examples/)** — Ready-to-use `.toml` files you can copy into your projects.
* **[Architecture & Internals](./architecture.md)** — How `obscat` translates `obscat.toml` into OCI bundles, OverlayFS mounts, and network namespaces.
