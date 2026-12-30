// SPDX-License-Identifier: Apache-2.0

//! The gallery example's own logic, headless: its keymap and menus load
//! cleanly on every platform, and its typed commands, from an invocation,
//! a key or a button, page through it and switch the theme.

#[path = "../examples/gallery/app.rs"]
mod app;
#[path = "../examples/gallery/commands.rs"]
mod commands;
#[path = "../examples/gallery/pages/mod.rs"]
mod pages;
#[path = "support/platform_keymaps.rs"]
mod platform_keymaps;
#[path = "../examples/gallery/settings.rs"]
mod settings;
#[path = "../examples/gallery/setup.rs"]
mod setup;

use gpui::{AppContext as _, Entity, Focusable as _, Modifiers, TestAppContext, VisualTestContext};
use kiln::{
    command::Invocation,
    core::Os,
    platform::{Capabilities, commands::catalog},
    prelude::*,
    ui::{Appearance, ThemeMode},
};

use app::Gallery;
use pages::Page;

fn init(cx: &mut gpui::App) {
    let diagnostics = kiln::init(cx, setup::config());
    assert_eq!(diagnostics, []);
}

/// The gallery's window, set up as `main` does, its root focused.
fn gallery(cx: &mut TestAppContext) -> (Entity<Gallery>, &mut VisualTestContext) {
    cx.update(init);
    let (gallery, cx) = cx.add_window_view(Gallery::new);
    cx.update(|window, cx| {
        let focus = gallery.focus_handle(cx);
        window.focus(&focus, cx);
    });
    cx.run_until_parked();
    (gallery, cx)
}

fn run(command: &str, cx: &mut VisualTestContext) {
    let invocation = Invocation::of(command).unwrap();
    cx.update(|window, cx| window.run_command(invocation, cx).unwrap());
    cx.run_until_parked();
}

fn page(gallery: &Entity<Gallery>, cx: &mut VisualTestContext) -> Page {
    cx.read(|cx| gallery.read(cx).page())
}

/// `keys` with this platform's `secondary`, in GPUI's spelling.
fn sec(keys: &str) -> String {
    let secondary = if Os::current() == Os::MacOs {
        "cmd"
    } else {
        "ctrl"
    };
    keys.replace("secondary", secondary)
}

#[gpui::test]
fn keymap_and_menus_load_cleanly_on_every_platform(cx: &mut TestAppContext) {
    cx.update(init);
    cx.update(|cx| {
        let catalog = catalog(cx);
        let config = setup::config();
        platform_keymaps::assert_keymaps_agree(
            &config,
            &*catalog,
            &[(
                "alt-backspace",
                "ctrl-backspace",
                "gallery.input_delete_word",
            )],
        );
        for os in [Os::MacOs, Os::Linux, Os::Windows] {
            let (menus, diagnostics) = config.menu_bar_for(os, Some(&*catalog));
            assert_eq!(diagnostics, [], "menus on {os:?}");
            assert_eq!(menus.menus.len(), 3, "menus on {os:?}");
        }
    });
}

#[gpui::test]
fn historical_gallery_settings_theme_and_command_ids_still_work(cx: &mut TestAppContext) {
    // The K0 Gallery tables are copied verbatim from 2bceba9. Tide is the
    // first application theme used in the K1 Gallery comparison (aff47b0).
    let dir = tempfile::tempdir().unwrap();
    let settings_path = dir.path().join("settings.toml");
    let theme_path = dir.path().join("theme.toml");
    std::fs::write(
        &settings_path,
        include_str!("fixtures/k4/gallery-settings.toml"),
    )
    .unwrap();
    std::fs::write(&theme_path, include_str!("fixtures/k4/tide.toml")).unwrap();
    let (_, closed) = kiln::platform::config::batch_channel();
    let config = setup::config()
        .theme_mode(ThemeMode::Dark)
        .settings::<settings::GallerySettings>(Some(settings_path), None)
        .user_theme(theme_path)
        .keymap(
            "keymap.toml",
            include_str!("fixtures/k4/gallery-keymap.toml"),
        )
        .menus("menus.toml", include_str!("fixtures/k4/gallery-menus.toml"))
        .watch_with(closed)
        .fail_fast(true);
    cx.update(|cx| {
        assert!(kiln::init(cx, config).is_empty());
        assert_eq!(
            cx.settings::<settings::GallerySettings>().title,
            "My Gallery"
        );
    });

    let (gallery, cx) = cx.add_window_view(Gallery::new);
    cx.update(|window, cx| window.focus(&gallery.focus_handle(cx), cx));
    draw(cx);
    assert_eq!(page(&gallery, cx), Page::Controls);
    cx.simulate_keystrokes(&sec("secondary-]"));
    assert_eq!(page(&gallery, cx), Page::Text);
    cx.simulate_keystrokes(&sec("secondary-["));
    assert_eq!(page(&gallery, cx), Page::Controls);
    let check_dark = |cx: &mut VisualTestContext| {
        cx.read(|cx| {
            assert_eq!(cx.theme().appearance, Appearance::Dark);
            let palette = &cx.theme().data().tokens;
            assert_eq!(
                palette.get("surface.background").unwrap().to_string(),
                "#13252b"
            );
            assert_eq!(palette.get("accent.base").unwrap().to_string(), "#74d9c5");
        });
    };
    check_dark(cx);
    run("gallery.toggle_theme", cx);
    assert_eq!(cx.read(|cx| cx.theme().appearance), Appearance::Light);
    run("gallery.toggle_theme", cx);
    check_dark(cx);
}

#[gpui::test]
fn page_commands_move_through_the_pages_and_wrap(cx: &mut TestAppContext) {
    let (gallery, cx) = gallery(cx);
    assert_eq!(page(&gallery, cx), Page::Controls);
    run("gallery.next_page", cx);
    run("gallery.next_page", cx);
    assert_eq!(page(&gallery, cx), Page::Lists);
    for _ in 0..3 {
        run("gallery.previous_page", cx);
    }
    let last = Page::ALL[Page::ALL.len() - 1];
    assert_eq!(page(&gallery, cx), last);
    run("gallery.next_page", cx);
    assert_eq!(page(&gallery, cx), Page::Controls);
}

#[gpui::test]
fn keys_from_the_keymap_run_the_page_commands(cx: &mut TestAppContext) {
    let (gallery, cx) = gallery(cx);
    cx.simulate_keystrokes(&sec("secondary-]"));
    assert_eq!(page(&gallery, cx), Page::Text);
    cx.simulate_keystrokes(&sec("secondary-[ secondary-["));
    assert_eq!(page(&gallery, cx), Page::ALL[Page::ALL.len() - 1]);
}

/// Wrapped in a `Root` drawn as on Linux, F10 opens the gallery's menus in
/// the window, and an item chosen with the keys runs in the gallery.
#[gpui::test]
fn f10_opens_the_menus_in_the_window(cx: &mut TestAppContext) {
    cx.update(init);
    // `init` loads the keymap and menus for the host, and the gallery binds
    // F10 everywhere but macOS: load them as on Linux, as the window draws.
    cx.update(|cx| {
        let config = setup::config();
        let catalog = catalog(cx);
        let (keymap, diagnostics) = config.keymap_for(Os::Linux, Some(&*catalog));
        assert_eq!(diagnostics, []);
        let (menus, diagnostics) = config.menu_bar_for(Os::Linux, Some(&*catalog));
        assert_eq!(diagnostics, []);
        kiln::platform::keys::set_keymap(cx, keymap);
        kiln::platform::menus::install(cx, menus);
    });
    let (root, cx) = cx.add_window_view(|window, cx| {
        let gallery = cx.new(|cx| Gallery::new(window, cx));
        kiln::Root::new(gallery, window, cx)
            .capabilities(Capabilities::for_os(Os::Linux))
            .title(setup::APP_NAME)
    });
    let gallery = root.read_with(cx, |root, _| {
        root.content().clone().downcast::<Gallery>().unwrap()
    });
    cx.update(|window, cx| window.focus(&gallery.focus_handle(cx), cx));
    cx.run_until_parked();
    assert!(cx.debug_bounds("menu:Go").is_some());
    cx.simulate_keystrokes("f10 right");
    let open = root.read_with(cx, |root, cx| root.menu_bar().unwrap().read(cx).open_menu());
    assert_eq!(open, Some((1, Some(0))), "Go, Next Page");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert_eq!(page(&gallery, cx), Page::Text);
}

#[gpui::test]
fn toggle_theme_flips_between_dark_and_light(cx: &mut TestAppContext) {
    let (_, cx) = gallery(cx);
    cx.update(|_, cx| cx.set_theme_mode(ThemeMode::Dark));
    run("gallery.toggle_theme", cx);
    assert_eq!(cx.read(|cx| cx.theme().appearance), Appearance::Light);
    run("gallery.toggle_theme", cx);
    assert_eq!(cx.read(|cx| cx.theme().appearance), Appearance::Dark);
}

#[gpui::test]
fn the_header_buttons_run_the_page_commands(cx: &mut TestAppContext) {
    let (gallery, cx) = gallery(cx);
    let click = |selector: &'static str, cx: &mut VisualTestContext| {
        let bounds = cx.debug_bounds(selector).expect(selector);
        cx.simulate_click(bounds.center(), Modifiers::none());
        cx.run_until_parked();
    };
    click("next-page", cx);
    assert_eq!(page(&gallery, cx), Page::Text);
    click("previous-page", cx);
    click("previous-page", cx);
    assert_eq!(page(&gallery, cx), Page::ALL[Page::ALL.len() - 1]);
}

#[gpui::test]
fn the_status_bar_labels_shortcuts_from_the_keymap(cx: &mut TestAppContext) {
    let (_, cx) = gallery(cx);
    let label = cx.update(|_, cx| cx.binding_label(&commands::NextPage::id()));
    let expected = if Os::current() == Os::MacOs {
        "⌘]"
    } else {
        "Ctrl+]"
    };
    assert_eq!(label.as_deref(), Some(expected));
    let quit = cx.update(|_, cx| cx.binding_label(&kiln::app::Quit::id()));
    assert!(quit.is_some(), "app.quit is bound");
}

fn draw(cx: &mut VisualTestContext) {
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.run_until_parked();
}

#[gpui::test]
fn keys_still_work_once_the_focused_page_is_hidden(cx: &mut TestAppContext) {
    let (gallery, cx) = gallery(cx);
    run("gallery.next_page", cx);
    let text = cx
        .read(|cx| gallery.read(cx).page_view(Page::Text))
        .downcast::<pages::TextPage>()
        .unwrap();
    cx.update(|window, cx| {
        let field = text.read(cx).field().focus_handle(cx);
        window.focus(&field, cx);
    });
    draw(cx);

    // The page goes, and its field with it: focus moves to the gallery,
    // so the next key still reaches it.
    cx.simulate_keystrokes(&sec("secondary-]"));
    draw(cx);
    assert_eq!(page(&gallery, cx), Page::Lists);
    cx.update(|window, cx| {
        assert!(gallery.focus_handle(cx).is_focused(window));
    });
    cx.simulate_keystrokes(&sec("secondary-]"));
    assert_eq!(page(&gallery, cx), Page::Layout);
}

#[gpui::test]
fn gallery_density_and_validation_preserve_the_field(cx: &mut TestAppContext) {
    use kiln::ui::{ControlDensity, control_density};
    let (gallery, cx) = gallery(cx);
    run("gallery.next_page", cx);
    let page = cx
        .read(|cx| gallery.read(cx).page_view(Page::Text))
        .downcast::<pages::TextPage>()
        .unwrap();
    let field = page.read_with(cx, |page, _| page.percent_field().clone());
    draw(cx);
    assert!(cx.debug_bounds("opacity-error").is_some());
    cx.update(|window, cx| window.focus(&field.focus_handle(cx), cx));
    cx.simulate_keystrokes(&sec("secondary-a"));
    cx.simulate_input("45");
    draw(cx);
    assert!(cx.debug_bounds("opacity-error").is_none());
    for (selector, density) in [
        ("segment:Compact", ControlDensity::Compact),
        ("segment:Comfortable", ControlDensity::Comfortable),
    ] {
        let point = cx.debug_bounds(selector).unwrap().center();
        cx.simulate_click(point, Modifiers::none());
        draw(cx);
        cx.update(|window, cx| {
            assert_eq!(control_density(cx), density);
            assert_eq!(field.read(cx).value(), "45");
            assert!(field.focus_handle(cx).is_focused(window));
        });
    }
}

#[gpui::test]
fn gallery_popup_preserves_selection_and_restores_keyboard_focus(cx: &mut TestAppContext) {
    use kiln::ui::{ControlDensity, set_control_density};
    let (gallery, cx) = gallery(cx);
    cx.update(|window, cx| {
        window.activate_window();
        gallery.update(cx, |gallery, cx| gallery.show(Page::Prompts, window, cx));
    });
    let page = cx
        .read(|cx| gallery.read(cx).page_view(Page::Prompts))
        .downcast::<pages::PromptsPage>()
        .unwrap();
    draw(cx);
    let opener = cx.debug_bounds("frequency").unwrap().center();
    cx.simulate_click(opener, Modifiers::none());
    draw(cx);
    assert!(cx.debug_bounds("repeat-popup").is_some());
    cx.update(|_, cx| set_control_density(cx, ControlDensity::Compact));
    draw(cx);
    let enter = |cx: &mut VisualTestContext| {
        cx.simulate_keystrokes("enter");
        cx.simulate_event(gpui::KeyUpEvent {
            keystroke: gpui::Keystroke::parse("enter").unwrap(),
        });
    };
    cx.simulate_keystrokes("end");
    enter(cx);
    draw(cx);
    assert_eq!(
        page.read_with(cx, |page, _| page.frequency()),
        "Every Monday"
    );
    assert!(cx.debug_bounds("repeat-popup").is_none());
    enter(cx);
    draw(cx);
    assert!(cx.debug_bounds("repeat-popup").is_some());
    cx.simulate_keystrokes("home escape");
    draw(cx);
    assert_eq!(
        page.read_with(cx, |page, _| page.frequency()),
        "Every Monday"
    );
    assert!(cx.debug_bounds("repeat-popup").is_none());
    let opener = cx.debug_bounds("frequency").unwrap().center();
    cx.simulate_click(opener, Modifiers::none());
    draw(cx);
    assert!(cx.debug_bounds("repeat-popup").is_some());
    cx.simulate_click(opener, Modifiers::none());
    draw(cx);
    assert!(cx.debug_bounds("repeat-popup").is_none());
}

#[gpui::test]
fn find_recipe_filters_cycles_and_recovers_from_no_matches(cx: &mut TestAppContext) {
    let (gallery, cx) = gallery(cx);
    cx.simulate_keystrokes(&sec("secondary-f"));
    draw(cx);
    assert_eq!(page(&gallery, cx), Page::Recipes);
    cx.simulate_input("  TOggle  space ");
    draw(cx);
    assert!(cx.debug_bounds("recipe:Button").is_none());
    assert!(cx.debug_bounds("preview:Checkbox:0").is_some());
    cx.simulate_keystrokes("enter");
    draw(cx);
    assert!(cx.debug_bounds("preview:Switch:0").is_some());
    cx.simulate_keystrokes("enter");
    draw(cx);
    assert!(cx.debug_bounds("preview:Checkbox:0").is_some());

    cx.simulate_input("nonsense");
    cx.simulate_keystrokes("enter");
    draw(cx);
    assert!(cx.debug_bounds("no-recipes").is_some());
    assert!(cx.debug_bounds("recipe-copy").is_none());
    assert!(cx.debug_bounds("preview:Checkbox:0").is_none());

    cx.simulate_keystrokes(&sec("secondary-a"));
    cx.simulate_input("arrow keys");
    draw(cx);
    assert!(cx.debug_bounds("preview:SegmentedControl:0").is_some());
    cx.simulate_keystrokes(&sec("secondary-]"));
    draw(cx);
    assert_eq!(page(&gallery, cx), Page::Controls);
    run("gallery.find_recipe", cx);
    draw(cx);
    assert!(cx.debug_bounds("preview:SegmentedControl:0").is_some());
    assert!(cx.debug_bounds("recipe:Button").is_none());
    // Invoking Find again selects the retained query for replacement.
    cx.simulate_input("line numbers");
    draw(cx);
    assert!(cx.debug_bounds("preview:Checkbox:0").is_some());
}

#[gpui::test]
fn recipe_keys_reach_the_live_control_and_skip_it_when_disabled(cx: &mut TestAppContext) {
    let (_, cx) = gallery(cx);
    run("gallery.find_recipe", cx);
    draw(cx);
    cx.simulate_input("autosave");
    draw(cx);
    // Search, sole match, state selector, live switch.
    cx.simulate_keystrokes("tab tab tab space");
    cx.simulate_event(gpui::KeyUpEvent {
        keystroke: gpui::Keystroke::parse("space").unwrap(),
    });
    draw(cx);
    assert!(cx.debug_bounds("preview:Switch:1").is_some());
    cx.simulate_keystrokes("shift-tab end");
    draw(cx);
    let disabled = cx.debug_bounds("preview:Switch:2").unwrap();
    cx.simulate_keystrokes("tab enter");
    cx.simulate_event(gpui::KeyUpEvent {
        keystroke: gpui::Keystroke::parse("enter").unwrap(),
    });
    draw(cx);
    assert!(
        cx.debug_bounds("recipe-code").is_some(),
        "Tab skipped the disabled switch and reached View source"
    );
    cx.simulate_click(disabled.center(), Modifiers::none());
    draw(cx);
    assert!(cx.debug_bounds("preview:Switch:2").is_some());
}

#[gpui::test]
fn selecting_a_recipe_resets_the_preview_and_closes_source(cx: &mut TestAppContext) {
    let (_, cx) = gallery(cx);
    run("gallery.find_recipe", cx);
    draw(cx);
    let click = |selector: &'static str, cx: &mut VisualTestContext| {
        let bounds = cx.debug_bounds(selector).expect(selector);
        cx.simulate_click(bounds.center(), Modifiers::none());
        draw(cx);
    };
    click("preview:Button:0", cx);
    assert!(cx.debug_bounds("preview:Button:1").is_some());
    click("recipe-source", cx);
    assert!(cx.debug_bounds("recipe-code").is_some());
    click("recipe:SegmentedControl", cx);
    assert!(cx.debug_bounds("recipe-code").is_none());
    assert!(cx.debug_bounds("preview:SegmentedControl:0").is_some());
    click("segment:Team", cx);
    assert!(cx.debug_bounds("preview:SegmentedControl:1").is_some());
}

#[gpui::test]
fn find_and_copy_every_recipe_with_the_keyboard(cx: &mut TestAppContext) {
    let (_, cx) = gallery(cx);
    for (query, selected, source) in [
        (
            "publish",
            "preview:Button:0",
            include_str!("../examples/gallery/pages/recipes/button.rs"),
        ),
        (
            "line numbers",
            "preview:Checkbox:0",
            include_str!("../examples/gallery/pages/recipes/checkbox.rs"),
        ),
        (
            "autosave",
            "preview:Switch:0",
            include_str!("../examples/gallery/pages/recipes/switch.rs"),
        ),
        (
            "arrow keys",
            "preview:SegmentedControl:0",
            include_str!("../examples/gallery/pages/recipes/segmented.rs"),
        ),
    ] {
        cx.simulate_keystrokes(&sec("secondary-f"));
        draw(cx);
        cx.simulate_input(query);
        draw(cx);
        assert!(cx.debug_bounds(selected).is_some(), "{query}");
        // Search, sole result, state selector, live control, filename, copy.
        cx.simulate_keystrokes("tab tab tab tab tab enter");
        cx.simulate_event(gpui::KeyUpEvent {
            keystroke: gpui::Keystroke::parse("enter").unwrap(),
        });
        draw(cx);
        assert_eq!(
            cx.read_from_clipboard()
                .and_then(|item| item.text())
                .as_deref(),
            Some(source),
            "{query}",
        );
    }
}

fn click_recipe(selector: &'static str, cx: &mut VisualTestContext) {
    let bounds = cx.debug_bounds(selector).expect(selector);
    cx.simulate_click(bounds.center(), Modifiers::none());
    draw(cx);
}

#[gpui::test]
fn playground_changes_geometry_and_language_without_losing_state(cx: &mut TestAppContext) {
    use kiln::ui::{ControlDensity, control_density};
    let (_, cx) = gallery(cx);
    run("gallery.find_recipe", cx);
    draw(cx);
    let initial = cx.debug_bounds("preview:Button:0").unwrap();
    click_recipe("segment:Deutsch", cx);
    let german = cx.debug_bounds("preview:Button:0").unwrap();
    assert!(german.size.width > initial.size.width);
    click_recipe("preview:Button:0", cx);
    click_recipe("segment:Compact", cx);
    assert_eq!(cx.read(control_density), ControlDensity::Compact);
    let compact = cx.debug_bounds("preview:Button:1").unwrap();
    assert!(compact.size.height < initial.size.height);
    click_recipe("segment:Light", cx);
    assert_eq!(cx.read(|cx| cx.theme().appearance), Appearance::Light);
    run("gallery.toggle_theme", cx);
    assert_eq!(cx.read(|cx| cx.theme().appearance), Appearance::Dark);
    click_recipe("segment:Comfortable", cx);
    let comfy = cx.debug_bounds("preview:Button:1").unwrap();
    assert_eq!(comfy.size.height, initial.size.height);
    click_recipe("recipe:SegmentedControl", cx);
    assert!(cx.debug_bounds("segment:Dich").is_some());
    click_recipe("segment:English", cx);
    assert!(cx.debug_bounds("segment:You").is_some());
}

#[gpui::test]
fn playground_focus_targets_each_live_recipe(cx: &mut TestAppContext) {
    let (_, cx) = gallery(cx);
    run("gallery.find_recipe", cx);
    draw(cx);
    for (recipe, key, changed) in [
        ("recipe:Button", "enter", "preview:Button:1"),
        ("recipe:Checkbox", "space", "preview:Checkbox:1"),
        ("recipe:Switch", "space", "preview:Switch:1"),
        (
            "recipe:SegmentedControl",
            "right",
            "preview:SegmentedControl:1",
        ),
    ] {
        click_recipe(recipe, cx);
        click_recipe("focus-example", cx);
        cx.simulate_keystrokes(key);
        cx.simulate_event(gpui::KeyUpEvent {
            keystroke: gpui::Keystroke::parse(key).unwrap(),
        });
        draw(cx);
        assert!(cx.debug_bounds(changed).is_some(), "{recipe}");
        assert!(cx.debug_bounds("focus-ring").is_some());
        click_recipe("segment:Disabled", cx);
        assert!(cx.debug_bounds("focus-ring").is_none());
        // Disabling the focused example hands the keyboard back to View source.
        cx.simulate_keystrokes("enter");
        cx.simulate_event(gpui::KeyUpEvent {
            keystroke: gpui::Keystroke::parse("enter").unwrap(),
        });
        draw(cx);
        assert!(cx.debug_bounds("recipe-code").is_some(), "{recipe}");
        click_recipe("focus-example", cx);
        assert!(cx.debug_bounds("focus-ring").is_none());
    }
}

#[gpui::test]
fn playground_replay_is_bounded_and_respects_system_motion(cx: &mut TestAppContext) {
    use kiln::ui::{MOTION_MAX, motion_enabled, take_tween_frames};
    let (_, cx) = gallery(cx);
    run("gallery.find_recipe", cx);
    draw(cx);
    click_recipe("segment:Reduced", cx);
    assert!(!cx.read(motion_enabled));
    take_tween_frames();
    click_recipe("replay", cx);
    assert!(!take_tween_frames().frames.iter().any(|frame| frame.running));
    click_recipe("segment:Standard", cx);
    assert!(cx.read(motion_enabled));
    click_recipe("replay", cx);
    assert!(take_tween_frames().frames.iter().any(|frame| frame.running));
    cx.executor().advance_clock(MOTION_MAX);
    cx.update(|window, cx| window.simulate_next_frame(cx));
    draw(cx);
    assert!(!take_tween_frames().frames.last().unwrap().running);
    cx.update(|_, cx| cx.set_reduce_motion(true));
    draw(cx);
    click_recipe("segment:Standard", cx);
    assert!(!cx.read(motion_enabled));
    click_recipe("replay", cx);
    assert!(!take_tween_frames().frames.iter().any(|frame| frame.running));
}

/// Exercise the real recorder on the Gallery thread. Linux kernels without
/// scheduler statistics still record paints and report null for wakeups.
#[gpui::test]
fn gallery_records_thread_wakeups_and_paints(cx: &mut TestAppContext) {
    cx.update(app::diagnostics::install);
    let (_, window) = gallery(cx);
    draw(window);
    let (painted, before) = window.read(app::diagnostics::sample);
    for _ in 0..4 {
        std::thread::sleep(std::time::Duration::from_millis(10));
        run("gallery.toggle_theme", window);
        draw(window);
    }
    let (total, after) = window.read(app::diagnostics::sample);
    assert!(total >= painted + 4);
    if let (Some(start), Some(stop)) = (before, after) {
        assert!(stop >= start + 4);
    } else {
        assert!(
            std::env::var_os("KILN_REQUIRE_WAKEUPS").is_none(),
            "This check needs a kernel exposing the per-thread wakeup counter"
        );
    }
    cx.quit();
}
