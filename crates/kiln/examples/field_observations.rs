// SPDX-License-Identifier: Apache-2.0
//! A virtualized observation list linked to a custom drawing surface.
use kiln::{
    gpui::{prelude::*, *},
    ui::{ActiveTheme as _, PAGE_TITLE, UI_LABEL, radius, space},
};
use std::{
    cell::{Cell, RefCell},
    collections::BTreeMap,
    ops::Range,
    rc::Rc,
    time::Duration,
};

const ROWS: usize = 100_000;
const TILE: usize = 100;
const PATCH_SIZE: usize = 128;

struct Survey {
    selected: usize,
    offsets: Rc<RefCell<BTreeMap<usize, i32>>>,
    scroll: UniformListScrollHandle,
    list_focus: FocusHandle,
    map_focus: FocusHandle,
    viewport: Viewport,
    drag: Option<(Point<Pixels>, Point<Pixels>)>,
    refresh: Option<Task<()>>,
    revision: i32,
    status: &'static str,
    trace: Option<Trace>,
}

#[derive(Clone, Default)]
struct Trace {
    range: Rc<RefCell<Option<Range<usize>>>>,
    live: Rc<Cell<usize>>,
    peak: Rc<Cell<usize>>,
}

// The row click handler survives until GPUI releases the row's event bindings.
// This counts overlapping generations of handlers, including old frames.
struct RowLease(Rc<Cell<usize>>);

impl Drop for RowLease {
    fn drop(&mut self) {
        self.0.set(self.0.get() - 1);
    }
}

impl Trace {
    fn retain_row(&self) -> RowLease {
        let live = self.live.get() + 1;
        self.live.set(live);
        if live > self.peak.get() {
            self.peak.set(live);
            println!("{}", serde_json::json!({"peak_live_handlers": live}));
        }
        RowLease(self.live.clone())
    }

    fn rows(&self, range: Range<usize>) {
        let mut last = self.range.borrow_mut();
        if last.as_ref() != Some(&range) {
            println!(
                "{}",
                serde_json::json!({"rows":[range.start, range.end], "count":range.len()})
            );
            *last = Some(range);
        }
    }
}

#[derive(Clone, Copy)]
struct Viewport {
    pan: Point<Pixels>,
    zoom: f32,
}

impl Default for Viewport {
    fn default() -> Self {
        Self {
            pan: point(px(0.), px(0.)),
            zoom: 1.,
        }
    }
}

impl Viewport {
    fn position(self, bounds: Bounds<Pixels>, index: usize) -> Point<Pixels> {
        let index = index % TILE;
        let step = bounds.size.width.min(bounds.size.height) * (self.zoom * 0.079);
        bounds.center()
            + self.pan
            + point(
                step * (index % 10) as f32 - step * 4.5,
                step * (index / 10) as f32 - step * 4.5,
            )
    }

    fn adjust_zoom(&mut self, factor: f32) {
        self.zoom = (self.zoom * factor).clamp(0.5, 4.);
    }
}

fn patch(selected: usize, revision: i32) -> Vec<(usize, i32)> {
    (0..PATCH_SIZE)
        .map(|index| ((selected + index * 743) % ROWS, revision))
        .collect()
}

fn reading(row: usize, offsets: &BTreeMap<usize, i32>) -> i32 {
    (row * 37 % 900) as i32 + 100 + offsets.get(&row).copied().unwrap_or_default()
}

impl Survey {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let list_focus = cx.focus_handle().tab_stop(true).tab_index(0);
        let map_focus = cx.focus_handle().tab_stop(true).tab_index(1);
        window.focus(&list_focus, cx);
        Self {
            selected: 0,
            offsets: Rc::default(),
            list_focus,
            map_focus,
            scroll: UniformListScrollHandle::new(),
            viewport: Viewport::default(),
            drag: None,
            refresh: None,
            revision: 0,
            status: "Ready",
            trace: std::env::var_os("KILN_DATA_TRACE").map(|_| Trace::default()),
        }
    }

    fn log(&self, event: &str) {
        if self.trace.is_some() {
            println!(
                "{}",
                serde_json::json!({
                    "event": event,
                    "selected": self.selected,
                    "reading": reading(self.selected, &self.offsets.borrow()),
                    "revision": self.revision,
                    "patched_rows": self.offsets.borrow().len(),
                    "pan": [f32::from(self.viewport.pan.x), f32::from(self.viewport.pan.y)],
                    "zoom": self.viewport.zoom,
                })
            );
        }
    }

    fn select(&mut self, row: usize, cx: &mut Context<Self>) {
        self.selected = row.min(ROWS - 1);
        self.scroll
            .scroll_to_item(self.selected, ScrollStrategy::Nearest);
        self.log("select");
        cx.notify();
    }

    fn refresh(&mut self, cx: &mut Context<Self>) {
        if self.refresh.is_some() {
            return;
        }
        let row = self.selected;
        let revision = self.revision.saturating_add(1);
        self.status = "Refreshing 128 observations… Esc cancels";
        self.log("refresh_started");
        self.refresh = Some(cx.spawn(async move |view, cx| {
            // Model an asynchronous batch response without network access.
            // Dropping this task cancels the wait before the patch is published.
            cx.background_executor()
                .timer(Duration::from_millis(900))
                .await;
            let job = cx.background_spawn(async move { patch(row, revision) });
            let updates = job.await;
            let _ = view.update(cx, |survey, cx| {
                survey.refresh = None;
                survey.offsets.borrow_mut().extend(updates);
                survey.revision = revision;
                survey.status = "128 observations refreshed";
                survey.log("refresh_committed");
                cx.notify();
            });
        }));
        cx.notify();
    }

    fn cancel(&mut self, cx: &mut Context<Self>) -> bool {
        if self.refresh.take().is_none() {
            return false;
        }
        self.status = "Refresh canceled";
        self.log("refresh_cancelled");
        cx.notify();
        true
    }

    fn key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let on_list = self.list_focus.is_focused(window);
        let on_map = self.map_focus.is_focused(window);
        let delta = px(24.);
        match event.keystroke.key.as_str() {
            "tab" => {
                if event.keystroke.modifiers.shift {
                    window.focus_prev(cx);
                } else {
                    window.focus_next(cx);
                }
                self.log(if self.map_focus.is_focused(window) {
                    "focus_map"
                } else {
                    "focus_list"
                });
            }
            "escape" => {
                if !self.cancel(cx) && on_map {
                    window.focus(&self.list_focus, cx);
                    self.log("focus_list");
                }
            }
            "r" => self.refresh(cx),
            "enter" if on_list => {
                window.focus(&self.map_focus, cx);
                self.log("focus_map");
            }
            "up" if on_list => self.select(self.selected.saturating_sub(1), cx),
            "down" if on_list => self.select(self.selected + 1, cx),
            "pageup" if on_list => self.select(self.selected.saturating_sub(20), cx),
            "pagedown" if on_list => self.select(self.selected + 20, cx),
            "home" if on_list => self.select(0, cx),
            "end" if on_list => self.select(ROWS - 1, cx),
            "left" if on_map => self.viewport.pan.x -= delta,
            "right" if on_map => self.viewport.pan.x += delta,
            "up" if on_map => self.viewport.pan.y -= delta,
            "down" if on_map => self.viewport.pan.y += delta,
            "=" | "+" | "equal" | "plus" if on_map => self.viewport.adjust_zoom(1.25),
            "-" | "minus" if on_map => self.viewport.adjust_zoom(0.8),
            "0" if on_map => self.viewport = Viewport::default(),
            _ => return,
        }
        if on_map
            && matches!(
                event.keystroke.key.as_str(),
                "left" | "right" | "up" | "down" | "=" | "+" | "equal" | "plus" | "minus" | "0"
            )
        {
            self.log("transform");
        }
        cx.notify();
        cx.stop_propagation();
    }

    fn rows(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let theme = cx.theme().colors;
        let selected = self.selected;
        let offsets = self.offsets.clone();
        let trace = self.trace.clone();
        let entity = cx.weak_entity();
        div()
            .id("table")
            .track_focus(&self.list_focus)
            .role(Role::List)
            .aria_label("Observations")
            .flex_1()
            .min_w_0()
            .border_1()
            .rounded(radius::MENU)
            .border_color(theme.surface.panel)
            .focus_visible(move |style| style.border_color(theme.accent.base))
            .overflow_hidden()
            .child(
                uniform_list("observations", ROWS, move |range, _, _| {
                    if let Some(trace) = &trace {
                        trace.rows(range.clone());
                    }
                    let offsets = offsets.borrow();
                    range
                        .map(|row| {
                            let entity = entity.clone();
                            let lease = trace.as_ref().map(Trace::retain_row);
                            div()
                                .id(row)
                                .role(Role::ListItem)
                                .aria_selected(row == selected)
                                .flex()
                                .items_center()
                                .justify_between()
                                .w_full()
                                .h(px(26.))
                                .px(space::S12)
                                .bg(if row == selected {
                                    theme.accent.base.opacity(0.24)
                                } else if row % 2 == 0 {
                                    theme.surface.panel
                                } else {
                                    theme.surface.background
                                })
                                .child(format!("Observation {:06}", row + 1))
                                .child(format!("{:.1}", f64::from(reading(row, &offsets)) / 10.))
                                .on_click(move |_, window, cx| {
                                    let _keep_alive = &lease;
                                    let _ = entity.update(cx, |survey, cx| {
                                        window.focus(&survey.list_focus, cx);
                                        survey.select(row, cx);
                                    });
                                })
                        })
                        .collect()
                })
                .size_full()
                .track_scroll(&self.scroll),
            )
    }

    fn surface(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let theme = cx.theme().colors;
        let selected = self.selected;
        let region = selected / TILE * TILE;
        let viewport = self.viewport;
        let offsets = self.offsets.clone();
        div()
            .id("surface")
            .track_focus(&self.map_focus)
            .role(Role::Image)
            .aria_label(format!("Observation grid. Selected observation {}.", selected + 1))
            .aria_description("Use arrow keys to pan, plus and minus to zoom, zero to reset, and Escape to return to observations.")
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .bg(theme.surface.panel)
            .border_1()
            .border_color(theme.surface.panel)
            .rounded(radius::MENU)
            .focus_visible(move |style| style.border_color(theme.accent.base))
            .overflow_hidden()
            .on_mouse_down(MouseButton::Left, cx.listener(|survey, event: &MouseDownEvent, window, cx| {
                window.focus(&survey.map_focus, cx);
                survey.log("focus_map");
                survey.drag = Some((event.position, survey.viewport.pan));
            }))
            .on_scroll_wheel(cx.listener(|survey, event: &ScrollWheelEvent, _, cx| {
                let delta = match event.delta {
                    ScrollDelta::Lines(delta) => delta.y,
                    ScrollDelta::Pixels(delta) => f32::from(delta.y) / 24.,
                };
                survey.viewport.adjust_zoom(1.15_f32.powf(delta));
                survey.log("transform");
                cx.stop_propagation();
                cx.notify();
            }))
            .child(div().px(space::S12).pt(space::S12)
                .child(format!("Tile {:04}  ·  Observation {:06}", region / TILE + 1, selected + 1)))
            .child(canvas(|_, _, _| (), move |bounds, _, window, _| {
                let offsets = offsets.borrow();
                window.with_content_mask(Some(ContentMask { bounds }), |window| {
                    for index in region..region + TILE {
                        let center = viewport.position(bounds, index);
                        let side = if selected == index { px(13.) } else { px(6.) };
                        let tint = if selected == index { theme.accent.base }
                            else if offsets.contains_key(&index) { theme.text.primary }
                            else { theme.text.muted.opacity(0.65) };
                        window.paint_quad(fill(
                            Bounds::new(center - point(side / 2., side / 2.), size(side, side)),
                            tint,
                        ));
                    }
                });
            }).flex_1())
            .child(UI_LABEL.apply(div(), cx).px(space::S12).pb(space::S12)
                .child("Drag to pan · Scroll to zoom · 0 resets"))
    }
}

impl Render for Survey {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().colors;
        div()
            .id("survey")
            .size_full()
            .bg(theme.surface.background)
            .text_color(theme.text.primary)
            .p(space::S24)
            .gap(space::S12)
            .flex()
            .flex_col()
            .on_key_down(cx.listener(Self::key))
            .on_mouse_move(cx.listener(|survey, event: &MouseMoveEvent, _, cx| {
                if let Some((start, pan)) = survey.drag
                    && event.dragging()
                {
                    survey.viewport.pan = pan + event.position - start;
                    survey.log("transform");
                    cx.notify();
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|survey, _, _, _| {
                    survey.drag = None;
                }),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|survey, _, _, _| {
                    survey.drag = None;
                }),
            )
            .child(PAGE_TITLE.apply(div(), cx).child("Field observations"))
            .child(
                div()
                    .flex()
                    .justify_between()
                    .child(
                        UI_LABEL
                            .apply(div(), cx)
                            .child("100,000 records · ↑ ↓ select · End jumps to last"),
                    )
                    .child(
                        UI_LABEL
                            .apply(div(), cx)
                            .child("R refreshes · Enter moves to grid"),
                    ),
            )
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .gap(space::S12)
                    .child(self.rows(cx))
                    .child(self.surface(cx)),
            )
            .child(div().id("status").role(Role::Status).child(self.status))
    }
}

fn main() {
    kiln::app("dev.kiln.FieldObservations", "Field Observations")
        .window(|mut spec| {
            spec.size = size(px(880.), px(600.));
            spec
        })
        .root(|window, cx| cx.new(|cx| Survey::new(window, cx)).into())
        .run();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[::core::prelude::v1::test]
    fn patches_are_sparse_unique_and_keep_stable_rows() {
        let selected = ROWS - 3;
        let base = BTreeMap::new();
        let updated: BTreeMap<_, _> = patch(selected, 4).into_iter().collect();
        assert_eq!(updated.len(), PATCH_SIZE);
        assert!(updated.keys().all(|row| *row < ROWS));
        assert_eq!(reading(selected, &updated), reading(selected, &base) + 4);
        assert_eq!(
            reading(selected - 1, &updated),
            reading(selected - 1, &base)
        );
    }

    #[::core::prelude::v1::test]
    fn viewport_centres_and_bounds_zoom() {
        let bounds = Bounds::new(point(px(40.), px(20.)), size(px(200.), px(180.)));
        let mut view = Viewport::default();
        let at = view.position(bounds, 0);
        view.pan = point(px(16.), px(5.));
        assert_eq!(view.position(bounds, 0), at + view.pan);
        view.adjust_zoom(999.);
        assert_eq!(view.zoom, 4.);
        view.adjust_zoom(0.0001);
        assert_eq!(view.zoom, 0.5);
    }
}
