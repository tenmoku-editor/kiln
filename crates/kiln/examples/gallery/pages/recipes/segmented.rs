// SPDX-License-Identifier: Apache-2.0

use kiln::{
    gpui::{App, ElementId, IntoElement, Window},
    ui::SegmentedControl,
};

pub(crate) fn example(
    id: impl Into<ElementId>,
    locale: &str,
    changed: bool,
    disabled: bool,
    on_change: impl Fn(&bool, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let (title, labels) = match locale {
        "de-DE" => ("Einstellungen für", ["Dich", "Team"]),
        _ => ("Settings scope", ["You", "Team"]),
    };
    SegmentedControl::new(id, title)
        .segments(labels)
        .selected(usize::from(changed))
        .disabled(disabled)
        .on_change(move |index, window, cx| on_change(&(*index == 1), window, cx))
}
