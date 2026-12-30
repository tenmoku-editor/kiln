// SPDX-License-Identifier: Apache-2.0

#[cfg(test)]
mod tests {
    use kiln::{
        gpui::{self, App, TestAppContext},
        testing::TestApp,
    };

    mod notes {
        kiln::commands!(
            notes,
            [
                /// Add Note
                AddNote,
            ]
        );
    }

    #[derive(Default)]
    struct NoteCount(usize);

    impl gpui::Global for NoteCount {}

    #[gpui::test]
    fn public_app_command_keyboard_and_menu(cx: &mut TestAppContext) {
        let builder = kiln::app("dev.kiln.UpgradeConsumer", "Upgrade Consumer")
            .workspace(|_, _, _| {})
            .commands(|cx| {
                notes::register(cx);
                cx.on_action(|_: &notes::AddNote, cx: &mut App| {
                    cx.default_global::<NoteCount>().0 += 1;
                });
            })
            .keymap(
                "keymap.toml",
                "[[bindings]]\nkeys = \"secondary-n\"\ncommand = \"notes.add_note\"\n",
            )
            .menus(
                "menus.toml",
                "[[menus]]\nname = \"Notes\"\n[[menus.items]]\ntitle = \"Add Note\"\ncommand = \"notes.add_note\"\n",
            );
        let mut app = TestApp::open(builder, cx);
        app.run_command("notes.add_note");
        assert_eq!(app.cx().read(|cx| cx.global::<NoteCount>().0), 1);
        app.press("secondary-n");
        assert_eq!(app.cx().read(|cx| cx.global::<NoteCount>().0), 2);
        app.menu("Notes", "Add Note");
        assert_eq!(app.cx().read(|cx| cx.global::<NoteCount>().0), 3);
    }
}
