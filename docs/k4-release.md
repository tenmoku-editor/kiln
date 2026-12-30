# K4.2 · Kiln Git release for Linux

Use [e36b1b5](https://github.com/tenmoku-editor/kiln/commit/e36b1b54c40516749d29f095c7d02a6f816a20eb) for the Linux release. An application on the tested starting revision can update its Kiln pin and lockfile without editing its Rust code or adopting any examples. The workspace version remains 0.4.0 and the [Kiln facade](../crates/kiln/Cargo.toml) disables registry publishing. The full Git revision identifies this release.

| Role | Revision |
| --- | --- |
| Linux release | `e36b1b54c40516749d29f095c7d02a6f816a20eb` |
| Tested starting point and rollback | `79e5d76e7f5bfabc0f846ade5805a998ce0078ab` |
| Upgrade runner and optional CPU pacing example | `770396fb37007e97a16d3ca9684cf44f52462aba` |

Both the starting point and the release include the opt-in shell background policy for opaque hosts. The release adds Gallery diagnostics, precision entry, a virtualized data view, linked comparisons and compatibility tests. All changes are confined to examples, tests, scripts and documentation. The framework sources, build scripts, manifests, toolchain and workspace lockfile are identical. Verify the comparison in a Kiln checkout with both revisions available.

~~~sh
git diff --exit-code 79e5d76e7f5bfabc0f846ade5805a998ce0078ab e36b1b54c40516749d29f095c7d02a6f816a20eb \
  -- crates ':!crates/*/examples/**' ':!crates/*/tests/**' Cargo.toml Cargo.lock rust-toolchain.toml
~~~

## Upgrade an existing application

Keep a copy of the last working application manifest and lockfile together. In the application's existing dependency table, change only the Kiln revision. Preserve any enabled features. A workspace can put the pin in its shared dependency table.

~~~toml
[dependencies]
kiln = { git = "https://github.com/tenmoku-editor/kiln.git", rev = "e36b1b54c40516749d29f095c7d02a6f816a20eb" }
~~~

The [toolchain](../rust-toolchain.toml) is Rust 1.98.1, edition 2024 with a declared minimum of Rust 1.98. The [workspace](../Cargo.toml) pins gpui-pre, gpui-pre-platform and gpui-pre-shared-string to 0.3.9. Prefer `kiln::gpui` for public GPUI types. Applications that also depend directly on sibling Kiln crates must keep those crates on the same Git source and revision to avoid duplicate type identities. See the [Linux build prerequisites](../README.md#building-and-testing).

From the application root, update the Kiln dependency. Review the manifest and lockfile together before committing them. In the tested consumer, only the Git source changed for the eight Kiln packages. Investigate any unexpected registry changes or mixed Kiln revisions. Keep the application's own lockfile.

~~~sh
cargo update -p kiln
git diff -- Cargo.toml Cargo.lock
cargo check --locked --workspace --all-targets
cargo tree --locked --workspace -d
cargo test --locked --workspace
~~~

Moving from `79e5d76` to `e36b1b5` requires no source migration, theme conversion, settings reset, layout rewrite or shortcut remapping. Try the application's existing window, custom palette, keyboard commands and a saved layout before adopting any new UI. For older starting points, review [control defaults and overrides](k1.md) and exercise the application's persisted state separately. Compatibility was verified for this starting point only.

## Rehearse both directions

Run the [upgrade runner](../scripts/check_kiln_upgrade.py) from the `770396f` Kiln checkout with both earlier commits available. It requires Python 3.11 or newer, the pinned toolchain and a populated Cargo registry cache. An absolute `CARGO_TARGET_DIR` can reuse existing artifacts. The scratch directory retains a local Git mirror, a standalone application and all three manifest and lockfile snapshots.

~~~sh
scratch=$(mktemp -d)
CARGO_PROFILE_DEV_DEBUG=0 python3 scripts/check_kiln_upgrade.py "$scratch"
cat "$scratch/report.json"
diff -u "$scratch/Cargo.before.toml" "$scratch/Cargo.upgrade.toml" || test "$?" = 1
cmp "$scratch/Cargo.before.lock" "$scratch/Cargo.rollback.lock"
~~~

The [headless consumer](../scripts/kiln_upgrade_consumer.rs) enables Kiln's `test-support` feature at all three stages. It dispatches the same command directly, by shortcut and through a menu, checking the result after each action. The runner uses a local Git URL and cached dependencies. This exercises Cargo revision selection independently of GitHub connectivity and native display tests.

## Optional examples

Run these from the root of the `e36b1b5` Kiln checkout. Copying examples into an application is a separate decision. The application owns conversion rules, undo, sparse updates and linked navigation.

| Example | Command |
| --- | --- |
| [Gallery controls and playground](k2.md) | `cargo run --locked -p kiln --example gallery` |
| [Precision entry and validation](k3-precision.md) | `cargo run --locked -p kiln --example precision` |
| [Hand-composed counterpart](k3-consumer.md) | `cargo run --locked -p kiln --example precision_manual` |
| [Virtual list and drawing surface](k3-data.md) | `cargo run --locked -p kiln --example field_observations` |
| [Linked maps](k3-comparison.md) | `cargo run --locked -p kiln --example comparison -- --map` |

The [interactive jobs example at 770396f](https://github.com/tenmoku-editor/kiln/blob/770396fb37007e97a16d3ca9684cf44f52462aba/docs/k4-input.md) is a separate experiment. Run `cargo run --locked --release -p kiln --example interactive_jobs` from that checkout. It trades background throughput for faster keyboard feedback when the application owns the workers. The release leaves scheduling unchanged.

## Evidence and limits

The [Linux Git rehearsal](evidence/k4/upgrade.json) passed the command, keyboard and menu test at all three stages using identical consumer source. Eight Kiln packages switched revisions. Registry dependencies stayed unchanged and rollback restored the original lockfile byte for byte.

The [Linux qualification report](k4-linux.md) covers the historical keymap, menu, theme and layout fixtures, X11 input and nested Wayland. The [standalone composition exercise](k3-consumer.md) built five binaries and passed 13 tests. The manual control and the recipe rendered identical pixels in 14 tested states. That exercise used a path dependency.

On the tested Linux host all six paint workloads cleared their baseline alerts. The converter's median trial p95 for keypress to changed pixels was 13.328 ms after the test load subsided and 28.567 ms when sharing cores with tests. Virtual displays cannot establish hardware presentation latency.

AT-SPI exposed the expected names and status changes. Screen-reader speech, mixed-DPI monitor transitions and input methods remain unverified. Native macOS and physical A/V verification are deferred. Windows remains unqualified here.

## Roll back

Restore the application's previous Kiln pin and matching Cargo.lock together, then repeat the locked build and tests. For this comparison the earlier revision is [79e5d76](https://github.com/tenmoku-editor/kiln/commit/79e5d76e7f5bfabc0f846ade5805a998ce0078ab). Reopen the same saved layout and verify commands and colors. Leave user files intact. Revert copied recipes separately if they are part of the change, since pinning an older library leaves application-owned source untouched.
