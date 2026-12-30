# K4.2 · Kiln Git upgrade candidate

This draft covers the [Linux-qualified checkpoint](https://github.com/tenmoku-editor/kiln/commit/e36b1b54c40516749d29f095c7d02a6f816a20eb). The workspace version remains 0.4.0. The [Kiln facade](../crates/kiln/Cargo.toml) has publishing disabled. Use the full Git revision to reproduce this candidate. A release tag and general platform sign-off remain open.

| Role | Revision |
| --- | --- |
| Candidate | `e36b1b54c40516749d29f095c7d02a6f816a20eb` |
| Rollback for this comparison | `79e5d76e7f5bfabc0f846ade5805a998ce0078ab` |

The rollback revision includes the last shell change in this range, the opt-in background policy for opaque hosts. From there to the candidate only examples, tests, scripts and documentation changed. The framework sources, build scripts, manifests, toolchain and dependency lock are identical. Verify in a Kiln checkout with both revisions available.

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

From the application root, let Cargo resolve the changed source once. Review the resulting lockfile for a single Kiln revision across the dependency graph and unexpected third-party churn. Keep the application's own lockfile.

~~~sh
cargo check --workspace --all-targets
git diff -- Cargo.toml Cargo.lock
cargo tree --locked --workspace -d
cargo test --locked --workspace
~~~

For the revision pair above no source changes, theme conversion, settings reset, layout rewrite or shortcut remapping are required. Try the application's existing window, custom palette, keyboard commands and a saved layout before adopting any new UI. For older starting points, review [control defaults and overrides](k1.md) and exercise the application's persisted state separately. The compatibility claim here is limited to the pair in the table.

## Rehearse both directions

From a Kiln checkout containing both Git objects and the [upgrade runner](../scripts/check_kiln_upgrade.py), use an empty scratch directory. The local Git mirror exercises Cargo revision selection without contacting the remote. Registry dependencies need to be cached. An absolute CARGO_TARGET_DIR can reuse existing artifacts.

~~~sh
scratch=$(mktemp -d)
CARGO_PROFILE_DEV_DEBUG=0 python3 scripts/check_kiln_upgrade.py "$scratch"
cat "$scratch/report.json"
~~~

The runner keeps the Rust application unchanged while resolving the older revision, upgrading and rolling back. Check the three manifest and lockfile snapshots, command routing, shortcut and menu behavior, and byte-for-byte restoration of the starting lockfile. This headless check is separate from the display tests below.

## Optional examples

Run these in the candidate Kiln checkout. Copying examples into an application is a separate decision. The application owns conversion rules, undo, sparse updates and linked navigation.

| Example | Command |
| --- | --- |
| [Gallery controls and playground](k2.md) | `cargo run --locked -p kiln --example gallery` |
| [Precision entry and validation](k3-precision.md) | `cargo run --locked -p kiln --example precision` |
| [Hand-composed counterpart](k3-consumer.md) | `cargo run --locked -p kiln --example precision_manual` |
| [Virtual list and drawing surface](k3-data.md) | `cargo run --locked -p kiln --example field_observations` |
| [Linked maps](k3-comparison.md) | `cargo run --locked -p kiln --example comparison -- --map` |

## Evidence and limits

The [Linux Git rehearsal](evidence/k4/upgrade.json) passed the command, keyboard and menu test at all three stages using identical consumer source. Eight Kiln packages switched revisions. Registry dependencies stayed unchanged and rollback restored the original lockfile byte for byte.

The [Linux qualification report](k4-linux.md) covers the historical keymap, menu, theme and layout fixtures, X11 input and nested Wayland. The [standalone composition exercise](k3-consumer.md) built five binaries and passed 13 tests. The manual control and the recipe rendered identical pixels in 14 tested states. That exercise used a path dependency.

The checkpoint's converter median trial p95 was 13.328 ms after the test load subsided and 28.567 ms when sharing cores with tests. Later experiments need their own revision and evidence before inclusion. Native macOS and physical A/V verification are deferred. The tested virtual displays cannot establish hardware presentation latency, and Windows remains unqualified here.

## Roll back

Restore the application's previous Kiln pin and matching Cargo.lock together, then repeat the locked build and tests. For this comparison the earlier revision is [79e5d76](https://github.com/tenmoku-editor/kiln/commit/79e5d76e7f5bfabc0f846ade5805a998ce0078ab). Reopen the same saved layout and verify commands and colors. Leave user files intact. Revert copied recipes separately if they are part of the change, since pinning an older library leaves application-owned source untouched.
