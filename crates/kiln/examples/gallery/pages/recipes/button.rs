// SPDX-License-Identifier: Apache-2.0

use kiln::{
    gpui::{App, ElementId, IntoElement, Window},
    ui::Button,
};

pub(crate) fn example(
    id: impl Into<ElementId>,
    locale: &str,
    changed: bool,
    disabled: bool,
    on_change: impl Fn(&bool, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let title = match (locale, changed) {
        ("de-DE", false) => "Veröffentlichen",
        ("de-DE", true) => "Rückgängig",
        (_, false) => "Publish",
        (_, true) => "Undo",
    };
    Button::new(id, kiln::l10n::Text::verbatim(title))
        .variant(kiln::ui::ButtonVariant::Primary)
        .disabled(disabled)
        .on_click(move |_, window, cx| on_change(&!changed, window, cx))
}
