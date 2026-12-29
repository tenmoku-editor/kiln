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

On the test host, `sched_schedstats` and `task_delayacct` were both 0, and tracefs was unreadable to the ordinary user. The compact schedstat file populated CPU and runnable wait, while wakeups remained null. Taskstats exposes CPU and delay accounting and context-switch counts. A separate guest exposed the counter for the [direct check](#scheduler-counter-verification). No host kernel settings were changed. [Linux taskstats fields](https://docs.kernel.org/accounting/taskstats-struct.html)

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

## Sustained animation under CPU contention

The Gallery benchmark can opt into a six-second animation with a 30 Hz target. A small strip in the sidebar moves a progress indicator and draws an indexed color marker. Click the strip to start it manually with `KILN_GALLERY_ANIMATION_PROBE=1`. The Gallery computes the index from elapsed time and stops requesting frames at index 180. Missed indices remain visible in the measurements. The workload uses the same code with the recorder off or on.

The external driver opens Recipes and samples the marker over X11 about every 2 ms. Each trace records index and elapsed microseconds from the click. This includes renderer and sampler delays. Intervals start at the first observed update. The final index is counted as an update. A gap of more than 50 ms exceeds one and a half frame periods at 30 Hz. A missing index can mean a missed update or one that the sampler did not observe. The passive paint counts include setup and shutdown. They count callbacks independently of the pixel sampler.

Repeat the paired comparison with and without CPU contention. The loaded condition runs one busy process pinned to each listed logical CPU during playback. The driver records their elapsed CPU ticks to verify the load. This host used Ubuntu 26.04, Ryzen 9 5900X, a 1000 × 660 X11 window and the lavapipe software renderer. Both profiles used the same debug binary and CPU mask.

```bash
cargo build --locked --offline -p kiln --example gallery
bin=${CARGO_TARGET_DIR:-target}/debug/examples/gallery
export VK_DRIVER_FILES=/usr/share/vulkan/icd.d/lvp_icd.json
runner=(taskset -c 8-9,20-21 xvfb-run -a -s '-screen 0 1200x820x24 -dpi 96')
"${runner[@]}" python3 scripts/gallery_diagnostics.py "$bin" --workload animation \
    > /tmp/gallery-animation-unloaded.json
"${runner[@]}" python3 scripts/gallery_diagnostics.py "$bin" --workload animation --load-cpus 8 9 \
    > /tmp/gallery-animation-contended.json
```

The animation workload additionally requires libXtst. Choose CPU affinity and a contention level for the host. Use the same mask on both sides of each paired comparison. The load processes stop when the driver closes their control pipes, including on driver interruption.

| Measure | Unloaded off | Unloaded on | First loaded off | First loaded on | Second loaded off | Second loaded on |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Observed updates out of 720 | 719 | 717 | 569 | 643 | 501 | 509 |
| Visible interval p50 (ms) | 32.09 | 32.05 | 46.25 | 33.27 | 48.00 | 47.98 |
| Visible interval p95 (ms) | 47.94 | 48.06 | 50.31 | 50.44 | 51.38 | 50.27 |
| Visible interval p99 (ms) | 48.84 | 48.76 | 67.19 | 63.00 | 66.72 | 52.60 |
| Visible intervals above 50 ms | 1 | 2 | 33 | 35 | 52 | 28 |
| Active runnable wait (ms) | 0.18 | 0.31 | 35.64 | 27.20 | 16.46 | 15.79 |

The table pools visible intervals across four launches per condition using nearest-rank percentiles. The runnable wait row is the median per-launch total across each six-second active phase. The load processes each used 5.3–6.1 seconds of scheduled CPU time during loaded samples.

The unloaded p95 values differed by 0.12 ms. Under contention, both runs saw fewer visible updates and longer gaps in each recorder condition. Across loaded pairs, the count difference moved from 74 more updates with the recorder to eight more, while p95 changed from 0.12 ms higher to 1.10 ms lower. An earlier trial with a development build and the first version of the load loop showed 16 fewer visible updates with the recorder enabled. The measurements leave the recorder's effect under load inconclusive. Runnable wait was higher with the load, and the interval also includes rendering and X11 sampling. Direct scheduler wakeup counts remained unavailable.

The first loaded measurement in the table preceded the pipe-managed worker. It used a continuous busy loop pinned to the same CPUs. The second loaded measurement used the final driver. The X11 marker and Gallery binary were identical across the three saved profiles. These runs preceded the cached-layout comparison below. The theme and resize regression checks each confirmed all 96 requested redraws per recorder condition. Kiln's Linux workspace suite passed 1,641 tests with 45 ignored. No physical display or macOS measurements were made.

[Unloaded animation](evidence/k2/gallery-animation-unloaded.json) · [First loaded animation](evidence/k2/gallery-animation-contended-first.json) · [Second loaded animation](evidence/k2/gallery-animation-contended.json)

## Frame pacing and static layout

Animation traces include an `animation_pacing` summary alongside their raw X11 samples.

| Field | Meaning |
| --- | --- |
| `visible_updates` | Number of different indices observed through the final update. |
| `missed_indices` | Count of unobserved indices between the click and the last update. |
| `longest_missed_run` | Longest contiguous run of unobserved indices, including startup. |
| `interval_us` | Time between successive samples with different indices. |
| `intervals_over_50_ms` | Count of observed intervals longer than one and a half frame periods. |
| `adjacent_interval_error_us` | Absolute difference from 33⅓ ms for successive observed indices with no miss between them. |
| `phase_error_us` | Absolute deviation from an ideal 30 Hz timeline originating at the first observed update and its index. |

The interval and error distributions use nearest-rank percentiles. The phase reference cancels click and first-update latency. Pixel samples can miss updates during contention and do not measure physical display presentation.

The animation probe can cache the static Gallery split pane while the indicator advances. The cache keeps the same render tree and relies on GPUI's bounds and dirty-view invalidation. The driver uses the same binary for both modes. With `--compare-animation-cache`, each pair runs both layout modes with diagnostics off and on. It reverses their order in the next pair.

```bash
"${runner[@]}" python3 scripts/gallery_diagnostics.py "$bin" --workload animation \
    --compare-animation-cache --pairs 2 --load-cpus 8 9
quiet_runner=(taskset -c 10-11,22-23 xvfb-run -a -s '-screen 0 1200x820x24 -dpi 96')
"${quiet_runner[@]}" python3 scripts/gallery_diagnostics.py "$bin" --workload animation \
    --compare-animation-cache --pairs 2
```

| CPU profile | Diagnostics | Missed indices without / with cache | Longest run without / with cache | p95 visible interval without / with cache | Main-thread CPU without / with cache |
| --- | --- | ---: | ---: | ---: | ---: |
| Contended | Off | 118 / 92 | 3 / 2 | 60.80 / 50.05 ms | 734 / 382 ms |
| Contended | On | 106 / 102 | 2 / 2 | 49.78 / 50.34 ms | 697 / 401 ms |
| Quiet | Off | 41 / 6 | 1 / 1 | 54.68 / 48.51 ms | 932 / 466 ms |
| Quiet | On | 8 / 24 | 1 / 1 | 48.23 / 48.07 ms | 873 / 509 ms |

Each condition has 360 expected updates across two launches. The visible interval column takes the median of per-launch p95. The CPU column takes the median per-launch main-thread CPU time during the six-second animation. This comparison used Ubuntu 26.04, Xvfb and lavapipe. The loaded runs used CPUs 8–9 and their SMT siblings with one busy worker pinned to each of CPUs 8 and 9. The quiet runs used CPUs 10–11 and their siblings. Compare the cache conditions within each profile.

Caching reduced main-thread CPU by 42–50% across the four conditions. The loaded runs observed more updates with the cache in both recorder conditions, while phase error and interval tails varied. The quiet runs with diagnostics on missed more indices with the cache. The small sample on this shared host establishes a CPU work reduction while pacing remains sensitive to rendering, sampling and scheduling. The cache is enabled only with the opt-in animation probe. Direct scheduler wakeup totals were unavailable.

The Linux workspace suite passed 1,641 tests with 45 ignored. Both native theme and resize regression pairs observed all 24 changes with diagnostics off and on.

[Contended pacing comparison](evidence/k2/gallery-pacing-loaded.json) · [Quiet pacing comparison](evidence/k2/gallery-pacing-unloaded.json)

## Attribute unobserved animation indices

With diagnostics and the animation probe both enabled, the Gallery saves two bounded sequences for the last animation. `animation_indices.advanced` records the indices selected by the desktop frame callback. `animation_indices.painted` records the corresponding Gallery content paint callbacks. Each contains at most 180 indices. Duplicate paints and the idle index zero are excluded. The sequences are emitted at quit alongside the paint and scheduler totals. The public Kiln crates have no recorder.

Compare these sequences with `animation_visible_frames` from the same launch:

| Field | Meaning |
| --- | --- |
| `missed_before_advance` | The frame callback moved straight past these elapsed-time indices. |
| `missed_before_paint` | The callback selected these indices without a corresponding content paint callback. |
| `missed_after_paint` | The content paint callback recorded these indices, but the X11 sampler did not observe them. |

The last category includes work between the paint callback and presentation, as well as sampler timing. It cannot distinguish a renderer stall, presentation timing or a sample delayed by CPU contention. A missing index before advance can also reflect time spent on an earlier render delaying the next frame callback. The driver validates the three stages against the same expected sequence and fails if any observed index is absent from an earlier stage.

```bash
probe_runner=(taskset -c 10-11,22-23 xvfb-run -a -s '-screen 0 1200x820x24 -dpi 96')
"${probe_runner[@]}" python3 scripts/gallery_diagnostics.py "$bin" \
    --workload animation --compare-animation-cache --pairs 2 --load-cpus 10 11
```

In two matched pairs under CPU contention, each condition expected 360 updates. The enabled launches attributed all 179 missing indices to advancement after the corresponding deadline. Every selected index reached both the paint callback and the X11 sampler.

| Recorder | Cache | Skipped before advance | Skipped before paint | Unobserved after paint | Total unobserved |
| --- | --- | ---: | ---: | ---: | ---: |
| Off | Off | — | — | — | 113 |
| Off | On | — | — | — | 70 |
| On | Off | 134 | 0 | 0 | 134 |
| On | On | 45 | 0 | 0 | 45 |

The run used the same debug binary across all launches on the Ryzen 9 5900X with software-rendered Xvfb at 96 DPI. The busy workers used 4.87–6.06 seconds of scheduled CPU time each during the six-second animation. Runnable wait varied from 15.31 to 316.73 ms across launches. This sample localizes the missing Gallery indices without isolating recorder overhead or determining why each callback ran late. It measures Gallery animation on Linux. Scheduler wakeups, physical presentation and macOS remain unverified.

[Stage attribution trace](evidence/k2/gallery-animation-attribution.json)

## Separate callback timing, content paint and observation

The animation trace records each frame callback's elapsed microseconds and selected index, including callbacks that keep the same index. `animation_indices.callbacks` retains the first 4,096 callbacks and `discarded_callbacks` counts the rest. `paint_us` aligns with the first paint of each index in `painted`. Both use the animation's clock.

The driver reports time between callbacks, time from selection to the first matching content paint, and time between X11 sample completions. The sampling loop has its own clock. A content paint callback precedes renderer submission and display, so its timestamp cannot measure either phase. A long callback interval can reflect time spent rendering the preceding frame.

The comparison above was repeated on the same two physical cores and their SMT siblings with two pinned workers. Per-launch percentiles are measured in milliseconds and the table uses the median across the two launches in each condition.

| Recorder | Cache | Missing indices | Callback interval p95 | Selection to paint p95 | X11 poll interval p95 |
| --- | --- | ---: | ---: | ---: | ---: |
| Off | Off | 153 | — | — | 5.30 ms |
| Off | On | 105 | — | — | 5.24 ms |
| On | Off | 110 | 56.00 ms | 3.85 ms | 5.48 ms |
| On | On | 42 | 48.02 ms | 1.33 ms | 6.37 ms |

The four instrumented launches missed 152 indices before selection, 0 before content paint and 0 after content paint. The longest callback interval was 143.82 ms, the longest selection-to-paint interval was 4.77 ms and the longest sample interval was 16.79 ms. These are separate intervals measured at their respective stages.

All 28 Gallery tests, formatting and strict Clippy passed. Native theme and resize probes observed all 24 changes per launch with no animation timing data. Native observation used Xvfb and lavapipe at 96 DPI. The host still does not expose the scheduler wakeup counter.

[Callback, paint and X11 timing trace](evidence/k2/gallery-animation-stage-timing.json)

## Window restoration during parallel work

During workspace verification, a Linux restore test found zero available windows just after releasing two claims. The original run had no process trace. A [regression test](../crates/kiln-core/src/layout_session_tests.rs) retained a duplicate of a claim file, which shares the open file description just as a forked child can before exec. With the old implementation this prevented restoration after the owner dropped its claim.

The [claim guard](../crates/kiln-core/src/layout.rs) now explicitly unlocks when it drops. Retrying restore would delay startup and still depend on when the last duplicate closes. An active claim still excludes other windows. Closing an old duplicate leaves a later claim intact. Layout files, public APIs and session ordering are unchanged.

All 125 core tests passed on Linux. The 14 layout tests also passed 20 consecutive eight-thread runs. Use an external temporary directory outside Cargo workspaces for the full suite so checkout discovery sees a standalone directory.

```bash
cargo test --locked -p kiln-core --lib layout:: -- --test-threads=8
```

## Scheduler counter verification

The [two recorder snapshots](evidence/k2/wakeups.json) exercise install through quit in the headless GPUI Gallery. Four 10 ms sleeps interleaved with theme changes produced 11 content paints in both environments. The native Linux 7.0.0-48-generic host reported null wakeups. A diskless, network-disabled QEMU 10.2.1 guest running Ubuntu Linux 7.0.0-56-generic with `schedstats=enable` reported four main-thread wakeups. This checks counter availability and event accounting only. Emulated timings are excluded from performance results.

Run the ordinary test on either host. To require wakeup support on an instrumented kernel, use the second command.

```sh
cargo test --locked -p kiln --test gallery gallery_records_thread_wakeups_and_paints -- --exact --nocapture --test-threads=1
KILN_REQUIRE_WAKEUPS=1 cargo test --locked -p kiln --test gallery gallery_records_thread_wakeups_and_paints -- --exact --nocapture --test-threads=1
```

For the guest, package the same Gallery test executable as `/gallery` with its dynamic libraries, loader and BusyBox in an initramfs. Boot with one emulated CPU, 1 GiB RAM and procfs mounted. Run `KILN_REQUIRE_WAKEUPS=1 /gallery --exact gallery_records_thread_wakeups_and_paints --nocapture --test-threads=1`.

The [native debug repeat](evidence/k2/theme-final.json) recorded 96 theme observations per condition. Pooled nearest-rank p50/p95/p99 visible latencies were 24.393/35.378/36.919 ms off and 24.501/35.942/36.475 ms on. Median active main-thread CPU per trial was 129.58 ms off and 130.16 ms on. The 0.59 ms difference is small relative to run variation. Four pairs do not establish a general overhead bound.

```sh
cargo build --locked -p kiln --example gallery
VK_DRIVER_FILES=/usr/share/vulkan/icd.d/lvp_icd.json taskset -c 4-5,16-17 xvfb-run -a -s '-screen 0 1200x820x24 -dpi 96' python3 scripts/gallery_diagnostics.py target/debug/examples/gallery --pairs 4
```
