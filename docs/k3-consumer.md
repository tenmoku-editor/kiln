# K3.4 · A fresh composition consumer

The [consumer exercise](../scripts/check_composition_consumer.py) creates a new Cargo workspace with five binaries. It copies the checked examples and precision module, pins the same toolchain, seeds dependency resolution from Kiln’s lockfile and runs the consumer tests with its own resulting lockfile. Kiln is a path dependency through its public facade. Field Observations also uses serde_json for optional trace output. None of the examples needs the Gallery, workspace test helpers or a direct GPUI dependency.

~~~sh
consumer=$(mktemp -d)
python3 scripts/check_composition_consumer.py "$consumer" --offline
bin="${CARGO_TARGET_DIR:-$consumer/target}/debug"
bash scripts/comparison_native.sh "$bin/comparison"
bash scripts/field_observations_native.sh "$bin/field_observations"
python3 scripts/precision_compare.py "$bin"
bash scripts/precision_native.sh "$bin/temperature" temperature
~~~

Omit the offline flag if dependencies are uncached. The exercise requires an empty directory and retains the result for editing. The native runners require Linux with Xvfb, lavapipe, xdotool, FFmpeg and Python 3.

## Recommendations

| Candidate | Placement | Evidence and trade-off |
| --- | --- | --- |
| Precision entry | Example recipe | [Drawing and temperature](k3-precision.md) share keyboard stepping, error feedback, accessible values and drag cancellation. Hand assembly must wire up all four behaviors. The recipe also fixes the layout and requires conversion, preview and history hooks. Keep those choices editable in application code. |
| Virtual list | Example recipe using GPUI uniform_list | [Field Observations](k3-data.md) constructs visible ranges directly. Stable selection and focus handoff are useful to copy. A second list abstraction would need to account for row geometry and variable-height content. |
| Sparse refresh | App-local | The simulated delay, 128-record patch, cancellation policy and reading offsets belong to one workload. |
| Drawing surface | App-local drawing with GPUI canvas | The observation grid uses continuous pan and zoom. The survey comparison anchors a discrete cell at each pane’s center. Both use a content mask and theme colors. Their coordinate and input rules differ. |
| Linked navigation | Example recipe using the existing SplitPane component | The [comparison example](k3-comparison.md) shares focus, keyboard and propagation logic. Each application defines a meaningful position and the rendering of each side. Keep matching, interpolation and conflict decisions in the application. |

## Matched drawing controls on Linux

The [manual drawing app](../crates/kiln/examples/precision_manual.rs) wires public Kiln fields, segments and buttons to its own slider, validation, preview and history. The [recipe app](../crates/kiln/examples/precision.rs) provides those domain operations to a [shared precision module](../crates/kiln/examples/support/precision_entry.rs). Both display tenths of a millimetre in mm or cm.

The [comparison runner](../scripts/precision_compare.py) drives each app with the same [native script](../scripts/precision_native.sh) under Xvfb at 96 DPI with lavapipe. It checks stroke thickness independently, then compares decoded RGB values across the full window. The [14 states](evidence/k3/precision-comparison.json) matched exactly for both workspace and standalone builds. They include keyboard steps, Tab, switching units, reset, submitting a value, rejecting and canceling invalid input, drag preview, cancel, release, undo and releasing outside. This comparison checks a single Linux rendering configuration.

| Version | App lines | Shared lines | Total for drawing | Two warm rebuilds |
| --- | ---: | ---: | ---: | --- |
| Hand composition | 383 | 0 | 383 | 1.24 s, 1.32 s |
| Recipe | 215 | 314 | 529 | 1.26 s, 1.33 s |

Counts include comments and blank lines before the test module. Hand composition uses 146 fewer lines for this one app. Adopting the existing recipe reduces application-specific code by 168 lines. The temperature app adds 192 lines to that shared module and exercises different units, bounds and undo behavior. These observations support a copyable recipe. There is no evidence here that a public precision widget would reduce maintenance.

The five-binary consumer built offline in 35.90 seconds with a populated target directory on Ubuntu 26.04, Rust 1.98.1 and development debug information disabled. All 13 consumer tests passed. Previous native checks covered the temperature, data and comparison examples. This run repeated the drawing comparison and exercised the standalone data view under Weston. The test build waited for another Cargo job and was excluded from timings.

To repeat the edit cycle, use an absolute CARGO_TARGET_DIR for both steps, set CARGO_PROFILE_DEV_DEBUG=0 and CARGO_INCREMENTAL=0 before building the consumer and run the following from its directory.

~~~sh
for name in precision_manual precision precision precision_manual; do
    touch "src/bin/$name.rs"
    cargo build --offline --locked -j 3 --bin "$name"
done
~~~

The warm runs used CPUs 9–11 and 21–23 with other tasks on the host. Touching the copied sources forces recompilation with unchanged behavior. The two timings per variant do not establish a speed difference. The implementer knew the existing recipe and input checks before writing the manual version. These measurements exclude onboarding and human authoring time.
