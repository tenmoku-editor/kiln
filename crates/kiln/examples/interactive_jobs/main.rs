// SPDX-License-Identifier: Apache-2.0
//! A converter with two finite CPU jobs sharing its process.
//! Set KILN_JOB_POLICY=busy for the unpaced comparison.
#[path = "../converter.rs"]
#[allow(dead_code)]
mod converter;

use kiln::core::platform::lower_thread_priority;
mod pacing;
use pacing::InputPause;
use std::{sync::Arc, thread, time::Instant};

fn main() {
    let paced = match std::env::var("KILN_JOB_POLICY").as_deref() {
        Ok("busy") => false,
        Ok("paced") | Err(std::env::VarError::NotPresent) => true,
        _ => panic!("choose busy or paced"),
    };
    converter::run(move |cx| {
        let start = Instant::now();
        let clock = move || start.elapsed().as_millis() as u64;
        let pause = Arc::new(InputPause::default());
        if paced {
            let input = pause.clone();
            cx.intercept_keystrokes(move |_, _, _| input.record(clock()))
                .detach();
        }
        for index in 0..2 {
            let pause = pause.clone();
            thread::spawn(move || {
                lower_thread_priority();
                let mut worker = pause.worker();
                let mut chunks = 0_u64;
                let mut last = 0;
                let mut total = 0_u64;
                // Bound this demonstration even if the window is left open.
                while clock() < 60_000 {
                    worker.checkpoint(clock);
                    for n in 0..65_536_u64 {
                        total = total.wrapping_add((n + chunks).count_ones() as u64);
                    }
                    std::hint::black_box(total);
                    chunks += 1;
                    let now = clock();
                    if now - last >= 250 {
                        println!("progress {index} {now} {chunks}");
                        last = now;
                    }
                }
            });
        }
    });
}
