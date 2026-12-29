# K0 · Paired release measurements

The [workloads](k0-workloads.md) ran on Ubuntu 26.04 x86_64, Ryzen 9 5900X, Rust 1.98.1, locked dependencies at 645f521, default scale on Xvfb with lavapipe. Each pair uses the same release executable. Launch order alternates. The three workloads ran concurrently on separate CPU sets and virtual displays on a shared development machine. A temporary storage limit interrupted trial five. After freeing space we resumed at pair five and kept only complete pairs. The [raw files](evidence/k0/release/) retain 30 fresh launches, 120 measured paints per launch after 30 seconds idle and five separate converter runs.

| Workload | Launch | First ms | Paint ms | Trial p95 range | Alert ms | Interval ms | Gaps | MiB | Rows | Idle paints | Ticks | Switches |
| --- | --- | ---: | --- | --- | ---: | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| window | gpui | 94.8 | 0.081/0.195/0.320 | 0.086–0.320 | 0.320 | 47.999/48.076/48.765 | 0 | 162.5 | 0 | 0 | 3 | 1876 |
| window | kiln | 102.7 | 0.119/0.206/0.257 | 0.137–0.257 | 0.257 | 47.999/48.051/48.098 | 0 | 147.1 | 0 | 0 | 3 | 1876 |
| list | gpui | 97.7 | 0.287/0.501/0.711 | 0.281–0.651 | 0.651 | 47.998/48.159/48.455 | 0 | 162.4 | 15 | 0 | 3 | 1876 |
| list | kiln | 106.5 | 0.322/0.432/0.578 | 0.350–0.578 | 0.578 | 47.999/48.081/48.260 | 0 | 147.5 | 15 | 0 | 2 | 1876 |
| canvas | gpui | 94.2 | 0.277/0.354/0.412 | 0.298–0.409 | 0.409 | 47.999/48.060/48.980 | 0 | 156.6 | 0 | 0 | 3 | 1876 |
| canvas | kiln | 107.1 | 0.357/0.420/0.496 | 0.361–0.496 | 0.496 | 47.998/48.038/48.196 | 0 | 148.6 | 0 | 0 | 3 | 1876 |

First is median main-to-content-paint time. Paint measures CPU render to the paint callback. Paint and inter-paint intervals show pooled p50/p95/p99, excluding intervals across runs. Gaps count intervals above 1.5 times the median. The roughly 48 ms virtual display cadence limits interpretation. Hardware missed frames, compositor presentation and physical display latency remain unmeasured. Memory is the largest sampled process VmHWM. Rows count the largest list callback batch, which bounds work per callback but cannot establish retained objects. Idle paints sum workload paints. Ticks and switches are median idle process CPU ticks at 100 Hz and main-thread voluntary context switches. Process-wide wakeups remain unmeasured.

The converter took 11.886/13.175/18.702 ms from synthetic direction key to changed result pixels over 150 samples, polling at 2 ms. Trial p95 ranged from 12.513 to 16.553 ms. The preliminary alert is 16.553 ms. For this and each paint row investigate when the median of five new trial p95s exceeds the larger of the worst observed trial p95 and 120% of the baseline median p95. Repeat on equivalent hardware and settings. Treat a changed result, missing input or unbounded row batch as a correctness failure regardless of speed.

Kiln first paint medians were 8–13 ms later. List and canvas pooled paint p95 stayed below 0.5 ms on the Kiln path. These observations and the [shell controls](k0-shell.md) support keeping the current root API. They cannot attribute cost to a linked dependency or justify a frame-rate guarantee.

## Reproduction

Run from the Kiln root with the Linux tools in [the workload guide](k0-workloads.md), xdotool, libX11 and libXtst. Adjust CPU sets for another host. Use a fresh target directory for the first build. Release builds with 12 jobs took 102.98 s clean and 0.34 s unchanged with dependencies already downloaded. A separate warm development target with debug info disabled took 1.50 s for the converter-only rebuild. Each build timing is one observation.

```bash
export CARGO_TARGET_DIR="$PWD/target/k0-release" CARGO_BUILD_JOBS=12
for pass in clean unchanged; do
    /usr/bin/time -v cargo build --locked --offline --release -p kiln --example baseline --example converter
done
unset WAYLAND_DISPLAY
export VK_DRIVER_FILES=/usr/share/vulkan/icd.d/lvp_icd.json
scripts=crates/kiln/examples/baseline
bin=$CARGO_TARGET_DIR/release/examples
out=$CARGO_TARGET_DIR/traces
mkdir -p "$out"
for spec in 'window 0-2,12-14 135' 'list 3-5,15-17 145' 'canvas 6-8,18-20 155'; do
    read -r workload cores display <<<"$spec"
    taskset -c "$cores" xvfb-run -a -n "$display" -s '-screen 0 1280x800x24' \
        python3 "$scripts/run.py" "$bin/baseline" --workload "$workload" --profile release \
        --display-label 'X11 Xvfb 1280x800x24 default scale lavapipe' \
        --revision "$(git rev-parse HEAD)" > "$out/$workload.jsonl" &
done
wait
taskset -c 11,23 xvfb-run -a -s '-screen 0 1200x800x24' \
    python3 "$scripts/response.py" "$bin/converter" > "$out/converter.jsonl"
python3 "$scripts/summarize.py" "$out"
python3 "$scripts/summarize.py" docs/evidence/k0/release

export CARGO_PROFILE_DEV_DEBUG=0 CARGO_BUILD_JOBS=3
cargo build --offline --locked -p kiln --example converter
/usr/bin/time -v taskset -c 9-11,21-23 cargo rustc --offline --locked -p kiln --example converter -- --cfg kiln_k0_rebuild
```
