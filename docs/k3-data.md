# K3.2 · Virtualized observations and a linked drawing surface

Field Observations presents 100,000 synthetic records in a scrollable list beside a grid showing the selected group of 100. Select a row with the pointer or arrow keys. Home and End jump to either end. Page Up and Page Down move 20 records. Enter focuses the grid from the list. Tab and Shift+Tab move focus in either direction. Escape returns focus to the list when idle.

Drag the grid or use arrow keys with the grid focused to pan. Scroll or press plus or minus to zoom. Press zero to reset the view. A square marks the observation selected in the list. The grid draws within its own clipped area.

Press **R** to refresh 128 observation readings in one operation. The example waits for a simulated response before computing the patch on the background executor. Escape cancels the pending operation. The list retains its selection and scroll position throughout. The example publishes the completed patch once on the UI thread and highlights refreshed readings on the grid.

## Composition

The example uses Kiln's app shell, theme and typography with GPUI's uniform list, focus handles and canvas. Synthetic base readings are computed by stable record index. The shared sparse map retains changed readings, and each publish writes only the patch entries. The list constructs elements for the callback's requested range. The canvas paints 100 associated observations at each view transform. Data generation, selection and the simulated refresh stay in this example.

## Linux verification

Run from the Kiln checkout root.

~~~sh
cargo build --locked -p kiln --example field_observations
cargo test --locked -p kiln --example field_observations
cargo clippy --locked -p kiln --example field_observations -- -D warnings
bash scripts/field_observations_native.sh target/debug/examples/field_observations matrix
~~~

The native runner uses Xvfb, xdotool, FFmpeg and Python 3. It defaults to lavapipe and captures eight window and interaction states at each scale. Set the binary path from your active Cargo target directory if it differs. The example writes JSON range and interaction traces on stdout when `KILN_DATA_TRACE` is set. Each record batch reports the exact half-open index range requested by the uniform list.

The [Linux traces](evidence/k3/observations.json) cover three separate Xvfb sessions at 96 DPI. Each sets GPUI_X11_SCALE_FACTOR before launch and verifies the physical window dimensions. Each session resizes the same window from 880 × 600 to 1080 × 820, then 760 × 480, then back to its starting size in logical pixels.

| GPUI scale | Initial physical size | Rows per batch during resize | Peak live row handlers |
| --- | --- | --- | --- |
| 1× | 880 × 600 | 16 → 25 → 12 → 16 | 43 |
| 1.5× | 1320 × 900 | 16 → 25 → 12 → 16 | 43 |
| 2× | 1760 × 1200 | 16 → 25 → 12 → 16 | 43 |

Each traced row holds a counter guard until GPUI drops its event handler. This includes overlapping frames. The runner checks a bound of 64 live handlers and 32 rows per batch for these windows. Neither count measures total retained memory.

Every session reached the last record through repeated End/Home jumps. Tab and Shift+Tab transferred focus, a pointer drag panned by 36 × 24 logical pixels, and a wheel gesture increased zoom. Clicking the list after moving the grid allowed Up to select the preceding row. The canceled refresh wrote zero entries. The next refresh wrote 128 and increased the selected reading by one canonical unit.

This example uses fixed-height rows and synthetic data. Changing display scale during a live session, screen-reader output and macOS remain unverified.
