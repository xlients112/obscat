# Obscat Container Engine — Benchmark

This page documents performance benchmarks for Obscat Container Engine, measuring daemon resource overhead, deployment throughput, and system-wide memory impact.

## Benchmark Results

### Latest Release (364-Container Stress Test)

#### Test Environment

| Property | Value |
| :--- | :--- |
| **Test Date** | December 13, 2026 |
| **Environment** | Cloud Sandbox VM (1 vCPU) |
| **OS / Kernel** | Linux `6.8.0-155-generic` |
| **CPU Model** | Intel Xeon E312xx (Sandy Bridge, IBRS) |
| **Total Host RAM** | 1.9 GiB (1.0 GiB Available Post-Deploy) |
| **Target Path** | `/root/deploy-test` |
| **Daemon PID(s)** | `4638`, `5362` (`obscatd`) |
| **Exit Status** | Success (`0`) |

#### Execution Time & Throughput

| Metric | Result |
| :--- | :--- |
| **Containers Deployed** | **364 Containers** (clean start) |
| **Total Wall-Clock Time** | **53.188 seconds** |
| **Average Time / Container** | **146.12 ms** |
| **Deployment Throughput** | **6.84 containers/s** |
| **CLI Peak RAM (`obscat`)** | **6.38 MB** |

#### Daemon Resource Footprint (`obscatd`)

| Lifecycle Phase | CPU Usage | RAM Usage |
| :--- | :--- | :--- |
| **Pre-Deploy (Idle)** | 0.00% | 25.82 MB |
| **Average Load (Deploying)** | 5.32% | — |
| **Peak Load (Deploying)** | 10.80% | 26.67 MB |
| **Post-Deploy (Running)** | 0.00% | 26.67 MB |

#### Memory Overhead Summary

| Metric | Result |
| :--- | :--- |
| **Net Daemon RAM Increase** | **+0.85 MB** (25.82 MB → 26.67 MB) |
| **Daemon Overhead / Container** | **2.39 KB** |
| **Host RAM Delta (All Layers)** | **+349.35 MB** (544.63 MB → 893.98 MB) |
| **Full Footprint / Container** | **0.96 MB** (includes kernel, OverlayFS, netns & workload) |

#### Raw Benchmark Log

```text
====================================================================
                  OBSCAT CONTAINER ENGINE BENCHMARK
====================================================================
Timestamp        : 2026-12-13 15:27:53 UTC
Target Path      : /root/deploy-test
Deploy Status    : SUCCESS (Exit Code: 0)
--------------------------------------------------------------------
SYSTEM SPECIFICATIONS
--------------------------------------------------------------------
OS / Kernel      : Linux 6.8.0-155-generic
CPU Model        : Intel Xeon E312xx (Sandy Bridge, IBRS upda (1 vCPU)
Host Memory      : 1.9Gi Total (1.0Gi Available Now)
Daemon PID(s)    : 4638 5362 (obscatd)
Container Count  : 364 newly deployed (364 total active)
====================================================================

1. EXECUTION TIME & THROUGHPUT METRICS
+------------------------------------------+-----------------------+

| Metric                                   | Value                 |
+------------------------------------------+-----------------------+

| Total Wall-Clock Deploy Time             | 53.188 s              |
| Average Time per Container               | 146.12 ms             |
| Deployment Throughput                    | 6.84 containers/s     |
| CLI Peak Memory Usage (obscat)           | 6.38 MB               |
+------------------------------------------+-----------------------+

2. DAEMON RESOURCE FOOTPRINT (obscatd - All Processes)
+------------------------------------------+-----------+-----------+

| Lifecycle Phase                          | CPU (%)   | RAM (MB)  |
+------------------------------------------+-----------+-----------+

| Pre-Deploy (Idle)                        | 0.00%     | 25.82     |
| Average Load (During Deploy)             | 5.32%     | -         |
| Peak Load (During Deploy)                | 10.80%    | 26.67     |
| Post-Deploy (Steady Running)             | 0.00%     | 26.67     |
+------------------------------------------+-----------+-----------+

| Net Daemon RAM Overhead (Idle->Running)  |           | +0.85 MB  |
| Daemon Overhead per Container            |           | 2.39 KB   |
+------------------------------------------+-----------+-----------+

3. SYSTEM-WIDE MEMORY IMPACT (Kernel + Workloads + Daemon)
+------------------------------------------+-----------------------+

| Metric                                   | Value                 |
+------------------------------------------+-----------------------+

| Host Used RAM (Pre-Deploy)               | 544.63 MB             |
| Host Used RAM (Post-Deploy)              | 893.98 MB             |
| Total Host RAM Delta (All Layers)        | +349.35 MB            |
| Total Footprint per Container (Full)     | 0.96 MB               |
+------------------------------------------+-----------------------+

====================================================================
Note: CPU sampled via /proc/[pid]/stat deltas (100ms intervals).
      System-wide impact includes container processes, OverlayFS,
      network namespaces, and cgroups.
====================================================================
```

---

## Methodology & Tools

* **Sampling:** Daemon CPU ticks are calculated from `/proc/[pid]/stat` deltas and RSS across all `obscatd` processes at 100 ms intervals.
* **System-Wide Impact:** Host RAM delta (`free -k`) captures the combined cost of container processes, OverlayFS mounts, network namespaces, `veth` pairs, and cgroups.
* **Scripts:** Reproduce this test locally using `setup-test.sh` and `benchmark.sh` in the [benchmark directory](https://github.com).

## Release History

| Release | Containers | Deploy Time | Peak Daemon RAM | Overhead / Container |
| :--- | :--- | :--- | :--- | :--- |
| **Latest** | 364 | 53.188 s | 26.67 MB | 2.39 KB |
| **v0.1.3** | 11 | 1.101 s | 5.79 MB | ~10.2 KB |

---

**Obscat Container Engine** — *Lightweight container orchestration with minimal daemon overhead.*
