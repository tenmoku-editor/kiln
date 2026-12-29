// SPDX-License-Identifier: Apache-2.0

//! Gallery preferences are live. Only the example's language and the
//! one-shot animation belong to this page.

use gpui::{
    Context, Div, InteractiveElement as _, ParentElement as _, Styled as _, Window, div, px,
};
use kiln::{
    l10n::Text,
    prelude::*,
    ui::{
        Button, ControlDensity, GlobalTheme, LabelColors, MOTION_MAX, SegmentedControl, ThemeMode,
        Tween, control_density, h_flex, set_control_density, set_motion, v_flex,
    },
};

use super::RecipesPage;

const MODES: [ThemeMode; 3] = [ThemeMode::Dark, ThemeMode::Light, ThemeMode::System];
const DENSITIES: [ControlDensity; 2] = [ControlDensity::Comfortable, ControlDensity::Compact];
const LOCALES: [&str; 2] = ["en-US", "de-DE"];

#[derive(Default)]
pub(super) struct Playground {
    language: usize,
    reduced: bool,
    replay: Option<Tween>,
}

impl Playground {
    pub(super) fn locale(&self) -> &'static str {
        LOCALES[self.language]
    }
}

impl RecipesPage {
    // Each enabled recipe is a single native tab stop immediately before
    // View source. Follow the same tab order as the keyboard, without
    // requiring consumer recipes to expose their internal focus handles.
    pub(crate) fn focus_example(&self, window: &mut Window, cx: &mut Context<Self>) {
        if self.variant != 2 && !self.matches.is_empty() {
            window.focus(&self.source_focus, cx);
            window.focus_prev(cx);
            cx.notify();
        }
    }

    pub(super) fn focus_button(&self, cx: &Context<Self>) -> Button {
        Button::new("focus-example", Text::verbatim("Focus preview"))
            .small()
            .disabled(self.variant == 2)
            .debug_selector(|| "focus-example".into())
            .on_click(cx.listener(|page, _, window, cx| page.focus_example(window, cx)))
    }

    fn motion(&mut self, window: &Window, cx: &mut Context<Self>) -> Div {
        let colors = cx.theme().colors;
        let progress = self.playground.replay.map_or(1., |tween| {
            let sample = tween.sample(window, cx);
            if sample.done {
                self.playground.replay = None;
            }
            sample.value
        });
        let reduced = cx.reduce_motion() || self.playground.reduced;
        h_flex()
            .gap_2()
            .flex_wrap()
            .items_center()
            .child(
                SegmentedControl::new("motion", "Gallery motion")
                    .segments(["Standard", "Reduced"])
                    .selected(usize::from(reduced))
                    .disabled(cx.reduce_motion())
                    .on_change(cx.listener(|page, index: &usize, _, cx| {
                        page.playground.reduced = *index == 1;
                        set_motion(!page.playground.reduced, cx);
                        page.playground.replay = None;
                        cx.notify();
                    })),
            )
            .child(
                Button::new("replay", Text::verbatim("Replay"))
                    .small()
                    .debug_selector(|| "replay".into())
                    .on_click(cx.listener(|page, _, _, cx| {
                        page.playground.replay = Some(Tween::new(0., 1., MOTION_MAX, cx));
                        cx.notify();
                    })),
            )
            .child(
                div()
                    .w(px(60.))
                    .h(px(4.))
                    .rounded_full()
                    .bg(colors.border.default)
                    .child(
                        div()
                            .debug_selector(|| "replay-progress".into())
                            .w(px(progress * 60.))
                            .h_full()
                            .rounded_full()
                            .bg(colors.accent.base),
                    ),
            )
            .child(
                div()
                    .text_color(LabelColors::active(cx).secondary)
                    .text_size(px(12.))
                    .child(if reduced {
                        "Instant".to_owned()
                    } else {
                        format!("{} ms", MOTION_MAX.as_millis())
                    }),
            )
    }

    pub(super) fn playground(&mut self, window: &Window, cx: &mut Context<Self>) -> Div {
        let mode = cx.global::<GlobalTheme>().mode().unwrap_or_default();
        let theme = SegmentedControl::new("mode", "Gallery theme")
            .segments(["Dark", "Light", "System"])
            .selected(MODES.iter().position(|m| *m == mode).unwrap())
            .on_change(cx.listener(|_, index: &usize, _, cx| cx.set_theme_mode(MODES[*index])));
        let density = SegmentedControl::new("density", "Gallery density")
            .segments(["Comfortable", "Compact"])
            .selected(usize::from(control_density(cx) == ControlDensity::Compact))
            .on_change(
                cx.listener(|_, index: &usize, _, cx| set_control_density(cx, DENSITIES[*index])),
            );
        let locale = SegmentedControl::new("locale", "Example locale")
            .segments(["English", "Deutsch"])
            .selected(self.playground.language)
            .on_change(cx.listener(|page, index: &usize, _, cx| {
                page.playground.language = *index;
                cx.notify();
            }));
        let secondary = LabelColors::active(cx).secondary;
        let label =
            |title: &'static str| div().text_size(px(12.)).text_color(secondary).child(title);
        let motion = self.motion(window, cx);
        v_flex()
            .border_t_1()
            .border_color(cx.theme().colors.border.default)
            .pt_3()
            .gap_3()
            .child(
                h_flex()
                    .items_center()
                    .flex_wrap()
                    .gap_3()
                    .child(div().text_size(px(15.)).child("Playground"))
                    .child(label(if cx.reduce_motion() {
                        "System settings require reduced motion."
                    } else {
                        "Locale applies to the example. Other settings apply across Gallery."
                    })),
            )
            .child(
                h_flex()
                    .flex_wrap()
                    .gap_4()
                    .child(v_flex().gap_1().child(label("Theme")).child(theme))
                    .child(v_flex().gap_1().child(label("Density")).child(density))
                    .child(v_flex().gap_1().child(label("Locale")).child(locale)),
            )
            .child(
                h_flex()
                    .items_center()
                    .gap_3()
                    .flex_wrap()
                    .child(label("Motion"))
                    .child(motion),
            )
    }

    #[allow(
        dead_code,
        reason = "the offscreen Gallery renderer sets the initial state"
    )]
    pub(crate) fn configure_scene(
        &mut self,
        locale: &str,
        reduced: bool,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(index) = LOCALES.iter().position(|tag| *tag == locale) else {
            return false;
        };
        self.playground.language = index;
        self.playground.reduced = reduced;
        set_motion(!reduced, cx);
        cx.notify();
        true
    }
}
