use std::time::Duration;

use iced::Subscription;

use super::{App, message::Message};

/// RFC 047 S6 / review 161 #3: how often the similar-pairs dialog's
/// progress line is refreshed while a scan is running. A snapshot read,
/// not a push - cheap enough at this interval that the exact value is
/// not load-bearing, just frequent enough to read as "live" rather than
/// stuck.
const SIMILAR_PAIRS_PROGRESS_INTERVAL: Duration = Duration::from_millis(150);

impl App {
    pub fn subscription(&self) -> Subscription<Message> {
        // RFC 044: `iced::keyboard::listen()` only fires for keys no
        // widget already claimed (it filters on
        // `event::Status::Ignored`) - Phase 0.1 confirmed every key arama
        // cares about (Escape, F6, Tab) is ignored today, so this is the
        // one subscription that reaches all of them.
        let key_sub = iced::keyboard::listen().map(|event| match event {
            iced::keyboard::Event::KeyPressed { key, modifiers, .. } => {
                Message::KeyPressed(key, modifiers)
            }
            _ => Message::NoOp,
        });

        // RFC 047 S6 / review 161 #3: only present while a scan is
        // actually in flight. The `.map` closure must not capture
        // anything (`Subscription::map`'s own requirement - confirmed
        // by hitting its const-eval panic when it first did), so this
        // emits a bare tick; `handle_similar_pairs_progress_tick` is
        // where the live `ScanControl` snapshot is actually read, with
        // `&self` access `subscription()` does not need here.
        let similar_pairs_progress_sub = if self.similar_pairs_scan.is_some() {
            iced::time::every(SIMILAR_PAIRS_PROGRESS_INTERVAL)
                .map(|_| Message::SimilarPairsProgressTick)
        } else {
            Subscription::none()
        };

        // T102 (snora 0.70 -> 0.74, RFC-148): `snora::toast::subscription`
        // and the `ToastSweep` message it drove are removed - the toast
        // stack keeps its own time and publishes a toast's own
        // `on_dismiss` when it is due, with no subscription from arama.

        // Review 209 (R10, replacing round 2's `window::events().map(...)`):
        // that version mapped *every* window event to a `Message` -
        // `Rescaled` to `WindowScaleFactorChanged`, everything else to
        // `Message::NoOp` - on the mistaken assumption that
        // `listen_with`'s own runtime filtered out the events this task
        // does not care about, the same way `key_sub` above relies on
        // `event::Status::Ignored` to filter keys. It does not:
        // `iced_futures::event::listen_with` only ever drops
        // `RedrawRequested` itself, so every window move, resize step,
        // focus change and file-hover event reached `update` as a
        // `NoOp`, and iced rebuilds `view()` after every message - one
        // full gallery rebuild (a cell per file, RFC 048 §1) per resize
        // step on a large library. `iced::event::listen_with`'s filter
        // function returns `Option<Message>` *before* any `Message` is
        // produced, so returning `None` for everything but `Rescaled`
        // drops those events at the source - no `NoOp` is ever built for
        // them, and no `view()` rebuild follows.
        // T110 (review 209 round 3, R13): `Resized` joins `Rescaled`
        // here, for the same reason and under the same discipline the
        // comment above already explains - `listen_with`'s own filter
        // still drops every other window event (moves, focus changes,
        // file-hover) at the source, so this still produces no message,
        // and so no `view()` rebuild, for any of those.
        let rescale_sub = iced::event::listen_with(|event, _status, _window_id| match event {
            iced::Event::Window(iced::window::Event::Rescaled(factor)) => {
                Some(Message::WindowScaleFactorChanged(factor))
            }
            iced::Event::Window(iced::window::Event::Resized(_)) => Some(Message::WindowResized),
            _ => None,
        });

        // Review 209 (R11): the window's own `Opened` event, answered in
        // `update` with a `Task` that reads that window's real scale
        // factor - see `Message::WindowOpened`'s doc comment for why
        // this replaced the boot-time `window::latest()` query that used
        // to live in `App::new`.
        let window_opened_sub = iced::window::open_events().map(Message::WindowOpened);

        Subscription::batch([
            key_sub,
            similar_pairs_progress_sub,
            rescale_sub,
            window_opened_sub,
        ])
    }
}
