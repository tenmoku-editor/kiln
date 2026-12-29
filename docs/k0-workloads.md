# K0.2 · Linux workload baseline

The baseline example compares a direct GPUI window with Kiln's public app builder using the same content and executable. The two variants request a 680 × 420 logical-pixel window and lay out the measured content at 640 × 360. The Kiln variant uses a custom root with layout restoration disabled. It still initializes Kiln's regular configuration and platform services. The direct variant calls `gpui_platform::application()` and opens a GPUI window.

| Workload | Controlled input |
| --- | --- |
| Window | Two text lines and a counter updated once per synthetic step |
| List | 100,000 synthetic records in GPUI's uniform list, 24 px per row, advancing 19 rows each step |
| Canvas | 512 deterministic moving quads submitted through GPUI's paint API |

Each process records its first content paint, waits two seconds for startup work to settle and samples idle. It then drives 12 warmup steps followed by the requested number of samples. The trace includes timestamps in microseconds since entry to `main`, render-to-content-paint duration, largest list callback batch and process counters. Values describe the application process. Linux CPU ticks come from `/proc/self/stat`, context switches concern the main thread and peak RSS comes from `VmHWM`. The list counters record the largest batch constructed during a paint.

## Reproduce on Linux

From the root of the Kiln repository with its pinned Rust toolchain and GPUI libraries installed:

```sh
CARGO_PROFILE_DEV_DEBUG=0 cargo build --locked -p kiln --example baseline
python3 crates/kiln/examples/baseline/run.py target/debug/examples/baseline \
  --profile dev-debug0 --revision "$(git rev-parse HEAD)" \
  --display-label 'X11, describe refresh rate, scale and GPU' > target/k0-workloads.jsonl
```

Run on an existing display for an interactive baseline or wrap the Python invocation below for a software-only smoke run. Update the display label to match the test environment. The runner uses fresh Kiln configuration and state directories, alternates launch order and stops if a trace is incomplete or the virtual list builds an unbounded batch.

```sh
env -u WAYLAND_DISPLAY VK_DRIVER_FILES=/usr/share/vulkan/icd.d/lvp_icd.json \
  xvfb-run -a -s '-screen 0 1280x800x24' \
  python3 crates/kiln/examples/baseline/run.py target/debug/examples/baseline \
    --profile dev-debug0 --revision "$(git rev-parse HEAD)" \
    --display-label 'X11 Xvfb 1280x800x24 default scale lavapipe' \
    --repeats 2 --idle 1 --samples 24 > target/k0-smoke.jsonl
```

Each JSONL file includes one run descriptor and a separate object per launch, workload and repeat. The standard runner performs five repeats with 30 seconds of settled idle and 120 measured paints. For render-to-paint quantiles, sort the sample values and use the element at rank `ceil(p × n)`. Compute paint intervals by subtracting adjacent timestamps within each run before combining runs.

## First Xvfb traces

See the [raw trace](../crates/kiln/examples/baseline/linux-xvfb.jsonl) for the short paired run on Ubuntu 26.04, Linux 7.0.0-48-generic x86_64 and an AMD Ryzen 9 5900X. The run used Rust 1.98.1, locked GPUI 0.3.9 and the development profile with debug info disabled. Other build and verification work was running on the host.

| Workload | Launch | First paint range (ms) | Render-to-paint p50/p95/p99 (ms) | Paint interval p50/p95/p99 (ms) | Peak RSS range (MiB) |
| --- | --- | ---: | ---: | ---: | ---: |
| Window | GPUI | 202.1–218.7 | 0.39/0.66/1.19 | 47.99/48.60/48.80 | 179.4–179.8 |
| Window | Kiln | 206.4–231.2 | 0.52/0.78/1.27 | 47.98/48.63/51.11 | 183.2–183.6 |
| List | GPUI | 208.3–240.7 | 2.16/3.06/3.08 | 48.00/48.35/48.85 | 181.5–181.8 |
| List | Kiln | 216.1–252.3 | 2.26/3.27/4.02 | 47.99/48.96/49.73 | 184.2–184.4 |
| Canvas | GPUI | 200.6–214.6 | 0.32/0.36/0.40 | 47.99/48.09/48.12 | 171.3–171.8 |
| Canvas | Kiln | 207.9–231.1 | 0.47/0.69/0.77 | 47.99/48.22/48.61 | 184.6–185.0 |

The list built at most 15 visible rows per callback in each launch mode. The idle period produced zero workload paints in all twelve runs. CPU tick deltas during the short idle windows were 0–1, at 100 ticks per second.

## Measurement scope

The Xvfb trace checks the executable, simulated update loop and measurement pipeline. It does not establish release budgets. The content-paint marker runs inside the GPUI paint pass. The measurements exclude process load before `main`, GPU completion, compositor presentation, physical input and display scanout. Xvfb without a window manager can keep windows inactive, so the paint interval is specific to this virtual display and the platform's frame scheduling. Main-thread context switches do not count all process wakeups.

Both launch modes link the same executable. The equal inner surface holds the workload constant even when Kiln reserves space for its in-window menu. Use separate minimal consumers if measuring build time, binary size, feature graph or process loader cost. Use a sustained idle run and independent CPU and GPU tracing before drawing conclusions about runtime overhead. macOS, Wayland, physical display timing and hardware A/V remain unverified.
