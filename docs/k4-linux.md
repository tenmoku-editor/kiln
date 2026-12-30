# K4.1 · Linux qualification

The starting revision is `7655fde`. The local K3.4 and K4.1 changes add examples, tests, runners and documentation. The release workloads use the unchanged framework and benchmark sources. The local host runs Ubuntu 26.04 LTS on x86_64, AMD Ryzen 9 5900X. Kiln pins Rust 1.98.1 and gpui-pre 0.3.9. The [CI job](../.github/workflows/ci.yml) targets Ubuntu 24.04 separately.

## Qualification matrix

| Area | Evidence required | Status |
| --- | --- | --- |
| Build and tests | Boundary checks, formatting, all targets, workspace tests, ignored tests and standalone consumer | Passed. 1,643 workspace tests passed and 45 were ignored. All 13 standalone composition tests passed. The Gallery consumer checked offline. |
| Compatibility | Existing settings, restore of split panes, drafts and dock geometry, custom theme reload and fallback, command IDs and shortcuts | Passed, including the two new historical fixture tests. The v1 workspace restored its horizontal 40/60 split and 310 px hidden dock. |
| Linux X11 | Input, focus, menu activation and rendering under Xvfb with lavapipe. Record window size and scale. | Passed. Gallery at 1100 × 760 and 1×, F10, Return and Ctrl+Shift+T. Matched drawing controls passed [14 states](k3-consumer.md). |
| Linux Wayland | Native client, mapped content, keyboard input and resulting state. Identify the compositor and its host backend. | Passed on nested Weston 14.0.2 with Pixman and an X11 host. [Native client events](evidence/k4/wayland.json) matched the standalone build. |
| Fonts and accessibility | Font choice, fallback, high contrast, keyboard navigation, accessible nodes and assistive output | Fontconfig resolves DejaVu Sans and DejaVu Sans Mono for the generic families on this host. Native screen-reader output and multilingual shaping remain unverified. |
| Scaling | Check initial physical dimensions at each scale. Distinguish resizing from moving a live window across monitors. | [K3.2](k3-data.md) covers 1×, 1.5× and 2× on separate X11 sessions. Mixed-DPI transitions remain open. |
| Performance | Repeated release samples against [K0 thresholds](k0-release.md#reproduction) on comparable hardware | All six paint measurements cleared the baseline. Converter latency was sensitive to CPU sharing. See results below. |

macOS and physical A/V verification are deferred. Windows has no native result in this matrix. Release publication remains a separate K4.2 decision.

## Repeat the build and compatibility checks

Start from the Kiln root with the [Linux prerequisites](../README.md#building-and-testing). A temporary directory outside a Cargo workspace keeps the project-discovery fixtures isolated. Run process tests where native child processes can use stdin. The test harness leaves ignored tests disabled.

~~~sh
export CARGO_PROFILE_DEV_DEBUG=0
export TMPDIR="$(mktemp -d /tmp/kiln-k4.XXXXXX)"
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$PWD/target}"
python3 scripts/check_kiln_boundary.py --self-test
python3 scripts/check_kiln_boundary.py
cargo fmt --all -- --check
cargo check --locked --workspace --all-targets
env -u DISPLAY -u WAYLAND_DISPLAY cargo test --locked --workspace --no-fail-fast -- --test-threads=3
python3 scripts/check_gallery_consumer.py "$(mktemp -d)" --check --offline
~~~

Workspace testing used separate library, integration and doctest batches for disk space. The counts exclude filtered child-process reruns. Formatting, the boundary self-test and check, all-target checking and strict Clippy on affected targets passed. The CI target and other distribution versions still need separate evidence.

One parallel crash-report test got an empty command list. Production intentionally skips command history when the nonblocking snapshot lock is busy. Concurrent watchdog reports in the same test binary can take that lock. The serial rerun passed. A [test-only guard](../crates/kiln-platform/tests/crash_report.rs) now gives the exact-history assertion exclusive access and permits concurrent watchdog tests. All 16 tests passed in each of 30 stress repetitions with 12 test threads. The panic hook and application locking are unchanged.

For a narrower compatibility rerun use the following filters.

~~~sh
cargo test --locked -p kiln --test host
cargo test --locked -p kiln --test gallery --test app_workspace historical
cargo test --locked -p kiln-ui --lib theme_tokens
cargo test --locked -p kiln-ui --lib ui_theme_compat
cargo test --locked -p kiln-ui --lib text_input_a11y
~~~

The [host tests](../crates/kiln/tests/host.rs) have the same Git blob at K0 revision `6a38e11` and `7655fde`. They load a pre-builder layout with two panes and unsent drafts, exercise New Conversation by key, palette and menu, and load a version-one theme with a custom `[chat]` color. A simulated save changes the bubble color from `#123456` to `#abcdef`. Switching to a theme without that table restores the accent fallback.

The [historical fixtures](../crates/kiln/tests/fixtures/k4/) exercise a version-one layout with the workspace shape from `e51ef0a`, the Gallery title setting from `3ec8829`, menu and keymap tables from `2bceba9` and the Tide palette from `aff47b0`. The [workspace test](../crates/kiln/tests/app_workspace.rs) checks active panes and tabs, missing pin metadata and a hidden dock. The [Gallery test](../crates/kiln/tests/gallery.rs) checks title loading, page shortcuts and theme switching through `gallery.toggle_theme`.

The [token tests](../crates/kiln-ui/src/tests/theme_tokens.rs) exercise flat legacy overrides, invalid partial themes, density, contrast and live font changes. The [widget color tests](../crates/kiln-ui/src/tests/ui_theme_compat.rs) cover the previous programmatic theme API. The [text input tests](../crates/kiln-ui/src/tests/text_input_a11y.rs) inspect AccessKit selection, value and UTF-16 lengths. Headless menu and accessibility tests cannot establish what a desktop user sees or hears.

## Distinguish display backends

The [precision](k3-precision.md), [observation](k3-data.md) and [comparison](k3-comparison.md) runners use X11. The [Wayland runner](../scripts/wayland_native.sh) launches nested Weston with Pixman on a virtual X11 display. Only Weston and the input driver need X11. Field Observations starts without DISPLAY and connects to a private Wayland socket. The runner checks the client title, buffer attachment and surface commit in the protocol trace, then checks selection and focus in the app trace. End selects the final record, Enter transfers focus to the grid, Right pans the grid 24 logical pixels, Escape returns to the list and Up selects the preceding record.

~~~sh
cargo build --locked -p kiln --example field_observations --example gallery
bash scripts/gallery_menu_native.sh "${CARGO_TARGET_DIR:-target}/debug/examples/gallery"
example="${CARGO_TARGET_DIR:-target}/debug/examples/field_observations"
bash scripts/field_observations_native.sh "$example" matrix
bash scripts/wayland_native.sh "$example"
~~~

The [menu test](../scripts/gallery_menu_native.sh) uses libXtst to send F10 directly. A disposable instrumented Gallery showed that xdotool generated Alt+F10 on this Xvfb keymap. With unmodified F10, the menu opened. Return changed 98.62% of the window’s grayscale pixels by more than 20 levels. Ctrl+Shift+T restored the original appearance within 0.32% by the same measure.

The Wayland check probes a nested software compositor. Direct hardware presentation, desktop-specific decorations, input methods and native fractional scaling need their own checks. For release timing, repeat the [paired workloads](k0-release.md) and [shell controls](k0-shell.md) with the specified warmup and idle periods, retain raw traces and compare trial distributions. A smoke run alone cannot establish a performance trend.

## Release comparison with K0

Run the [K0 release commands](k0-release.md#reproduction) on matching CPU sets with Xvfb, default scale and lavapipe. The [raw traces](evidence/k4/release/) contain five pairs per workload with alternating launch order. Each fresh process settled for two seconds, recorded 30 seconds of idle time and ran 12 warmup steps before measuring 120 content paints. A clean offline release build with 12 jobs took 111.28 seconds while the host was also building development targets.

For each row compare the median of five per-process p95 values against the larger of the K0 maximum trial p95 and 120% of its median. All values below are milliseconds. The first three rows describe direct GPUI controls for the paired Kiln runs.

| Workload | Launch | Median trial p95 | K0 alert | Pooled paint p50 / p95 / p99 |
| --- | --- | ---: | ---: | --- |
| Window | GPUI | 0.082 | 0.320 | 0.059 / 0.084 / 0.101 |
| List | GPUI | 0.272 | 0.651 | 0.267 / 0.272 / 0.362 |
| Canvas | GPUI | 0.300 | 0.409 | 0.269 / 0.299 / 0.315 |
| Window | Kiln | 0.151 | 0.257 | 0.120 / 0.151 / 0.178 |
| List | Kiln | 0.356 | 0.578 | 0.309 / 0.359 / 0.384 |
| Canvas | Kiln | 0.421 | 0.496 | 0.399 / 0.420 / 0.445 |

The largest list batch was 15 rows. No idle content paints or intervals above 1.5 times median were observed. The virtual display interval was approximately 48 ms. Kiln peak process RSS reached 149.7 MiB. The median idle tick count was two to three at 100 Hz with 1,876 main-thread voluntary switches. Process-wide wakeups, hardware frame delivery and physical input latency remain unmeasured.

The converter runner polls result pixels every 2 ms following a synthetic direction key. Each condition contains five launches of 30 keys. The original K0 median trial p95 was 13.176 ms with a 16.553 ms alert.

| Trial conditions in order | Median trial p95 | Pooled p50 / p95 / p99 |
| --- | ---: | --- |
| [CPUs 11,23 shared with workspace tests](evidence/k4/release/converter-shared.jsonl) | 28.567 | 22.831 / 28.552 / 29.430 |
| [CPUs 0,12 separate from tests](evidence/k4/release/converter-separate.jsonl) | 13.873 | 11.870 / 13.654 / 22.010 |
| [CPUs 11,23 after the test load](evidence/k4/release/converter.jsonl) | 13.328 | 11.893 / 13.384 / 19.095 |

The same executable cleared the alert on the original CPU pair after the workspace load subsided. Keep the shared-core result as evidence of contention sensitivity. The workload and scheduler were uncontrolled during the first run. A dedicated load benchmark would be needed to set a contention budget.

~~~sh
python3 crates/kiln/examples/baseline/summarize.py docs/evidence/k0/release
python3 crates/kiln/examples/baseline/summarize.py docs/evidence/k4/release
~~~

The summary prints pooled percentiles, trial ranges and a potential alert for each dataset. The comparison above retains the K0 alerts.
