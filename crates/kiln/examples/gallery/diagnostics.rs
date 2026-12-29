// SPDX-License-Identifier: Apache-2.0

//! Gallery-only diagnostics and an independent animation workload.

use std::{
    cell::RefCell,
    collections::VecDeque,
    fs,
    rc::Rc,
    time::{Duration, Instant},
};

use gpui::{
    App, Div, Global, IntoElement, ParentElement as _, Pixels, Size, Styled as _, canvas, div, px,
    rgb,
};
use serde_json::{Value, json};

const HISTORY: usize = 4096;
const LONG_GAP: Duration = Duration::from_millis(100);

#[derive(Clone, Copy)]
struct Paint {
    at: Instant,
    viewport: Size<Pixels>,
}

struct Interval {
    elapsed: Duration,
    resized: bool,
}

#[derive(Default)]
struct Frames {
    paints: u64,
    viewport_change_paints: u64,
    first: Option<Instant>,
    last: Option<Paint>,
    intervals: VecDeque<Interval>,
    animation: Option<AnimationTrace>,
}

impl Frames {
    fn paint(&mut self, now: Instant, viewport: Size<Pixels>) {
        self.paints += 1;
        if let Some(last) = self.last.replace(Paint { at: now, viewport }) {
            let resized = last.viewport != viewport;
            self.viewport_change_paints += u64::from(resized);
            if self.intervals.len() == HISTORY {
                self.intervals.pop_front();
            }
            self.intervals.push_back(Interval {
                elapsed: now.duration_since(last.at),
                resized,
            });
        } else {
            self.first = Some(now);
        }
    }

    fn distribution(&self, include: impl Fn(&Interval) -> bool) -> Value {
        let mut intervals: Vec<_> = self
            .intervals
            .iter()
            .filter(|interval| include(interval))
            .map(|interval| interval.elapsed.as_micros())
            .collect();
        intervals.sort_unstable();
        if intervals.is_empty() {
            return Value::Null;
        }
        let percentile = |p: usize| intervals[(p * intervals.len()).div_ceil(100) - 1];
        json!({
            "count": intervals.len(),
            "p50": percentile(50), "p95": percentile(95), "p99": percentile(99),
            "max": intervals.last()
        })
    }

    fn cadence(&self) -> Value {
        json!({
            "long_gap_threshold_us": LONG_GAP.as_micros(),
            "same_viewport_us": self.distribution(|i| i.elapsed < LONG_GAP && !i.resized),
            "changed_viewport_us": self.distribution(|i| i.elapsed < LONG_GAP && i.resized),
            "long_gap_us": self.distribution(|i| i.elapsed >= LONG_GAP),
        })
    }
}

fn counter(input: &str, name: &str) -> Option<u64> {
    input.lines().find_map(|line| {
        let (key, value) = line.split_once(':')?;
        (key.trim() == name)
            .then(|| value.trim().parse().ok())
            .flatten()
    })
}

struct RunTime {
    cpu_ns: u64,
    runnable_wait_ns: u64,
}

fn run_time(input: &str) -> Option<RunTime> {
    let mut fields = input.split_whitespace();
    let cpu_ns = fields.next()?.parse().ok()?;
    let runnable_wait_ns = fields.next()?.parse().ok()?;
    let timeslices = fields.next()?.parse::<u64>().ok()?;
    // The kernel can return three zeroes when scheduler accounting is inactive.
    if fields.next().is_some() || (cpu_ns, runnable_wait_ns, timeslices) == (0, 0, 0) {
        return None;
    }
    Some(RunTime {
        cpu_ns,
        runnable_wait_ns,
    })
}

fn wakeups(sched: &str) -> Option<u64> {
    counter(sched, "nr_wakeups").or_else(|| counter(sched, "se.statistics.nr_wakeups"))
}

struct Schedule {
    wakeups: Option<u64>,
    voluntary_switches: Option<u64>,
    involuntary_switches: Option<u64>,
    run_time: Option<RunTime>,
}

impl Schedule {
    fn read() -> Self {
        let sched = fs::read_to_string("/proc/thread-self/sched").unwrap_or_default();
        let schedstat = fs::read_to_string("/proc/thread-self/schedstat").unwrap_or_default();
        Self {
            wakeups: wakeups(&sched),
            voluntary_switches: counter(&sched, "nr_voluntary_switches"),
            involuntary_switches: counter(&sched, "nr_involuntary_switches"),
            run_time: run_time(&schedstat),
        }
    }
}

fn delta(before: Option<u64>, after: Option<u64>) -> Option<u64> {
    after?.checked_sub(before?)
}

struct AnimationTrace {
    started: Instant,
    advanced: Vec<u8>,
    painted: Vec<u8>,
    callbacks: Vec<(u8, u128)>,
    paint_us: Vec<u128>,
    discarded_callbacks: usize,
}

impl AnimationTrace {
    fn new(started: Instant) -> Self {
        let capacity = usize::from(LAST_ANIMATION_FRAME);
        Self {
            started,
            advanced: Vec::with_capacity(capacity),
            painted: Vec::with_capacity(capacity),
            callbacks: Vec::with_capacity(HISTORY),
            paint_us: Vec::with_capacity(capacity),
            discarded_callbacks: 0,
        }
    }

    fn record_callback(&mut self, now: Instant, index: u8) {
        Self::record(&mut self.advanced, index);
        if self.callbacks.len() < HISTORY {
            self.callbacks
                .push((index, (now - self.started).as_micros()));
        } else {
            self.discarded_callbacks += 1;
        }
    }

    fn record_paint(&mut self, now: Instant, index: u8) {
        if Self::record(&mut self.painted, index) {
            self.paint_us.push((now - self.started).as_micros());
        }
    }

    fn record(indices: &mut Vec<u8>, index: u8) -> bool {
        // A frame may paint more than once if another part of the window
        // refreshes. Exclude the marker's initial, idle index.
        if index > indices.last().copied().unwrap_or(0) {
            indices.push(index);
            true
        } else {
            false
        }
    }
}

#[derive(Clone, Default)]
struct Recorder(Rc<RefCell<Frames>>);

impl Global for Recorder {}

#[allow(dead_code, reason = "installed only by the native Gallery entry point")]
pub(crate) fn install(cx: &mut App) {
    let started = Instant::now();
    let before = Schedule::read();
    let recorder = Recorder::default();
    cx.set_global(recorder.clone());
    cx.on_app_quit(move |_| {
        let end = Schedule::read();
        let frames = recorder.0.borrow();
        let run_time_delta = |get: fn(&RunTime) -> u64| {
            delta(before.run_time.as_ref().map(get), end.run_time.as_ref().map(get))
        };
        let report = json!({
            "gallery_diagnostics": 1,
            "elapsed_us": started.elapsed().as_micros(),
            "content_paints": frames.paints,
            "first_content_paint_us": frames.first.map(|first| (first - started).as_micros()),
            "paint_interval_us": frames.distribution(|_| true),
            "viewport_change_paints": frames.viewport_change_paints,
            "paint_cadence": frames.cadence(),
            "animation_indices": frames.animation.as_ref().map(|trace| json!({
                "advanced": trace.advanced,
                "painted": trace.painted,
                "callbacks": trace.callbacks,
                "paint_us": trace.paint_us,
                "discarded_callbacks": trace.discarded_callbacks,
            })),
            "main_thread_wakeups": delta(before.wakeups, end.wakeups),
            "main_thread_voluntary_switches": delta(before.voluntary_switches, end.voluntary_switches),
            "main_thread_involuntary_switches": delta(before.involuntary_switches, end.involuntary_switches),
            "main_thread_cpu_ns": run_time_delta(|run_time| run_time.cpu_ns),
            "main_thread_runnable_wait_ns": run_time_delta(|run_time| run_time.runnable_wait_ns),
        });
        eprintln!("{report}");
        std::future::ready(())
    }).detach();
}

pub(super) fn begin_animation(cx: &App, now: Instant) {
    if let Some(recorder) = cx.try_global::<Recorder>() {
        recorder.0.borrow_mut().animation = Some(AnimationTrace::new(now));
    }
}

pub(super) fn record_callback(cx: &App, now: Instant, index: u8) {
    if let Some(recorder) = cx.try_global::<Recorder>()
        && let Some(trace) = &mut recorder.0.borrow_mut().animation
    {
        trace.record_callback(now, index);
    }
}

pub(super) fn marker(cx: &App, animation_index: Option<u8>) -> Option<impl IntoElement> {
    let recorder = cx.try_global::<Recorder>()?.clone();
    Some(
        canvas(
            |_, _, _| (),
            move |_, (), window, _| {
                let mut frames = recorder.0.borrow_mut();
                let now = Instant::now();
                frames.paint(now, window.viewport_size());
                if let (Some(trace), Some(index)) = (&mut frames.animation, animation_index) {
                    trace.record_paint(now, index);
                }
            },
        )
        .absolute()
        .size_full(),
    )
}

const ANIMATION_FPS: u128 = 30;
const LAST_ANIMATION_FRAME: u8 = 180;

#[derive(Default)]
pub(super) struct AnimationProbe {
    started: Option<Instant>,
    frame: u8,
}

impl AnimationProbe {
    pub(super) fn start(&mut self, now: Instant) {
        self.started = Some(now);
        self.frame = 0;
    }

    pub(super) fn index(&self) -> u8 {
        self.frame
    }

    pub(super) fn playing(&self) -> bool {
        self.started.is_some()
    }

    pub(super) fn advance(&mut self, now: Instant) -> bool {
        let Some(started) = self.started else {
            return false;
        };
        self.advance_to(now - started)
    }

    fn advance_to(&mut self, elapsed: Duration) -> bool {
        let frame = (elapsed.as_nanos() * ANIMATION_FPS / 1_000_000_000)
            .min(u128::from(LAST_ANIMATION_FRAME)) as u8;
        if frame == LAST_ANIMATION_FRAME {
            self.started = None;
        }
        let changed = frame != self.frame;
        self.frame = frame;
        changed
    }

    pub(super) fn element(&self) -> Div {
        let frame = self.frame;
        // The X11 sampler reads the frame index from a solid square. The
        // repeated blue-channel pattern distinguishes it from nearby UI.
        let marker = rgb(0xe5_00_00 | (u32::from(frame) << 8) | u32::from(frame.wrapping_mul(97)));
        div()
            .absolute()
            .left(px(12.))
            .top(px(112.))
            .w(px(168.))
            .h(px(28.))
            .bg(rgb(0x20252e))
            .cursor_pointer()
            .child(
                div()
                    .absolute()
                    .left(px(2.))
                    .top(px(8.))
                    .size(px(12.))
                    .bg(marker),
            )
            .child(
                div()
                    .absolute()
                    .top(px(12.))
                    .left(px(20.))
                    .w(px(140.))
                    .h(px(4.))
                    .bg(rgb(0x505a69)),
            )
            .child(
                div()
                    .absolute()
                    .top(px(8.))
                    .left(px(
                        20. + f32::from(frame) / f32::from(LAST_ANIMATION_FRAME) * 128.
                    ))
                    .size(px(12.))
                    .rounded_full()
                    .bg(rgb(0xebd078)),
            )
    }
}

#[cfg(test)]
#[allow(dead_code, reason = "used by the Gallery integration test")]
pub(crate) fn sample(cx: &App) -> (u64, Option<u64>) {
    (
        cx.global::<Recorder>().0.borrow().paints,
        Schedule::read().wakeups,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{px, size};

    #[test]
    fn animation_advances_by_elapsed_time_and_stops_at_its_last_frame() {
        let mut probe = AnimationProbe::default();
        let at = Instant::now();
        assert!(!probe.advance(at));
        assert!(!probe.playing());
        probe.start(at);
        assert!(!probe.advance_to(Duration::from_millis(33)));
        assert!(probe.advance_to(Duration::from_millis(34)));
        assert_eq!(probe.frame, 1);
        assert!(probe.advance_to(Duration::from_millis(167)));
        assert_eq!(probe.frame, 5);
        assert!(probe.advance_to(Duration::from_secs(7)));
        assert_eq!(probe.frame, LAST_ANIMATION_FRAME);
        assert!(!probe.playing());
        assert!(!probe.advance(at));
    }

    #[test]
    fn animation_trace_excludes_idle_and_duplicate_paints() {
        let started = Instant::now();
        let mut trace = AnimationTrace::new(started);
        for (us, index) in [0, 1, 1, 4, LAST_ANIMATION_FRAME, LAST_ANIMATION_FRAME]
            .into_iter()
            .enumerate()
        {
            let callback = started + Duration::from_micros(us as u64 * 2);
            trace.record_callback(callback, index);
            trace.record_paint(callback + Duration::from_micros(1), index);
        }
        assert_eq!(trace.advanced, [1, 4, LAST_ANIMATION_FRAME]);
        assert_eq!(trace.painted, trace.advanced);
        assert_eq!(trace.callbacks.len(), 6);
        assert_eq!(trace.paint_us, [3, 7, 9]);
        let last = started + Duration::from_secs(7);
        for _ in 0..HISTORY {
            trace.record_callback(last, LAST_ANIMATION_FRAME);
        }
        assert_eq!(trace.callbacks.len(), HISTORY);
        assert_eq!(trace.discarded_callbacks, 6);
    }

    #[test]
    fn bounded_intervals_preserve_total_paints_and_use_nearest_rank() {
        let mut frames = Frames::default();
        let mut at = Instant::now();
        let first = at;
        let viewport = size(px(1000.), px(660.));
        assert_eq!(frames.first, None);
        frames.paint(first, viewport);
        assert_eq!(frames.distribution(|_| true), Value::Null);
        for gap in 1..=100 {
            at += Duration::from_micros(gap);
            frames.paint(at, viewport);
        }
        assert_eq!(
            frames.distribution(|_| true),
            json!({"count":100,"p50":50,"p95":95,"p99":99,"max":100})
        );
        for _ in 0..HISTORY {
            at += Duration::from_micros(7);
            frames.paint(at, viewport);
        }
        assert_eq!(frames.paints, HISTORY as u64 + 101);
        assert_eq!(frames.first, Some(first));
        assert_eq!(frames.distribution(|_| true)["count"], HISTORY);
        assert_eq!(frames.distribution(|_| true)["max"], 7);
    }

    #[test]
    fn cadence_distinguishes_viewport_changes_from_long_intervals() {
        let mut frames = Frames::default();
        let start = Instant::now();
        let wide = size(px(1000.), px(660.));
        let narrow = size(px(872.), px(620.));
        for (ms, viewport) in [
            (0, wide),
            (16, wide),
            (48, narrow),
            (148, wide),
            (164, wide),
        ] {
            frames.paint(start + Duration::from_millis(ms), viewport);
        }
        let cadence = frames.cadence();
        assert_eq!(frames.viewport_change_paints, 2);
        assert_eq!(cadence["same_viewport_us"]["count"], 2);
        assert_eq!(cadence["same_viewport_us"]["max"], 16_000);
        assert_eq!(cadence["changed_viewport_us"]["count"], 1);
        assert_eq!(cadence["changed_viewport_us"]["max"], 32_000);
        assert_eq!(cadence["long_gap_us"]["count"], 1);
        assert_eq!(cadence["long_gap_us"]["max"], 100_000);
    }

    #[test]
    fn unavailable_wakeups_are_distinct_from_switch_counts_and_zero() {
        let sample = "nr_voluntary_switches : 23\nse.statistics.nr_wakeups_local : 15\n";
        assert_eq!(wakeups(sample), None);
        assert_eq!(counter(sample, "nr_voluntary_switches"), Some(23));
        assert_eq!(wakeups("se.statistics.nr_wakeups : 0"), Some(0));
        assert_eq!(wakeups("nr_wakeups : 6"), Some(6));
        assert_eq!(wakeups("nr_wakeups : bogus"), None);
        assert_eq!(delta(Some(5), Some(7)), Some(2));
        assert_eq!(delta(None, Some(7)), None);
        assert_eq!(delta(Some(10), Some(1)), None);
    }

    #[test]
    fn run_time_distinguishes_zero_wait_from_unavailable_accounting() {
        let times = run_time("40181000 0 27\n").unwrap();
        assert_eq!(times.cpu_ns, 40181000);
        assert_eq!(times.runnable_wait_ns, 0);
        assert!(run_time("0 0 0").is_none());
        assert!(run_time("21 400").is_none());
        assert!(run_time("21 400 7 5").is_none());
        assert!(run_time("21 unavailable 7").is_none());
    }
}
