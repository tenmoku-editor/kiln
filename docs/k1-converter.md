# K1.3 · A keyboard-driven converter

The [example](../crates/kiln/examples/converter.rs) uses public Kiln and GPUI APIs. Run `cargo run --locked -p kiln --example converter` from the repository root. The [theme and migration notes](k1.md#type-spacing-icons-and-motion) apply to other applications.

| K0 | K1 |
| --- | --- |
| ![Original converter](evidence/k0/converter.png) | ![Converter with full width units and distinct result](evidence/k1/converter/initial.png) |
| ![Earlier error feedback](evidence/k0/invalid.png) | ![Input with both error border and focus ring](evidence/k1/converter/invalid.png) |

Both editions use the same 420 × 290 logical window. The two choices now split the available width. The source unit is visible above the focused field. A successful result has a dedicated surface and accessible status. Invalid input replaces the result and changes the field description and border while preserving the focus ring. The application still owns parsing, conversion, formatting and validation. The public `kiln::l10n::Text` re-export lets an application supply validation text without a separate dependency.

## Keyboard trace

The release example ran on Ubuntu 26.04 x86_64, Ryzen 9 5900X, Rust 1.98.1 and locked GPUI 0.3.9. Each pass ran under Xvfb at 1200 × 800 × 24 with lavapipe and a fresh configuration. Set `GPUI_X11_SCALE_FACTOR` to 1, 1.5 or 2 before launching. We inspected captures at all three scales. Physical output, screen-reader speech and macOS remain unverified.

| Keys | Expected and observed |
| --- | --- |
| Open | The input receives focus. 20 °C becomes 68.00 °F. |
| Ctrl+A, 32 | [The result changes to 89.60 °F](evidence/k1/converter/changed.png). |
| Tab, Right | [The group has focus](evidence/k1/converter/reversed.png). 32 °F becomes 0.00 °C. [At 200%](evidence/k1/converter/reversed-200.png) both choices fit. |
| Shift+Tab, Ctrl+A, oops | [The field regains focus](evidence/k1/converter/invalid-200.png). No prior numeric result remains. |
| Ctrl+A, Backspace | [The prompt returns](evidence/k1/converter/empty.png) and the error clears. |
| 212 | [The result is 100.00 °C](evidence/k1/converter/corrected.png) with no error. [At 150%](evidence/k1/converter/corrected-150.png) the ring and result remain visible. |

## Setup and costs

Both versions use one custom root, one text field, one segmented control and one local Tab traversal handler. Neither requires pane registration, persistence, app commands or a new dependency. The [K0 exercise](k0.md#k03--build-a-unit-converter) recorded 103 lines to the first working screen. The formatted revision immediately before this change had 109 lines before the test module. K1 has 155, including the validation callback, explicit typography and status layout. Release executable size went from 30,964,576 to 30,973,536 bytes.

The automated K1 exercise took approximately 26 seconds from applying the prepared example changes to the first captured development window. The build took 6.49 seconds with framework changes, then 1.54 seconds on a converter-only edit. K0 reported 54 seconds and a 1.33 second incremental build. This agent already knew the example and had read the APIs and prepared the edits before the timer. Order, familiarity, subprocess setup and shared machine load differ. These observations cannot establish an authoring speedup. Human onboarding and a fresh dependency build were not timed in this pass.

## Release comparison

The [K0 probe](../crates/kiln/examples/baseline/response.py) drives 30 direction changes per fresh process and checks the expected pixels on every change. Each measurement series uses five processes. It polls an X11 region below the input every 2 ms. The new centered result also changes in that region. These are synthetic key-to-result measurements. They exclude physical display latency.

| Release | Pooled p50 / p95 / p99 in ms | Median trial p95 in ms |
| --- | --- | ---: |
| [K0 reference](evidence/k0/release/converter.jsonl) | 11.886 / 13.175 / 18.702 | 13.176 |
| [a141f05 before the rebuild](evidence/k1/converter/pinned-before.jsonl) | 11.845 / 13.697 / 20.426 | 13.697 |
| [K1 rebuilt](evidence/k1/converter/pinned-after.jsonl) | 11.780 / 14.632 / 29.030 | 14.221 |

The median trial p95 passes the [predefined 16.553 ms investigation threshold](k0-release.md). Tail latency warrants attention. Trial four's final switches took 29.030 and 33.496 ms, raising the pooled p99. All 150 requested changes produced the expected result on each binary. A separate diagnostic sample after entering 32, moving focus to the group and switching directions twelve times showed peak RSS of 150,064 and 149,964 KiB, then 5 and 6 process CPU ticks respectively over 30 s idle at 100 Hz. One pair cannot establish a resource improvement. First paint, frame cadence, missed frames and total wakeups were not instrumented in the converter.

An initial run on CPUs 8 and 20 overlapped other tests. Both [previous](evidence/k1/converter/shared-before.jsonl) and [rebuilt](evidence/k1/converter/shared-after.jsonl) binaries exceeded the K0 alert with median trial p95 of 28.467 and 41.437 ms. We repeated both on the original K0 CPU pair 11 and 23 after other media measurements released those cores. The table reports this repeat. Placement and contention changed together, so the data cannot isolate the cause. Avoid extrapolating the result to a loaded workstation.

## Reproduction

Run from the Kiln root with the [K0 Linux prerequisites](k0-release.md#reproduction). Repeat the release commands on `a141f05` in a separate checkout for the previous example. The rebuild and previous example ran sequentially, in that order.

```bash
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_BUILD_JOBS=4
cargo build --locked --release -p kiln --example converter
bin=${CARGO_TARGET_DIR:-target}/release/examples/converter
unset WAYLAND_DISPLAY
export VK_DRIVER_FILES=/usr/share/vulkan/icd.d/lvp_icd.json
taskset -c 11,23 xvfb-run -a -s '-screen 0 1200x800x24' \
    python3 crates/kiln/examples/baseline/response.py "$bin" >converter.jsonl
python3 - <<'PY'
import json, runpy
s = runpy.run_path("crates/kiln/examples/baseline/summarize.py")
rows = [json.loads(line)["samples_us"] for line in open("converter.jsonl")]
assert len(rows) == 5 and all(len(row) == 30 for row in rows)
print(s["latency"](rows), s["median"]([s["q"](row, 95) for row in rows]) / 1000)
PY
cargo fmt --all -- --check
python3 scripts/check_kiln_boundary.py --self-test
python3 scripts/check_kiln_boundary.py
cargo check --locked --workspace --all-targets
cargo clippy --locked -p kiln-ui --all-targets --no-deps -- -D warnings
cargo clippy --locked -p kiln --example converter --example gallery --example gallery-screenshots --test gallery --no-deps -- -D warnings
cargo test --locked -p kiln --test gallery --example converter
env -u DISPLAY -u WAYLAND_DISPLAY TMPDIR="$(mktemp -d)" \
    cargo test --locked --workspace --no-fail-fast -- --test-threads=3
```

The native workspace run passed 1,628 tests with 45 existing ignores. The separate converter target passed three tests and the Gallery integration suite passed 15. Formatting, both package boundary checks, all-target workspace checking and targeted Clippy passed.
