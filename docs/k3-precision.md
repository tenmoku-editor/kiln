# K3.1 · Precision entry on a drawing canvas

The Precision Entry example lets a drawing tool adjust the physical width of a stroke. It combines a Kiln text field with inline errors, a segmented unit selector and buttons for Reset and Undo. A focusable GPUI slider supplies horizontal drag adjustment and the canvas previews the stroke.

- Type a decimal value and press Enter to apply it. The field shows errors for values outside 0.5–30 mm or inputs that cannot be parsed. Values round to the closest tenth of a millimetre.
- Switch between millimetres and centimetres to display the same committed width in a different unit. Switching replaces any unsubmitted text with that formatted width.
- Press Up or Down in the field or on the slider to step by 0.1 mm. Shift steps by 1 mm. Steps stop at the ends of the range.
- Drag horizontally to preview an adjustment. Release inside the window to apply it. Escape, release outside the window or loss of focus cancels the drag. Undo reverses a whole drag in one press.

The drawing owns the amount in integer tenths of a millimetre, its bounds and its undo history. The unit affects only formatting and parsing. Dragging updates a temporary width before changing the drawing. The preview uses two logical pixels per millimetre to make differences visible. Its apparent size depends on the display.

This first K3.1 example uses the public controls in a standalone app. It keeps the precision interaction app-local until a second consumer can show which parts should be reusable.

## Build and verify on Linux

```bash
cargo build --locked -p kiln --example precision
cargo test --locked -p kiln --example precision
cargo clippy --locked -p kiln --example precision -- -D warnings
cargo run --locked -p kiln --example precision
```

The unit tests exercise exact display round trips at every supported width, invalid input, rounding and the drag commit boundary. Run the native smoke with Xvfb, xdotool, FFmpeg and Python 3 on PATH. It uses lavapipe by default and keeps the original captures in the directory printed by the runner.

```bash
bash scripts/precision_native.sh target/debug/examples/precision
```

The smoke measures the width of the canvas stroke after typing, keyboard stepping, switching units, resetting, releasing a drag, canceling a drag and undoing a release. It checks Tab navigation from the field to the slider. The example was exercised on Linux X11 at 96 DPI in the 520 × 410 default window. Native screen-reader interaction and macOS remain unverified.
