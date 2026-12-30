# K3.3 · Comparing two views

Run either version from the Kiln root.

~~~sh
cargo run --locked -p kiln --example comparison
cargo run --locked -p kiln --example comparison -- --map
~~~

Use Tab or Shift+Tab to switch panes. Scroll or press Up and Down to move. The map also supports Left and Right. Press L to unlink the views, move one side and press L again. The focused pane sets the shared location on relink. Drag the divider to change the available space.

The [example](../crates/kiln/examples/comparison.rs) passes two GPUI views to Kiln’s public SplitPane. The application chooses a location type and supplies the movement and drawing code. A gesture updates the pair once. Both views observe that change without sending any navigation events back to each other. There are no decision buttons or assumptions about how changes should be accepted.

| Example | Shared location | What each pane draws |
| --- | --- | --- |
| [Field guide](evidence/k3/document.png) | Section index | Original or revised paragraphs. The same section starts at the top even when a paragraph wraps differently. |
| [Survey map](evidence/k3/map.png) | Integer grid coordinates | Two synthetic layers with the same central cell. Wider panes show more terrain. |

The guide assumes matching section order. A real document with insertions needs an application-defined matching rule. The map uses a synthetic grid and discrete steps. Continuous trackpad input and geospatial projections remain outside this example.

## Linux verification

~~~sh
cargo build --locked -p kiln --example comparison
cargo test --locked -p kiln --example comparison
cargo clippy --locked -p kiln --example comparison -- -D warnings
bash scripts/comparison_native.sh target/debug/examples/comparison
~~~

The runner starts each mode in Xvfb at 1000 × 620 using lavapipe. It checks the navigation trace and compares RGB crops of both panes. With linking off, one wheel step moved the right pane while the left stayed pixel-identical. Relinking from the right, switching back with Shift+Tab and moving up restored the previous right-hand content. Right Arrow then moved both map centers east. The captures above show the independent state. The runner needs xdotool, Python 3 and FFmpeg with X11 capture.
