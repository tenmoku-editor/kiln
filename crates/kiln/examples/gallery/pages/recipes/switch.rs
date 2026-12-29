// SPDX-License-Identifier: Apache-2.0

use kiln::{
    gpui::{App, ElementId, IntoElement, Window},
    ui::Switch,
};

pub(crate) fn example(
    id: impl Into<ElementId>,
    locale: &str,
    changed: bool,
    disabled: bool,
    on_change: impl Fn(&bool, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    Switch::new(id)
        .label(if locale == "de-DE" {
            "Automatisch speichern"
        } else {
            "Autosave"
        })
        .on(changed)
        .disabled(disabled)
        .on_change(on_change)
}
