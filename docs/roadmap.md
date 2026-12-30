# Kiln implementation roadmap

This plan serves the [product vision](vision.md) under the [architecture and extension policy](architecture.md). IDs describe proposed work, not shipped APIs, versions or dates. The framework has its own release gates. Applications can adopt a compatible revision without waiting for the entire plan.

## K0 · Establish the baseline

**Linux baseline complete.** The [inventory and automated converter exercise](k0.md), [paired release traces](k0-release.md) and [shell decision](k0-shell.md) establish the K1 comparison. Keep existing crate boundaries. Human onboarding time and physical presentation remain unmeasured.

| Ticket | Requires | Deliverable and exit |
| --- | --- | --- |
| K0.1 | Current checkout | Inventory existing controls, theme roles, Gallery pages, command registration, shell services and test coverage. Record a capability matrix with source links, missing states and current defaults. Reproduce Notes, Gallery and host tests. |
| K0.2 | Current checkout | Create repeatable workloads for a small window, a scrolling list and a custom GPUI surface. Record direct GPUI and current Kiln costs where comparable. Save commands, raw runs and host metadata. |
| K0.3 | K0.1 | Time a developer building a keyboard-driven unit converter using public APIs. Record app code, dependencies, workaround count and screenshots. Identify every workspace assumption. |

**Decision.** Profile shell initialization and feature dependencies before adding crate or feature boundaries. If avoiding pane registration is sufficient, document that path. If measurements show unnecessary work, isolate that service and verify the default application still works.

## K1 · Give applications a coherent visual foundation

**Linux K1 complete.** [Control roles, migration and captures](k1.md) cover theme switching, density, families, contrast, reduced motion, localized labels and accessibility states. The [rebuilt converter](k1-converter.md) passed the keyboard trace at three scales and the K0 median trial p95 threshold. The report retains the slower loaded runs and tail latency. Human onboarding, physical output and macOS remain unmeasured.

| Ticket | Requires | Deliverable and exit |
| --- | --- | --- |
| K1.1 | K0.1 | Extend existing theme roles for surfaces, type, spacing, density, state, icons and motion. Resolve legacy and incomplete themes. Test live switching, user overrides and local customization without restarting. |
| K1.2 | K1.1, K0.2 | Apply roles to buttons, fields, selection, menus and overlays. Show the same controls in light, dark and a distinct application theme at two densities. Capture focus, disabled, selected and error states. Check long labels, scaling, reduced motion and high contrast. |
| K1.3 | K0.3, K1.2 | Rebuild the converter with polished defaults. Verify typing, invalid input, focus restoration and switching units without a mouse. Compare setup, code and costs against K0. Keep a runnable example. |

**Exit.** A developer can change the app's identity centrally and override one control without forking it. Publish the old-theme migration test and an annotated before/after comparison.

## K2 · Make the Gallery a development tool

**K2 complete on Linux.** [Four searchable recipes](k2.md) provide live control states, keyboard guidance and reusable Rust source. A [standalone app](k2.md#reuse-a-recipe-in-a-separate-crate) builds from all four copied files. The [playground](k2.md#k22--compare-a-live-recipe) exercises theme, density, locale, focus and motion. [K2.3 diagnostics](k2-diagnostics.md) record first content paint, viewport-aware paint cadence and per-thread scheduler time, with paired Linux theme, resize and sustained animation measurements under controlled CPU affinity. The animation probe tracks missed runs and phase error and measures cached layout separately from presentation cadence. The animation trace also distinguishes indices missed at frame advance, at content paint and in X11 observation. The trace measures callback intervals, selection-to-content-paint latency and X11 polling gaps separately. An [isolated Linux guest](k2-diagnostics.md#scheduler-counter-verification) verified the wakeup counter. The native host verified the unavailable case.

| Ticket | Requires | Deliverable and exit |
| --- | --- | --- |
| K2.1 | K0.1 | Extend the [existing Gallery](../README.md#the-gallery) with searchable entries, runnable state variants, keyboard usage and links to exact example source. Verify search and navigation headlessly. |
| K2.2 | K2.1, K1.2 | Add a playground for theme, density, locale, focus and motion. Use the existing screenshot harness for reproducible captures. Require reviewed explanations for visual changes. |
| K2.3 | K2.1, K0.2 | Add opt-in diagnostics for frame distributions, wakeups and redraw counts. Validate instrumentation overhead against a run with diagnostics off. Keep test assets and telemetry out of normal builds. |

**Exit.** A developer can find, customize and compile a control in a separate consumer without copying Gallery internals. A failing example or inaccessible state has a reproducible test.

## K3 · Prove composition beyond editors

**K3.1 verified on Linux.** The [drawing and room controller examples](k3-precision.md) share a precision-entry recipe with validation, keyboard steps and cancellable drag preview. Each owns conversion, preview and undo. Keep the recipe in examples following the K3.4 consumer exercise.

**K3.2 verified on Linux.** [Field Observations](k3-data.md) links a 100,000-record list to a pan-and-zoom canvas. Resizing at three scales produced a peak of 43 live handlers. Cancellation, sparse updates and keyboard and pointer focus transfer passed.

**K3.3 verified on Linux.** [Document and map comparison](k3-comparison.md) uses two public views in a split pane. Independent scrolling, focus transfer and relinking passed in both examples.

**K3.4 verified on Linux.** The [standalone consumer](k3-consumer.md) built five examples and passed 13 tests. The manual drawing control and shared recipe matched across 14 native interaction states. Keep precision entry and linked navigation as recipes.

| Ticket | Requires | Deliverable and exit |
| --- | --- | --- |
| K3.1 | K1.2, K2.1 | Compose precision entry with units, validation, keyboard steps, drag adjustment, cancel and reset. Exercise it with physical quantities and a drawing canvas. Keep unit conversion and undo with each app. |
| K3.2 | K0.2, K1.2 | Build a virtualized data view with 100,000 synthetic records and sparse updates plus a custom drawing surface with pan, zoom and overlays. Demonstrate bounded live rows, cancellable work and correct focus handoff. |
| K3.3 | K2.2 | Build a comparison recipe using two public views. Demonstrate linked navigation in a document and a map, including independent scrolling and a version with no decision buttons. Show the small app-owned adapter for each. |
| K3.4 | K1.3, K3.1–K3.3 | Repeat the developer exercise in a fresh consumer. Publish a component, recipe or app-local recommendation for each candidate. Keep examples as examples when the only commonality is layout. |

**Exit.** The converter, data view and canvas work without editor-specific types. Compare recipes against hand composition with the same keyboard, styling and error requirements. A framework API needs a clear reuse and maintenance benefit.

## K4 · Qualify and publish a compatible revision

**K4.1 complete on the tested Linux host.** [Linux qualification](k4-linux.md) covers historical settings, layouts, themes and commands, X11, native AT-SPI, nested Wayland and the baseline workloads. See the [contention experiment](k4-input.md) for the impact of cooperating background workers. macOS and physical A/V verification remain deferred.

**K4.2 complete for the Linux Git release.** The [upgrade guide](k4-release.md) covers the published e36b1b5 revision. The unchanged consumer passed before upgrade, after upgrade and after restoring 79e5d76. Revision 770396f publishes the guide, runner, evidence and optional worker example. No registry release or cross-platform qualification is implied.

| Ticket | Requires | Deliverable and exit |
| --- | --- | --- |
| K4.1 | K2.3, K3.4 | Run the baseline suite on the supported Linux and macOS configurations, distinguish X11 and Wayland, and record native input, fonts, menus, accessibility and scaling gaps. Exercise old settings, layouts, custom themes and command IDs. Keep Windows claims limited to verified capabilities. |
| K4.2 | K4.1 | Publish dependency pins, examples, migration notes, known limitations, results and a rollback revision. A consumer should be able to update via a single revision pin and lockfile change before opting into new UI. Breaking changes require an explicit migration decision. Ship independently verified increments earlier when useful. |

## Phase two · Build distinctive applications quickly

**Planned.** Start with K5 on Linux. K6 design studies and K8 scaffolding can proceed alongside the scheduling work. Keep domain logic in applications and use the [extension policy](architecture.md#from-a-use-case-to-a-framework-api) to decide which patterns warrant public APIs. macOS and physical A/V verification remain deferred.

## K5 · Keep applications responsive under load

Use the [worker pacing and X11 redraw experiments](k4-input.md) as starting points. An application should benefit on a standard desktop. Keep compositor tuning in separate deployment guidance.

| Ticket | Requires | Deliverable and exit |
| --- | --- | --- |
| K5.1 | K4.2 | Establish input latency and background throughput budgets for X11 and native Wayland under idle and contended conditions. Repeat fixed and irregular keyboard traces on the converter and add a pointer workload in Field Observations. Record backend, CPU affinity and default compositor settings. Distinguish input dispatch, frame submission, visible pixel changes and physical presentation. |
| K5.2 | K3.2, K4.2 | Prototype an opt-in service for bounded concurrency, cooperative cancellation, progress and input prioritization. Test queue saturation, rapid replacement, stale results, window closure and held keys. Verify workers keep making progress and the UI thread never waits on a job. |
| K5.3 | K2.3, K5.1 | Extend live Gallery diagnostics with input latency distributions, queue depth, cancellation and worker throughput. Show unavailable measurements explicitly. Compare instrumentation on and off and preserve the idle baseline. |
| K5.4 | K5.1–K5.3 | Compare the service with application-owned scheduling in the converter and data view. Publish paired traces, regression checks and an adoption example. Promote only the shared behavior that meets both responsiveness and throughput budgets. |

**Exit.** A standalone consumer can start, replace and cancel work while remaining interactive. Publish costs and fallback behavior for each measured backend. Keep existing scheduling defaults for consumers that opt out.

## K6 · Extend the visual system

| Ticket | Requires | Deliverable and exit |
| --- | --- | --- |
| K6.1 | K1.2, K2.2 | Explore materials, elevation, typography and icon treatment in three distinct visual studies. Review light, dark and high-contrast variants at two densities before selecting shared roles. |
| K6.2 | K6.1 | Implement the selected roles with local overrides and fallbacks for old themes, missing fonts and unsupported effects. Verify text hierarchy, focus visibility, scaling and long labels in a compact utility and a dense workspace. |
| K6.3 | K5.1, K6.2 | Add interruptible transitions and microinteractions for focus, selection, disclosure and progress. Verify rapid reversal, reduced motion and keyboard parity. Measure frame cost and confirm animation stops at rest. |

**Exit.** Two applications can establish distinct identities through themes and local styling while sharing accessible controls. Publish reviewed captures and measured rendering costs.

## K7 · Compose adaptive workspaces

| Ticket | Requires | Deliverable and exit |
| --- | --- | --- |
| K7.1 | K3.3, K6.2 | Exercise adaptive splits, docking and collapsible panels across narrow and wide windows. Preserve selection and keyboard focus during reflow. Restore existing saved layouts and recover from invalid geometry. |
| K7.2 | K7.1 | Add floating panels and anchored overlays with predictable stacking, dismissal, focus return and keyboard alternatives to dragging. Test clipping, resizing and nested overlays. |
| K7.3 | K5.4, K7.2 | Detach and reattach a view across windows. Verify command routing, job ownership, close and reopen behavior, and recovery when a saved display is unavailable. |

**Exit.** A host can move between single-window and multi-window layouts without losing state or leaving hidden work running. Small utilities can continue using a custom root.

## K8 · Shorten the path from idea to working app

| Ticket | Requires | Deliverable and exit |
| --- | --- | --- |
| K8.1 | K4.2 | Scaffold a small utility and a workspace application in fresh directories. Build both against a pinned Kiln revision outside the repository. Include an accessible action, theme override, test and documented upgrade path. |
| K8.2 | K2.2, K6.3 | Add live component previews with editable states, theme and density controls, error recovery and links to the corresponding Rust source. Measure edit-to-preview time and verify previews agree with standalone builds. |
| K8.3 | K5.4, K7.3, K8.1, K8.2 | Expand the searchable Gallery with background jobs, motion and workspace recipes. Repeat the K0 developer exercise from a clean checkout and report setup time, application code, dependencies and workarounds. |

**Exit.** A developer can scaffold an app, find and customize a recipe, then run and test it independently. Record human onboarding time separately from automated build time.

## K9 · Validate Kiln in three unrelated applications

Build these in parallel as independent consumers of the same public revision. Give each its own visual direction and keep application data, workflows and assets outside the framework.

| Ticket | Requires | Deliverable and exit |
| --- | --- | --- |
| K9.1 | K8.3 | Build a music player with artwork, motion, queue navigation and custom transport controls. Verify keyboard operation, seeking and progress using a deterministic playback clock. Track physical playback verification separately. |
| K9.2 | K8.3 | Build an analytics dashboard with linked charts, virtualized tables and responsive panels. Filter and sort a large synthetic dataset during updates. Check cancellation, focus and bounded memory. |
| K9.3 | K8.3 | Build a personal notebook with a typography-led reading view, search and distraction-free writing. Verify keyboard navigation, draft recovery, theme changes and focus restoration. |
| K9.4 | K9.1–K9.3 | Compare screenshots, interaction traces, accessibility, idle cost, build time and developer effort. Identify repeated work and document which improvements belong in controls, recipes or application code. |

**Exit.** Each consumer builds independently and completes its primary workflow. Review the three designs together for visual distinction and publish reproducible evidence for each.

## K10 · Prepare a stable release

| Ticket | Requires | Deliverable and exit |
| --- | --- | --- |
| K10.1 | K9.4 | Repeat compatibility, performance and accessibility checks across the declared support matrix. Cover keyboard, assistive technology, input methods, fonts and scaling. Report platform gaps and deferrals explicitly. |
| K10.2 | K9.4 | Define the supported API surface, feature defaults, versioning and deprecation policy. Rehearse upgrades and rollback for all three consumers, including saved state and themes. Document any required migrations. |
| K10.3 | K10.1, K10.2 | Verify packaging and installation from clean environments for each supported target. Audit dependency licenses and notices. Publish release artifacts, checksums, known limitations and recovery instructions for qualified targets. |

**Exit.** A consumer can install, upgrade and roll back a documented release. Limit support claims to configurations with passing evidence and keep deferred checks visible.

## Evidence for each increment

Use the [current build instructions](../README.md#building-and-testing) and [CI workflow](../.github/workflows/ci.yml). Start with the affected crate and example, then run the workspace gates before release.

```sh
python3 scripts/check_kiln_boundary.py --self-test
python3 scripts/check_kiln_boundary.py
cargo fmt --all --check
cargo check --locked --workspace --all-targets
cargo test --locked --workspace
```

Record the revision, locked toolchain, release profile, hardware, display backend, scale, dataset and input trace. Separate cold startup, warm interaction and 30 seconds of settled idle. Repeat interactive traces at least five times, retaining raw samples and reporting p50/p95/p99 frame and input latency, missed frames, peak memory, retained rows and wakeups. Distinguish CPU work, presentation and background I/O. Treat 16.67 ms at 60 Hz and 8.33 ms at 120 Hz as display intervals, not measured guarantees.

Use K0 variance to set per-workload regression thresholds before optimizing. A reproducible regression outside the agreed range requires a fix or a documented trade-off and new baseline. Report missing measurements explicitly. Track clean and incremental build time, time to first working screen and changes needed to integrate the example separately from runtime. Record developer familiarity and task order when comparing authoring effort.
