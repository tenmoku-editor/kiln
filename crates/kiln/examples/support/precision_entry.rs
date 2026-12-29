// SPDX-License-Identifier: Apache-2.0
//! Control composition shared by the drawing and room controller examples.
use kiln::{
    gpui::{prelude::*, *},
    l10n::Text,
    ui::{
        ActiveTheme as _, Button, LabelColors, PAGE_TITLE, SegmentedControl, TextField,
        TextFieldEvent, UI_LABEL, radius, space,
    },
};

pub(crate) trait PrecisionModel: 'static {
    const MIN: i32;
    const MAX: i32;
    const DEFAULT: i32;
    const STEP: i32 = 1;
    const COARSE_STEP: i32 = 10;
    const TITLE: &'static str;
    const LABEL: &'static str;
    const UNITS: &'static [&'static str];
    const INVALID: &'static str;

    fn format(index: usize, ticks: i32) -> String;
    fn display_number(index: usize, ticks: i32) -> f64;
    fn parse(index: usize, text: &str) -> Option<i32>;
    fn help(index: usize) -> &'static str;

    fn value(&self) -> i32;
    fn commit(&mut self, ticks: i32);
    fn can_undo(&self) -> bool;
    fn undo(&mut self);
    fn preview(ticks: i32, unit: usize, cx: &App) -> AnyElement;
}

struct Drag {
    start: Pixels,
    original: i32,
    preview: i32,
}

impl Drag {
    fn update<M: PrecisionModel>(&mut self, pointer: Pixels) {
        // Two logical pixels per model tick.
        let delta = (f32::from(pointer - self.start) / 2.).round() as i32;
        self.preview = self.original.saturating_add(delta).clamp(M::MIN, M::MAX);
    }
}

pub(crate) struct Precision<M> {
    model: M,
    unit: usize,
    drag: Option<Drag>,
    field: Entity<TextField>,
    drag_focus: FocusHandle,
}

impl<M: PrecisionModel> Precision<M> {
    pub(crate) fn new(model: M, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let field = cx.new(|cx| {
            TextField::new(window, cx)
                .name(M::LABEL)
                .tab_stop(true)
                .text(&M::format(0, model.value()))
        });
        cx.subscribe(&field, |this, field, event, cx| {
            if matches!(event, TextFieldEvent::Changed | TextFieldEvent::Submitted) {
                let value = M::parse(this.unit, field.read(cx).value());
                if *event == TextFieldEvent::Submitted
                    && let Some(value) = value
                {
                    this.commit(value, cx);
                } else {
                    field.update(cx, |field, cx| {
                        field.set_error(value.is_none().then(|| Text::verbatim(M::INVALID)), cx);
                    });
                    cx.notify();
                }
            }
        })
        .detach();
        let drag_focus = cx.focus_handle().tab_stop(true);
        cx.on_blur(&drag_focus, window, |this, _, cx| {
            if this.drag.is_some() {
                this.cancel(cx);
            }
        })
        .detach();
        cx.observe_window_activation(window, |this, window, cx| {
            if !window.is_window_active() && this.drag.is_some() {
                this.cancel(cx);
            }
        })
        .detach();
        window.focus(&field.focus_handle(cx), cx);
        Self {
            model,
            unit: 0,
            drag: None,
            field,
            drag_focus,
        }
    }

    fn value(&self) -> i32 {
        self.drag
            .as_ref()
            .map_or(self.model.value(), |drag| drag.preview)
    }

    fn finish_drag(&mut self, drop_at: Pixels, cx: &mut Context<Self>) {
        if let Some(mut drag) = self.drag.take() {
            drag.update::<M>(drop_at);
            self.model.commit(drag.preview);
            self.sync_field(cx);
        }
    }

    fn sync_field(&self, cx: &mut Context<Self>) {
        let value = M::format(self.unit, self.value());
        self.field.update(cx, |field, cx| {
            field.set_value(&value, cx);
            field.set_error(None, cx);
        });
        cx.notify();
    }

    fn commit(&mut self, width: i32, cx: &mut Context<Self>) {
        self.drag = None;
        self.model.commit(width);
        self.sync_field(cx);
    }

    fn change_unit(&mut self, index: usize, cx: &mut Context<Self>) {
        if self.unit != index {
            self.drag = None;
            self.unit = index;
            self.sync_field(cx);
        }
    }

    fn cancel(&mut self, cx: &mut Context<Self>) {
        self.drag = None;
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
                    M::COARSE_STEP
                } else {
                    M::STEP
                };
                let base = if self.field.focus_handle(cx).is_focused(window) {
                    M::parse(self.unit, self.field.read(cx).value()).unwrap_or(self.model.value())
                } else {
                    self.value()
                };
                let delta = if event.keystroke.key == "up" {
                    amount
                } else {
                    -amount
                };
                self.commit(base.saturating_add(delta).clamp(M::MIN, M::MAX), cx);
            }
            _ => return,
        }
        cx.stop_propagation();
    }
}

impl<M: PrecisionModel> Render for Precision<M> {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = cx.theme().colors;
        let labels = LabelColors::active(cx);
        let value = self.value();
        let unit = self.unit;
        let invalid = M::parse(unit, self.field.read(cx).value()).is_none();
        let help = if invalid { M::INVALID } else { M::help(unit) };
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
                if let Some(drag) = &mut this.drag
                    && event.dragging()
                {
                    drag.update::<M>(event.position.x);
                    this.sync_field(cx);
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, event: &MouseUpEvent, _, cx| {
                    this.finish_drag(event.position.x, cx);
                }),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    if this.drag.is_some() {
                        this.cancel(cx);
                    }
                }),
            )
            .child(PAGE_TITLE.apply(div(), cx).child(M::TITLE))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(UI_LABEL.apply(div(), cx).child(M::LABEL))
                    .child(
                        SegmentedControl::new("unit", "Display unit")
                            .segments(M::UNITS.iter().copied())
                            .selected(unit)
                            .on_change(cx.listener(|this, index: &usize, _, cx| {
                                this.change_unit(*index, cx);
                            })),
                    ),
            )
            .child(self.field.clone())
            .child(
                div()
                    .id("precision-slider")
                    .track_focus(&self.drag_focus)
                    .role(Role::Slider)
                    .aria_numeric_value(M::display_number(unit, value))
                    .aria_min_numeric_value(M::display_number(unit, M::MIN))
                    .aria_max_numeric_value(M::display_number(unit, M::MAX))
                    .aria_numeric_value_step(
                        M::display_number(unit, M::STEP) - M::display_number(unit, 0),
                    )
                    .aria_value(format!("{} {}", M::format(unit, value), M::UNITS[unit]))
                    .aria_label(format!("Adjust {}", M::LABEL.to_lowercase()))
                    .aria_description("Drag horizontally or press Up and Down to adjust.")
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
                            this.drag = Some(Drag {
                                start: event.position.x,
                                original: this.model.value(),
                                preview: this.model.value(),
                            });
                            this.sync_field(cx);
                        }),
                    )
                    .child("↔  Drag to adjust"),
            )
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
                    .child(help),
            )
            .child(M::preview(value, unit, cx))
            .child(
                div()
                    .flex()
                    .gap(space::S8)
                    .child(
                        Button::new("reset", Text::verbatim("Reset"))
                            .on_click(cx.listener(|this, _, _, cx| this.commit(M::DEFAULT, cx))),
                    )
                    .child(
                        Button::new("undo", Text::verbatim("Undo"))
                            .disabled(!self.model.can_undo())
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.drag = None;
                                this.model.undo();
                                this.sync_field(cx);
                            })),
                    ),
            )
    }
}
