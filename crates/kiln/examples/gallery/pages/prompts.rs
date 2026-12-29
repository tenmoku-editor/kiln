// SPDX-License-Identifier: Apache-2.0

//! `window.prompt(..)`, plain GPUI: native alerts on macOS, kiln-ui's
//! in-window prompt elsewhere (`kiln::shell::init` installs it).

use gpui::{
    AppContext as _, ClickEvent, Context, Entity, FocusHandle, InteractiveElement as _,
    IntoElement, ParentElement as _, PromptLevel, Render, Styled as _, Window, deferred, div,
    prelude::FluentBuilder as _, px, svg,
};
use kiln::{
    prelude::*,
    ui::{
        Button, Icon, MenuEntry, MenuInput, PopupMenu, Tooltip, control_density, h_flex, ui_theme,
    },
};
use kiln_l10n::Text;

use super::{page_frame, page_root, section};

const ANSWERS: [&str; 3] = ["Save", "Don't Save", "Cancel"];

const REPEAT: [&str; 4] = [
    "Every day",
    "Every weekday",
    "Every Monday",
    "Custom schedule…",
];
pub(crate) struct PromptsPage {
    answer: Option<String>,
    opener: FocusHandle,
    menu: Option<PopupMenu>,
    repeat: usize,
    hint: Entity<Tooltip>,
}

impl PromptsPage {
    pub(crate) fn new(cx: &mut Context<Self>) -> Self {
        Self {
            answer: None,
            opener: cx.focus_handle().tab_stop(true),
            menu: None,
            repeat: 1,
            hint: cx.new(|cx| Tooltip::new("Close menu", Some("Esc"), &ui_theme(cx))),
        }
    }

    pub(crate) fn frequency(&self) -> &'static str {
        REPEAT[self.repeat]
    }

    pub(crate) fn open_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let mut entries: Vec<_> = REPEAT
            .into_iter()
            .map(|title| MenuEntry::Item {
                title: title.into(),
                shortcut: None,
            })
            .collect();
        entries.insert(3, MenuEntry::Separator);
        let mut menu = PopupMenu::new(entries)
            .disabled([4])
            .item_nodes()
            .take_focus(&self.opener, "repeat_menu", window, cx, |page, _, cx| {
                page.menu = None;
                cx.notify();
            });
        menu.set_highlighted(Some(self.repeat));
        self.menu = Some(menu);
        cx.notify();
    }

    fn on_menu(&mut self, input: MenuInput, window: &mut Window, cx: &mut Context<Self>) {
        if let MenuInput::Chosen(ix) = input {
            self.repeat = ix;
        }
        if input != MenuInput::Handled
            && let Some(menu) = self.menu.take()
        {
            menu.close(window, cx);
        }
        cx.notify();
    }

    /// Asks a question at `level`, and shows the answer once it comes.
    pub(crate) fn ask(&mut self, level: PromptLevel, window: &mut Window, cx: &mut Context<Self>) {
        let answer = window.prompt(
            level,
            "Save changes to “notes.md” before closing?",
            Some("Your changes will be lost if you don't save them."),
            &ANSWERS,
            cx,
        );
        cx.spawn_in(window, async move |page, cx| {
            let answer = answer.await.ok();
            page.update(cx, |page, cx| {
                page.answer = Some(match answer {
                    Some(ix) => format!("Answered “{}”", ANSWERS[ix]),
                    None => "Dismissed".to_owned(),
                });
                cx.notify();
            })
            .ok();
        })
        .detach();
        cx.notify();
    }
}

impl Render for PromptsPage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = cx.theme().colors;
        let levels = [
            (PromptLevel::Info, "Info"),
            (PromptLevel::Warning, "Warning"),
            (PromptLevel::Critical, "Critical"),
        ];
        let buttons =
            h_flex().gap_2().children(levels.map(|(level, label)| {
                Button::new(label, Text::verbatim(format!("Ask ({label})")))
                    .primary()
                    .on_click(cx.listener(move |page, _: &ClickEvent, window, cx| {
                        page.ask(level, window, cx)
                    }))
            }));
        let popup = self.menu.as_ref().map(|menu| {
            let panel = menu.render("repeat-popup", cx, |page| page.menu.as_mut(), Self::on_menu);
            deferred(
                div()
                    .absolute()
                    .left_0()
                    .top(control_density(cx).height() + px(4.))
                    .child(panel),
            )
        });
        let repeat = div()
            .relative()
            .child(
                Button::new("frequency", Text::verbatim(self.frequency()))
                    .justify_between()
                    .after_label(
                        svg()
                            .path(Icon::ChevronDown.path())
                            .size(px(14.))
                            .text_color(c.text.primary),
                    )
                    .focus_handle(&self.opener)
                    .debug_selector(|| "frequency".into())
                    .when(self.menu.is_none(), |button| {
                        button.on_click(cx.listener(|page, _: &ClickEvent, window, cx| {
                            page.open_menu(window, cx)
                        }))
                    }),
            )
            .children(popup);
        let answer = self
            .answer
            .clone()
            .unwrap_or_else(|| "No answer yet".to_owned());
        page_root("prompts-page", cx).child(
            page_frame(
                "Prompts",
                "Try a dialog or choose a reminder interval from the popup.",
                cx,
            )
            .child(section("WINDOW.PROMPT", buttons, cx))
            .child(
                div()
                    .text_color(kiln::ui::LabelColors::active(cx).secondary)
                    .child(answer),
            )
            .child(
                h_flex()
                    .items_start()
                    .gap_6()
                    .child(
                        div()
                            .w(px(220.))
                            .child(section("REMINDER FREQUENCY", repeat, cx)),
                    )
                    .child(section("TOOLTIP PREVIEW", self.hint.clone(), cx)),
            ),
        )
    }
}
