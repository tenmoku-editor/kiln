# K3.4 · A fresh composition consumer

The [consumer exercise](../scripts/check_composition_consumer.py) creates a new Cargo workspace with four binaries. It copies the checked examples and precision module, pins the same toolchain, seeds dependency resolution from Kiln’s lockfile and runs the consumer tests with its own resulting lockfile. Kiln is a path dependency through its public facade. Field Observations also uses serde_json for optional trace output. None of the examples needs the Gallery, workspace test helpers or a direct GPUI dependency.

~~~sh
consumer=$(mktemp -d)
python3 scripts/check_composition_consumer.py "$consumer" --offline
bin="${CARGO_TARGET_DIR:-$consumer/target}/debug"
bash scripts/comparison_native.sh "$bin/comparison"
bash scripts/field_observations_native.sh "$bin/field_observations"
bash scripts/precision_native.sh "$bin/precision"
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

## Linux observations

The offline development build took 31.17 seconds with cached dependencies and a shared Cargo target directory. The test build took 1.28 seconds. All 11 consumer tests passed. The native checks passed on the standalone binaries in both comparison modes, the observation list at 1×, the drawing canvas and the temperature gauge. The timings cover Cargo compilation with a warm cache. They provide no estimate of human authoring time.

The remaining comparison is an independently hand-composed control with the same theme, keyboard behavior, validation and cancellation checks. Measure the code and edit cycle against the recipe before proposing a public control. No public API or dependency change is needed for these examples.
