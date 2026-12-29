// SPDX-License-Identifier: Apache-2.0

//! Each file is both the running example and the source offered for reuse.

mod button;
mod checkbox;
mod playground;
mod segmented;
mod switch;

use gpui::{
    AnyElement, AppContext as _, ClipboardItem, Context, Div, Entity, FocusHandle, Focusable,
    InteractiveElement as _, IntoElement, ParentElement as _, Render, Role, ScrollHandle,
    StatefulInteractiveElement as _, Styled as _, Subscription, Window, div, px,
};
use kiln::{
    l10n::Text,
    prelude::*,
    ui::{
        Button, ButtonVariant, LabelColors, SegmentedControl, TextField, TextFieldEvent, h_flex,
        v_flex,
    },
};

use super::{page_frame, page_root};

struct Recipe {
    title: &'static str,
    keywords: &'static str,
    keys: &'static str,
    filename: &'static str,
    source: &'static str,
    preview: fn(&str, bool, bool, &mut Context<RecipesPage>) -> AnyElement,
}

// Tie the file we display and copy to the module we actually compile.
macro_rules! recipe {
    ($module:ident, $title:literal, $keywords:literal, $keys:literal) => {
        Recipe {
            title: $title,
            keywords: $keywords,
            keys: $keys,
            filename: concat!(stringify!($module), ".rs"),
            source: include_str!(concat!(stringify!($module), ".rs")),
            preview: |locale, changed, disabled, cx| {
                $module::example(
                    stringify!($module),
                    locale,
                    changed,
                    disabled,
                    cx.listener(|page, value: &bool, _, cx| {
                        page.variant = usize::from(*value);
                        cx.notify();
                    }),
                )
                .into_any_element()
            },
        }
    };
}

static RECIPES: &[Recipe] = &[
    recipe!(
        button,
        "Button",
        "action primary publish undo",
        "Press Enter or Space to publish or undo."
    ),
    recipe!(
        checkbox,
        "Checkbox",
        "toggle checked line numbers",
        "Press Space to show or hide line numbers."
    ),
    recipe!(
        switch,
        "Switch",
        "toggle on off autosave",
        "Press Space to turn autosave on or off."
    ),
    recipe!(
        segmented,
        "SegmentedControl",
        "radio group scope you team",
        "Use the arrow keys to change scope. Home and End jump to the first and last options."
    ),
];

pub(crate) struct RecipesPage {
    search: Entity<TextField>,
    _subscription: Subscription,
    matches: Vec<&'static Recipe>,
    selected: usize,
    variant: usize,
    show_source: bool,
    copied: bool,
    scroll: ScrollHandle,
    source_focus: FocusHandle,
    preview_focus: FocusHandle,
    playground: playground::Playground,
}

impl RecipesPage {
    pub(crate) fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let search = cx.new(|cx| {
            TextField::new(window, cx)
                .search()
                .name("Find a recipe")
                .placeholder(Text::verbatim("Try “toggle”, “primary” or “arrow keys”"))
                .tab_stop(true)
        });
        let subscription = cx.subscribe(&search, |page, search, event, cx| {
            match event {
                TextFieldEvent::Changed => {
                    let query = search.read(cx).value().to_lowercase();
                    page.matches = RECIPES
                        .iter()
                        .filter(|recipe| {
                            let text =
                                format!("{} {} {}", recipe.title, recipe.keywords, recipe.keys)
                                    .to_lowercase();
                            query.split_whitespace().all(|term| text.contains(term))
                        })
                        .collect();
                    page.select(0);
                }
                TextFieldEvent::Submitted if page.matches.len() > 1 => {
                    page.select((page.selected + 1) % page.matches.len());
                }
                _ => return,
            }
            cx.notify();
        });
        Self {
            search,
            _subscription: subscription,
            matches: RECIPES.iter().collect(),
            selected: 0,
            variant: 0,
            show_source: false,
            copied: false,
            scroll: ScrollHandle::default(),
            source_focus: cx.focus_handle(),
            preview_focus: cx.focus_handle(),
            playground: playground::Playground::default(),
        }
    }

    pub(crate) fn focus_search(&self, window: &mut Window, cx: &mut Context<Self>) {
        self.scroll.set_offset(Default::default());
        window.focus(&self.search.focus_handle(cx), cx);
        self.search.update(cx, |field, cx| {
            field.set_selection(0, field.value().len(), cx)
        });
        cx.notify();
    }

    fn select(&mut self, index: usize) {
        self.selected = index;
        self.variant = 0;
        self.show_source = false;
        self.copied = false;
    }

    fn results(&self, cx: &Context<Self>) -> Div {
        h_flex()
            .flex_wrap()
            .gap_2()
            .children(self.matches.iter().enumerate().map(|(index, recipe)| {
                Button::new(recipe.title, Text::verbatim(recipe.title))
                    .variant(if index == self.selected {
                        ButtonVariant::Primary
                    } else {
                        ButtonVariant::Ghost
                    })
                    .debug_selector(move || format!("recipe:{}", recipe.title))
                    .on_click(cx.listener(move |page, _, window, cx| {
                        if page.preview_focus.contains_focused(window, cx) {
                            window.focus(&page.source_focus, cx);
                        }
                        page.select(index);
                        cx.notify();
                    }))
            }))
    }

    fn detail(&mut self, recipe: &'static Recipe, window: &Window, cx: &mut Context<Self>) -> Div {
        let colors = cx.theme().colors;
        let secondary = LabelColors::active(cx).secondary;
        let variant = self.variant;
        let preview = (recipe.preview)(self.playground.locale(), variant == 1, variant == 2, cx);
        let variants = SegmentedControl::new("variant", "Preview state")
            .segments(["Default", "Changed", "Disabled"])
            .selected(variant)
            .on_change(cx.listener(|page, index: &usize, window, cx| {
                if *index == 2 && page.preview_focus.contains_focused(window, cx) {
                    window.focus(&page.source_focus, cx);
                }
                page.variant = *index;
                cx.notify();
            }));
        let source = Button::new(
            "source",
            Text::verbatim(if self.show_source {
                "Hide source"
            } else {
                recipe.filename
            }),
        )
        .name(format!(
            "{} {}",
            if self.show_source { "Hide" } else { "View" },
            recipe.filename
        ))
        .small()
        .focus_handle(&self.source_focus)
        .debug_selector(|| "recipe-source".into())
        .on_click(cx.listener(|page, _, _, cx| {
            page.show_source = !page.show_source;
            cx.notify();
        }));
        let copy = Button::new("copy", Text::verbatim("Copy Rust"))
            .small()
            .ghost()
            .name(format!("Copy Rust from {}", recipe.filename))
            .debug_selector(|| "recipe-copy".into())
            .on_click(cx.listener(move |page, _, _, cx| {
                cx.write_to_clipboard(ClipboardItem::new_string(recipe.source.to_owned()));
                page.copied = true;
                cx.notify();
            }));
        let focused = self.preview_focus.contains_focused(window, cx);
        let mut content = v_flex()
            .gap_3()
            .child(
                h_flex()
                    .flex_wrap()
                    .items_center()
                    .gap_2()
                    .child(div().text_size(px(16.)).child(recipe.title))
                    .child(div().flex_1())
                    .child(variants),
            )
            .child(
                h_flex()
                    .justify_center()
                    .items_center()
                    .h(px(88.))
                    .flex_none()
                    .bg(colors.surface.panel)
                    .border_1()
                    .border_color(if focused {
                        colors.accent.base
                    } else {
                        colors.border.default
                    })
                    .rounded_md()
                    .child(
                        div()
                            .id("live-preview")
                            .track_focus(&self.preview_focus)
                            .debug_selector(move || format!("preview:{}:{variant}", recipe.title))
                            .child(preview),
                    ),
            )
            .child(div().text_color(secondary).child(if variant == 2 {
                "Disabled controls ignore clicks and skip keyboard focus."
            } else {
                recipe.keys
            }))
            .child(
                h_flex()
                    .gap_2()
                    .items_center()
                    .flex_wrap()
                    .child(div().text_color(secondary).child("Source"))
                    .child(source)
                    .child(copy)
                    .children(self.copied.then(|| {
                        div()
                            .id("copied")
                            .role(Role::Status)
                            .aria_label(format!("Copied {}", recipe.filename))
                            .text_color(secondary)
                            .child("Copied")
                    }))
                    .child(div().flex_1())
                    .child(self.focus_button(cx)),
            );
        if self.show_source {
            content = content
                .child(div().text_color(secondary).child(format!(
                    "crates/kiln/examples/gallery/pages/recipes/{}",
                    recipe.filename
                )))
                .child(
                    div()
                        .id("source-code")
                        .debug_selector(|| "recipe-code".into())
                        .bg(colors.surface.panel)
                        .rounded_md()
                        .p_3()
                        .font_family("monospace")
                        .text_size(px(12.))
                        .overflow_x_scroll()
                        .child(recipe.source),
                );
        } else {
            content = content.child(self.playground(window, cx));
        }
        content
    }
}

impl Render for RecipesPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut frame = page_frame("Recipes", "Search by control, task or key. Enter cycles through matches. Tab moves between controls.", cx)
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
            .child(self.search.clone());
        if let Some(recipe) = self.matches.get(self.selected).copied() {
            frame = frame
                .child(self.results(cx))
                .child(self.detail(recipe, window, cx));
        } else {
            frame = frame.child(
                div()
                    .id("no-recipes")
                    .role(Role::Status)
                    .aria_label("No recipes match")
                    .debug_selector(|| "no-recipes".into())
                    .child("No recipes match. Clear the search to see all controls."),
            );
        }
        page_root("recipes-page", cx)
            .track_scroll(&self.scroll)
            .child(frame)
    }
}
