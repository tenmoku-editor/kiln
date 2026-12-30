// SPDX-License-Identifier: Apache-2.0
//! Hand-composed counterpart to the precision drawing example.
use kiln::{
    gpui::{prelude::*, *},
    l10n::Text,
    ui::{
        ActiveTheme as _, Button, LabelColors, PAGE_TITLE, SegmentedControl, TextField,
        TextFieldEvent, UI_LABEL, radius, space,
    },
};

const TITLE: &str = "Drawing scale";
const LABEL: &str = "Stroke width";
const UNITS: [&str; 2] = ["mm", "cm"];
const INVALID: &str = "Enter a width from 0.5 to 30 mm (0.05 to 3 cm).";

// Committed and preview widths are both expressed in tenths of a millimetre.
const MIN: i32 = 5;
const MAX: i32 = 300;
const DEFAULT: i32 = 45;

fn displayed(unit: usize, width: i32) -> f64 {
    f64::from(width) / if unit == 0 { 10. } else { 100. }
}

fn format_width(unit: usize, width: i32) -> String {
    format!("{:.*}", unit + 1, displayed(unit, width))
}

fn parse_width(unit: usize, input: &str) -> Option<i32> {
    let input = input.trim();
    let input = input.strip_prefix('+').unwrap_or(input);
    let (whole, fraction) = input.split_once('.').unwrap_or((input, ""));
    if input.is_empty()
        || (whole.is_empty() && fraction.is_empty())
        || !whole
            .bytes()
            .chain(fraction.bytes())
            .all(|b| b.is_ascii_digit())
    {
        return None;
    }

    let mut value = if whole.is_empty() {
        0
    } else {
        whole.parse::<i32>().ok()?
    };
    let mut fractional_digits = fraction.bytes();
    // Accumulate digits only to the stored resolution. Test the remaining tail
    // for overflow of the exact bound before considering half-up rounding.
    for _ in 0..=unit {
        let digit = i32::from(fractional_digits.next().unwrap_or(b'0') - b'0');
        value = value.checked_mul(10)?.checked_add(digit)?;
    }
    let next_digit = fractional_digits.next().unwrap_or(b'0');
    if !(MIN..=MAX).contains(&value)
        || (value == MAX && (next_digit != b'0' || fractional_digits.any(|b| b != b'0')))
    {
        return None;
    }
    Some(value + i32::from(next_digit >= b'5'))
}

struct Adjustment {
    start_x: Pixels,
    width: i32,
}

struct Drawing {
    field: Entity<TextField>,
    slider_focus: FocusHandle,
    unit: usize,
    width: i32,
    previous_widths: Vec<i32>,
    adjustment: Option<Adjustment>,
}

impl Drawing {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let field = cx.new(|cx| {
            TextField::new(window, cx)
                .name(LABEL)
                .tab_stop(true)
                .text(&format_width(0, DEFAULT))
        });
        cx.subscribe(&field, |drawing, field, event, cx| match event {
            TextFieldEvent::Changed | TextFieldEvent::Submitted => {
                let width = parse_width(drawing.unit, field.read(cx).value());
                if let (TextFieldEvent::Submitted, Some(width)) = (event, width) {
                    drawing.apply_width(width, cx);
                } else {
                    field.update(cx, |field, cx| {
                        field.set_error(width.is_none().then(|| Text::verbatim(INVALID)), cx);
                    });
                    cx.notify();
                }
            }
            _ => {}
        })
        .detach();

        let slider_focus = cx.focus_handle().tab_stop(true);
        cx.on_blur(&slider_focus, window, |drawing, _, cx| {
            drawing.cancel_adjustment(cx);
        })
        .detach();
        cx.observe_window_activation(window, |drawing, window, cx| {
            if !window.is_window_active() {
                drawing.cancel_adjustment(cx);
            }
        })
        .detach();
        window.focus(&field.focus_handle(cx), cx);

        Self {
            field,
            slider_focus,
            unit: 0,
            width: DEFAULT,
            previous_widths: Vec::new(),
            adjustment: None,
        }
    }

    fn preview_width(&self) -> i32 {
        self.adjustment
            .as_ref()
            .map_or(self.width, |drag| drag.width)
    }

    fn sync_field(&self, cx: &mut Context<Self>) {
        let text = format_width(self.unit, self.preview_width());
        self.field.update(cx, |field, cx| {
            field.set_value(&text, cx);
            field.set_error(None, cx);
        });
        cx.notify();
    }

    fn apply_width(&mut self, width: i32, cx: &mut Context<Self>) {
        self.adjustment = None;
        if width != self.width {
            self.previous_widths.push(self.width);
            self.width = width;
        }
        self.sync_field(cx);
    }

    fn width_at(&self, pointer: Pixels) -> Option<i32> {
        let start = self.adjustment.as_ref()?.start_x;
        let delta = (f32::from(pointer - start) / 2.).round() as i32;
        Some(self.width.saturating_add(delta).clamp(MIN, MAX))
    }

    fn cancel_adjustment(&mut self, cx: &mut Context<Self>) {
        if self.adjustment.take().is_some() {
            self.sync_field(cx);
        }
    }

    fn handle_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let key = &event.keystroke;
        if key.key == "tab" {
            if key.modifiers.shift {
                window.focus_prev(cx);
            } else {
                window.focus_next(cx);
            }
        } else {
            let field_focused = self.field.focus_handle(cx).is_focused(window);
            if !field_focused && !self.slider_focus.is_focused(window) {
                return;
            }
            match key.key.as_str() {
                "escape" => {
                    self.adjustment = None;
                    self.sync_field(cx);
                }
                "up" | "down" => {
                    let base = if field_focused {
                        parse_width(self.unit, self.field.read(cx).value()).unwrap_or(self.width)
                    } else {
                        self.preview_width()
                    };
                    let steps = if key.modifiers.shift { 10 } else { 1 };
                    let direction = if key.key == "up" { 1 } else { -1 };
                    self.apply_width((base + steps * direction).clamp(MIN, MAX), cx);
                }
                _ => return,
            }
        }
        cx.stop_propagation();
    }

    fn slider(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let unit = self.unit;
        let width = self.preview_width();
        let colors = cx.theme().colors;
        div()
            .id("precision-slider")
            .track_focus(&self.slider_focus)
            .role(Role::Slider)
            .aria_label("Adjust stroke width")
            .aria_description("Drag horizontally or press Up and Down to adjust.")
            .aria_numeric_value(displayed(unit, width))
            .aria_min_numeric_value(displayed(unit, MIN))
            .aria_max_numeric_value(displayed(unit, MAX))
            .aria_numeric_value_step(displayed(unit, 1))
            .aria_value(format!("{} {}", format_width(unit, width), UNITS[unit]))
            .h(px(34.))
            .rounded(radius::MENU)
            .border_1()
            .border_color(colors.surface.panel)
            .bg(colors.surface.panel)
            .focus_visible(move |style| style.border_color(colors.accent.base))
            .cursor(CursorStyle::ResizeLeftRight)
            .flex()
            .justify_center()
            .items_center()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|drawing, event: &MouseDownEvent, window, cx| {
                    window.focus(&drawing.slider_focus, cx);
                    drawing.adjustment = Some(Adjustment {
                        start_x: event.position.x,
                        width: drawing.width,
                    });
                    drawing.sync_field(cx);
                }),
            )
            .child("↔  Drag to adjust")
    }

    fn preview(&self, cx: &App) -> impl IntoElement + use<> {
        let width = self.preview_width();
        let colors = cx.theme().colors;
        div()
            .id("drawing")
            .role(Role::Image)
            .aria_label(format!(
                "Stroke preview at {} {}",
                format_width(self.unit, width),
                UNITS[self.unit]
            ))
            .flex_1()
            .min_h(px(100.))
            .bg(colors.surface.panel)
            .rounded(radius::MENU)
            .overflow_hidden()
            .child(
                canvas(
                    |_, _, _| (),
                    move |bounds, (), window, _| {
                        let thickness = px(width as f32 / 5.);
                        let span = (bounds.size.width - px(72.)).max(px(0.));
                        let left = bounds.left() + px(36.);
                        let top = bounds.center().y - thickness / 2.;
                        for y in [top, top + thickness] {
                            window.paint_quad(fill(
                                Bounds::new(point(left, y), size(span, px(1.))),
                                colors.text.muted.opacity(0.35),
                            ));
                        }
                        window.paint_quad(fill(
                            Bounds::new(point(left + span / 8., top), size(span * 0.75, thickness)),
                            colors.text.primary,
                        ));
                    },
                )
                .size_full(),
            )
    }
}

impl Render for Drawing {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = cx.theme().colors;
        let labels = LabelColors::active(cx);
        let invalid = parse_width(self.unit, self.field.read(cx).value()).is_none();
        let status = match (invalid, self.unit) {
            (true, _) => INVALID,
            (false, 0) => "↑ and ↓ step by 0.1 mm. Hold Shift for 1 mm. Escape cancels.",
            (false, _) => "↑ and ↓ step by 0.01 cm. Hold Shift for 0.10 cm. Escape cancels.",
        };
        div()
            .id("precision")
            .size_full()
            .bg(colors.surface.background)
            .text_color(colors.text.primary)
            .flex()
            .flex_col()
            .p(space::S24)
            .gap(space::S12)
            .on_key_down(cx.listener(Self::handle_key))
            .on_mouse_move(cx.listener(|drawing, event: &MouseMoveEvent, _, cx| {
                if event.dragging()
                    && let Some(width) = drawing.width_at(event.position.x)
                    && let Some(adjustment) = &mut drawing.adjustment
                {
                    adjustment.width = width;
                    drawing.sync_field(cx);
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|drawing, event: &MouseUpEvent, _, cx| {
                    if let Some(width) = drawing.width_at(event.position.x) {
                        drawing.apply_width(width, cx);
                    }
                }),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|drawing, _, _, cx| drawing.cancel_adjustment(cx)),
            )
            .child(PAGE_TITLE.apply(div(), cx).child(TITLE))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(UI_LABEL.apply(div(), cx).child(LABEL))
                    .child(
                        SegmentedControl::new("unit", "Display unit")
                            .segments(UNITS)
                            .selected(self.unit)
                            .on_change(cx.listener(|drawing, unit: &usize, _, cx| {
                                if drawing.unit != *unit {
                                    drawing.adjustment = None;
                                    drawing.unit = *unit;
                                    drawing.sync_field(cx);
                                }
                            })),
                    ),
            )
            .child(self.field.clone())
            .child(self.slider(cx))
            .child(
                UI_LABEL
                    .apply(div(), cx)
                    .id("precision-help")
                    .role(Role::Status)
                    .text_color(if invalid {
                        labels.error
                    } else {
                        labels.secondary
                    })
                    .child(status),
            )
            .child(self.preview(cx))
            .child(
                div()
                    .flex()
                    .gap(space::S8)
                    .child(Button::new("reset", Text::verbatim("Reset")).on_click(
                        cx.listener(|drawing, _, _, cx| drawing.apply_width(DEFAULT, cx)),
                    ))
                    .child(
                        Button::new("undo", Text::verbatim("Undo"))
                            .disabled(self.previous_widths.is_empty())
                            .on_click(cx.listener(|drawing, _, _, cx| {
                                drawing.adjustment = None;
                                if let Some(width) = drawing.previous_widths.pop() {
                                    drawing.width = width;
                                }
                                drawing.sync_field(cx);
                            })),
                    ),
            )
    }
}

fn main() {
    kiln::app("dev.kiln.PrecisionManual", "Precision Entry")
        .window(|mut spec| {
            spec.size = size(px(520.), px(410.));
            spec
        })
        .root(|window, cx| cx.new(|cx| Drawing::new(window, cx)).into())
        .run();
}

#[cfg(test)]
mod tests {
    use super::{MAX, MIN, format_width, parse_width};

    #[test]
    fn displayed_widths_round_trip_in_both_units() {
        for unit in 0..=1 {
            for width in MIN..=MAX {
                assert_eq!(parse_width(unit, &format_width(unit, width)), Some(width));
            }
        }
    }

    #[test]
    fn checks_exact_bounds_and_decimal_midpoints_in_both_units() {
        for (mm, cm, expected) in [
            ("1.449999999999999999", "0.1449999999999999999", Some(14)),
            (" +1.450 ", ".14500", Some(15)),
            ("0.499999999999999999", ".0499999999999999999", None),
            ("30.000000000000000001", "3.0000000000000000001", None),
            ("++1", "++1", None),
            ("NaN", "1e-2", None),
            ("", ".", None),
        ] {
            assert_eq!(parse_width(0, mm), expected, "{mm} mm");
            assert_eq!(parse_width(1, cm), expected, "{cm} cm");
        }
    }
}
