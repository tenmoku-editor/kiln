// SPDX-License-Identifier: Apache-2.0
//! Request an early frame on GPUI's timer-driven X11 backend. Route an
//! Expose to the owning window so GPUI draws through its usual event loop.
use gpui::{App, Subscription, Window};
use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};

/// Counts redraw requests acknowledged by the server. Presentation may
/// still be pending or coalesced with another request.
#[derive(Clone, Default)]
pub struct RedrawStats(Arc<AtomicUsize>);

impl RedrawStats {
    /// A zero count throughout interaction can indicate timer fallback.
    pub fn acknowledged(&self) -> usize {
        self.0.load(Ordering::Relaxed)
    }
}

/// Ask for an earlier redraw on keystrokes delivered to this window.
/// Keep the subscription for the window's lifetime. Drop it to stop.
/// Returns None on backends without the XCB frame timer. If a connection
/// fails later, GPUI continues to draw at its usual cadence.
pub fn on_keystroke(window: &Window, cx: &mut App) -> Option<(Subscription, RedrawStats)> {
    #[cfg(target_os = "linux")]
    {
        let stats = RedrawStats::default();
        let mut request = x11::requester(window, stats.clone())?;
        let target = window.window_handle();
        let start = std::time::Instant::now();
        let subscription = cx.intercept_keystrokes(move |_, window, _| {
            if window.window_handle() == target {
                request(start.elapsed().as_millis() as u64);
            }
        });
        Some((subscription, stats))
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (window, cx);
        None
    }
}

#[cfg(target_os = "linux")]
mod x11 {
    use super::{Ordering, RedrawStats, Window};
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use std::{sync::mpsc::sync_channel, thread};
    use x11rb::protocol::xproto::{ConnectionExt, EXPOSE_EVENT, EventMask, ExposeEvent};

    pub(super) fn requester(
        window: &Window,
        stats: RedrawStats,
    ) -> Option<impl FnMut(u64) + use<>> {
        let handle = HasWindowHandle::window_handle(window).ok()?;
        let RawWindowHandle::Xcb(xcb) = handle.as_raw() else {
            return None;
        };
        let window = xcb.window.get();
        // No X server I/O on the UI thread. Coalesce queued requests and fall
        // back to GPUI's regular frame timer if the connection is unavailable.
        let (send, receive) = sync_channel(1);
        thread::Builder::new()
            .name("kiln-input-redraw".into())
            .spawn(move || {
                let Ok((connection, _)) = x11rb::connect(None) else {
                    return;
                };
                for () in receive {
                    let event = ExposeEvent {
                        response_type: EXPOSE_EVENT,
                        window,
                        width: 1,
                        height: 1,
                        ..Default::default()
                    };
                    let Ok(cookie) =
                        connection.send_event(false, window, EventMask::NO_EVENT, event)
                    else {
                        break;
                    };
                    if cookie.check().is_err() {
                        break;
                    }
                    stats.0.fetch_add(1, Ordering::Relaxed);
                }
            })
            .ok()?;
        Some(throttle(move || send.try_send(()).is_ok()))
    }

    fn throttle(mut request: impl FnMut() -> bool) -> impl FnMut(u64) {
        let mut next = 0;
        move |now| {
            if now >= next && request() {
                next = now.saturating_add(16);
            }
        }
    }

    #[cfg(test)]
    mod tests {
        use super::throttle;

        #[test]
        fn coalesces_bursts_without_delaying_retries_after_a_full_queue() {
            let mut calls = 0;
            {
                let mut request = throttle(|| {
                    calls += 1;
                    calls != 1
                });
                for time in [0, 1, 2, 16, 17, 18] {
                    request(time);
                }
            }
            assert_eq!(calls, 3);
        }
    }
}

#[cfg(test)]
#[gpui::test]
fn unsupported_window_keeps_the_backend_timer(cx: &mut gpui::TestAppContext) {
    cx.add_empty_window().update(|window, cx| {
        assert!(on_keystroke(window, cx).is_none());
    });
}
