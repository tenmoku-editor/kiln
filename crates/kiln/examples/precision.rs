// SPDX-License-Identifier: Apache-2.0
//! A drawing tool composed from Kiln controls and a GPUI canvas.
use kiln::{
    gpui::{prelude::*, *},
    l10n::Text,
    ui::{
        ActiveTheme as _, Button, LabelColors, PAGE_TITLE, SegmentedControl, TextField,
        TextFieldEvent, UI_LABEL, radius, space,
    },
};

// The drawing owns its physical quantity in tenths of a millimetre.
const MIN: i32 = 5;
const MAX: i32 = 300;
const DEFAULT: i32 = 45;
const INVALID: &str = "Enter a width from 0.5 to 30 mm (0.05 to 3 cm).";

#[derive(Clone, Copy, PartialEq, Eq)]
enum Unit {
    Millimetres,
    Centimetres,
}

impl Unit {
    fn decimal_places(self) -> u32 {
        match self {
            Self::Millimetres => 1,
            Self::Centimetres => 2,
        }
    }

    fn scale(self) -> f64 {
        f64::from(10_i32.pow(self.decimal_places()))
    }

    fn format(self, ticks: i32) -> String {
        let value = f64::from(ticks) / self.scale();
        match self {
            Self::Millimetres => format!("{value:.1}"),
            Self::Centimetres => format!("{value:.2}"),
        }
    }

    fn parse(self, text: &str) -> Option<i32> {
        let text = text.trim();
        let unsigned = text.strip_prefix('+').unwrap_or(text);
        let (whole, fraction) = unsigned.split_once('.').unwrap_or((unsigned, ""));
        if (whole.is_empty() && fraction.is_empty())
            || !whole
                .bytes()
                .chain(fraction.bytes())
                .all(|digit| digit.is_ascii_digit())
        {
            return None;
        }

        let places = self.decimal_places();
        let whole = if whole.is_empty() {
            0
        } else {
            whole.parse::<i32>().ok()?
        };
        let mut ticks = whole.checked_mul(10_i32.pow(places))?;
        let mut digits = fraction.bytes();
        let mut fractional_ticks = 0;
        for _ in 0..places {
            fractional_ticks =
                fractional_ticks * 10 + i32::from(digits.next().unwrap_or(b'0') - b'0');
        }
        ticks = ticks.checked_add(fractional_ticks)?;
        // Validate the exact input first, then round using its next digit.
        // The same midpoint must round identically in either display unit.
        let next = digits.next().unwrap_or(b'0');
        if !(MIN..=MAX).contains(&ticks)
            || (ticks == MAX && (next != b'0' || digits.any(|digit| digit != b'0')))
        {
            return None;
        }
        Some(ticks + i32::from(next >= b'5'))
    }

    fn suffix(self) -> &'static str {
        match self {
            Self::Millimetres => "mm",
            Self::Centimetres => "cm",
        }
    }
}

struct Drag {
    start: Pixels,
    original: i32,
    preview: i32,
}

impl Drag {
    fn update(&mut self, pointer: Pixels) {
        // Two logical pixels per tenth of a millimetre.
        let delta = (f32::from(pointer - self.start) / 2.).round() as i32;
        self.preview = self.original.saturating_add(delta).clamp(MIN, MAX);
    }
}

struct Drawing {
    width: i32,
    undo: Vec<i32>,
    drag: Option<Drag>,
}

impl Drawing {
    fn commit(&mut self, width: i32) {
        if self.width != width {
            self.undo.push(self.width);
            self.width = width;
        }
    }

    fn preview(&self) -> i32 {
        self.drag.as_ref().map_or(self.width, |drag| drag.preview)
    }

    fn finish_drag(&mut self, drop_at: Option<Pixels>) {
        if let Some(mut drag) = self.drag.take()
            && let Some(pointer) = drop_at
        {
            drag.update(pointer);
            self.commit(drag.preview);
        }
    }
}

struct Precision {
    drawing: Drawing,
    unit: Unit,
    field: Entity<TextField>,
    drag_focus: FocusHandle,
}

impl Precision {
    fn sync_field(&self, cx: &mut Context<Self>) {
        let value = self.unit.format(self.drawing.preview());
        self.field.update(cx, |field, cx| {
            field.set_value(&value, cx);
            field.set_error(None, cx);
        });
        cx.notify();
    }

    fn commit(&mut self, width: i32, cx: &mut Context<Self>) {
        self.drawing.finish_drag(None);
        self.drawing.commit(width);
        self.sync_field(cx);
    }

    fn change_unit(&mut self, index: usize, cx: &mut Context<Self>) {
        let unit = if index == 0 {
            Unit::Millimetres
        } else {
            Unit::Centimetres
        };
        if unit != self.unit {
            self.drawing.finish_drag(None);
            self.unit = unit;
            self.sync_field(cx);
        }
    }

    fn cancel(&mut self, cx: &mut Context<Self>) {
        self.drawing.finish_drag(None);
        self.sync_field(cx);
    }

    fn key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if !self.field.focus_handle(cx).is_focused(window) && !self.drag_focus.is_focused(window) {
            return;
        }
        match event.keystroke.key.as_str() {
            "escape" => self.cancel(cx),
            "up" | "down" => {
                let amount = if event.keystroke.modifiers.shift {
                    10
                } else {
                    1
                };
                let base = self
                    .unit
                    .parse(self.field.read(cx).value())
                    .unwrap_or(self.drawing.width);
                let delta = if event.keystroke.key == "up" {
                    amount
                } else {
                    -amount
                };
                self.commit((base + delta).clamp(MIN, MAX), cx);
            }
            _ => return,
        }
        cx.stop_propagation();
    }
}

impl Render for Precision {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = cx.theme().colors;
        let labels = LabelColors::active(cx);
        let width = self.drawing.preview();
        let unit = self.unit;
        let invalid = unit.parse(self.field.read(cx).value()).is_none();
        let help = if invalid {
            INVALID
        } else {
            "↑ and ↓ step by 0.1 mm. Hold Shift for 1 mm. Escape cancels."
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
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                if event.keystroke.key == "tab" {
                    if event.keystroke.modifiers.shift {
                        window.focus_prev(cx);
                    } else {
                        window.focus_next(cx);
                    }
                    cx.stop_propagation();
                } else {
                    this.key(event, window, cx);
                }
            }))
            .on_mouse_move(cx.listener(|this, event: &MouseMoveEvent, _, cx| {
                if let Some(drag) = &mut this.drawing.drag
                    && event.dragging()
                {
                    drag.update(event.position.x);
                    this.sync_field(cx);
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, event: &MouseUpEvent, _, cx| {
                    if this.drawing.drag.is_some() {
                        this.drawing.finish_drag(Some(event.position.x));
                        this.sync_field(cx);
                    }
                }),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    if this.drawing.drag.is_some() {
                        this.cancel(cx);
                    }
                }),
            )
            .child(PAGE_TITLE.apply(div(), cx).child("Drawing scale"))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(UI_LABEL.apply(div(), cx).child("Stroke width"))
                    .child(
                        SegmentedControl::new("unit", "Width unit")
                            .segments(["mm", "cm"])
                            .selected(usize::from(unit == Unit::Centimetres))
                            .on_change(cx.listener(|this, index: &usize, _, cx| {
                                this.change_unit(*index, cx);
                            })),
                    ),
            )
            .child(self.field.clone())
            .child(
                div()
                    .id("scrub-width")
                    .track_focus(&self.drag_focus)
                    .role(Role::Slider)
                    .aria_numeric_value(f64::from(width) / unit.scale())
                    .aria_numeric_value_step(1. / unit.scale())
                    .aria_value(format!("{} {}", unit.format(width), unit.suffix()))
                    .aria_label("Adjust width")
                    .aria_description("Drag horizontally or press Up and Down to change the width.")
                    .flex()
                    .justify_center()
                    .items_center()
                    .h(px(34.))
                    .rounded(radius::MENU)
                    .border_1()
                    .border_color(colors.surface.panel)
                    .bg(colors.surface.panel)
                    .focus_visible(move |style| style.border_color(colors.accent.base))
                    .cursor(CursorStyle::ResizeLeftRight)
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, event: &MouseDownEvent, window, cx| {
                            window.focus(&this.drag_focus, cx);
                            this.drawing.drag = Some(Drag {
                                start: event.position.x,
                                original: this.drawing.width,
                                preview: this.drawing.width,
                            });
                            this.sync_field(cx);
                        }),
                    )
                    .child("↔  Drag to adjust"),
            )
            .child(
                UI_LABEL
                    .apply(div(), cx)
                    .id("width-help")
                    .role(Role::Status)
                    .text_color(if invalid {
                        labels.error
                    } else {
                        labels.secondary
                    })
                    .child(help),
            )
            .child(
                div()
                    .id("drawing")
                    .role(Role::Image)
                    .aria_label(format!(
                        "Stroke preview at {} {}",
                        unit.format(width),
                        unit.suffix()
                    ))
                    .flex_1()
                    .min_h(px(100.))
                    .bg(colors.surface.panel)
                    .rounded(radius::MENU)
                    .overflow_hidden()
                    .child(stroke_preview(
                        width,
                        colors.text.primary,
                        colors.text.muted,
                    )),
            )
            .child(
                div()
                    .flex()
                    .gap(space::S8)
                    .child(
                        Button::new("reset", Text::verbatim("Reset"))
                            .on_click(cx.listener(|this, _, _, cx| this.commit(DEFAULT, cx))),
                    )
                    .child(
                        Button::new("undo", Text::verbatim("Undo"))
                            .disabled(self.drawing.undo.is_empty())
                            .on_click(cx.listener(|this, _, _, cx| {
                                if let Some(width) = this.drawing.undo.pop() {
                                    this.drawing.finish_drag(None);
                                    this.drawing.width = width;
                                    this.sync_field(cx);
                                }
                            })),
                    ),
            )
    }
}

fn stroke_preview(width: i32, ink: Hsla, guide: Hsla) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds, (), window, _| {
            // Preview width uses a fixed scale in logical pixels.
            let thickness = px(width as f32 / 5.);
            let inset = px(36.);
            let span = (bounds.size.width - inset * 2.).max(px(0.));
            let center = bounds.center();
            let start = point(bounds.left() + inset, center.y);
            for y in [start.y - thickness / 2., start.y + thickness / 2.] {
                window.paint_quad(fill(
                    Bounds::new(point(start.x, y), size(span, px(1.))),
                    guide.opacity(0.35),
                ));
            }
            let padding = span / 8.;
            window.paint_quad(fill(
                Bounds::new(
                    point(start.x + padding, center.y - thickness / 2.),
                    size(span - padding * 2., thickness),
                ),
                ink,
            ));
        },
    )
    .size_full()
}

fn main() {
    kiln::app("dev.kiln.Precision", "Precision Entry")
        .window(|mut spec| {
            spec.size = size(px(520.), px(410.));
            spec
        })
        .root(|window, cx| {
            cx.new(|cx| {
                let unit = Unit::Millimetres;
                let field = cx.new(|cx| {
                    TextField::new(window, cx)
                        .name("Stroke width")
                        .tab_stop(true)
                        .text(&unit.format(DEFAULT))
                });
                cx.subscribe(
                    &field,
                    |this: &mut Precision, field, event, cx| match event {
                        TextFieldEvent::Changed | TextFieldEvent::Submitted => {
                            let width = this.unit.parse(field.read(cx).value());
                            if *event == TextFieldEvent::Submitted
                                && let Some(width) = width
                            {
                                this.commit(width, cx);
                            } else {
                                field.update(cx, |field, cx| {
                                    field.set_error(
                                        width.is_none().then(|| Text::verbatim(INVALID)),
                                        cx,
                                    );
                                });
                                cx.notify();
                            }
                        }
                        _ => {}
                    },
                )
                .detach();
                let drag_focus = cx.focus_handle().tab_stop(true);
                cx.on_blur(&drag_focus, window, |this, _, cx| {
                    if this.drawing.drag.is_some() {
                        this.cancel(cx);
                    }
                })
                .detach();
                cx.observe_window_activation(window, |this, window, cx| {
                    if !window.is_window_active() && this.drawing.drag.is_some() {
                        this.cancel(cx);
                    }
                })
                .detach();
                window.focus(&field.focus_handle(cx), cx);
                Precision {
                    drawing: Drawing {
                        width: DEFAULT,
                        undo: Vec::new(),
                        drag: None,
                    },
                    unit,
                    field,
                    drag_focus,
                }
            })
            .into()
        })
        .run();
}

#[cfg(test)]
mod tests {
    use super::{DEFAULT, Drag, Drawing, MAX, MIN, Unit, px};

    #[test]
    fn both_units_round_trip_every_allowed_width() {
        for width in MIN..=MAX {
            for unit in [Unit::Millimetres, Unit::Centimetres] {
                assert_eq!(unit.parse(&unit.format(width)), Some(width));
            }
        }
    }

    #[test]
    fn rejects_invalid_numbers_and_rounds_to_a_tenth_of_a_millimetre() {
        for input in ["", "three", "NaN", "-inf", "1e308", "0.49", "30.1"] {
            assert_eq!(Unit::Millimetres.parse(input), None);
        }
        assert_eq!(Unit::Centimetres.parse(" 0.4551 "), Some(46));
    }

    #[test]
    fn equivalent_decimals_round_identically_in_each_unit() {
        for (mm, cm, expected) in [
            ("1.449999999999999999", "0.1449999999999999999", Some(14)),
            ("1.45", "0.145", Some(15)),
            ("+1.4500", ".14500", Some(15)),
            ("0.499999999999999999", ".0499999999999999999", None),
            ("30.000000000000000001", "3.0000000000000000001", None),
        ] {
            assert_eq!(Unit::Millimetres.parse(mm), expected, "{mm} mm");
            assert_eq!(Unit::Centimetres.parse(cm), expected, "{cm} cm");
        }
    }

    #[test]
    fn release_commits_once_and_cancel_leaves_no_history() {
        let mut drawing = Drawing {
            width: DEFAULT,
            undo: Vec::new(),
            drag: None,
        };
        for release in [None, Some(px(100.))] {
            drawing.drag = Some(Drag {
                start: px(80.),
                original: DEFAULT,
                preview: DEFAULT,
            });
            drawing.drag.as_mut().unwrap().update(px(96.));
            assert_eq!(drawing.preview(), DEFAULT + 8);
            assert_eq!(drawing.width, DEFAULT);
            assert!(drawing.undo.is_empty());
            drawing.finish_drag(release);
        }
        drawing.finish_drag(Some(px(600.)));
        assert_eq!(drawing.width, DEFAULT + 10);
        assert_eq!(drawing.undo, [DEFAULT]);
    }
}
