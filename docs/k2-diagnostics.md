# K2.3 · Measure the Gallery

Start the native Gallery with `KILN_GALLERY_DIAGNOSTICS=1 cargo run --locked -p kiln --example gallery`. Interact with the window and quit normally with Ctrl+Q on Linux. A single JSON object marked `"gallery_diagnostics": 1` goes to stderr on quit. Unset the variable for ordinary use.

The [recorder](../crates/kiln/examples/gallery/diagnostics.rs) runs only in the Gallery example. There is no per-frame logging, timer, upload, overlay, application setting, new dependency or GPUI change. A passive canvas samples the time of the Gallery content paint callback. The recorder keeps a total count and the most recent 4,096 intervals. It sorts those samples once on exit. The example with diagnostics disabled omits this canvas and its storage. The public facade and consumer builds include no recorder.

| Field | Meaning |
| --- | --- |
| `content_paints` | Paint callbacks for the Gallery content since installation. This excludes compositor re-presentation of unchanged content. |
| `paint_interval_us` | Microseconds between successive content paints, including deliberate idle gaps. Count, nearest-rank p50, p95, p99 and maximum. Null until the second paint. These intervals cannot measure GPU completion or screen latency. |
| `elapsed_us` | Time from installing diagnostics to the quit callback, including window creation. |
| `main_thread_wakeups` | Change in the Linux scheduler's `se.statistics.nr_wakeups` value for the calling thread where available. |
| `main_thread_voluntary_switches` | Change in `nr_voluntary_switches` for the same thread. Voluntary switches and wakeups count different events. |

The scheduler fields use two reads of `/proc/thread-self/sched`. A missing, malformed or decreasing counter returns null. Linux scheduler statistics were disabled on this host, so the wakeup count remains unverified. No kernel settings were changed. The parser tests distinguish a recorded zero from an unavailable signal. There is no process-wide wakeup count.

## Paired overhead check

Run from the repository root with Python 3.11 or newer, libX11, Xvfb, xdotool, Vulkan and the lavapipe ICD. Use available cores on your host. The original run used Ryzen 9 5900X cores 8–9 and their siblings 20–21, Ubuntu 26.04 x86_64 and Rust 1.98.1.

```bash
cargo build --locked --offline -p kiln --example gallery
bin=${CARGO_TARGET_DIR:-target}/debug/examples/gallery
export VK_DRIVER_FILES=/usr/share/vulkan/icd.d/lvp_icd.json
taskset -c 8-9,20-21 xvfb-run -a -s '-screen 0 1200x820x24 -dpi 96' \
    python3 scripts/gallery_diagnostics.py "$bin" > /tmp/gallery-diagnostics.json
cargo test --locked --offline -p kiln --test gallery
```

The [external driver](../scripts/gallery_diagnostics.py) launches the same debug binary eight times in fresh configurations. Each of four pairs reverses the previous order. All runs use a 1000 × 660 X11 window, open Recipes and leave the search field before a one-second idle sample. Each active run sends 24 theme shortcuts. It waits for a header pixel to change after each shortcut before pausing another 25 ms. A missed toggle, unexpected report or fewer recorded paints than toggles fails the run. The disabled launches emitted no report.

| External measurement | Off | On |
| --- | ---: | ---: |
| Confirmed changes | 96 | 96 |
| Shortcut to X11 change p50 | 25.17 ms | 24.52 ms |
| p95 | 36.84 ms | 35.31 ms |
| p99 | 40.85 ms | 36.25 ms |
| Active process CPU ticks | 149.5 | 147.5 |
| Idle process CPU ticks | 0 | 0 |
| Idle main-thread voluntary switches | 62.5 | 63 |

[Raw samples, binary digest and reports](evidence/k2/diagnostics.json). Timing percentiles pool changes by condition using nearest rank. CPU and switch values are medians across launches. The clock has 100 ticks per second. External timings include xdotool launch, event delivery, painting and 2 ms polling. Every enabled run reported 31 paints and 30 intervals, including window setup and idle. The four paired trials show no consistent slowdown at this resolution. Faster observed medians do not establish a speedup. This is a Linux debug-build check. Performance on an accelerated desktop, macOS, hardware wakeups and physical presentation remain unverified.
