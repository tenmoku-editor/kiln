// SPDX-License-Identifier: Apache-2.0
//! A drawing tool composed from Kiln controls and a GPUI canvas.
#[path = "support/precision_entry.rs"]
mod precision_entry;

use kiln::{
    gpui::{prelude::*, *},
    ui::{ActiveTheme as _, radius},
};
use precision_entry::{Precision, PrecisionModel};

// The drawing owns its physical quantity in tenths of a millimetre.
const MIN: i32 = 5;
const MAX: i32 = 300;
const DEFAULT: i32 = 45;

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
}

impl Unit {
    fn at(index: usize) -> Self {
        if index == 0 {
            Self::Millimetres
        } else {
            Self::Centimetres
        }
    }
}

struct Drawing {
    width: i32,
    undo: Vec<i32>,
}

impl PrecisionModel for Drawing {
    const MIN: i32 = MIN;
    const MAX: i32 = MAX;
    const DEFAULT: i32 = DEFAULT;
    const TITLE: &'static str = "Drawing scale";
    const LABEL: &'static str = "Stroke width";
    const UNITS: &'static [&'static str] = &["mm", "cm"];
    const INVALID: &'static str = "Enter a width from 0.5 to 30 mm (0.05 to 3 cm).";

    fn format(unit: usize, ticks: i32) -> String {
        Unit::at(unit).format(ticks)
    }
    fn display_number(unit: usize, ticks: i32) -> f64 {
        f64::from(ticks) / Unit::at(unit).scale()
    }
    fn parse(unit: usize, text: &str) -> Option<i32> {
        Unit::at(unit).parse(text)
    }
    fn help(unit: usize) -> &'static str {
        if unit == 0 {
            "↑ and ↓ step by 0.1 mm. Hold Shift for 1 mm. Escape cancels."
        } else {
            "↑ and ↓ step by 0.01 cm. Hold Shift for 0.10 cm. Escape cancels."
        }
    }
    fn value(&self) -> i32 {
        self.width
    }
    fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }
    fn undo(&mut self) {
        if let Some(width) = self.undo.pop() {
            self.width = width;
        }
    }

    fn commit(&mut self, width: i32) {
        if self.width != width {
            self.undo.push(self.width);
            self.width = width;
        }
    }

    fn preview(width: i32, unit: usize, cx: &App) -> AnyElement {
        let colors = cx.theme().colors;
        div()
            .id("drawing")
            .role(Role::Image)
            .aria_label(format!(
                "Stroke preview at {} {}",
                Self::format(unit, width),
                Self::UNITS[unit]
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
            ))
            .into_any_element()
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
                Precision::new(
                    Drawing {
                        width: DEFAULT,
                        undo: Vec::new(),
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
    use super::{DEFAULT, Drawing, MAX, MIN, PrecisionModel, Unit};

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
    fn drawing_owns_width_history() {
        let mut drawing = Drawing {
            width: DEFAULT,
            undo: Vec::new(),
        };
        drawing.commit(DEFAULT);
        assert!(!drawing.can_undo());
        drawing.commit(DEFAULT + 10);
        assert_eq!(drawing.value(), DEFAULT + 10);
        drawing.undo();
        assert_eq!(drawing.value(), DEFAULT);
        assert!(!drawing.can_undo());
    }
}
