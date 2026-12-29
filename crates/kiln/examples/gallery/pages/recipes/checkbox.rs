// SPDX-License-Identifier: Apache-2.0

use kiln::{
    gpui::{App, IntoElement, Window},
    ui::Checkbox,
};

pub(crate) fn example(
    changed: bool,
    disabled: bool,
    on_change: impl Fn(&bool, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    Checkbox::new("line-numbers")
        .label("Line numbers")
        .checked(changed)
        .disabled(disabled)
        .on_change(on_change)
}
