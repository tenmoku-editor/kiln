# Kiln architecture and extension policy

This document translates the [product vision](vision.md) into design decisions for future changes. The [framework design](framework.md) describes the current implementation and the [command model](command-model.md) governs dispatch. The baseline is workspace 0.4.0 at 9ab8d5b with GPUI pinned to 0.3.9 in [Cargo.toml](../Cargo.toml). Use the manifest for the dependency version. Proposed capabilities below are roadmap work.

## Composition and ownership

Choose the smallest existing owner for a change. The rows are responsibilities, not a proposal for new crates.

| Owner | Contract |
| --- | --- |
| `kiln-command`, `kiln-core`, `kiln-l10n` | Keep commands, settings, portable data and localization usable without a window. The owning application validates permissions and business invariants. |
| `kiln-platform` and `kiln-core/src/platform` | Isolate backend and OS differences under the existing [boundary rules](../README.md#boundary-rules). Surface capabilities and fallbacks. |
| `kiln-ui` | Resolve presentation, accessible interaction and reusable GPUI controls. Accept application content and callbacks. No dependency on application models or workspace state. |
| `kiln-shell` | Compose opt-in user experiences such as panes, palettes and layout restoration. A standalone control must work outside a pane. |
| `kiln` and `kiln-macros` | Provide entry points, re-exports and registration conventions. Preserve manual registration, direct GPUI access and the existing model/entity lifecycle. |
| `kiln-plugin` | Keep extension concerns separate from ordinary control use. A Gallery recipe needs no plugin runtime. |
| Gallery and host examples | Depend on public interfaces as applications do. Keep examples, sample data, instrumentation and source browsing out of normal application dependencies. |

Kiln crates must never import an app crate. Reuse the existing host, Notes and [Gallery](../crates/kiln/examples/gallery) to check compatibility. App-facing examples may compose any public layer. Library code cannot depend on examples.

### Three supported paths to evaluate

- **Small app.** Start with the existing `.root(..)` custom view and `.restore_layout(false)` overrides, then compare a single GPUI window with Kiln platform conventions and basic fields. Verify which services are actually initialized. The current facade depends on `kiln-shell`. Omitting visible panes alone proves nothing about build or runtime cost. Measure a smaller dependency path before proposing any feature split.
- **Custom surface.** Let an app implement a GPUI element, own the scene and handle gestures. Compose normal controls around it. Preserve event propagation, focus restoration and command routing when popovers appear. A custom control supplies its own accessible representation.
- **Workspace.** Use the app builder, shell and contribution points for multi-pane and multi-window apps. Keep persisted layout identity, command IDs and user overrides compatible across upgrades.

## Design system

Extend the existing theme resolution and `cx.theme()` reads. Prefer semantic roles to literal colors in reusable controls. Resolve platform and user preferences, app defaults and local overrides through one documented precedence order. User accessibility preferences constrain every level. Test live changes, invalid config fallback and preservation of existing themes before changing resolution.

| Contract | Required examples |
| --- | --- |
| Surface, content, border and state roles | Flat content, inset editable field, raised action, transient overlay, selected and disabled states |
| Type and geometry | Proportional and numeric text, density distinct from scale, fallback fonts, long translations and wrapped labels |
| Interaction | Pointer, keyboard, focus visible, shortcuts, accessible name and value, error feedback, reduced motion and cancellation |
| Icons | Bundled and app-supplied symbols, optical alignment, high scale and textual alternatives |

Keep typed defaults and small overrides. Reuse GPUI elements for layout and paint. Central styling must not introduce an element wrapper per node, a parallel event tree or an extra reactive runtime. Keep new public fields compatible with external construction or introduce a versioned migration.

## From a use case to a framework API

Start with an app implementation. Identify the repeated behavior, then demonstrate it with unrelated content in the Gallery. Prefer an example over a new public type until a stable contract is clear. Platform fixes and accessibility corrections can ship directly with a regression test.

For comparison, compose two caller-provided views with a split pane. Let the caller link them by record ID, coordinates, text position or time. Keep approval, revision checks and data fetching outside the widget. A document diff might need no approval and a map might have no meaningful shared cursor. Avoid a universal comparison controller with optional fields for every domain.

A proposed Gallery recipe is ordinary, runnable Rust with small fixture data, dependency and feature instructions, a source link, state examples and tests. Source must correspond to the tested example. Avoid a second DSL, pasted snippets that drift from the build or dependencies on private Gallery helpers.

## Runtime and compatibility

Use GPUI entities with narrow observation. Keep paint reads bounded, isolate worker results by owner and generation, discard stale completions and stop subscriptions when a view closes. Virtualize visible ranges, cap queues and caches, and animate only while visible and active. Measure the idle case with tracing disabled. Gate diagnostic collectors behind development or test entry points.

Preserve the existing platform matrix and headless command tests. Treat a GPUI bump as a separate change. Check current dependency policy, licensing and [clean-room rules](../CLEAN_ROOM.md) for fonts, icons, code and examples. Keep app-specific art out of framework defaults. Document default changes, fallback behavior, migrations and a rollback path in each affected release.

See the [implementation roadmap](roadmap.md) for checkpoints and regression policy.
