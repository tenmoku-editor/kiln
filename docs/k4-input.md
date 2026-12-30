# K4.1 · Keyboard response during CPU work

Use [interactive_jobs](../crates/kiln/examples/interactive_jobs/main.rs) when an application controls its own CPU-heavy work. Run `cargo run --locked --release -p kiln --example interactive_jobs` for the paced version. Set `KILN_JOB_POLICY=busy` to compare the same executable with pacing disabled. Both modes run two lower-priority jobs for up to a minute. The normal converter and the Kiln scheduler retain their defaults.

The [pacing helper](../crates/kiln/examples/interactive_jobs/pacing.rs) records a deadline on each GPUI keystroke. Each dedicated thread checks it between short chunks and sleeps for the remaining time, up to 20 ms per request. After waking, the worker has an equal interval of wall time to work before another sleep is allowed. This protects progress during key repeat. The UI only publishes a timestamp. Keep sleeps outside shared locks and off async executors. This technique cannot pause another process or recover time spent waiting for the keystroke to reach the application.

## Linux release results

| Schedule | Policy | Median trial p95 (ms) | Pooled p50 / p95 / p99 (ms) | Median chunks/s |
| --- | --- | ---: | --- | ---: |
| [Fixed](evidence/k4/input/fixed.jsonl) | Busy | 30.813 | 25.025 / 30.332 / 32.444 | 32,272.0 |
| Fixed | Paced | 11.965 | 10.374 / 11.965 / 19.726 | 28,361.6 |
| [Irregular](evidence/k4/input/irregular.jsonl) | Busy | 29.110 | 19.766 / 28.457 / 31.646 | 32,979.5 |
| Irregular | Paced | 25.031 | 15.130 / 24.997 / 26.998 | 28,297.0 |

Median trial p95 fell 61% for fixed delays and 14% for irregular delays. Throughput fell 12% and 14% respectively. Fixed delays can synchronize with drawing. Only the fixed paced run cleared the [quiet K0 alert](k4-linux.md) of 16.553 ms. That reference is useful for comparison but does not establish a budget under load. Keep this an opt-in example and measure the application's own input pattern before adopting it.

Each policy has five fresh launches of 30 alternating direction keys per schedule. The pair order alternates. The runner waits after each confirmed pixel change, either 100 ms or a seeded 60–140 ms sequence shared within a pair. XTest injects each key and the runner polls the expected result region every 2 ms. A trial fails on the wrong starting state or a missing result. Each chunk computes 65,536 population counts. Rates sum progress from both workers using their first and last samples from three seconds after startup onward, sampled about every 250 ms.

The [Linux host](k4-linux.md) used CPUs 11 and 23, the two hardware threads of one physical core, for the runner, Xvfb, lavapipe and application. Other builds used separate cores during the repeat. An initial fixed run overlapped another benchmark on the same core and was replaced in full. The virtual display and polling interval affect the results. These measurements exclude physical presentation, pointer input and IME.

## Choice of pause

The [24 ms](evidence/k4/input/pilot24.jsonl) and [12 ms](evidence/k4/input/pilot12.jsonl) pilots let repeated keys extend pauses without reserving time for work. We rejected that behavior even though their fixed-delay median trial p95 values were below 12 ms. With a work interval, [12 ms](evidence/k4/input/bounded12.jsonl) reduced median trial p95 from 29.992 to 26.124 ms. The final 20 ms allows roughly a 60 Hz refresh plus drawing time. An earlier [converter caching experiment](evidence/k4/input/converter-cache.jsonl) under external CPU load showed no reliable benefit and was dropped. Those exploratory traces use different builds or workloads and are excluded from the table.

## Reproduce

Use the [K0 Linux tools](k0-release.md#reproduction) and choose an equivalent sibling pair on the test host. Run each schedule separately.

~~~sh
cargo build --locked --release -p kiln --example interactive_jobs
export VK_DRIVER_FILES=/usr/share/vulkan/icd.d/lvp_icd.json
unset WAYLAND_DISPLAY
script=crates/kiln/examples/baseline
bin="${CARGO_TARGET_DIR:-target}/release/examples/interactive_jobs"
taskset -c 11,23 xvfb-run -a -s '-screen 0 1200x800x24' python3 -B "$script/contention.py" "$bin" >fixed.jsonl
taskset -c 11,23 xvfb-run -a -s '-screen 0 1200x800x24' python3 -B "$script/contention.py" "$bin" --jitter >irregular.jsonl
python3 "$script/summarize_contention.py" fixed.jsonl irregular.jsonl
~~~

## Earlier redraw on X11

This follow-up is separate from the [K4.2 Linux Git release](k4-release.md). Use `KILN_JOB_POLICY=responsive cargo run --locked --release -p kiln --example interactive_jobs` to combine the same 20 ms worker pause with an early X11 redraw. Remove the variable to go back to pacing alone.

GPUI 0.3.9 normally checks for work on a periodic X11 timer. A key arriving just after a tick can wait almost another interval. Extending the worker pause still leaves that wait. The [platform helper](../crates/kiln-platform/src/input_redraw.rs) asks the server to send an Expose event to the window owner. GPUI then handles invalidation, drawing and presentation through its usual event loop. The request carries no input or content. The helper coalesces requests within 16 ms and queues at most one behind the current request. A dedicated thread owns the extra connection and waits for acknowledgements. An acknowledgement confirms that the server processed the request. The pixel probe measures when the result actually changed.

The example enables the `kiln-platform` feature `input-redraw` through its development dependencies. To try it in a host built from the same source, enable that feature and call `kiln::platform::input_redraw::on_keystroke(window, cx)` once per window. Keep the returned subscription with the window and drop it to disable requests. The single-window example detaches it for the process lifetime. Other backends and headless windows return `None`. Failure to open a connection or send a request leaves ordinary timer-driven rendering in place. Each enabled window costs a thread and an X connection. Measure those costs before adopting this in a multi-window host.

### Paired comparison

| Schedule | Policy | Median trial p95 (ms) | Pooled p50 / p95 / p99 (ms) | Median chunks/s |
| --- | --- | ---: | --- | ---: |
| [Irregular](evidence/k4/redraw/irregular.jsonl) | Paced | 23.919 | 14.808 / 24.022 / 27.999 | 28,545.6 |
| Irregular | Responsive | 8.108 | 7.096 / 9.132 / 9.593 | 28,070.5 |
| [Fixed](evidence/k4/redraw/fixed.jsonl) | Paced | 11.557 | 10.141 / 11.557 / 13.405 | 28,702.3 |
| Fixed | Responsive | 7.429 | 6.410 / 7.798 / 8.321 | 28,369.6 |

Median trial p95 for irregular input fell 66% with 1.7% lower median throughput. All five irregular trials with early redraw cleared the 16.553 ms quiet-host reference. Across the ten responsive launches, the last progress samples reported 31–33 server acknowledgements each.

Both schedules use the earlier CPU pair and release profile. The control is the existing paced policy. Five alternating pairs per schedule use the same binary and identical delays within each pair. The runner checks the binary hash after each launch. It rejects responsive trials with fewer than 28 acknowledged requests across warmup and 30 measured inputs. Worker progress samples arrive every 250 ms, so the final sample can precede the last few keystrokes. Only the instrumented trials are included. The [accessibility probe](evidence/k4/redraw/atspi.txt) also checked the result after both direction changes.

The [quiet-host threshold](k4-linux.md) is a reference for this comparison. These virtual-display results do not predict scanout, behavior under a physical compositor or improvement on Wayland. Background throughput covers the same number of keys over different elapsed times because each delay starts after the expected result appears.

Run these commands after the build and environment setup above.

~~~sh
taskset -c 11,23 xvfb-run -a -s '-screen 0 1200x800x24' python3 -B "$script/contention.py" "$bin" --responsive --jitter >early-irregular.jsonl
taskset -c 11,23 xvfb-run -a -s '-screen 0 1200x800x24' python3 -B "$script/contention.py" "$bin" --responsive >early-fixed.jsonl
python3 "$script/summarize_contention.py" early-irregular.jsonl early-fixed.jsonl
KILN_JOB_POLICY=responsive bash scripts/converter_atspi.sh "$bin"
~~~
