# Kiln product vision

Make it fast to build beautiful, responsive native applications in Rust. Give developers a polished first window, a short path to a distinctive product and control over every expensive operation.

Kiln grew out of Tenmoku. CineSpec adds another demanding use case. Both applications have documents, inspectors and dense workspaces. A developer making a calculator, a music player or a map should have just as convincing a reason to choose Kiln.

## The developer experience we want

1. **Start small.** Open a window, bind an action and give it accessible controls with working keyboard navigation. A single-screen utility can stop here.
2. **Find a working example.** Search the Gallery by task. Run the example, inspect its states, try themes and density, then follow a link to the exact Rust source for this version.
3. **Make it yours.** Change semantic styles once, override an individual control locally or mix in a custom GPUI element. Choose navigation and window structure independently of the visual theme.
4. **Grow deliberately.** Add commands, configuration, localization, background work, panes and persistence as needed. Keep domain logic independently testable.
5. **Know the cost.** See what redraws, allocates and wakes up. Compare a small app with a direct GPUI baseline and a busy one with its prior release.

## Product principles

- **A coherent default is a feature.** Typography, focus, spacing, icons, motion and interaction states belong together. Polished keyboard, pointer and assistive experiences are part of the same design.
- **Compose at different levels.** A team can adopt a platform service, a control, a complete shell or just a Gallery example. Custom paint and input remain ordinary GPUI work.
- **Protect the frame budget.** Keep expensive work away from input and paint. Bound retained data, virtualize large collections and let idle windows sleep. Measure startup and build cost as well as runtime.
- **Keep the framework independent.** Apps own their data, policy and workflows. A split view can serve two maps, two documents or two frames. Only the application knows what “the same position” means.
- **Be honest about portability.** Document native behavior, tested backends and fallbacks. Keep system menus, shortcuts, appearance, text input and window conventions working when branding changes.

## Reference experiences

| Experience | Question it must answer |
| --- | --- |
| Single-window unit converter | Can a newcomer ship keyboard-friendly fields, validation and a result without configuring a workspace? |
| Custom map or drawing canvas | Can the app own gestures and drawing while sharing focus, menus and floating controls? |
| Data dashboard | Can a large, frequently updated collection scroll smoothly without rebuilding unrelated views? |
| Tenmoku and CineSpec | Can demanding applications adopt shared controls incrementally and keep their own interaction models? |

Keep the first three as small, maintainable examples. The external applications can supply evidence without becoming build requirements or release dependencies.

## What success means

Measure time to a working screen, application-specific code and custom overrides for a fixed task. Pair these with visual review, keyboard and accessibility checks, startup, idle wakeups, memory and frame-time distributions. A shorter example that loses essential behavior does not count as a win. Publish results with the workload and hardware.

The scope excludes a prescribed app aesthetic, an application data model, media or text production engines, agent policy, and a second UI language or renderer. The [architecture](architecture.md) establishes the boundaries. The [roadmap](roadmap.md) defines the experiments and acceptance evidence.
