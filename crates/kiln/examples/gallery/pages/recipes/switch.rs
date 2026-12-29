// SPDX-License-Identifier: Apache-2.0

use kiln::{
    gpui::{App, IntoElement, Window},
    ui::Switch,
};

pub(crate) fn example(
    changed: bool,
    disabled: bool,
    on_change: impl Fn(&bool, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    Switch::new("autosave")
        .label("Autosave")
        .on(changed)
        .disabled(disabled)
        .on_change(on_change)
}
