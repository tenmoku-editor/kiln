// SPDX-License-Identifier: Apache-2.0
//! A single-window utility using a custom root, with no workspace or app settings.
use kiln::{
    gpui::{prelude::*, *},
    ui::{SegmentedControl, TextField, TextFieldEvent, ui_theme},
};

fn convert(input: &str, reverse: bool) -> Option<String> {
    let value = input.trim().parse::<f64>().ok()?;
    let (out, unit) = if reverse {
        ((value - 32.) / 1.8, "°C")
    } else {
        (value * 1.8 + 32., "°F")
    };
    out.is_finite().then(|| {
        if out.abs() >= 1e9 {
            format!("{out:.2e} {unit}")
        } else {
            format!("{out:.2} {unit}")
        }
    })
}

struct Converter {
    field: Entity<TextField>,
    reverse: bool,
}

impl Render for Converter {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = ui_theme(cx);
        let value = self.field.read(cx).value();
        let result = convert(value, self.reverse);
        let color = if value.trim().is_empty() {
            theme.muted_text
        } else if result.is_none() {
            theme.error_text
        } else {
            theme.text
        };
        let output = result.unwrap_or_else(|| {
            if value.trim().is_empty() {
                "Enter a temperature"
            } else {
                "Check the number"
            }
            .to_owned()
        });
        div()
            .size_full()
            .bg(theme.background)
            .text_color(theme.text)
            .flex()
            .flex_col()
            .justify_center()
            .p_6()
            .gap_3()
            .on_key_down(|event, window, cx| {
                if event.keystroke.key == "tab" {
                    if event.keystroke.modifiers.shift {
                        window.focus_prev(cx);
                    } else {
                        window.focus_next(cx);
                    }
                    cx.stop_propagation();
                }
            })
            .child(div().text_lg().child("Temperature"))
            .child(
                SegmentedControl::new("direction", "Conversion direction")
                    .segments(["°C to °F", "°F to °C"])
                    .selected(usize::from(self.reverse))
                    .on_change(cx.listener(|this, ix: &usize, _, cx| {
                        this.reverse = *ix == 1;
                        cx.notify();
                    })),
            )
            .child(self.field.clone())
            .child(div().text_color(color).text_2xl().child(output))
    }
}

fn main() {
    kiln::app("dev.kiln.Converter", "Converter")
        .window(|mut spec| {
            spec.size = size(px(420.), px(290.));
            spec
        })
        .root(|window, cx| {
            cx.new(|cx| {
                let field = cx.new(|cx| {
                    TextField::new(window, cx)
                        .name("Temperature")
                        .tab_stop(true)
                        .text("20")
                });
                cx.subscribe(&field, |_, _, _: &TextFieldEvent, cx| cx.notify())
                    .detach();
                window.focus(&field.focus_handle(cx), cx);
                Converter {
                    field,
                    reverse: false,
                }
            })
            .into()
        })
        .run();
}

#[cfg(test)]
mod tests {
    use super::convert;

    #[test]
    fn converts_both_directions() {
        assert_eq!(convert(" 20 ", false).as_deref(), Some("68.00 °F"));
        assert_eq!(convert("32", true).as_deref(), Some("0.00 °C"));
        assert_eq!(convert("-40", true).as_deref(), Some("-40.00 °C"));
    }

    #[test]
    fn large_results_fit_the_window() {
        assert_eq!(convert("1e100", false).as_deref(), Some("1.80e100 °F"));
        assert_eq!(convert("-1e100", false).as_deref(), Some("-1.80e100 °F"));
    }

    #[test]
    fn rejects_invalid_input_and_overflow() {
        for bad in ["", "water", "NaN", "inf", "1.7e308"] {
            assert_eq!(convert(bad, false), None);
        }
    }
}
