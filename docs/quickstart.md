# Quickstart Guide

Walk through starting the background daemon, fetching a base image, launching a single container, opening an interactive shell, and deploying multiple services without building images.

---

## 1. Start and Verify the Daemon

Ensure the background daemon is running and reachable over the local Unix Domain Socket (`/run/obscatd.sock`):

```bash
sudo obscat daemon-start
sudo obscat daemon-check
```

---

## 2. Pull a Base Image

Download a base OCI image from Docker Hub and verify it appears in your local image store:

```bash
sudo obscat image pull docker-hub alpine:latest
sudo obscat image list
```

---

## 3. Run a Single Container

Create a project directory, initialize a manifest template, and launch the container.

```bash
mkdir hello-obscat && cd hello-obscat
sudo obscat init-manifest
```

Edit `obscat.toml` to define your package and container command:

```toml
[package]
name = "hello-obscat"
version = "0.1.0"

[container]
image = "alpine:latest"
command = ["sh", "-c", "while true; do sleep 3600; done"]
```

Create and inspect the running instance:

```bash
sudo obscat create .
sudo obscat list
```

---

## 4. Access the Container Shell (`sneak`)

Open an interactive pseudo-terminal (TTY) session inside the running container using its ID from `obscat list`:

```bash
sudo obscat sneak <container_id>
```

Type `exit` inside the container prompt to return to your host terminal.

---

## 5. Zero-Build Multi-Service Deployment

Deployment mode mounts application directories directly into container root filesystems via OverlayFS so multiple services launch in one step.

1. Initialize a deployment workspace:
   ```bash
   sudo obscat init-deployment web-stack
   cd web-stack
   ```
2. Place your application files inside `service/<service-name>/`.
3. Configure `obscat.toml` with one or more `[service.<name>]` blocks:
   ```toml
   [package]
   name = "web-stack"
   version = "0.1.0"

   [service.frontend]
   image = "alpine:latest"
   destination = "/srv"
   command = ["/bin/sh", "-c", "sleep infinity"]
   ```
4. Deploy and later tear down all services in the workspace:
   ```bash
   sudo obscat deploy .
   sudo obscat undeploy .
   ```

---

## Next Steps

* **[CLI Reference](./cli-reference.md)** — Explore all subcommands, flags, and container lifecycle operations.
* **[Manifest Specification](./manifest-guide.md)** — Configure environment variables, port forwarding, custom bridge IPs, and cgroup limits.
* **[Examples](./examples/)** — Copy ready-made TOML templates for common workloads.
