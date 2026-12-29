// SPDX-License-Identifier: Apache-2.0

mod button;
mod checkbox;
mod segmented;
mod switch;

use kiln::{
    Config, Root, WindowSpec,
    gpui::{prelude::*, *},
    prelude::*,
    ui::v_flex,
};

struct Preferences {
    focus: FocusHandle,
    published: bool,
    line_numbers: bool,
    autosave_notes: bool,
    autosave_drafts: bool,
    team: bool,
}

impl Render for Preferences {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = cx.theme().colors;
        v_flex()
            .id("publishing-preferences")
            .track_focus(&self.focus)
            .size_full()
            .items_start()
            .p_6()
            .gap_4()
            .bg(colors.surface.background)
            .text_color(colors.text.primary)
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
            .child("Publishing preferences")
            .child(button::example(
                "publish-draft",
                "en-US",
                self.published,
                false,
                cx.listener(|prefs, value: &bool, _, cx| {
                    prefs.published = *value;
                    cx.notify();
                }),
            ))
            .child(checkbox::example(
                "editor-line-numbers",
                "en-US",
                self.line_numbers,
                false,
                cx.listener(|prefs, value: &bool, _, cx| {
                    prefs.line_numbers = *value;
                    cx.notify();
                }),
            ))
            .child(switch::example(
                "autosave-notes",
                "en-US",
                self.autosave_notes,
                false,
                cx.listener(|prefs, value: &bool, _, cx| {
                    prefs.autosave_notes = *value;
                    cx.notify();
                }),
            ))
            .child(switch::example(
                "autosave-drafts",
                "de-DE",
                self.autosave_drafts,
                false,
                cx.listener(|prefs, value: &bool, _, cx| {
                    prefs.autosave_drafts = *value;
                    cx.notify();
                }),
            ))
            .child(segmented::example(
                "share-with",
                "en-US",
                self.team,
                false,
                cx.listener(|prefs, value: &bool, _, cx| {
                    prefs.team = *value;
                    cx.notify();
                }),
            ))
    }
}

fn main() {
    const TITLE: &str = "Gallery Recipe Consumer";
    kiln::application().run(|cx: &mut App| {
        kiln::init(cx, Config::new("dev.kiln.RecipeConsumer", TITLE));
        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();
        cx.open_window(
            kiln::window_options(&WindowSpec::main(TITLE), cx),
            |window, cx| {
                let preferences = cx.new(|cx| Preferences {
                    focus: cx.focus_handle(),
                    published: false,
                    line_numbers: false,
                    autosave_notes: false,
                    autosave_drafts: false,
                    team: false,
                });
                let focus = preferences.read(cx).focus.clone();
                window.focus(&focus, cx);
                cx.new(|cx| Root::new(preferences, window, cx).title(TITLE))
            },
        )
        .expect("open recipe consumer");
        cx.activate(true);
    });
}
