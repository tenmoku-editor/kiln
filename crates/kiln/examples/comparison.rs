// SPDX-License-Identifier: Apache-2.0
//! Compare document sections or survey maps using two views and a SplitPane.
use kiln::{
    gpui::{prelude::*, *},
    ui::{ActiveTheme as _, PAGE_TITLE, SplitPane, UI_LABEL, space},
};

// Linking copies a logical location once per gesture. Neither pane listens
// for scroll events from its peer, so relinking cannot start a feedback loop.
struct Pair<P> {
    positions: [P; 2],
    linked: bool,
}

impl<P: Copy> Pair<P> {
    fn navigate(&mut self, side: usize, position: P) {
        self.positions[side] = position;
        if self.linked {
            self.positions[1 - side] = position;
        }
    }

    fn toggle(&mut self, side: usize) {
        self.linked = !self.linked;
        self.navigate(side, self.positions[side]);
    }
}

trait Location: Copy + Default + std::fmt::Debug + 'static {
    const TITLES: [&'static str; 2];
    fn step(self, dx: i32, dy: i32) -> Self;
    fn content(self, side: usize, cx: &App) -> AnyElement;
}

// Each section has its own anchor even when the revisions wrap differently.
#[derive(Clone, Copy, Default, Debug, PartialEq)]
struct Section(usize);
const SECTIONS: [[&str; 3]; 6] = [
    [
        "Approach",
        "Enter from the west gate.",
        "Use the new entrance by the mill.",
    ],
    [
        "Crossing",
        "Follow the footbridge.",
        "The bridge is closed. Follow the east bank to the ferry.",
    ],
    ["Shelter", "Stop at the clearing.", "Stop at the clearing."],
    [
        "Survey",
        "Record the water level.",
        "Record the water level and temperature.",
    ],
    [
        "Return",
        "Take the forest path.",
        "Take the marked ridge path.",
    ],
    [
        "Report",
        "File the field notes.",
        "Attach the site photographs to the field notes.",
    ],
];

impl Location for Section {
    const TITLES: [&'static str; 2] = ["Field guide · Original", "Field guide · Revised"];
    fn step(self, _: i32, dy: i32) -> Self {
        Self(
            self.0
                .saturating_add_signed(dy as isize)
                .min(SECTIONS.len() - 1),
        )
    }
    fn content(self, side: usize, cx: &App) -> AnyElement {
        let colors = cx.theme().colors;
        div()
            .flex()
            .flex_col()
            .gap(space::S24)
            .children(
                SECTIONS
                    .iter()
                    .enumerate()
                    .skip(self.0)
                    .map(|(i, section)| {
                        div()
                            .flex_none()
                            .child(
                                div()
                                    .text_color(if i == self.0 {
                                        colors.accent.base
                                    } else {
                                        colors.text.muted
                                    })
                                    .child(format!("{:02}   {}", i + 1, section[0])),
                            )
                            .child(section[side + 1])
                    }),
            )
            .into_any_element()
    }
}

// Both survey layers use the same integer grid, independent of pane width.
#[derive(Clone, Copy, Default, Debug, PartialEq)]
struct Cell(i32, i32);
impl Location for Cell {
    const TITLES: [&'static str; 2] = ["Terrain · Elevation", "Terrain · Moisture"];
    fn step(self, dx: i32, dy: i32) -> Self {
        Self(
            (self.0 + dx).clamp(-100, 100),
            (self.1 + dy).clamp(-100, 100),
        )
    }
    fn content(self, side: usize, cx: &App) -> AnyElement {
        let colors = cx.theme().colors;
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .gap(space::S12)
            .child(format!("Grid  {:+}  /  {:+}", self.0, self.1))
            .child(
                canvas(
                    |_, _, _| (),
                    move |bounds, _, window, _| {
                        window.with_content_mask(Some(ContentMask { bounds }), |window| {
                            let width = (f32::from(bounds.size.width) / 32.).ceil() as i32;
                            let height = (f32::from(bounds.size.height) / 32.).ceil() as i32;
                            for y in -height..=height {
                                for x in -width..=width {
                                    let east = (x + self.0) as f32;
                                    let south = (y + self.1) as f32;
                                    let level =
                                        (east * 0.42 + side as f32).sin() * (south * 0.28).cos();
                                    let origin = bounds.center()
                                        + point(px((x * 16 - 8) as f32), px((y * 16 - 8) as f32));
                                    let tint = if (x, y) == (0, 0) {
                                        colors.text.primary
                                    } else {
                                        colors.accent.base.opacity(0.46 + level * 0.38)
                                    };
                                    window.paint_quad(fill(
                                        Bounds::new(origin, size(px(15.), px(15.))),
                                        tint,
                                    ));
                                }
                            }
                        });
                    },
                )
                .flex_1(),
            )
            .into_any_element()
    }
}

struct Pane<P> {
    side: usize,
    pair: Entity<Pair<P>>,
    focus: FocusHandle,
}

impl<P: Location> Pane<P> {
    fn change(&self, delta: Option<(i32, i32)>, cx: &mut Context<Self>) {
        self.pair.update(cx, |pair, cx| {
            if let Some((dx, dy)) = delta {
                pair.navigate(self.side, pair.positions[self.side].step(dx, dy));
            } else {
                pair.toggle(self.side);
            }
            if std::env::var_os("KILN_COMPARE_TRACE").is_some() {
                println!(
                    "pane={} linked={} {:?}",
                    self.side, pair.linked, pair.positions
                );
            }
            cx.notify();
        });
    }
}

impl<P: Location> Render for Pane<P> {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = cx.theme().colors;
        let state = self.pair.read(cx);
        let title = P::TITLES[self.side];
        let mode = if state.linked {
            "Linked"
        } else {
            "Independent"
        };
        div()
            .id("comparison-pane")
            .size_full()
            .flex()
            .flex_col()
            .gap(space::S12)
            .bg(colors.surface.panel)
            .text_color(colors.text.primary)
            .overflow_hidden()
            .border_1()
            .border_color(colors.surface.panel)
            .p(space::S24)
            .track_focus(&self.focus)
            .role(Role::Group)
            .aria_label(format!("{title}, {mode}"))
            .focus_visible(move |style| style.border_color(colors.accent.base))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|pane, _, window, cx| window.focus(&pane.focus, cx)),
            )
            .on_key_down(cx.listener(|pane, event: &KeyDownEvent, window, cx| {
                match event.keystroke.key.as_str() {
                    "tab" => {
                        if event.keystroke.modifiers.shift {
                            window.focus_prev(cx)
                        } else {
                            window.focus_next(cx)
                        }
                    }
                    "l" => pane.change(None, cx),
                    "up" => pane.change(Some((0, -1)), cx),
                    "down" => pane.change(Some((0, 1)), cx),
                    "left" => pane.change(Some((-1, 0)), cx),
                    "right" => pane.change(Some((1, 0)), cx),
                    _ => return,
                }
                cx.stop_propagation();
            }))
            .on_scroll_wheel(cx.listener(|pane, event: &ScrollWheelEvent, _, cx| {
                let d = match event.delta {
                    ScrollDelta::Lines(d) => d.y,
                    ScrollDelta::Pixels(d) => f32::from(d.y),
                };
                if d != 0. {
                    pane.change(Some((0, if d > 0. { -1 } else { 1 })), cx);
                    cx.stop_propagation();
                }
            }))
            .child(
                UI_LABEL
                    .apply(div(), cx)
                    .text_color(colors.text.muted)
                    .child(format!("{mode}   ·   L to toggle   ·   Tab to switch")),
            )
            .child(PAGE_TITLE.apply(div(), cx).child(title))
            .child(
                UI_LABEL
                    .apply(div(), cx)
                    .child("Arrows or wheel to navigate"),
            )
            .child(state.positions[self.side].content(self.side, cx))
    }
}

fn comparison<P: Location>(window: &mut Window, cx: &mut App) -> AnyView {
    let pair = cx.new(|_| Pair {
        positions: [P::default(); 2],
        linked: true,
    });
    let [a, b] = [0, 1].map(|side| {
        cx.new(|cx| {
            cx.observe(&pair, |_, _, cx| cx.notify()).detach();
            Pane {
                side,
                pair: pair.clone(),
                focus: cx.focus_handle().tab_stop(true).tab_index(side as isize),
            }
        })
    });
    window.focus(&a.read(cx).focus.clone(), cx);
    cx.new(|_| SplitPane::new(Axis::Horizontal, a, b).with_min_sizes(px(320.), px(320.)))
        .into()
}

fn main() {
    let map = std::env::args().any(|arg| arg == "--map");
    kiln::app("dev.kiln.Comparison", "Comparison")
        .window(|mut spec| {
            spec.size = size(px(1000.), px(620.));
            spec
        })
        .root(move |window, cx| {
            if map {
                comparison::<Cell>(window, cx)
            } else {
                comparison::<Section>(window, cx)
            }
        })
        .run();
}

#[cfg(test)]
mod tests {
    use super::{Cell, Location, Pair, Section};
    #[test]
    fn independent_navigation_and_relink_from_right() {
        let mut pair = Pair {
            positions: [Section(0); 2],
            linked: true,
        };
        pair.navigate(0, Section(2));
        assert_eq!(pair.positions, [Section(2); 2]);
        pair.toggle(1);
        pair.navigate(1, Section(4));
        assert_eq!(pair.positions, [Section(2), Section(4)]);
        pair.toggle(1);
        assert_eq!(pair.positions, [Section(4); 2]);
    }
    #[test]
    fn adapters_bound_navigation() {
        assert_eq!(Section(0).step(1, -1), Section(0));
        assert_eq!(Section(5).step(0, 1), Section(5));
        assert_eq!(Cell(100, -100).step(1, -1), Cell(100, -100));
        assert_eq!(Cell(1, 2).step(-1, 1), Cell(0, 3));
    }
}
