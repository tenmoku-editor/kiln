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
