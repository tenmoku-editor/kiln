# K2.3 · Measure the Gallery

Start the native Gallery with `KILN_GALLERY_DIAGNOSTICS=1 cargo run --locked -p kiln --example gallery`. Interact with the window and quit normally with Ctrl+Q on Linux. A single JSON object marked `"gallery_diagnostics": 1` goes to stderr on quit. Unset the variable for ordinary use.

The [recorder](../crates/kiln/examples/gallery/diagnostics.rs) runs only in the Gallery example. There is no per-frame logging, timer, upload, overlay, application setting, new dependency or GPUI change. A passive canvas samples each Gallery content paint callback and the viewport size. The recorder keeps a total count and the most recent 4,096 intervals. It computes percentiles on exit. The example with diagnostics disabled omits this canvas and its storage. The public facade and consumer builds include no recorder.

| Field | Meaning |
| --- | --- |
| `content_paints` | Paint callbacks for the Gallery content since installation. This excludes compositor re-presentation of unchanged content. |
| `first_content_paint_us` | Microseconds from installing the recorder to the first Gallery content paint callback. Null before the first callback. |
| `paint_interval_us` | Microseconds between successive content paints, including deliberate idle gaps. Count, nearest-rank p50, p95, p99 and maximum. Null until the second paint. These intervals cannot measure GPU completion or screen latency. |
| `viewport_change_paints` | Total content paints with a different viewport size from the preceding paint. The first paint has no preceding size. |
| `paint_cadence` | Distributions for retained paint intervals under 100 ms at the same or changed viewport, plus a distribution for longer gaps. Each empty category is null. A long gap may be deliberate inactivity or a stall. |
| `elapsed_us` | Time from installing diagnostics to the quit callback, including window creation. |
| `main_thread_wakeups` | Change in the Linux scheduler wakeup counter for the calling thread where available. Reads `nr_wakeups` or `se.statistics.nr_wakeups`. |
| `main_thread_voluntary_switches` | Change in `nr_voluntary_switches` for the same thread. |
| `main_thread_involuntary_switches` | Change in `nr_involuntary_switches` for the same thread. |
| `main_thread_cpu_ns` | Scheduled CPU time on the Gallery thread. |
| `main_thread_runnable_wait_ns` | Time the Gallery thread was runnable and waiting for CPU. |

The recorder snapshots `/proc/thread-self/sched` and `/proc/thread-self/schedstat` at install and quit. Missing, malformed and decreasing counters return null. The parser treats the kernel's all-zero schedstat record as unavailable and preserves a measured zero wait when accounting is active. CPU time and runnable wait help distinguish work on the Gallery thread from CPU contention. A thread blocked waiting for rendering or I/O is outside runnable wait. Context switches, timeslices and wakeups count separate scheduler events. [Linux scheduler statistics](https://www.kernel.org/doc/html/latest/scheduler/sched-stats.html) · [Linux schedstat export](https://github.com/torvalds/linux/blob/v7.0/fs/proc/base.c#L478-L493)

On the test host, `sched_schedstats` and `task_delayacct` were both 0, and tracefs was unreadable to the ordinary user. The compact schedstat file populated CPU and runnable wait, while wakeups remained null. Taskstats exposes CPU and delay accounting and context-switch counts. Direct wakeup validation still requires a host that exports the counter. No kernel settings were changed. [Linux taskstats fields](https://docs.kernel.org/accounting/taskstats-struct.html)

## Paired overhead check

Run from the repository root with Python 3.11 or newer, libX11, Xvfb, xdotool, Vulkan and the lavapipe ICD. Use available cores on your host. The original run used Ryzen 9 5900X cores 8–9 and their siblings 20–21, Ubuntu 26.04 x86_64 and Rust 1.98.1.

```bash
cargo build --locked --offline -p kiln --example gallery
bin=${CARGO_TARGET_DIR:-target}/debug/examples/gallery
export VK_DRIVER_FILES=/usr/share/vulkan/icd.d/lvp_icd.json
taskset -c 8-9,20-21 xvfb-run -a -s '-screen 0 1200x820x24 -dpi 96' \
    python3 scripts/gallery_diagnostics.py "$bin" > /tmp/gallery-diagnostics.json
taskset -c 8 xvfb-run -a -s '-screen 0 1200x820x24 -dpi 96' \
    python3 scripts/gallery_diagnostics.py "$bin" > /tmp/gallery-diagnostics-one-cpu.json
cargo test --locked --offline -p kiln --test gallery
```

The [external driver](../scripts/gallery_diagnostics.py) launches the same debug binary eight times in fresh configurations. Each of four pairs reverses the previous order. All runs use a 1000 × 660 X11 window, open Recipes and leave the search field before a one-second idle sample. Each active run sends 24 theme shortcuts. It waits for a header pixel to change after each shortcut before pausing another 25 ms. A missed toggle, unexpected report or fewer recorded paints than toggles fails the run. The disabled launches emitted no report.

The two-core profile allows cores 8–9 and their SMT siblings. The one-CPU profile shares logical CPU 8 between Gallery, its software renderer, Xvfb and the driver.

| External measurement | Two cores off | Two cores on | One CPU off | One CPU on |
| --- | ---: | ---: | ---: | ---: |
| Confirmed changes | 96 | 96 | 96 | 96 |
| Shortcut to X11 change p50 | 24.94 ms | 24.68 ms | 53.28 ms | 54.53 ms |
| p95 | 36.06 ms | 35.63 ms | 58.65 ms | 58.07 ms |
| p99 | 37.38 ms | 37.21 ms | 59.86 ms | 93.62 ms |
| Active main-thread CPU time | 131.72 ms | 130.06 ms | 145.03 ms | 166.30 ms |
| Active main-thread runnable wait | 0.033 ms | 0.014 ms | 52.26 ms | 62.01 ms |
| Idle main-thread voluntary switches | 62 | 63 | 62.5 | 62.5 |

Timing percentiles pool changes by condition using nearest rank. Scheduler values are medians across launches. External timings include xdotool launch, event delivery, painting and 2 ms polling. Every enabled run recorded 31 paints and 30 intervals. First paint took 228.8–238.2 ms on two cores and 229.0–398.8 ms on one CPU. The in-app scheduler totals include startup and shutdown. Independent external snapshots bracket the idle and active phases. The active Gallery thread had substantially longer runnable waits with one CPU available.

Two-core response percentiles were similar in both conditions. One-CPU p50 and p95 were close in the first set, with one 93.6 ms sample raising the enabled p99. A repeat during a workspace build pinned to a different core still delivered all changes. Its p95 was 117.77 ms off and 101.72 ms on. Both sides showed longer tails, with p99 of 135.83 ms off and 164.14 ms on. Median active main-thread runnable wait rose to 128.80 ms off and 127.95 ms on. This variation leaves the effect on tail latency under contention inconclusive. These debug runs measure the overhead and contention on this software-rendered desktop. Accelerated desktop performance, macOS and physical presentation remain unverified.

[Two-core trace](evidence/k2/scheduler-two-core.json) · [One-CPU trace](evidence/k2/scheduler-one-cpu.json) · [One-CPU repeat](evidence/k2/scheduler-one-cpu-repeat.json) · [Original on/off trace](evidence/k2/diagnostics.json)

## Repeated window resize

Add `--workload resize` to the same driver command. This opens the Recipes page in a fresh configuration, calibrates a header pixel at 1000 × 660 and 872 × 620, and idles for one second. The driver alternates the two sizes using XResizeWindow and waits for the expected pixel before pausing another 25 ms. The resize p95 therefore measures responsiveness to individually observed requests. The paint cadence also includes the interval from the preceding paint, so it can reflect the request spacing and the initial idle period. The enabled trials also verify that the new cadence counts sum to the full set of retained intervals.

| Measure | Two cores off | Two cores on | Repeat off | Repeat on | One CPU off | One CPU on |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Confirmed resize redraws | 96 | 96 | 96 | 96 | 96 | 96 |
| Request to X11 pixel change p50 | 22.09 ms | 23.39 ms | 32.10 ms | 22.92 ms | 41.93 ms | 41.08 ms |
| p95 | 28.83 ms | 39.16 ms | 61.68 ms | 49.11 ms | 48.01 ms | 46.84 ms |
| p99 | 30.68 ms | 42.59 ms | 73.60 ms | 66.24 ms | 72.40 ms | 47.56 ms |
| Active main-thread runnable wait | 0.02 ms | 0.06 ms | 73.24 ms | 6.47 ms | 46.62 ms | 46.69 ms |

The two-core comparison ran twice on cores 8–9 and their SMT siblings. The one-CPU run pins Gallery, the driver and Xvfb to CPU 8. Latencies use nearest-rank percentiles pooled across the 96 requests per condition. Runnable wait is the median total for the active phase across the four launches.

Every enabled resize launch recorded 28 viewport-changing content paints including setup and calibration. The per-launch median short interval ending in a changed viewport ranged from 46 to 55 ms on two cores and 66 to 67 ms on one CPU. The longer gaps were tracked separately. The theme run also delivered all 96 changes per condition. Its enabled launches had 26 short intervals at the same viewport and four long gaps each. [Theme cadence trace](evidence/k2/gallery-resize-theme-regression.json)

Two-core p95 moved in opposite directions across repeats. Active runnable wait was higher in the off launches during the repeat, showing different scheduler conditions. The one-CPU p95 was within 1.2 ms across conditions. These runs show no consistent effect of the recorder on resize tail latency.

The measurements describe the Gallery content paint callback and X11 pixel change on this software renderer. Hardware presentation, compositor frame times and wakeup counts remain unverified.

[Two-core resize trace](evidence/k2/gallery-resize.json) · [Two-core repeat](evidence/k2/gallery-resize-repeat.json) · [One-CPU resize trace](evidence/k2/gallery-resize-one-cpu.json)

## Window restoration during parallel work

During workspace verification, a Linux restore test found zero available windows just after releasing two claims. The original run had no process trace. A [regression test](../crates/kiln-core/src/layout_session_tests.rs) retained a duplicate of a claim file, which shares the open file description just as a forked child can before exec. With the old implementation this prevented restoration after the owner dropped its claim.

The [claim guard](../crates/kiln-core/src/layout.rs) now explicitly unlocks when it drops. Retrying restore would delay startup and still depend on when the last duplicate closes. An active claim still excludes other windows. Closing an old duplicate leaves a later claim intact. Layout files, public APIs and session ordering are unchanged.

All 125 core tests passed on Linux. The 14 layout tests also passed 20 consecutive eight-thread runs. Use an external temporary directory outside Cargo workspaces for the full suite so checkout discovery sees a standalone directory.

```bash
cargo test --locked -p kiln-core --lib layout:: -- --test-threads=8
```
