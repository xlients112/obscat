# Obscat Examples

Ready-to-run project templates demonstrating **Single Container** and **Zero-Build Multi-Service Deployment** workflows.

## Available Examples

| Folder | Mode | Description |
| :--- | :--- | :--- |
| [`single-container/`](./single-container/) | Single Container | Serves a static `index.html` page using `busybox` HTTPd with custom environment variables and cgroup resource limits. |
| [`multi-service-deployment/`](./multi-service-deployment/) | Multi-Service Deployment | Deploys two isolated services (`web` and `worker`) simultaneously from a single `obscat.toml` without building images. |

## Quick Usage

Before running either example, ensure the daemon is running and pull the base image:

```bash
sudo obscat daemon-start
sudo obscat image pull docker-hub busybox:latest
```
