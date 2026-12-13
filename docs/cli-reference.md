# CLI Reference

Complete reference for the `obscat` command-line interface.

> **Privilege Note:** Because `obscatd` manages kernel namespaces, cgroups, and OverlayFS mounts over a root-owned Unix Domain Socket (`/run/obscatd.sock`), commands that communicate with the daemon require `sudo` (or `root` privileges).

---

## Daemon & System Commands

### `daemon-start`
Start the `obscatd` background daemon.

```bash
sudo obscat daemon-start
```

### `daemon-check`
Verify that `obscatd` is running and reachable over `/run/obscatd.sock`.

```bash
sudo obscat daemon-check
```

### `version`
Display the installed `obscat` CLI version.

```bash
obscat version
```

---

## Image Management (`obscat image`)

### `image pull`
Download a base OCI image from a supported registry into `/var/lib/obscatd/images/`.

```bash
sudo obscat image pull <registry> <image:tag>
```

**Example:**
```bash
sudo obscat image pull docker-hub alpine:latest
```

### `image list`
List all base images currently stored locally.

```bash
sudo obscat image list
```

### `image build`
Snapshot an existing container's filesystem layer into a reusable base image.

```bash
sudo obscat image build <container_id> <name> <tag>
```

**Example:**
```bash
sudo obscat image build satrio-satriojink-bf0a82 my-custom-app latest
```

---

## Single Container Lifecycle

### `init-manifest`
Generate a starter `obscat.toml` manifest template in the current directory.

```bash
obscat init-manifest
```

### `create`
Read `obscat.toml` from the specified project path, prepare OverlayFS mounts and networking, and start the container instance.

```bash
sudo obscat create <path>
```

**Examples:**
```bash
# Inside the project directory
sudo obscat create .

# Pointing to an external directory
sudo obscat create /path/to/my-project
```

### `list`
Display a table of all managed containers, including their IDs, service/deployment names, base images, statuses, IP addresses, and port mappings.

```bash
sudo obscat list
```

### `state`
Inspect detailed runtime state metadata for a specific container.

```bash
sudo obscat state <container_id>
```

### `sneak`
Attach an interactive pseudo-terminal (TTY) shell session directly into a running container via gRPC streaming.

```bash
sudo obscat sneak <container_id>
```

* Automatically detects `/bin/bash` in the container rootfs and falls back to `/bin/sh`.
* Sets `TERM=xterm-256color` for full terminal color support.
* Type `exit` inside the container shell to cleanly restore host terminal settings and disconnect.

### `delete`
Stop and remove a single container instance defined by the manifest in `<path>`, cleaning up its OverlayFS mount, network namespace, and bundle directory.

```bash
sudo obscat delete <path>
```

**Examples:**
```bash
sudo obscat delete .
sudo obscat delete /path/to/my-project
```

---

## Multi-Service Deployment (`deploy` / `undeploy`)

### `init-deployment`
Initialize a new deployment workspace directory containing a template `obscat.toml` and `service/` directory.

```bash
obscat init-deployment <folder-name>
```

### `deploy`
Deploy all services defined in `obscat.toml` inside `<deployment-path>` simultaneously using zero-build OverlayFS mounts, and generate an `obscat.lock` file for state tracking.

```bash
sudo obscat deploy <deployment-path>
```

**Examples:**
```bash
# Inside the deployment workspace
sudo obscat deploy .

# From outside the deployment workspace
sudo obscat deploy /home/user/my-deployment
```

### `undeploy`
Read `obscat.lock` inside `<deployment-path>` and tear down all active containers belonging to that deployment, unmounting OverlayFS layers, removing network interfaces/namespaces, and deleting runtime bundles.

```bash
sudo obscat undeploy <deployment-path>
```

**Examples:**
```bash
sudo obscat undeploy .
sudo obscat undeploy /home/user/my-deployment
```

---

## Next Steps

* **[Manifest Specification (`obscat.toml`)](./manifest-guide.md)** — Detailed field reference for single containers, multi-service deployments, networking, and cgroup resource limits.
* **[Architecture & Internals](./architecture.md)** — Learn how `obscat` and `obscatd` operate under the hood.
