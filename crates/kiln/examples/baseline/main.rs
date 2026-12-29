// SPDX-License-Identifier: Apache-2.0

//! Repeatable GPUI and Kiln workload comparison. See docs/k0-workloads.md.

use gpui::{
    AnyElement, App, AppContext, Context, IntoElement, ParentElement, Pixels, Render,
    ScrollStrategy, Styled, UniformListScrollHandle, Window, WindowBounds, WindowOptions, canvas,
    div, fill, point, px, rgb, size, uniform_list,
};
use serde::Serialize;
use std::{
    cell::{Cell, RefCell},
    env, fs,
    rc::Rc,
    time::{Duration, Instant},
};

const ROW_COUNT: usize = 100_000;
const SHAPE_COUNT: usize = 512;
const WARMUP_FRAMES: usize = 12;

#[derive(Clone, Copy)]
enum Workload {
    Window,
    List,
    Canvas,
}

impl Workload {
    fn name(self) -> &'static str {
        match self {
            Self::Window => "window",
            Self::List => "list",
            Self::Canvas => "canvas",
        }
    }
}

#[derive(Clone, Copy)]
struct Run {
    launch: &'static str,
    workload: Workload,
    idle: Duration,
    samples: usize,
    started: Instant,
}

#[derive(Serialize)]
struct Sample {
    paint_us: u128,
    render_to_paint_us: u128,
    largest_row_batch: usize,
}

#[derive(Serialize)]
struct ProcSnapshot {
    cpu_ticks: Option<u64>,
    voluntary_context_switches: Option<u64>,
    involuntary_context_switches: Option<u64>,
    peak_rss_kib: Option<u64>,
}

impl ProcSnapshot {
    fn read() -> Self {
        let stat = fs::read_to_string("/proc/self/stat").unwrap_or_default();
        // Skip the pid and the parenthesized command name (which can contain spaces).
        let mut fields = stat
            .rsplit_once(')')
            .map_or("", |(_, fields)| fields)
            .split_whitespace();
        let user = fields.nth(11).and_then(|field| field.parse::<u64>().ok());
        let system = fields.next().and_then(|field| field.parse::<u64>().ok());
        let status = fs::read_to_string("/proc/self/status").unwrap_or_default();
        let probe = |key: &str| {
            status.lines().find_map(|line| {
                line.strip_prefix(key)?
                    .split_whitespace()
                    .next()?
                    .parse::<u64>()
                    .ok()
            })
        };
        Self {
            cpu_ticks: user.zip(system).map(|(user, system)| user + system),
            voluntary_context_switches: probe("voluntary_ctxt_switches:"),
            involuntary_context_switches: probe("nonvoluntary_ctxt_switches:"),
            peak_rss_kib: probe("VmHWM:"),
        }
    }
}

#[derive(Default)]
struct Measurements {
    first_paint_us: Option<u128>,
    content_paints: usize,
    idle_paints: usize,
    idle_start: Option<ProcSnapshot>,
    idle_end: Option<ProcSnapshot>,
    idle_actual_us: Option<u128>,
    samples: Vec<Sample>,
}

struct Baseline {
    run: Run,
    frame: Option<usize>,
    scroll: UniformListScrollHandle,
    measurements: Rc<RefCell<Measurements>>,
}

impl Baseline {
    fn new(run: Run, cx: &mut Context<Self>) -> Self {
        let measurements = Rc::new(RefCell::new(Measurements {
            samples: Vec::with_capacity(run.samples),
            ..Measurements::default()
        }));
        cx.spawn(async move |view, cx| {
            // Allow initial window, font and theme events to settle before measuring idle.
            cx.background_executor().timer(Duration::from_secs(2)).await;
            let start = view.update(cx, |view, _| {
                let mut measurements = view.measurements.borrow_mut();
                measurements.idle_start = Some(ProcSnapshot::read());
                (Instant::now(), measurements.content_paints)
            });
            let Ok((idle_started, initial_paints)) = start else {
                return;
            };
            cx.background_executor().timer(run.idle).await;
            let _ = view.update(cx, |view, cx| {
                let mut measurements = view.measurements.borrow_mut();
                measurements.idle_actual_us = Some(idle_started.elapsed().as_micros());
                measurements.idle_paints = measurements.content_paints - initial_paints;
                measurements.idle_end = Some(ProcSnapshot::read());
                view.frame = Some(0);
                cx.notify();
            });
        })
        .detach();
        Self {
            run,
            frame: None,
            scroll: UniformListScrollHandle::new(),
            measurements,
        }
    }

    fn content(&self, frame: usize, largest_batch: Rc<Cell<usize>>) -> AnyElement {
        match self.run.workload {
            Workload::Window => div()
                .size_full()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap_2()
                .child("Small window")
                .child(format!("Update {frame}"))
                .into_any_element(),
            Workload::List => uniform_list("rows", ROW_COUNT, move |range, _, _| {
                largest_batch.set(largest_batch.get().max(range.len()));
                range
                    .map(|row| {
                        div()
                            .h(px(24.))
                            .px_3()
                            .bg(rgb(if row % 2 == 0 { 0x202c35 } else { 0x1b2228 }))
                            .child(format!("Record {row:06}"))
                    })
                    .collect()
            })
            .size_full()
            .track_scroll(&self.scroll)
            .into_any_element(),
            Workload::Canvas => canvas(
                |_, _, _| (),
                move |bounds, _, window, _| {
                    for index in 0..SHAPE_COUNT {
                        let x = ((index * 29 + frame * 3) % 630) as f32;
                        let y = ((index * 47) % 350) as f32;
                        window.paint_quad(fill(
                            gpui::Bounds::new(
                                bounds.origin + point(px(x), px(y)),
                                size(px(8.), px(8.)),
                            ),
                            rgb(if index % 2 == 0 { 0x82dac9 } else { 0x668fa8 }),
                        ));
                    }
                },
            )
            .size_full()
            .into_any_element(),
        }
    }
}

impl Render for Baseline {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let render_started = Instant::now();
        let frame = self.frame;
        let run = self.run;
        let measurements = self.measurements.clone();
        if let Some(frame) = frame {
            if matches!(run.workload, Workload::List) {
                self.scroll
                    .scroll_to_item_strict(frame * 19 % (ROW_COUNT - 60), ScrollStrategy::Top);
            }

            let view = cx.weak_entity();
            let measurements = measurements.clone();
            window.on_next_frame(move |_, cx| {
                if frame + 1 >= WARMUP_FRAMES + run.samples {
                    let measured = measurements.borrow();
                    let output = serde_json::json!({
                        "launch": run.launch,
                        "workload": run.workload.name(),
                        "first_paint_us": measured.first_paint_us,
                        "idle_us": measured.idle_actual_us,
                        "idle_content_paints": measured.idle_paints,
                        "idle_start": measured.idle_start,
                        "idle_end": measured.idle_end,
                        "end": ProcSnapshot::read(),
                        "samples": measured.samples,
                    });
                    println!("{output}");
                    cx.quit();
                } else {
                    let _ = view.update(cx, |view, cx| {
                        view.frame = Some(frame + 1);
                        cx.notify();
                    });
                }
            });
        }

        let largest_batch = Rc::new(Cell::new(0));
        let content = self.content(frame.unwrap_or_default(), largest_batch.clone());
        div()
            .relative()
            .size_full()
            .bg(rgb(0x1b2228))
            .text_color(rgb(0xfafafa))
            .child(div().w(px(640.)).h(px(360.)).child(content))
            .child(
                canvas(
                    |_, _, _| (),
                    move |_, _, _, _| {
                        let painted = Instant::now();
                        let paint_us = (painted - run.started).as_micros();
                        let mut measured = measurements.borrow_mut();
                        measured.first_paint_us.get_or_insert(paint_us);
                        measured.content_paints += 1;
                        if frame.is_some_and(|frame| frame >= WARMUP_FRAMES)
                            && measured.samples.len() < run.samples
                        {
                            measured.samples.push(Sample {
                                paint_us,
                                render_to_paint_us: (painted - render_started).as_micros(),
                                largest_row_batch: largest_batch.get(),
                            });
                        }
                    },
                )
                .absolute()
                .top_0()
                .left_0()
                .w(px(1.))
                .h(px(1.)),
            )
    }
}

fn viewport() -> gpui::Size<Pixels> {
    size(px(680.), px(420.))
}

fn main() {
    let started = Instant::now();
    let mut args = env::args().skip(1);
    let launch = match args.next().as_deref() {
        Some("gpui") => "gpui",
        Some("kiln") => "kiln",
        _ => usage(),
    };
    let workload = match args.next().as_deref() {
        Some("window") => Workload::Window,
        Some("list") => Workload::List,
        Some("canvas") => Workload::Canvas,
        _ => usage(),
    };
    let idle = args
        .next()
        .map_or(30, |arg| arg.parse().unwrap_or_else(|_| usage()));
    let samples = args
        .next()
        .map_or(120, |arg| arg.parse().unwrap_or_else(|_| usage()));
    if args.next().is_some() || !(1..=120).contains(&idle) || !(2..=600).contains(&samples) {
        usage();
    }
    let run = Run {
        launch,
        workload,
        idle: Duration::from_secs(idle),
        samples,
        started,
    };

    if launch == "gpui" {
        gpui_platform::application().run(move |cx: &mut App| {
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::centered(viewport(), cx)),
                ..WindowOptions::default()
            };
            cx.open_window(options, |window, cx| {
                window.set_window_title("Kiln baseline");
                cx.new(|cx| Baseline::new(run, cx))
            })
            .expect("open direct GPUI window");
            cx.activate(true);
        });
    } else {
        kiln::app("dev.kiln.Baseline", "Kiln Baseline")
            .short_name("kiln-baseline")
            .restore_layout(false)
            .window(|spec| spec.size(viewport()))
            .root(move |_, cx| cx.new(|cx| Baseline::new(run, cx)).into())
            .run();
    }
}

fn usage() -> ! {
    eprintln!("usage: baseline <gpui|kiln> <window|list|canvas> [idle_seconds] [sample_count]");
    std::process::exit(2)
}
