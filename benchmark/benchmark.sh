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

# Helper: Sum total RSS (in KB) across ALL obscatd processes
get_daemon_rss_kb() {
    local pids
    pids=$(pgrep -x obscatd | tr '\n' ',' | sed 's/,$//')
    if [ -z "$pids" ]; then
        echo 0
    else
        ps -p "$pids" -o rss= 2>/dev/null | awk '{sum+=$1} END {print sum+0}'
    fi
}

# Helper: Read total CPU jiffies (utime + stime) across ALL obscatd processes from /proc
get_daemon_cpu_ticks() {
    local total=0
    for pid in $(pgrep -x obscatd); do
        if [ -r "/proc/$pid/stat" ]; then
            ticks=$(awk '{print $14 + $15}' "/proc/$pid/stat" 2>/dev/null)
            total=$((total + ${ticks:-0}))
        fi
    done
    echo "$total"
}

# Helper: Count currently running containers
get_running_containers() {
    local count
    count=$(obscat list 2>/dev/null | grep -c "Running" || true)
    if [ "$count" -eq 0 ]; then
        count=$(obscat list 2>/dev/null | tail -n +2 | grep -cve '^\s*$' || true)
    fi
    echo "${count:-0}"
}

# 1. Check if the obscatd daemon is currently running
DAEMON_PIDS=$(pgrep -x obscatd | tr '\n' ' ' | sed 's/ $//')
if [ -z "$DAEMON_PIDS" ]; then
    echo "[ERROR] Process 'obscatd' not found!"
    echo "Please run 'sudo obscat daemon-start' before starting the benchmark."
    exit 1
fi

CLK_TCK=$(getconf CLK_TCK 2>/dev/null || echo 100)
BEFORE_CONT_COUNT=$(get_running_containers)

echo "===================================================================="
echo " Starting Obscat Container Engine Benchmark..."
echo " Target Directory  : $(realpath "$TARGET_DIR")"
echo " Daemon PID(s)     : $DAEMON_PIDS"
echo " Existing Cont.    : $BEFORE_CONT_COUNT"
echo "===================================================================="

# 2. Record baseline (Idle) daemon & host memory metrics
IDLE_RAM_KB=$(get_daemon_rss_kb)
IDLE_RAM_MB=$(awk "BEGIN {printf \"%.2f\", $IDLE_RAM_KB/1024}")
HOST_USED_BEFORE_KB=$(free -k | awk '/^Mem:/ {print $3}')
HOST_USED_BEFORE_MB=$(awk "BEGIN {printf \"%.2f\", $HOST_USED_BEFORE_KB/1024}")

# 3. Start background sampler to measure instantaneous CPU (%) & total RSS every 0.1s
(
    PREV_TICKS=$(get_daemon_cpu_ticks)
    PREV_TIME=$(date +%s.%N)
    while [ -n "$(pgrep -x obscatd)" ]; do
        sleep 0.1
        CURR_TICKS=$(get_daemon_cpu_ticks)
        CURR_TIME=$(date +%s.%N)
        CURR_RSS_KB=$(get_daemon_rss_kb)

        INST_CPU=$(awk -v t1="$PREV_TICKS" -v t2="$CURR_TICKS" -v s1="$PREV_TIME" -v s2="$CURR_TIME" -v hz="$CLK_TCK" '
            BEGIN {
                dt = s2 - s1;
                if (dt > 0 && t2 >= t1) {
                    printf "%.2f", ((t2 - t1) / hz) / dt * 100;
                } else {
                    print "0.00";
                }
            }')
        echo "$INST_CPU $CURR_RSS_KB" >> "$TMP_LOG"
        PREV_TICKS=$CURR_TICKS
        PREV_TIME=$CURR_TIME
    done
) &
MON_PID=$!

# Short pause to capture idle baseline samples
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

# Capture trailing daemon activity, then stop background sampler
sleep 0.5
kill "$MON_PID" 2>/dev/null
wait "$MON_PID" 2>/dev/null

# 5. Record post-deployment (Running) metrics
POST_RAM_KB=$(get_daemon_rss_kb)
POST_RAM_MB=$(awk "BEGIN {printf \"%.2f\", $POST_RAM_KB/1024}")
HOST_USED_AFTER_KB=$(free -k | awk '/^Mem:/ {print $3}')
HOST_USED_AFTER_MB=$(awk "BEGIN {printf \"%.2f\", $HOST_USED_AFTER_KB/1024}")
HOST_DELTA_MB=$(awk "BEGIN {printf \"%.2f\", $HOST_USED_AFTER_MB - $HOST_USED_BEFORE_MB}")

# Measure post-deploy steady CPU over 0.5s
TICKS_1=$(get_daemon_cpu_ticks)
sleep 0.5
TICKS_2=$(get_daemon_cpu_ticks)
POST_CPU=$(awk -v t1="$TICKS_1" -v t2="$TICKS_2" -v hz="$CLK_TCK" 'BEGIN {printf "%.2f", ((t2 - t1) / hz) / 0.5 * 100}')

# 6. Calculate metrics & system information
DURATION=$(awk "BEGIN {printf \"%.3f\", $END_TIME - $START_TIME}")

PEAK_CPU=$(awk '{if($1>max) max=$1} END {printf "%.2f", max+0}' "$TMP_LOG")
AVG_CPU=$(awk '{sum+=$1; n++} END {if(n>0) printf "%.2f", sum/n; else print "0.00"}' "$TMP_LOG")
PEAK_RAM_KB=$(awk '{if($2>max) max=$2} END {print max+0}' "$TMP_LOG")
PEAK_RAM_MB=$(awk "BEGIN {printf \"%.2f\", $PEAK_RAM_KB/1024}")
RAM_DELTA_MB=$(awk "BEGIN {printf \"%.2f\", $POST_RAM_MB - $IDLE_RAM_MB}")

if [ "$CLI_PEAK_KB" -gt 0 ] 2>/dev/null; then
    CLI_PEAK_MB=$(awk "BEGIN {printf \"%.2f MB\", $CLI_PEAK_KB/1024}")
else
    CLI_PEAK_MB="N/A (install 'time' pkg)"
fi

CPU_MODEL=$(lscpu | grep "Model name:" | sed 's/Model name:[[:space:]]*//' | head -n 1 | cut -c 1-42)
CPU_CORES=$(nproc)
TOTAL_RAM=$(free -h | awk '/^Mem:/ {print $2}')
AVAIL_RAM_NOW=$(free -h | awk '/^Mem:/ {print $7}')
KERNEL_VER=$(uname -r)

AFTER_CONT_COUNT=$(get_running_containers)
NEWLY_DEPLOYED=$((AFTER_CONT_COUNT - BEFORE_CONT_COUNT))
[ "$NEWLY_DEPLOYED" -lt 0 ] && NEWLY_DEPLOYED=0

# Calculate per-container averages based on newly deployed instances
if [ "$NEWLY_DEPLOYED" -gt 0 ]; then
    AVG_TIME_MS=$(awk "BEGIN {printf \"%.2f ms\", ($DURATION * 1000) / $NEWLY_DEPLOYED}")
    THROUGHPUT=$(awk "BEGIN {printf \"%.2f containers/s\", $NEWLY_DEPLOYED / $DURATION}")
    DAEMON_PER_CONT_KB=$(awk "BEGIN {printf \"%.2f KB\", ($RAM_DELTA_MB * 1024) / $NEWLY_DEPLOYED}")
    HOST_PER_CONT_MB=$(awk "BEGIN {printf \"%.2f MB\", $HOST_DELTA_MB / $NEWLY_DEPLOYED}")
else
    AVG_TIME_MS="N/A"
    THROUGHPUT="N/A"
    DAEMON_PER_CONT_KB="N/A"
    HOST_PER_CONT_MB="N/A"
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
Host Memory      : $TOTAL_RAM Total ($AVAIL_RAM_NOW Available Now)
Daemon PID(s)    : $DAEMON_PIDS (obscatd)
Container Count  : $NEWLY_DEPLOYED newly deployed ($AFTER_CONT_COUNT total active)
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

2. DAEMON RESOURCE FOOTPRINT (obscatd - All Processes)
+------------------------------------------+-----------+-----------+

| Lifecycle Phase                          | CPU (%)   | RAM (MB)  |
+------------------------------------------+-----------+-----------+

| Pre-Deploy (Idle)                        | $(printf "%-9s" "0.00%") | $(printf "%-9s" "$IDLE_RAM_MB") |
| Average Load (During Deploy)             | $(printf "%-9s" "${AVG_CPU}%") | $(printf "%-9s" "-") |
| Peak Load (During Deploy)                | $(printf "%-9s" "${PEAK_CPU}%") | $(printf "%-9s" "$PEAK_RAM_MB") |
| Post-Deploy (Steady Running)             | $(printf "%-9s" "${POST_CPU}%") | $(printf "%-9s" "$POST_RAM_MB") |
+------------------------------------------+-----------+-----------+

| Net Daemon RAM Overhead (Idle->Running)  |           | $(printf "%-9s" "+${RAM_DELTA_MB} MB") |
| Daemon Overhead per Container            |           | $(printf "%-9s" "$DAEMON_PER_CONT_KB") |
+------------------------------------------+-----------+-----------+

3. SYSTEM-WIDE MEMORY IMPACT (Kernel + Workloads + Daemon)
+------------------------------------------+-----------------------+

| Metric                                   | Value                 |
+------------------------------------------+-----------------------+

| Host Used RAM (Pre-Deploy)               | $(printf "%-21s" "${HOST_USED_BEFORE_MB} MB") |
| Host Used RAM (Post-Deploy)              | $(printf "%-21s" "${HOST_USED_AFTER_MB} MB") |
| Total Host RAM Delta (All Layers)        | $(printf "%-21s" "+${HOST_DELTA_MB} MB") |
| Total Footprint per Container (Full)     | $(printf "%-21s" "$HOST_PER_CONT_MB") |
+------------------------------------------+-----------------------+

====================================================================
Note: CPU sampled via /proc/[pid]/stat deltas (100ms intervals).
      System-wide impact includes container processes, OverlayFS,
      network namespaces, and cgroups.
====================================================================
EOF

echo ""
echo "Benchmark completed! Report saved to: $REPORT_FILE"
echo ""
cat "$REPORT_FILE"
