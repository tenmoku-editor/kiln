// SPDX-License-Identifier: Apache-2.0

use kiln::{
    gpui::{App, ElementId, IntoElement, Window},
    ui::Checkbox,
};

pub(crate) fn example(
    id: impl Into<ElementId>,
    locale: &str,
    changed: bool,
    disabled: bool,
    on_change: impl Fn(&bool, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    Checkbox::new(id)
        .label(if locale == "de-DE" {
            "Zeilennummern"
        } else {
            "Line numbers"
        })
        .checked(changed)
        .disabled(disabled)
        .on_change(on_change)
}
