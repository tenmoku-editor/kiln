// SPDX-License-Identifier: Apache-2.0
//! A single-window utility using a custom root, with no workspace or app settings.
use kiln::{
    gpui::{prelude::*, *},
    l10n::Text,
    ui::{
        ActiveTheme as _, LabelColors, PAGE_TITLE, SECTION_HEADING, SegmentedControl, TextField,
        TextFieldEvent, UI_LABEL, radius, space,
    },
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

const INVALID: &str = "Enter a finite number";

impl Converter {
    fn validate(&self, cx: &mut Context<Self>) {
        self.field.update(cx, |field, cx| {
            let input = field.value().trim();
            let invalid = !input.is_empty() && convert(input, self.reverse).is_none();
            field.set_error(invalid.then(|| Text::verbatim(INVALID)), cx);
        });
        cx.notify();
    }
}

impl Render for Converter {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = cx.theme().colors;
        let labels = LabelColors::active(cx);
        let input = self.field.read(cx).value().trim();
        let result = convert(input, self.reverse);
        let surface = if result.is_some() {
            colors.surface.panel
        } else {
            colors.surface.background
        };
        let (output, ink, role) = match result {
            Some(result) => (result, colors.text.primary, PAGE_TITLE),
            None if input.is_empty() => (
                "Enter a temperature".into(),
                labels.secondary,
                SECTION_HEADING,
            ),
            None => (INVALID.into(), labels.error, SECTION_HEADING),
        };
        let unit = if self.reverse {
            "Fahrenheit (°F)"
        } else {
            "Celsius (°C)"
        };
        div()
            .size_full()
            .bg(colors.surface.background)
            .text_color(colors.text.primary)
            .flex()
            .flex_col()
            .justify_center()
            .p(space::S24)
            .gap(space::S12)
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
            .child(SECTION_HEADING.apply(div(), cx).child("Temperature"))
            .child(
                SegmentedControl::new("direction", "Conversion direction")
                    .segments(["Celsius to Fahrenheit", "Fahrenheit to Celsius"])
                    .fill()
                    .selected(usize::from(self.reverse))
                    .on_change(cx.listener(|this, ix: &usize, _, cx| {
                        this.reverse = *ix == 1;
                        this.validate(cx);
                    })),
            )
            .child(
                UI_LABEL
                    .apply(div(), cx)
                    .text_color(labels.secondary)
                    .child(unit),
            )
            .child(self.field.clone())
            .child(
                role.apply(div(), cx)
                    .id("result")
                    .role(Role::Status)
                    .aria_label(output.clone())
                    .text_color(ink)
                    .bg(surface)
                    .rounded(radius::MENU)
                    .h(px(56.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(output),
            )
    }
}

fn main() {
    run(|_, _| {});
}

// The contention example adds a workload to this same window.
pub(crate) fn run(setup: impl FnOnce(&mut Window, &mut App) + 'static) {
    kiln::app("dev.kiln.Converter", "Converter")
        .window(|mut spec| {
            spec.size = size(px(420.), px(290.));
            spec
        })
        .root(move |window, cx| {
            setup(window, cx);
            cx.new(|cx| {
                let field = cx.new(|cx| {
                    TextField::new(window, cx)
                        .name("Temperature")
                        .tab_stop(true)
                        .text("20")
                });
                cx.subscribe(&field, |this: &mut Converter, _, event, cx| {
                    if *event == TextFieldEvent::Changed {
                        this.validate(cx);
                    }
                })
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
