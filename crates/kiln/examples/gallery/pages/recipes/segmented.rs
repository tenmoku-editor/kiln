// SPDX-License-Identifier: Apache-2.0

use kiln::{
    gpui::{App, IntoElement, Window},
    ui::SegmentedControl,
};

pub(crate) fn example(
    changed: bool,
    disabled: bool,
    on_change: impl Fn(&bool, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    SegmentedControl::new("scope", "Settings scope")
        .segments(["You", "Team"])
        .selected(usize::from(changed))
        .disabled(disabled)
        .on_change(move |index, window, cx| on_change(&(*index == 1), window, cx))
}
