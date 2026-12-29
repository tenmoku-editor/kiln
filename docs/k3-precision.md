# K3.1 · Precision entry in two applications

Two standalone examples compose Kiln text fields, segmented controls and buttons with a focusable GPUI slider. The drawing canvas adjusts stroke width. The simulated room controller adjusts a signed temperature setpoint and shows the requested temperature on a gauge.

| Example | Canonical value | Display units and valid input | Undo policy |
| --- | --- | --- | --- |
| `precision` | Tenths of a millimetre | 0.5–30 mm or 0.05–3 cm. Both representations place the same midpoint on the same tick. | Undo a sequence of drawing changes |
| `temperature` | Tenths of a degree Celsius | −25–40 °C or −13–104 °F. Accepts up to three decimal places and validates the range before rounding. | Recall the previous setpoint once |

Type a decimal value and press Enter to commit. The field displays a validation message for invalid values. Changing units reformats the committed value and discards unsubmitted text. Press Up or Down with the field or slider focused to step one canonical tick. Shift steps ten ticks. Holding Shift in Fahrenheit changes the display value by 1.8 °F. Steps stop at the ends of the range.

Drag the slider horizontally to preview. Releasing inside the window commits once. Escape, release outside the window and loss of focus cancel the drag. Reset applies the application's default through its ordinary commit path.

## What the two examples share

The [composition recipe](../crates/kiln/examples/support/precision_entry.rs) supplies focus, the validation and submission hooks, keyboard stepping, a slider with accessibility range and value metadata, and the distinction between temporary drag state and committed edits. The two applications supply conversions, bounds, their preview elements and domain-specific undo. The room controller deliberately uses an affine conversion with a signed range. This gives the slider different display steps and exercises inclusive physical bounds in both units.

Keep this as an examples-only recipe for K3.1. Both windows use the same layout and editable amount, which gives enough evidence to share the interaction. A public component would need real consumers to establish how the field, slider and app actions should be placed and wired in existing views.

## Build and verify on Linux

```sh
cargo build --locked -p kiln --example precision --example temperature
cargo test --locked -p kiln --example precision --example temperature
cargo clippy --locked -p kiln --example precision --example temperature -- -D warnings
cargo run --locked -p kiln --example precision
cargo run --locked -p kiln --example temperature
```

The seven tests check round trips at every allowed canonical value, equivalent midpoints, exact bounds and both undo policies. The native smoke uses Xvfb, xdotool, FFmpeg and Python 3. It uses lavapipe by default and retains captures in the directory printed by the runner.

```sh
bash scripts/precision_native.sh target/debug/examples/precision
bash scripts/precision_native.sh target/debug/examples/temperature temperature
```

Both smoke runs exercise Tab navigation, keyboard steps, unit switching, Enter, validation, drag preview and release, Escape, release outside, Reset and Undo. They measure the rendered stroke and gauge at 96 DPI on X11. The drawing changed from 40 to 46 pixels during drag and returned to 40 on cancellation or Undo. The temperature gauge preserved its 305-pixel fill when switching to Fahrenheit. Submitting −4 °F gave 34 pixels of fill, drag preview gave 54, and cancellation or Undo restored 34.

A separate X11 check set `GPUI_X11_SCALE_FACTOR=2` and used a 1280 × 960 Xvfb screen. The temperature window measured 1040 × 820. Moving from the field to the slider with Tab and pressing Shift+Up increased the gauge fill from 609 to 623 pixels, consistent with the one-degree step. Native screen-reader interaction and macOS remain unverified.
