// SPDX-License-Identifier: Apache-2.0

//! TextField (caret, selection, IME, undo) and the older TextInput, which
//! appends only and leaves its editing keys to the app: the gallery binds
//! `backspace` in the `text_input` context to its own commands, handled
//! here.

use gpui::{
    AppContext as _, Context, Entity, InteractiveElement as _, IntoElement, ParentElement as _,
    Render, Styled as _, Subscription, Window, div, px,
};
use kiln::ui::{
    ControlDensity, SegmentedControl, TextField, TextFieldEvent, TextInput, TextInputEvent,
    control_density, set_control_density, ui_theme, v_flex,
};
use kiln_l10n::Text;

use super::{labelled, page_frame, page_root, section};
use crate::commands::{InputBackspace, InputDeleteWord};

pub(crate) struct TextPage {
    field: Entity<TextField>,
    percent: Entity<TextField>,
    input: Entity<TextInput>,
    /// The field's text when Enter was last pressed in it.
    submitted: Option<String>,
    _subscriptions: [Subscription; 3],
}

// The field displays host feedback. The application owns the valid range.
const PERCENT_ERROR: &str = "Enter a whole number from 0 to 100.";

fn percent_error(value: &str) -> Option<Text> {
    let valid = value.parse::<u8>().is_ok_and(|n| n <= 100);
    (!valid).then(|| Text::verbatim(PERCENT_ERROR))
}

impl TextPage {
    pub(crate) fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let field = cx.new(|cx| {
            TextField::new(window, cx)
                .placeholder(Text::verbatim("Type, select with shift-arrows, undo…"))
        });
        let percent = cx.new(|cx| {
            let mut field = TextField::new(window, cx)
                .name("Opacity in percent")
                .tab_stop(true)
                .text("125");
            field.set_error(percent_error(field.value()), cx);
            field
        });
        let percent_events = cx.subscribe(&percent, |_, field, event, cx| {
            if *event == TextFieldEvent::Changed {
                field.update(cx, |field, cx| {
                    field.set_error(percent_error(field.value()), cx)
                });
                cx.notify();
            }
        });
        let input = cx.new(|cx| {
            TextInput::new(Text::verbatim("Type; backspace deletes"), &ui_theme(cx), cx).bordered()
        });
        let field_events = cx.subscribe_in(&field, window, |page, field, event, _, cx| {
            if *event == TextFieldEvent::Submitted {
                page.submitted = Some(field.read(cx).value().to_owned());
            }
            cx.notify();
        });
        let input_events = cx.subscribe(&input, |_, _, _: &TextInputEvent, cx| cx.notify());
        Self {
            field,
            percent,
            input,
            submitted: None,
            _subscriptions: [field_events, percent_events, input_events],
        }
    }
}

impl TextPage {
    #[allow(dead_code, reason = "for tests and offscreen captures")]
    pub(crate) fn percent_field(&self) -> &Entity<TextField> {
        &self.percent
    }

    #[allow(dead_code, reason = "for tests/gallery.rs")]
    pub(crate) fn field(&self) -> &Entity<TextField> {
        &self.field
    }
}

impl Render for TextPage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let labels = kiln::ui::LabelColors::active(cx);
        let value = self.field.read(cx).value().to_owned();
        let selected = self.field.read(cx).selected_range();
        let input_text = self.input.read(cx).text().to_owned();
        let field = v_flex()
            .gap_2()
            .w(px(420.))
            .child(self.field.clone())
            .child(
                div()
                    .text_color(labels.secondary)
                    .child(format!("Value: {value:?}, selection {selected:?}")),
            )
            .child(
                div()
                    .text_color(labels.secondary)
                    .child(match &self.submitted {
                        Some(text) => format!("Submitted: {text:?}"),
                        None => "Press Enter to submit".to_owned(),
                    }),
            );
        let input = v_flex()
            .gap_2()
            .w(px(420.))
            .child(
                // Its editing keys are the gallery's commands.
                div()
                    .on_action(cx.listener(|page, _: &InputBackspace, _, cx| {
                        page.input.update(cx, |input, cx| input.backspace(cx))
                    }))
                    .on_action(cx.listener(|page, _: &InputDeleteWord, _, cx| {
                        page.input
                            .update(cx, |input, cx| input.delete_word_left(cx))
                    }))
                    .child(self.input.clone()),
            )
            .child(
                div()
                    .text_color(labels.secondary)
                    .child(format!("Text: {input_text:?}")),
            );
        let density = SegmentedControl::new("density", "Control density")
            .segments(["Comfortable", "Compact"])
            .selected(usize::from(control_density(cx) == ControlDensity::Compact))
            .on_change(|ix, _, cx| {
                let density = if *ix == 1 {
                    ControlDensity::Compact
                } else {
                    ControlDensity::Comfortable
                };
                set_control_density(cx, density);
            });
        let error = percent_error(self.percent.read(cx).value());
        let percent = v_flex()
            .gap_2()
            .w(px(420.))
            .child(self.percent.clone())
            .child(match error {
                Some(message) => div()
                    .debug_selector(|| "opacity-error".into())
                    .text_color(labels.error)
                    .child(message.resolve()),
                None => div()
                    .text_color(labels.secondary)
                    .child("Whole numbers from 0 to 100"),
            });
        page_root("text-page", cx).child(
            page_frame(
                "Text",
                "Edit a TextField, or append text with the older TextInput.",
                cx,
            )
            .child(section(
                "CONTROL DENSITY",
                labelled("Spacing", density, cx),
                cx,
            ))
            .child(section(
                "VALIDATION",
                labelled("Opacity (%)", percent, cx),
                cx,
            ))
            .child(section("TEXTFIELD", labelled("Field", field, cx), cx))
            .child(section("TEXTINPUT", labelled("Input", input, cx), cx)),
        )
    }
}
