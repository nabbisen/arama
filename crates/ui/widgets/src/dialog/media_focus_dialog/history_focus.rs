//! T105 rework (review 206 R3): the media-focus history ← → buttons
//! are structurally identical to Settings → General's *Sub dir depth*
//! arrows (`general_settings/tests.rs`'s own doc comment) - a clamped,
//! two-ended range where each end disables the control that reached
//! it. The architect decided the successor (review 206 R3's table):
//! the *other* arrow, exactly the same pattern as *Sub dir depth*.
//!
//! Technique: `iced_test`'s `UserInterface` built directly from
//! `MediaFocusDialog::view()` (this crate, `arama-ui-widgets`, owns
//! the fix per handoff §11) - the same "focus by id, read after the
//! next frame with nothing applied by hand" technique `general_
//! settings/tests.rs` uses for the disclosure cases, and review 206
//! R2's `run_focus_task` (shared, `crate::test_support`) for the
//! replacement cases, which actually runs the `Task` `update()`
//! returns rather than hand-applying a stand-in focus operation.
//!
//! A three-entry history (`history_index` 0, 1, 2) exercises every
//! transition at both ends:
//! - ← at index 2 -> 1: stays enabled (disclosure).
//! - ← at index 1 -> 0: disables itself (replacement; focuses →).
//! - → at index 0 -> 1: stays enabled (disclosure).
//! - → at index 1 -> 2: disables itself (replacement; focuses ←).
//!
//! Every `HistoryPrevious`/`HistoryNext` press also always returns a
//! `similar_media()` refetch `Task` (unrelated to this fix, already
//! existing behaviour) - the disclosure tests discard it unrun, the
//! same way `update/tests.rs`'s own existing tests already do for
//! every other message. The replacement tests run the *real*,
//! returned `Task` (which batches the refetch together with the new
//! focus action) via `run_focus_task`, under an isolated
//! `ARAMA_DATA_HOME` (`crate::test_support::scratch_data_home`) so
//! that `similar_media()`'s real cache read, which the batched `Task`
//! does also execute, never reaches outside a scratch directory.
//!
//! Run first against unmodified `main` (before this task's changes -
//! no ids, no `keeps_focus`, `update.rs` returning only the refetch
//! `Task`) to confirm the replacement tests fail there because no
//! focus action is returned at all - see the review package's
//! evidence for the exact failure messages.
//!
//! **Review 206 round 4 (R10), added to every test in this file.** The
//! checks above all stopped at the press's own immediate `update()`
//! return, and never delivered the refetch's own later
//! `Message::SimilarMediaReady` - which is exactly how round 3's
//! real-window capture (`63`-`66`) caught a live defect these tests
//! missed: `SimilarMediaReady`'s handler unconditionally focused the
//! strip whenever it arrived non-empty, regardless of which press
//! started the fetch that produced it, overriding whatever focus the
//! history arrows (or the cache-lookup select) had just placed
//! synchronously. Every test below now also delivers that refetch's
//! result through a real `dialog.update()` call and checks focus
//! again afterward - which needs the refetch to actually come back
//! *non-empty* to exercise the bug at all (the old nonexistent-path
//! fixture always came back empty, which is why that shape alone could
//! not have caught this). `seed_similar_pair`, below, seeds a real,
//! minimal cache for exactly that - see its own doc comment.

use arama_cache::{
    CacheConfig, DbLocation, ImageCacheConfig, ImageCacheWriter, UpsertImageRequest,
};
use arama_env::cache_lookup_strategy::CacheLookupStrategy;
use iced::Size;
use iced::keyboard::{Key, key::Named};
use iced_test::core::Rectangle;
use iced_test::core::renderer::Headless;
use iced_test::core::widget::Id;
use iced_test::core::widget::operation::{self, Focusable, Operation, Outcome, focusable};
use iced_test::core::{Font, clipboard, mouse, time, window};
use iced_test::runtime::{UserInterface, user_interface};
use iced_test::simulator::{press_key, release_key};

use super::MediaFocusDialog;
use super::message::Message;
use crate::test_support::{DATA_HOME_TEST_LOCK, scratch_data_home};

type Renderer = iced_test::renderer::Renderer;

fn headless_renderer() -> Renderer {
    iced_test::futures::futures::executor::block_on(Renderer::new(
        Font::DEFAULT,
        iced::Pixels(16.0),
        std::env::var("ICED_TEST_BACKEND").ok().as_deref(),
    ))
    .expect("create a new headless renderer")
}

const WINDOW: Size = Size::new(800.0, 600.0);

fn build<'a>(
    element: impl Into<iced::Element<'a, Message, iced::Theme, Renderer>>,
    renderer: &mut Renderer,
) -> UserInterface<'a, Message, iced::Theme, Renderer> {
    UserInterface::build(element, WINDOW, user_interface::Cache::default(), renderer)
}

fn redraw(renderer: &mut Renderer, raw: &mut UserInterface<'_, Message, iced::Theme, Renderer>) {
    let _ = raw.update(
        &[iced_test::core::Event::Window(
            window::Event::RedrawRequested(time::Instant::now()),
        )],
        mouse::Cursor::Unavailable,
        renderer,
        &mut clipboard::Null,
        &mut Vec::new(),
    );
}

struct FocusedId {
    found: Option<Id>,
}

impl Operation<()> for FocusedId {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation<()>)) {
        operate(self);
    }

    fn focusable(&mut self, id: Option<&Id>, _bounds: Rectangle, state: &mut dyn Focusable) {
        if state.is_focused() {
            self.found = id.cloned();
        }
    }

    fn finish(&self) -> Outcome<()> {
        Outcome::None
    }
}

fn focused_id(
    renderer: &Renderer,
    raw: &mut UserInterface<'_, Message, iced::Theme, Renderer>,
) -> Option<Id> {
    let mut probe = FocusedId { found: None };
    raw.operate(renderer, &mut probe);
    probe.found
}

/// Review 206 round 4 (R10): seeds a real, minimal image cache - at
/// whatever `cache_storage_path()` resolves to under the caller's own
/// `ARAMA_DATA_HOME`, which must already be set to a scratch directory
/// before this runs - and returns the target file's own path. The
/// file's bytes are inert fixture content (never decoded; `arama-ai`'s
/// similarity is computed from the CLIP vectors stored directly below,
/// the same reasoning `media_focus_dialog/similar_media/tests.rs`
/// already relies on), but the path itself is real, so `similar_
/// media()`'s own `path.canonicalize()` succeeds and the lookup
/// actually returns the one seeded match rather than an empty result.
///
/// This is needed because this round's own bug only shows up once the
/// strip actually becomes non-empty - the pre-round-4 fixture below
/// (`dialog_with_three_entry_history`'s own nonexistent paths) always
/// came back empty, which could not have exercised it either way.
fn seed_similar_pair(scratch: &std::path::Path) -> std::path::PathBuf {
    std::fs::create_dir_all(scratch).expect("create scratch ARAMA_DATA_HOME");
    let target = scratch.join("history-focus-target.jpg");
    let similar = scratch.join("history-focus-similar.jpg");
    std::fs::write(&target, b"fixture content").expect("create target fixture file");
    std::fs::write(&similar, b"fixture content").expect("create similar fixture file");

    let cache_config = CacheConfig {
        db_location: DbLocation::Custom(
            arama_env::cache_storage_path()
                .expect("cache_storage_path must resolve under a scratch ARAMA_DATA_HOME"),
        ),
        read_conns: 2,
        // `None`, not `cache_thumbnail_dir_path()` - a real thumbnail_
        // dir makes `upsert` actually decode the fixture file to
        // generate one, which fails since it is inert bytes, not a
        // real JPEG (`media_focus_dialog/similar_media/tests.rs`'s own
        // `TestCache` makes the same choice, for the same reason).
        // Similarity itself is computed from the stored CLIP vector,
        // never from a thumbnail.
        thumbnail_dir: None,
    };
    let writer = ImageCacheWriter::as_session(ImageCacheConfig { cache_config })
        .expect("open image cache writer under scratch ARAMA_DATA_HOME");
    writer
        .upsert(UpsertImageRequest {
            path: target.clone(),
            clip_vector: Some(vec![1.0, 0.0, 0.0]),
        })
        .expect("upsert target entry");
    writer
        .upsert(UpsertImageRequest {
            path: similar,
            clip_vector: Some(vec![1.0, 0.0, 0.0]),
        })
        .expect("upsert similar entry");

    target
}

/// A dialog with a three-entry history, current index 2 (the last),
/// every entry pointing at the same real, seeded `path` (review 206
/// round 4/R10 - see `seed_similar_pair`'s own doc comment for why a
/// real path is needed now). Pushing the two extra entries goes
/// through the real `update()` (`Message::SimilarMediaItemDoubleClicked`)
/// so `history`/`history_index` stay consistent with each other, the
/// same as the real app - its own returned (real-cache-reading) `Task`
/// is simply never run here, exactly as `update/tests.rs`'s own
/// existing tests already do for every message whose `Task` this file
/// does not care about.
fn dialog_with_three_entry_history(path: std::path::PathBuf) -> MediaFocusDialog {
    let mut dialog =
        MediaFocusDialog::new(path.clone(), CacheLookupStrategy::default(), 0.5, None);
    let _ = dialog.update(Message::SimilarMediaItemDoubleClicked(path.clone()), 1.0);
    let _ = dialog.update(Message::SimilarMediaItemDoubleClicked(path), 1.0);
    dialog
}

/// Focuses `target_id`, taps Enter, and returns the messages the
/// widget tree published together with the `Cache` the caller must
/// carry into the next frame - the same shape `general_settings/
/// tests.rs`'s own `tap_enter_on_id` uses.
fn tap_enter_on_id(
    dialog: &MediaFocusDialog,
    target_id: &'static str,
) -> (Vec<Message>, Renderer, user_interface::Cache) {
    let mut renderer = headless_renderer();
    let element = dialog.view();
    let mut raw = build(element, &mut renderer);
    redraw(&mut renderer, &mut raw);

    let mut focus_op = focusable::focus::<Message>(Id::from(target_id));
    raw.operate(
        &renderer,
        &mut operation::black_box::<Message, _>(&mut focus_op),
    );
    redraw(&mut renderer, &mut raw);

    let mut messages = Vec::new();
    let _ = raw.update(
        &[
            press_key(Key::Named(Named::Enter), None),
            release_key(Key::Named(Named::Enter)),
        ],
        mouse::Cursor::Unavailable,
        &mut renderer,
        &mut clipboard::Null,
        &mut messages,
    );
    let cache = raw.into_cache();
    (messages, renderer, cache)
}

/// Disclosure cases: nothing applied by hand, nothing run - `.keeps_
/// focus` is the widget tree's own automatic mechanism, no `Task`
/// needs to run for it to take effect.
///
/// Only the carried-forward `Cache` - which is what actually holds the
/// diffing/focus bookkeeping `.keeps_focus` relies on - is reused for
/// the next frame; the `Renderer` passed in by the caller is dropped
/// in favour of a fresh one. Reusing the same `Renderer` would mean
/// looking up the dialog's own current-item image's raster handle a
/// second time, since a disclosure test never changes `history_index`
/// between frames here - and a second lookup of a handle whose first
/// decode already failed is `iced_tiny_skia`'s own "Image should be
/// allocated" panic (`raster.rs`), not a bug in this fix.
fn focused_id_after_next_frame(
    dialog: &MediaFocusDialog,
    renderer: Renderer,
    cache: user_interface::Cache,
) -> Option<Id> {
    drop(renderer);
    let mut renderer = headless_renderer();
    let element = dialog.view();
    let mut raw = UserInterface::build(element, WINDOW, cache, &mut renderer);
    redraw(&mut renderer, &mut raw);
    focused_id(&renderer, &mut raw)
}

/// Review 206 round 4 (R10): runs `message` through `dialog.update()`
/// (the real `Task` this returns, including its own batched refetch,
/// via `run_focus_task`), reads focus right after - the same check
/// every test in this file already did before this round - then finds
/// that refetch's own `Message::SimilarMediaReady` among the outputs
/// `run_focus_task` collects and delivers *that* to `dialog.update()`
/// too, running whatever `Task` it returns, and reads focus again.
/// Returns `(after_press, after_refetch)` - the two must agree for
/// every history arrow press and for the cache-lookup select's own
/// change, which the tests before this round never checked, because
/// they never ran the refetch to completion at all.
fn focus_before_and_after_refetch(
    dialog: &mut MediaFocusDialog,
    message: Message,
    renderer: Renderer,
    cache: user_interface::Cache,
) -> (Option<Id>, Option<Id>) {
    // `renderer` (from the caller's own `tap_enter_on_id`) has already
    // looked up the current item's image once, on the pre-press frame -
    // a fresh renderer here avoids `iced_tiny_skia`'s "Image should be
    // allocated" panic on this build's own lookup of that same path
    // (see the second build's comment below for the full explanation).
    drop(renderer);
    let mut renderer = headless_renderer();
    let task = dialog.update(message, 1.0);

    let element = dialog.view();
    let mut raw = UserInterface::build(element, WINDOW, cache, &mut renderer);
    redraw(&mut renderer, &mut raw);

    let outputs = crate::test_support::run_focus_task(task, &mut renderer, &mut raw);
    let after_press = focused_id(&renderer, &mut raw);

    let ready = outputs
        .into_iter()
        .find(|m| matches!(m, Message::SimilarMediaReady(_)))
        .expect(
            "HistoryPrevious/HistoryNext/CacheLookupStrategyChanged always batch a \
             similar_media refetch",
        );

    let cache = raw.into_cache();
    let task = dialog.update(ready, 1.0);
    // The refetch never changes `history_index` - this build shows the
    // exact same current-item image path the build above already
    // looked up once on `renderer`. A fresh renderer here avoids the
    // same `iced_tiny_skia` "Image should be allocated" panic
    // `focused_id_after_next_frame`'s own doc comment explains (a
    // second lookup, same renderer, of a path whose first decode
    // already failed) - only the `Cache` (the diffing/focus
    // bookkeeping) is carried forward, not the renderer.
    drop(renderer);
    let mut renderer = headless_renderer();
    let element = dialog.view();
    let mut raw = UserInterface::build(element, WINDOW, cache, &mut renderer);
    redraw(&mut renderer, &mut raw);
    let _ = crate::test_support::run_focus_task(task, &mut renderer, &mut raw);
    let after_refetch = focused_id(&renderer, &mut raw);

    (after_press, after_refetch)
}

#[test]
fn history_previous_at_index_2_keeps_focus_on_previous() {
    let _guard = DATA_HOME_TEST_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let previous_env = std::env::var_os(arama_env::DATA_HOME_ENV_VAR);
    let scratch = scratch_data_home("history-previous-keeps-focus");
    unsafe {
        std::env::set_var(arama_env::DATA_HOME_ENV_VAR, &scratch);
    }
    let target = seed_similar_pair(&scratch);

    let dialog = dialog_with_three_entry_history(target);
    let (messages, renderer, cache) =
        tap_enter_on_id(&dialog, MediaFocusDialog::HISTORY_PREVIOUS_ID);
    eprintln!("=== Enter on ← at index 2 -> {messages:?} ===");
    assert!(
        messages
            .iter()
            .any(|m| matches!(m, Message::HistoryPrevious)),
        "pressing ← at index 2 must publish HistoryPrevious - got {messages:?}"
    );

    let found = focused_id_after_next_frame(&dialog, renderer, cache);
    eprintln!(
        "=== focus after ← 2 -> 1, nothing applied -> {found:?} (expected Some(previous)) ==="
    );
    assert_eq!(
        found,
        Some(Id::from(MediaFocusDialog::HISTORY_PREVIOUS_ID)),
        "T105: ← stays enabled after a press at index 2 (a disclosure) and must keep its own \
         focus. Found {found:?} instead."
    );

    // T105 rework (review 206 round 4, R10): a fresh press/update
    // cycle, this time run all the way through its own refetch's
    // SimilarMediaReady - the check above never did that.
    let mut dialog = dialog;
    let (messages, renderer, cache) =
        tap_enter_on_id(&dialog, MediaFocusDialog::HISTORY_PREVIOUS_ID);
    let message = messages
        .into_iter()
        .find(|m| matches!(m, Message::HistoryPrevious))
        .expect("asserted present above");
    let (after_press, after_refetch) =
        focus_before_and_after_refetch(&mut dialog, message, renderer, cache);
    eprintln!(
        "=== after running ← 2 -> 1's own real Task -> {after_press:?}; after delivering its \
         refetch's SimilarMediaReady -> {after_refetch:?} (expected Some(previous) both times) \
         ==="
    );
    assert_eq!(
        after_press,
        Some(Id::from(MediaFocusDialog::HISTORY_PREVIOUS_ID)),
        "T105: running ← 2 -> 1's own real Task must leave focus on ← itself. Found \
         {after_press:?} instead."
    );
    assert_eq!(
        after_refetch,
        Some(Id::from(MediaFocusDialog::HISTORY_PREVIOUS_ID)),
        "T105 (review 206 round 4, R10): ← 2 -> 1's own refetch must not move focus to the \
         strip once its SimilarMediaReady arrives non-empty - ← already kept its own focus via \
         `keeps_focus`. Found {after_refetch:?} instead (on 31d0a16, SimilarMediaReady \
         unconditionally focuses the strip whenever it is non-empty, regardless of which press \
         started the fetch)."
    );

    unsafe {
        match &previous_env {
            Some(value) => std::env::set_var(arama_env::DATA_HOME_ENV_VAR, value),
            None => std::env::remove_var(arama_env::DATA_HOME_ENV_VAR),
        }
    }
    let _ = std::fs::remove_dir_all(&scratch);
}

#[test]
fn history_previous_at_index_1_focuses_next() {
    let _guard = DATA_HOME_TEST_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let previous_env = std::env::var_os(arama_env::DATA_HOME_ENV_VAR);
    let scratch = scratch_data_home("history-previous-focuses-next");
    unsafe {
        std::env::set_var(arama_env::DATA_HOME_ENV_VAR, &scratch);
    }
    let target = seed_similar_pair(&scratch);

    let mut dialog = dialog_with_three_entry_history(target);
    let _ = dialog.update(Message::HistoryPrevious, 1.0); // index 2 -> 1
    let (messages, renderer, cache) =
        tap_enter_on_id(&dialog, MediaFocusDialog::HISTORY_PREVIOUS_ID);
    eprintln!("=== Enter on ← at index 1 -> {messages:?} ===");
    assert!(
        messages
            .iter()
            .any(|m| matches!(m, Message::HistoryPrevious)),
        "pressing ← at index 1 must publish HistoryPrevious - got {messages:?}"
    );
    let message = messages
        .into_iter()
        .find(|m| matches!(m, Message::HistoryPrevious))
        .expect("asserted present above");

    let (after_press, after_refetch) =
        focus_before_and_after_refetch(&mut dialog, message, renderer, cache);
    eprintln!(
        "=== focus after running ← 1 -> 0's own returned Task (← now disabled) -> \
         {after_press:?} (expected Some(next)); after delivering its refetch's \
         SimilarMediaReady -> {after_refetch:?} (expected Some(next) too) ==="
    );
    assert_eq!(
        after_press,
        Some(Id::from(MediaFocusDialog::HISTORY_NEXT_ID)),
        "T105 (review 206 R3, R2): ← disables itself at index 0 - a replacement; `update.rs` \
         must return a Task that focuses → explicitly instead, in the same update - and \
         actually running that real Task must land focus there. On unmodified main, \
         `update.rs` returns only the refetch Task for this transition, so no focus action is \
         returned at all. Found {after_press:?} instead."
    );
    assert_eq!(
        after_refetch,
        Some(Id::from(MediaFocusDialog::HISTORY_NEXT_ID)),
        "T105 (review 206 round 4, R10): ← 1 -> 0's own refetch must not move focus off → and \
         onto the strip once its SimilarMediaReady arrives non-empty - → is this transition's \
         own, already-placed successor. Found {after_refetch:?} instead (on 31d0a16, \
         SimilarMediaReady unconditionally focuses the strip whenever it is non-empty)."
    );

    unsafe {
        match &previous_env {
            Some(value) => std::env::set_var(arama_env::DATA_HOME_ENV_VAR, value),
            None => std::env::remove_var(arama_env::DATA_HOME_ENV_VAR),
        }
    }
    let _ = std::fs::remove_dir_all(&scratch);
}

#[test]
fn history_next_at_index_0_keeps_focus_on_next() {
    let _guard = DATA_HOME_TEST_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let previous_env = std::env::var_os(arama_env::DATA_HOME_ENV_VAR);
    let scratch = scratch_data_home("history-next-keeps-focus");
    unsafe {
        std::env::set_var(arama_env::DATA_HOME_ENV_VAR, &scratch);
    }
    let target = seed_similar_pair(&scratch);

    let mut dialog = dialog_with_three_entry_history(target);
    let _ = dialog.update(Message::HistoryPrevious, 1.0); // index 2 -> 1
    let _ = dialog.update(Message::HistoryPrevious, 1.0); // index 1 -> 0
    let (messages, renderer, cache) = tap_enter_on_id(&dialog, MediaFocusDialog::HISTORY_NEXT_ID);
    eprintln!("=== Enter on → at index 0 -> {messages:?} ===");
    assert!(
        messages.iter().any(|m| matches!(m, Message::HistoryNext)),
        "pressing → at index 0 must publish HistoryNext - got {messages:?}"
    );

    let found = focused_id_after_next_frame(&dialog, renderer, cache);
    eprintln!("=== focus after → 0 -> 1, nothing applied -> {found:?} (expected Some(next)) ===");
    assert_eq!(
        found,
        Some(Id::from(MediaFocusDialog::HISTORY_NEXT_ID)),
        "T105: → stays enabled after a press at index 0 (a disclosure) and must keep its own \
         focus. Found {found:?} instead."
    );

    // T105 rework (review 206 round 4, R10): same extension as the
    // other disclosure case above.
    let (messages, renderer, cache) = tap_enter_on_id(&dialog, MediaFocusDialog::HISTORY_NEXT_ID);
    let message = messages
        .into_iter()
        .find(|m| matches!(m, Message::HistoryNext))
        .expect("asserted present above");
    let (after_press, after_refetch) =
        focus_before_and_after_refetch(&mut dialog, message, renderer, cache);
    eprintln!(
        "=== after running → 0 -> 1's own real Task -> {after_press:?}; after delivering its \
         refetch's SimilarMediaReady -> {after_refetch:?} (expected Some(next) both times) ==="
    );
    assert_eq!(
        after_press,
        Some(Id::from(MediaFocusDialog::HISTORY_NEXT_ID)),
        "T105: running → 0 -> 1's own real Task must leave focus on → itself. Found \
         {after_press:?} instead."
    );
    assert_eq!(
        after_refetch,
        Some(Id::from(MediaFocusDialog::HISTORY_NEXT_ID)),
        "T105 (review 206 round 4, R10): → 0 -> 1's own refetch must not move focus to the \
         strip once its SimilarMediaReady arrives non-empty - → already kept its own focus via \
         `keeps_focus`. Found {after_refetch:?} instead (on 31d0a16, SimilarMediaReady \
         unconditionally focuses the strip whenever it is non-empty)."
    );

    unsafe {
        match &previous_env {
            Some(value) => std::env::set_var(arama_env::DATA_HOME_ENV_VAR, value),
            None => std::env::remove_var(arama_env::DATA_HOME_ENV_VAR),
        }
    }
    let _ = std::fs::remove_dir_all(&scratch);
}

#[test]
fn history_next_at_index_1_focuses_previous() {
    let _guard = DATA_HOME_TEST_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let previous_env = std::env::var_os(arama_env::DATA_HOME_ENV_VAR);
    let scratch = scratch_data_home("history-next-focuses-previous");
    unsafe {
        std::env::set_var(arama_env::DATA_HOME_ENV_VAR, &scratch);
    }
    let target = seed_similar_pair(&scratch);

    let mut dialog = dialog_with_three_entry_history(target);
    let _ = dialog.update(Message::HistoryPrevious, 1.0); // index 2 -> 1
    let (messages, renderer, cache) = tap_enter_on_id(&dialog, MediaFocusDialog::HISTORY_NEXT_ID);
    eprintln!("=== Enter on → at index 1 -> {messages:?} ===");
    assert!(
        messages.iter().any(|m| matches!(m, Message::HistoryNext)),
        "pressing → at index 1 must publish HistoryNext - got {messages:?}"
    );
    let message = messages
        .into_iter()
        .find(|m| matches!(m, Message::HistoryNext))
        .expect("asserted present above");

    let (after_press, after_refetch) =
        focus_before_and_after_refetch(&mut dialog, message, renderer, cache);
    eprintln!(
        "=== focus after running → 1 -> 2's own returned Task (→ now disabled) -> \
         {after_press:?} (expected Some(previous)); after delivering its refetch's \
         SimilarMediaReady -> {after_refetch:?} (expected Some(previous) too) ==="
    );
    assert_eq!(
        after_press,
        Some(Id::from(MediaFocusDialog::HISTORY_PREVIOUS_ID)),
        "T105 (review 206 R3, R2): → disables itself at index 2 - a replacement; `update.rs` \
         must return a Task that focuses ← explicitly instead, in the same update - and \
         actually running that real Task must land focus there. On unmodified main, \
         `update.rs` returns only the refetch Task for this transition, so no focus action is \
         returned at all. Found {after_press:?} instead."
    );
    assert_eq!(
        after_refetch,
        Some(Id::from(MediaFocusDialog::HISTORY_PREVIOUS_ID)),
        "T105 (review 206 round 4, R10): → 1 -> 2's own refetch must not move focus off ← and \
         onto the strip once its SimilarMediaReady arrives non-empty - ← is this transition's \
         own, already-placed successor. Found {after_refetch:?} instead (on 31d0a16, \
         SimilarMediaReady unconditionally focuses the strip whenever it is non-empty)."
    );

    unsafe {
        match &previous_env {
            Some(value) => std::env::set_var(arama_env::DATA_HOME_ENV_VAR, value),
            None => std::env::remove_var(arama_env::DATA_HOME_ENV_VAR),
        }
    }
    let _ = std::fs::remove_dir_all(&scratch);
}

/// Review 206 round 4 (R10): the cache-lookup select's own refetch must
/// not move focus to the strip either. `update.rs`'s own
/// `CacheLookupStrategyChanged` arm never returns an explicit focus
/// `Task` of its own at all (the select keeps/moves its own focus at
/// the widget level, outside this dialog's `update()`) - so whatever
/// already held focus beforehand must still hold it both right after
/// this message's own `update()` call and after its refetch's
/// `SimilarMediaReady` arrives. Standing in for "wherever the select's
/// own on-choice placement left it" by focusing another, already-id'd
/// control directly (the same stand-in technique `app`'s own
/// `prune_completion_does_not_steal_focus_back_from_a_control_the_
/// user_moved_to` uses for "the user moved on").
#[test]
fn cache_lookup_strategy_changed_does_not_move_focus_to_the_strip() {
    let _guard = DATA_HOME_TEST_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let previous_env = std::env::var_os(arama_env::DATA_HOME_ENV_VAR);
    let scratch = scratch_data_home("cache-lookup-strategy-changed");
    unsafe {
        std::env::set_var(arama_env::DATA_HOME_ENV_VAR, &scratch);
    }
    let target = seed_similar_pair(&scratch);

    let mut dialog = dialog_with_three_entry_history(target);

    let mut renderer = headless_renderer();
    let element = dialog.view();
    let mut raw = build(element, &mut renderer);
    redraw(&mut renderer, &mut raw);
    let mut focus_op = focusable::focus::<Message>(Id::from(MediaFocusDialog::HISTORY_PREVIOUS_ID));
    raw.operate(
        &renderer,
        &mut operation::black_box::<Message, _>(&mut focus_op),
    );
    redraw(&mut renderer, &mut raw);
    let cache = raw.into_cache();

    let (after_press, after_refetch) = focus_before_and_after_refetch(
        &mut dialog,
        Message::CacheLookupStrategyChanged(CacheLookupStrategy::Everywhere),
        renderer,
        cache,
    );
    eprintln!(
        "=== focus after CacheLookupStrategyChanged's own update -> {after_press:?}; after its \
         refetch's SimilarMediaReady -> {after_refetch:?} (expected Some(history-previous) both \
         times) ==="
    );
    assert_eq!(
        after_press,
        Some(Id::from(MediaFocusDialog::HISTORY_PREVIOUS_ID)),
        "T105: CacheLookupStrategyChanged's own update() never returns a focus Task of its own, \
         so whatever already held focus must still hold it right after. Found {after_press:?} \
         instead."
    );
    assert_eq!(
        after_refetch,
        Some(Id::from(MediaFocusDialog::HISTORY_PREVIOUS_ID)),
        "T105 (review 206 round 4, R10): the select's own refetch must not move focus to the \
         strip once its SimilarMediaReady arrives non-empty - the select already keeps/moves \
         its own focus on its own press. Found {after_refetch:?} instead (on 31d0a16, \
         SimilarMediaReady unconditionally focuses the strip whenever it is non-empty)."
    );

    unsafe {
        match &previous_env {
            Some(value) => std::env::set_var(arama_env::DATA_HOME_ENV_VAR, value),
            None => std::env::remove_var(arama_env::DATA_HOME_ENV_VAR),
        }
    }
    let _ = std::fs::remove_dir_all(&scratch);
}
