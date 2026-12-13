#!/bin/sh
INTERVAL="${INTERVAL_SEC:-10}"

echo "[worker] Started background job on host: $(hostname)"
while true; do
  echo "[worker] Heartbeat at $(date -u '+%Y-%m-%dT%H:%M:%SZ')"
  sleep "$INTERVAL"
done
