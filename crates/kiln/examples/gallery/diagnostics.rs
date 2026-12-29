// SPDX-License-Identifier: Apache-2.0

//! One bounded recorder for the single-window Gallery. No polling or animation frames.

use std::{cell::RefCell, collections::VecDeque, fs, rc::Rc, time::Instant};

use gpui::{App, Global, IntoElement, Styled as _, canvas};
use serde_json::{Value, json};

const HISTORY: usize = 4096;

#[derive(Default)]
struct Frames {
    paints: u64,
    last: Option<Instant>,
    intervals: VecDeque<u128>,
}

impl Frames {
    fn paint(&mut self, now: Instant) {
        self.paints += 1;
        if let Some(last) = self.last.replace(now) {
            if self.intervals.len() == HISTORY {
                self.intervals.pop_front();
            }
            self.intervals
                .push_back(now.duration_since(last).as_micros());
        }
    }

    fn distribution(&self) -> Value {
        let mut intervals: Vec<_> = self.intervals.iter().copied().collect();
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
}

fn counter(input: &str, name: &str) -> Option<u64> {
    input.lines().find_map(|line| {
        let (key, value) = line.split_once(':')?;
        (key.trim() == name)
            .then(|| value.trim().parse().ok())
            .flatten()
    })
}

struct Schedule {
    wakeups: Option<u64>,
    voluntary_switches: Option<u64>,
}

impl Schedule {
    fn read() -> Self {
        let sched = fs::read_to_string("/proc/thread-self/sched").unwrap_or_default();
        Self {
            wakeups: counter(&sched, "se.statistics.nr_wakeups"),
            voluntary_switches: counter(&sched, "nr_voluntary_switches"),
        }
    }
}

fn delta(before: Option<u64>, after: Option<u64>) -> Option<u64> {
    after?.checked_sub(before?)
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
        let report = json!({
            "gallery_diagnostics": 1,
            "elapsed_us": started.elapsed().as_micros(),
            "content_paints": frames.paints,
            "paint_interval_us": frames.distribution(),
            "main_thread_wakeups": delta(before.wakeups, end.wakeups),
            "main_thread_voluntary_switches": delta(before.voluntary_switches, end.voluntary_switches),
        });
        eprintln!("{report}");
        std::future::ready(())
    }).detach();
}

pub(super) fn marker(cx: &App) -> Option<impl IntoElement> {
    let recorder = cx.try_global::<Recorder>()?.clone();
    Some(
        canvas(
            |_, _, _| (),
            move |_, (), _, _| {
                recorder.0.borrow_mut().paint(Instant::now());
            },
        )
        .absolute()
        .size_full(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn bounded_intervals_preserve_total_paints_and_use_nearest_rank() {
        let mut frames = Frames::default();
        let mut at = Instant::now();
        frames.paint(at);
        assert_eq!(frames.distribution(), Value::Null);
        for gap in 1..=100 {
            at += Duration::from_micros(gap);
            frames.paint(at);
        }
        assert_eq!(
            frames.distribution(),
            json!({"count":100,"p50":50,"p95":95,"p99":99,"max":100})
        );
        for _ in 0..HISTORY {
            at += Duration::from_micros(7);
            frames.paint(at);
        }
        assert_eq!(frames.paints, HISTORY as u64 + 101);
        assert_eq!(frames.distribution()["count"], HISTORY);
        assert_eq!(frames.distribution()["max"], 7);
    }

    #[test]
    fn unavailable_wakeups_are_distinct_from_switch_counts_and_zero() {
        let sample = "nr_voluntary_switches : 23\nse.statistics.nr_wakeups_local : 15\n";
        assert_eq!(counter(sample, "se.statistics.nr_wakeups"), None);
        assert_eq!(counter(sample, "nr_voluntary_switches"), Some(23));
        assert_eq!(
            counter("se.statistics.nr_wakeups : 0", "se.statistics.nr_wakeups"),
            Some(0)
        );
        assert_eq!(delta(Some(5), Some(7)), Some(2));
        assert_eq!(delta(None, Some(7)), None);
        assert_eq!(delta(Some(10), Some(1)), None);
    }
}
