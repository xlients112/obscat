#!/bin/bash
set -e

DEPLOY_DIR="deploy-test"
COUNT="${1:-300}"

echo "[1/3] Configuring kernel parameters for $COUNT containers..."
# Increase inotify, PID, and ARP cache limits (essential for hundreds of veth/bridge interfaces)
sudo sysctl -w fs.inotify.max_user_instances=8192 >/dev/null
sudo sysctl -w fs.inotify.max_user_watches=524288 >/dev/null
sudo sysctl -w kernel.pid_max=4194304 >/dev/null
sudo sysctl -w net.ipv4.neigh.default.gc_thresh1=1024 >/dev/null 2>&1 || true
sudo sysctl -w net.ipv4.neigh.default.gc_thresh2=2048 >/dev/null 2>&1 || true
sudo sysctl -w net.ipv4.neigh.default.gc_thresh3=4096 >/dev/null 2>&1 || true

# Note: ulimit must be set in the same shell where obscatd is started
ulimit -n 1048576 2>/dev/null || ulimit -n 65535 2>/dev/null || true

echo "[2/3] Cleaning and creating directory ./$DEPLOY_DIR..."
rm -rf "$DEPLOY_DIR"
mkdir -p "$DEPLOY_DIR/service"

echo "[3/3] Generating $COUNT service directories and obscat.toml..."
python3 - << PY
import os

base_dir = "$DEPLOY_DIR"
count = $COUNT

with open(os.path.join(base_dir, "obscat.toml"), "w") as f:
    f.write('[package]\nname = "deploy-test"\nversion = "0.1.0"\n\n')
    for i in range(1, count + 1):
        svc_name = f"app-{i}"
        svc_dir = os.path.join(base_dir, "service", svc_name)
        os.makedirs(svc_dir, exist_ok=True)
        with open(os.path.join(svc_dir, "index.txt"), "w") as sf:
            sf.write(f"hello from {svc_name}\n")

        f.write(f"""[service.{svc_name}]
image = "alpine:latest"
destination = "/app"
command = ["/bin/sleep", "infinity"]
workdir = "/app"

[service.{svc_name}.resources]
mem = "4M"
pids = 8

""")
print(f"Done! {count} services have been created in ./{base_dir}")
PY

echo ""
echo "[TIP] Before running benchmark.sh, make sure obscatd is started with high open-file limits:"
echo "      sudo bash -c 'ulimit -n 1048576 && obscat daemon-start'"
