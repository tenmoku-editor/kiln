// SPDX-License-Identifier: Apache-2.0
//! Cooperative pacing for dedicated worker threads. Keep checkpoints outside
//! shared locks and off UI and async executor threads.
use std::{
    sync::atomic::{AtomicU64, Ordering},
    thread,
    time::Duration,
};

// One 16 ms Xvfb refresh plus a small allowance for drawing. Tune per app.
const INPUT_MS: u64 = 20;

/// One monotonic millisecond clock is shared by the input handler and workers.
/// Only the timestamp crosses threads, so there is no other data to publish.
#[derive(Default)]
pub(super) struct InputPause(AtomicU64);

impl InputPause {
    pub(super) fn record(&self, now: u64) {
        self.0
            .store(now.saturating_add(INPUT_MS), Ordering::Relaxed);
    }

    pub(super) fn worker(&self) -> Worker<'_> {
        Worker {
            input: self,
            work_until: 0,
        }
    }
}

pub(super) struct Worker<'a> {
    input: &'a InputPause,
    work_until: u64,
}

impl Worker<'_> {
    fn pause_ms(&self, now: u64) -> u64 {
        if now < self.work_until {
            return 0;
        }
        self.input.0.load(Ordering::Relaxed).saturating_sub(now)
    }

    // Even held keys leave a work interval after each requested sleep.
    fn resumed(&mut self, now: u64, slept_ms: u64) {
        self.work_until = now.saturating_add(slept_ms);
    }

    pub(super) fn checkpoint(&mut self, clock: impl Fn() -> u64) {
        let wait = self.pause_ms(clock());
        if wait != 0 {
            thread::sleep(Duration::from_millis(wait));
            self.resumed(clock(), wait);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::InputPause;

    #[test]
    fn idle_and_repeated_input() {
        let input = InputPause::default();
        let worker = input.worker();
        assert_eq!(worker.pause_ms(0), 0);
        input.record(100);
        assert_eq!(worker.pause_ms(105), 15);
        input.record(110);
        assert_eq!(worker.pause_ms(115), 15);
        assert_eq!(worker.pause_ms(130), 0);
    }

    #[test]
    fn sustained_keys_allow_each_worker_a_work_interval() {
        let input = InputPause::default();
        let mut first = input.worker();
        let second = input.worker();
        input.record(0);
        let wait = first.pause_ms(0);
        first.resumed(22, wait);
        for time in 22..42 {
            input.record(time);
            assert_eq!(first.pause_ms(time), 0);
            assert_eq!(second.pause_ms(time), 20);
        }
        assert_eq!(first.pause_ms(42), 19);
    }
}
