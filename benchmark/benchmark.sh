#!/bin/bash

# Default configuration (can be overridden via CLI argument)
TARGET_DIR="${1:-.}"
REPORT_FILE="benchmark_report_$(date +%Y%m%d_%H%M%S).txt"
TMP_LOG=$(mktemp)
TMP_TIME=$(mktemp)

# Ensure background monitor is terminated if the script is interrupted
cleanup() {
    if [ -n "$MON_PID" ] && kill -0 "$MON_PID" 2>/dev/null; then
        kill "$MON_PID" 2>/dev/null
    fi
    rm -f "$TMP_LOG" "$TMP_TIME"
}
trap cleanup EXIT

# 1. Check if the obscatd daemon is currently running
DAEMON_PID=$(pgrep -x obscatd | head -n 1)
if [ -z "$DAEMON_PID" ]; then
    echo "[ERROR] Process 'obscatd' not found!"
    echo "Please run 'sudo obscat daemon-start' before starting the benchmark."
    exit 1
fi

echo "===================================================================="
echo " Starting Obscat Container Engine Benchmark..."
echo " Target Directory : $(realpath "$TARGET_DIR")"
echo " Daemon PID       : $DAEMON_PID"
echo "===================================================================="

# 2. Record baseline (Idle) daemon metrics before deployment
IDLE_STATS=$(ps -p "$DAEMON_PID" -o %cpu=,rss=)
IDLE_CPU=$(echo "$IDLE_STATS" | awk '{printf "%.2f", $1+0}')
IDLE_RAM_KB=$(echo "$IDLE_STATS" | awk '{print $2+0}')
IDLE_RAM_MB=$(awk "BEGIN {printf \"%.2f\", $IDLE_RAM_KB/1024}")

# 3. Start background sampler to log obscatd CPU & RAM every 0.1s (100ms)
(
    while kill -0 "$DAEMON_PID" 2>/dev/null; do
        ps -p "$DAEMON_PID" -o %cpu=,rss= >> "$TMP_LOG" 2>/dev/null
        sleep 0.1
    done
) &
MON_PID=$!

# Short pause to ensure sampler is ready
sleep 0.3

# 4. Execute deployment and measure high-precision wall-clock duration
START_TIME=$(date +%s.%N)

if [ -x "/usr/bin/time" ]; then
    /usr/bin/time -f "%M" -o "$TMP_TIME" obscat deploy "$TARGET_DIR"
    DEPLOY_STATUS=$?
    CLI_PEAK_KB=$(cat "$TMP_TIME" 2>/dev/null | tr -d '[:space:]')
else
    obscat deploy "$TARGET_DIR"
    DEPLOY_STATUS=$?
    CLI_PEAK_KB=0
fi

END_TIME=$(date +%s.%N)

# Capture trailing daemon spike, then stop background sampler
sleep 0.5
kill "$MON_PID" 2>/dev/null
wait "$MON_PID" 2>/dev/null

# 5. Record post-deployment (Running) daemon metrics
POST_STATS=$(ps -p "$DAEMON_PID" -o %cpu=,rss=)
POST_CPU=$(echo "$POST_STATS" | awk '{printf "%.2f", $1+0}')
POST_RAM_KB=$(echo "$POST_STATS" | awk '{print $2+0}')
POST_RAM_MB=$(awk "BEGIN {printf \"%.2f\", $POST_RAM_KB/1024}")

# 6. Calculate metrics & system information
DURATION=$(awk "BEGIN {printf \"%.3f\", $END_TIME - $START_TIME}")

PEAK_CPU=$(awk '{if($1>max) max=$1} END {printf "%.2f", max+0}' "$TMP_LOG")
PEAK_RAM_KB=$(awk '{if($2>max) max=$2} END {print max+0}' "$TMP_LOG")
PEAK_RAM_MB=$(awk "BEGIN {printf \"%.2f\", $PEAK_RAM_KB/1024}")
RAM_DELTA_MB=$(awk "BEGIN {printf \"%.2f\", $POST_RAM_MB - $IDLE_RAM_MB}")

if [ "$CLI_PEAK_KB" -gt 0 ] 2>/dev/null; then
    CLI_PEAK_MB=$(awk "BEGIN {printf \"%.2f MB\", $CLI_PEAK_KB/1024}")
else
    CLI_PEAK_MB="N/A (install 'time' pkg)"
fi

CPU_MODEL=$(lscpu | grep "Model name:" | sed 's/Model name:[[:space:]]*//' | head -n 1 | cut -c 1-46)
CPU_CORES=$(nproc)
TOTAL_RAM=$(free -h | awk '/^Mem:/ {print $2}')
AVAIL_RAM_BEFORE=$(free -h | awk '/^Mem:/ {print $7}')
KERNEL_VER=$(uname -r)

# Count active running containers
CONTAINER_COUNT=$(obscat list 2>/dev/null | grep -c "Running" || true)
if [ "$CONTAINER_COUNT" -eq 0 ]; then
    CONTAINER_COUNT=$(obscat list 2>/dev/null | tail -n +2 | grep -cve '^\s*$')
fi

# Calculate per-container averages
if [ "$CONTAINER_COUNT" -gt 0 ]; then
    AVG_TIME_MS=$(awk "BEGIN {printf \"%.2f ms\", ($DURATION * 1000) / $CONTAINER_COUNT}")
    THROUGHPUT=$(awk "BEGIN {printf \"%.2f containers/s\", $CONTAINER_COUNT / $DURATION}")
    RAM_PER_CONT_KB=$(awk "BEGIN {printf \"%.2f KB\", ($RAM_DELTA_MB * 1024) / $CONTAINER_COUNT}")
else
    AVG_TIME_MS="N/A"
    THROUGHPUT="N/A"
    RAM_PER_CONT_KB="N/A"
fi

STATUS_STR=$([ $DEPLOY_STATUS -eq 0 ] && echo "SUCCESS (Exit Code: 0)" || echo "FAILED (Exit Code: $DEPLOY_STATUS)")

# 7. Write formatted report to file
cat << EOF > "$REPORT_FILE"
====================================================================
                  OBSCAT CONTAINER ENGINE BENCHMARK
====================================================================
Timestamp        : $(date +"%Y-%m-%d %H:%M:%S %Z")
Target Path      : $(realpath "$TARGET_DIR")
Deploy Status    : $STATUS_STR
--------------------------------------------------------------------
SYSTEM SPECIFICATIONS
--------------------------------------------------------------------
OS / Kernel      : Linux $KERNEL_VER
CPU Model        : ${CPU_MODEL:-Unknown} (${CPU_CORES} vCPU)
Host Memory      : $TOTAL_RAM Total ($AVAIL_RAM_BEFORE Available)
Daemon PID       : $DAEMON_PID (obscatd)
Active Instances : $CONTAINER_COUNT running containers
====================================================================

1. EXECUTION TIME & THROUGHPUT METRICS
+------------------------------------------+-----------------------+

| Metric                                   | Value                 |
+------------------------------------------+-----------------------+

| Total Wall-Clock Deploy Time             | $(printf "%-21s" "${DURATION} s") |
| Average Time per Container               | $(printf "%-21s" "$AVG_TIME_MS") |
| Deployment Throughput                    | $(printf "%-21s" "$THROUGHPUT") |
| CLI Peak Memory Usage (obscat)           | $(printf "%-21s" "$CLI_PEAK_MB") |
+------------------------------------------+-----------------------+

2. DAEMON RESOURCE FOOTPRINT (obscatd)
+------------------------------------------+-----------+-----------+

| Lifecycle Phase                          | CPU (%)   | RAM (MB)  |
+------------------------------------------+-----------+-----------+

| Pre-Deploy (Idle)                        | $(printf "%-9s" "${IDLE_CPU}%") | $(printf "%-9s" "$IDLE_RAM_MB") |
| Peak Load (During Deploy)                | $(printf "%-9s" "${PEAK_CPU}%") | $(printf "%-9s" "$PEAK_RAM_MB") |
| Post-Deploy (Steady Running)             | $(printf "%-9s" "${POST_CPU}%") | $(printf "%-9s" "$POST_RAM_MB") |
+------------------------------------------+-----------+-----------+

| Net Daemon RAM Overhead (Idle->Running)  |           | $(printf "%-9s" "+${RAM_DELTA_MB} MB") |
| Daemon Overhead per Container            |           | $(printf "%-9s" "$RAM_PER_CONT_KB") |
+------------------------------------------+-----------+-----------+

====================================================================
Note: Daemon metrics sampled at 100ms intervals via procfs/ps.
====================================================================
EOF

echo ""
echo "Benchmark completed! Report saved to: $REPORT_FILE"
echo ""
cat "$REPORT_FILE"
