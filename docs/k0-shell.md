# K0 decision · Starting a small application

**Decision.** Keep the existing crate boundaries and choose the runtime path explicitly. Recommend `kiln::app(...).root(...)` for a single-purpose window. Keep the normal workspace builder for an app that needs panes. Use `restore_layout(false)` to turn off layout persistence in a workspace. Choosing a custom root already skips layout persistence.

The distinction matters to a calculator. An otherwise empty `.workspace(...)` still creates the first pane, focus rules, modal layer, status bar and item-close handling. Removing saved layouts cannot prevent that initialization. A [custom root](../crates/kiln/examples/converter.rs) can do without these objects while retaining platform chrome, keyboard dispatch, prompts and live appearance.

## Runtime evidence

[Probe source](../crates/kiln/examples/shell_probe/main.rs) and [runner](../crates/kiln/examples/shell_probe/run.py) compare one 680 × 420 logical-pixel window, the same app identity, no documents, no user content, no declared settings or plugins, and fresh config and state directories each time. The app checks its actual root type, empty item state, window count, startup diagnostics, app ID and keymap. Each row below uses five new processes. Alternate the launch order each repeat.

- [Main pair](../crates/kiln/examples/shell_probe/linux-shell.jsonl) — custom root with a blank GPUI view and an empty workspace, both with layout restoration disabled. Sample process counters after two seconds of settling and again after 30 idle seconds.
- [Controls](../crates/kiln/examples/shell_probe/linux-controls.jsonl) — a blank root with an already-closed config channel and a workspace with layout restoration enabled. Use the same startup checks with a short one-second idle interval. These controls isolate service registration. Their CPU totals cover a different period.

| Mode | Start ms | RSS MiB | Idle CPU ms | Threads | Open descriptors | Watch marks | State files |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| root | 233.09 | 179.2 | 100 | 46 | 27 | 1 | 0 |
| workspace | 304.60 | 179.3 | 140 | 46 | 27 | 1 | 0 |
| no-watch | 313.71 | 178.9 | 0 | 44 | 24 | 0 | 0 |
| layout | 282.76 | 179.1 | 10 | 46 | 28 | 1 | 3 |

The median paired workspace-minus-root start difference was +29.45 ms. Individual differences ranged from −37.20 to +124.00 ms. The sign changed across pairs on this shared host. No stable startup penalty can be inferred. Compare each launch with its partner before taking the median. Subtracting the two marginal medians gives a different result.

The main pair had the same observed thread, descriptor and watch counts. Among these processes, removing config watching on the custom root coincided with two fewer threads and three fewer open descriptors. Enabling layout restoration in the empty workspace added one descriptor and three state files. These are useful controls for service ownership, with insufficient evidence for a startup or idle advantage from disabling live reload.

Start is the median elapsed time inside `AppBuilder::start` including window creation. The trace separates GPUI setup before the callback from builder configuration and start. Do not interpret configuration time as file loading time. The files are loaded inside start. It excludes process loading before `main`, physical input, presentation and shutdown. RSS is median end-of-period `VmRSS`. Kernel memory counters are approximate. The raw `peak_kib` field is sampled `VmHWM`, which decreased between samples in at least one run. Do not infer a lifetime peak or retained bytes from these snapshots. CPU is the median change in user plus system ticks for the process at 100 ticks/s. Thread, descriptor, inotify mark and file counts show end-of-period ranges. Voluntary switches reflect only the main thread.

### Where the costs come from

1. [AppBuilder](../crates/kiln/src/app_builder.rs) resolves contributions and calls [init](../crates/kiln/src/setup.rs) before choosing the root. Both routes install menus, text field bindings, theme and the keymap. Both call [shell initialization](../crates/kiln-shell/src/lib.rs) for close handling and the platform prompt fallback. This explains why dropping panes alone leaves configuration and reload support.
2. [Root](../crates/kiln-shell/src/root.rs) wraps the application view. [Workspace](../crates/kiln-shell/src/workspace.rs) calls `item_panes` and constructs a [Shell](../crates/kiln-shell/src/shell.rs). Turning layout restoration on adds a layout store and state files including locks. The runner samples all regular files beneath its private state directory while the window is open. It terminates the process after the second sample. Persistence on graceful close is exercised by [workspace tests](../crates/kiln/tests/app_workspace.rs).
3. [ConfigService](../crates/kiln-platform/src/config.rs) normally watches the directory containing keymap and theme files. The runner matches the inotify watch against the private config directory’s inode at both snapshots. Two watched file paths in the same directory can share one kernel mark. The `no-watch` case supplies its own closed batch channel via `Config::watch_with`, retaining initial configuration and losing live updates. This is an experimental control, not a recommended app default.

## Dependency decision and compatibility

On this Linux target the [facade](../crates/kiln/Cargo.toml) includes kiln-shell as an unconditional normal dependency even with `--no-default-features`. Comparing unique normal package sets for kiln-shell and kiln-ui yields one additional package, kiln-shell itself. The facade also brings the application builder, GPUI platform backends, registration and other dependencies. A direct kiln-ui build alone is not a runnable comparison for an app using that setup.

A new shell feature would introduce a second API surface, conditional defaults and another compatibility matrix. The custom root path already avoids workspace construction. No feature or migration is justified by these data. Revisit if a minimal, separately linked consumer demonstrates a repeatable build, startup or idle cost attributable to unused features. If watcher resources matter for a measured use case, investigate a documented configuration choice independently of the workspace. Preserve current live reload by default.

## Reproduction

Linux x86_64, Ubuntu 26.04, Ryzen 9 5900X, Rust 1.98.1, development profile without debug information, Xvfb and lavapipe. The recorded affinity was logical CPUs 9–11 and 21–23. Other workloads shared the host. Choose an available CPU set when reproducing. Use an isolated X display and a host where the runner can read its children's procfs counters. Run at the repository root.

```sh
export CARGO_PROFILE_DEV_DEBUG=0
cargo build --locked -p kiln --example shell_probe
cargo test --locked -p kiln --test app_builder --test app_workspace
cargo clippy --locked -p kiln --example shell_probe --no-deps -- -D warnings
probe=crates/kiln/examples/shell_probe
run_shell_probe() {
    env -u WAYLAND_DISPLAY VK_DRIVER_FILES=/usr/share/vulkan/icd.d/lvp_icd.json \
        taskset -c 9-11,21-23 xvfb-run -a -s '-screen 0 1280x800x24' \
        python3 "$probe/run.py" target/debug/examples/shell_probe \
        --profile dev-debug0 --revision "$(git rev-parse HEAD)" "$@"
}
run_shell_probe --repeats 5 --idle 30 >target/linux-shell.jsonl
run_shell_probe --repeats 5 --idle 1 --modes no-watch layout >target/linux-controls.jsonl
python3 "$probe/summarize.py" target/linux-shell.jsonl target/linux-controls.jsonl

cargo tree --locked -p kiln --no-default-features -e normal --depth 1 --format '{p} [{f}]'
for package in kiln-ui kiln-shell; do
    cargo tree --locked -p "$package" --no-default-features -e normal --prefix none \
        --format '{p}' | sed 's/ (\*)$//' | sort -u >"target/$package.txt"
done
comm -23 target/kiln-shell.txt target/kiln-ui.txt
```

All 20 builder and workspace integration tests passed. This check complements the [paint workloads](k0-workloads.md). macOS, physical input/display timing and hardware A/V remain unverified.
