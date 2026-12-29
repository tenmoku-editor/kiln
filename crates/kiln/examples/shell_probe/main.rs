// SPDX-License-Identifier: Apache-2.0

//! Measure custom-root and empty-workspace startup from the same binary.
//! See docs/k0-shell.md and the Linux runner alongside this file.

use std::{env, io::Write as _, time::Instant};

use kiln::{
    AppInfo, Root,
    gpui::{
        App, AppContext as _, Context, IntoElement, Render, Styled as _, Window, div, px, size,
    },
    platform::config::{batch_channel, keymap_store},
    shell::Workspace,
};

struct Blank;

impl Render for Blank {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full()
    }
}

fn main() {
    let main_start = Instant::now();
    let mode = env::args().nth(1).expect("expected shell probe mode");
    kiln::application().run(move |cx: &mut App| {
        let setup_start = Instant::now();
        let mut builder = kiln::app("dev.kiln.ShellProbe", "Shell Probe")
            .short_name("kiln-shell-probe")
            .window(|spec| spec.size(size(px(680.), px(420.))))
            .restore_layout(mode == "layout");
        let wants_root = matches!(mode.as_str(), "root" | "no-watch");
        if mode == "no-watch" {
            // Provide an already-closed config channel instead of starting a file watcher.
            let (_, batches) = batch_channel();
            builder = builder.config(move |config| config.watch_with(batches));
        }
        builder = match mode.as_str() {
            "root" | "no-watch" => builder.root(|_, cx| cx.new(|_| Blank).into()),
            "workspace" | "layout" => builder.workspace(|_, _, _| {}),
            _ => panic!("expected root, workspace, layout or no-watch"),
        };
        let start = Instant::now();
        let app = builder.start(cx);
        let ready = Instant::now();
        assert_eq!(app.windows.len(), 1);
        assert!(app.diagnostics.is_empty(), "{:?}", app.diagnostics);
        assert_eq!(app.window.root::<Root>(cx).is_some(), wants_root);
        let workspace = app.window.root::<Workspace>(cx);
        assert_eq!(workspace.is_some(), !wants_root);
        if let Some(workspace) = &workspace {
            assert!(workspace.read(cx).active_item(cx).is_none());
        }
        assert!(keymap_store(cx).is_some());
        assert_eq!(cx.global::<AppInfo>().id, "dev.kiln.ShellProbe");
        let event = serde_json::json!({
            "mode": mode,
            "main_to_setup_us": (setup_start-main_start).as_micros(),
            "configure_us": (start-setup_start).as_micros(),
            "start_us": (ready-start).as_micros(),
            "main_to_start_return_us": (ready-main_start).as_micros(),
            "workspace": workspace.is_some(),
        });
        cx.activate(true);
        println!("{event}");
        std::io::stdout().flush().expect("write startup data");
    });
}
