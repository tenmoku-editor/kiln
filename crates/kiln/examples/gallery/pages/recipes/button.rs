// SPDX-License-Identifier: Apache-2.0

use kiln::{
    gpui::{App, IntoElement, Window},
    ui::Button,
};

pub(crate) fn example(
    changed: bool,
    disabled: bool,
    on_change: impl Fn(&bool, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let title = if changed { "Undo" } else { "Publish" };
    Button::new("publish", kiln::l10n::Text::verbatim(title))
        .variant(kiln::ui::ButtonVariant::Primary)
        .disabled(disabled)
        .on_click(move |_, window, cx| on_change(&!changed, window, cx))
}
