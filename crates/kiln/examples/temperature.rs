// SPDX-License-Identifier: Apache-2.0
//! A simulated room controller that edits a signed setpoint.
#[path = "support/precision_entry.rs"]
mod precision_entry;

use kiln::{
    gpui::{prelude::*, *},
    ui::{ActiveTheme as _, UI_LABEL, radius, space},
};
use precision_entry::{Precision, PrecisionModel};

/// The controller stores tenths of a degree Celsius and one previous command.
struct Controller {
    setpoint: i32,
    previous: Option<i32>,
}

impl PrecisionModel for Controller {
    const MIN: i32 = -250;
    const MAX: i32 = 400;
    const DEFAULT: i32 = 200;
    const TITLE: &'static str = "Room setpoint";
    const LABEL: &'static str = "Setpoint";
    const UNITS: &'static [&'static str] = &["°C", "°F"];
    const INVALID: &'static str = "Enter −25 to 40 °C or −13 to 104 °F, with up to three decimals.";

    fn format(unit: usize, ticks: i32) -> String {
        let value = Self::display_number(unit, ticks);
        if unit == 0 {
            format!("{value:.1}")
        } else {
            format!("{value:.2}")
        }
    }

    fn display_number(unit: usize, ticks: i32) -> f64 {
        if unit == 0 {
            f64::from(ticks) / 10.
        } else {
            32. + f64::from(ticks) * 0.18
        }
    }

    fn parse(unit: usize, text: &str) -> Option<i32> {
        let (milli, denominator) = if unit == 0 {
            (parse_milli(text)?, 100_i64)
        } else {
            // Convert from thousandths of a degree Fahrenheit to exact tenths
            // of a degree Celsius, retaining the denominator until validation.
            ((parse_milli(text)? - 32_000) * 5, 900)
        };
        if !(i64::from(Self::MIN) * denominator..=i64::from(Self::MAX) * denominator)
            .contains(&milli)
        {
            return None;
        }
        let magnitude = (milli.abs() + denominator / 2) / denominator;
        Some((milli.signum() * magnitude) as i32)
    }

    fn help(unit: usize) -> &'static str {
        if unit == 0 {
            "↑ and ↓ step by 0.1 °C. Hold Shift for 1 °C. Escape cancels."
        } else {
            "↑ and ↓ step by 0.18 °F. Hold Shift for 1.8 °F. Escape cancels."
        }
    }

    fn value(&self) -> i32 {
        self.setpoint
    }

    fn commit(&mut self, ticks: i32) {
        if ticks != self.setpoint {
            self.previous = Some(self.setpoint);
            self.setpoint = ticks;
        }
    }

    fn can_undo(&self) -> bool {
        self.previous.is_some()
    }

    fn undo(&mut self) {
        if let Some(ticks) = self.previous.take() {
            self.setpoint = ticks;
        }
    }

    fn preview(ticks: i32, unit: usize, cx: &App) -> AnyElement {
        let colors = cx.theme().colors;
        let position = (ticks - Self::MIN) as f32 / (Self::MAX - Self::MIN) as f32;
        let label = |value| format!("{} {}", Self::format(unit, value), Self::UNITS[unit]);
        div()
            .id("setpoint-gauge")
            .role(Role::Image)
            .aria_label(format!("Requested temperature {}", label(ticks)))
            .flex_1()
            .min_h(px(100.))
            .bg(colors.surface.panel)
            .rounded(radius::MENU)
            .flex()
            .flex_col()
            .justify_center()
            .p(space::S16)
            .gap(space::S8)
            .child(
                UI_LABEL
                    .apply(div(), cx)
                    .child(format!("Requested temperature  {}", label(ticks))),
            )
            .child(
                canvas(
                    |_, _, _| (),
                    move |bounds, (), window, _| {
                        window.paint_quad(fill(bounds, colors.surface.background));
                        window.paint_quad(fill(
                            Bounds::new(
                                bounds.origin,
                                size(bounds.size.width * position, bounds.size.height),
                            ),
                            colors.accent.base,
                        ));
                    },
                )
                .w_full()
                .h(px(12.)),
            )
            .child(
                UI_LABEL
                    .apply(div(), cx)
                    .flex()
                    .justify_between()
                    .text_color(colors.text.muted)
                    .child(label(Self::MIN))
                    .child(label(Self::MAX)),
            )
            .into_any_element()
    }
}

fn parse_milli(text: &str) -> Option<i64> {
    let text = text.trim();
    let (sign, unsigned) = if let Some(rest) = text.strip_prefix(['-', '−']) {
        (-1, rest)
    } else {
        (1, text.strip_prefix('+').unwrap_or(text))
    };
    let (whole, fraction) = unsigned.split_once('.').unwrap_or((unsigned, ""));
    if (whole.is_empty() && fraction.is_empty())
        || fraction.len() > 3
        || !whole
            .bytes()
            .chain(fraction.bytes())
            .all(|byte| byte.is_ascii_digit())
    {
        return None;
    }
    let whole = if whole.is_empty() {
        0
    } else {
        i64::from(whole.parse::<i32>().ok()?)
    };
    let mut fractional = 0;
    for digit in fraction.bytes().chain(std::iter::repeat(b'0')).take(3) {
        fractional = fractional * 10 + i64::from(digit - b'0');
    }
    Some(sign * (whole * 1000 + fractional))
}

fn main() {
    kiln::app("dev.kiln.Temperature", "Temperature Setpoint")
        .window(|mut spec| {
            spec.size = size(px(520.), px(410.));
            spec
        })
        .root(|window, cx| {
            cx.new(|cx| {
                Precision::new(
                    Controller {
                        setpoint: Controller::DEFAULT,
                        previous: None,
                    },
                    window,
                    cx,
                )
            })
            .into()
        })
        .run();
}

#[cfg(test)]
mod tests {
    use super::{Controller, PrecisionModel};

    #[test]
    fn signed_affine_units_round_trip_every_setpoint() {
        for value in Controller::MIN..=Controller::MAX {
            for unit in 0..2 {
                assert_eq!(
                    Controller::parse(unit, &Controller::format(unit, value)),
                    Some(value)
                );
            }
        }
    }

    #[test]
    fn rounds_equivalent_half_steps_after_checking_the_exact_bounds() {
        for (celsius, fahrenheit, expected) in [
            ("−0.05", "31.91", Some(-1)),
            ("0.050", "32.090", Some(1)),
            ("−0.049", "31.912", Some(0)),
            ("−25.001", "−13.001", None),
            ("40.001", "104.001", None),
            ("NaN", "1e99", None),
        ] {
            assert_eq!(Controller::parse(0, celsius), expected, "{celsius} °C");
            assert_eq!(
                Controller::parse(1, fahrenheit),
                expected,
                "{fahrenheit} °F"
            );
        }
    }

    #[test]
    fn controller_can_undo_only_the_previous_command() {
        let mut controller = Controller {
            setpoint: 200,
            previous: None,
        };
        controller.commit(-100);
        controller.commit(-90);
        controller.commit(-90);
        controller.undo();
        assert_eq!(controller.value(), -100);
        assert!(!controller.can_undo());
    }
}
