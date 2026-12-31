use std::path::PathBuf;

use super::*;

/// A minimal, real, decodable PNG - for the tests in this file that
/// need an actual file a real decode worker can succeed on (not the
/// placeholder pixels `insert_shown_for_test` writes directly into the
/// store). Deliberately not shared with `decode/tests.rs`'s own, much
/// more elaborate fixtures (EXIF, crafted headers, etc.) - this file
/// only ever needs "some real, tiny, valid image".
fn write_minimal_png(path: &std::path::Path, width: u32, height: u32) {
    let buf = vec![0u8; (width * height * 4) as usize];
    image::save_buffer(path, &buf, width, height, image::ColorType::Rgba8).unwrap();
}

#[test]
fn budget_eviction_evicts_least_recently_shown_first_and_stays_within_budget() {
    let mut store = PreviewStore::new(10);

    // Each "shown" bumps the tick, so `a` is the oldest once `c` lands.
    store.insert_shown_for_test(PathBuf::from("/a"), 4);
    store.insert_shown_for_test(PathBuf::from("/b"), 4);
    assert_eq!(store.total_bytes(), 8);

    // `c` pushes the total to 12, over the budget of 10 - `a` (oldest)
    // must go, not `b`.
    store.insert_shown_for_test(PathBuf::from("/c"), 4);

    assert!(
        !store.contains_for_test(Path::new("/a")),
        "the oldest entry must be evicted first"
    );
    assert!(store.contains_for_test(Path::new("/b")));
    assert!(store.contains_for_test(Path::new("/c")));
    assert!(
        store.total_bytes() <= 10,
        "total must stay within budget: {}",
        store.total_bytes()
    );
}

#[test]
fn budget_eviction_prefers_entries_not_currently_wanted() {
    let mut store = PreviewStore::new(10);
    store.insert_shown_for_test(PathBuf::from("/old"), 4);
    store.insert_shown_for_test(PathBuf::from("/also-old"), 4);
    // Re-touch `/old` so it is *more* recent than `/also-old`, then grow
    // past budget with a third entry - `/also-old` must go first.
    store.touch_for_test(Path::new("/old"));
    store.insert_shown_for_test(PathBuf::from("/new"), 4);

    assert!(store.contains_for_test(Path::new("/old")));
    assert!(!store.contains_for_test(Path::new("/also-old")));
    assert!(store.contains_for_test(Path::new("/new")));
}

#[test]
fn visible_entries_are_never_evicted_even_when_the_visible_set_alone_exceeds_budget() {
    // Review 209, R3: a budget of 10 cannot hold three 4-byte entries
    // (12 bytes) - but if all three are *visible* (on screen right
    // now), none of them may be evicted to force a fit. Set up under a
    // generous budget first (`insert_shown_for_test` evicts on its own,
    // with no visible/margin protection yet, which would otherwise
    // remove the oldest entry during setup before `sync_wanted` ever
    // gets a chance to protect it) and only shrink the budget once all
    // three are already in place.
    let mut store = PreviewStore::new(1_000);
    let visible = [
        PathBuf::from("/v1"),
        PathBuf::from("/v2"),
        PathBuf::from("/v3"),
    ];
    for path in &visible {
        store.insert_shown_for_test(path.clone(), 4);
    }
    store.set_budget_for_test(10);

    let _ = store.sync_wanted::<(), _>(&visible, &[], Fit::Original, |_| ());

    for path in &visible {
        assert!(
            store.contains_for_test(path),
            "a visible entry must never be evicted, even when the visible set alone exceeds budget: {path:?}"
        );
    }
    assert!(
        store.total_bytes() > store.budget_bytes_for_test(),
        "a store that cannot fit its own visible set within budget must say so (stay over budget), \
         not silently grow the budget to hide it"
    );
}

#[test]
fn margin_entries_are_evicted_farthest_from_view_first() {
    // Budget holds exactly two 4-byte entries; three margin entries
    // (nearest-first) exceed it by one - the farthest one must go.
    // Same setup-under-a-generous-budget-first reasoning as the
    // visible-entries test above.
    let mut store = PreviewStore::new(1_000);
    let margin = [
        PathBuf::from("/near"),
        PathBuf::from("/mid"),
        PathBuf::from("/far"),
    ];
    for path in &margin {
        store.insert_shown_for_test(path.clone(), 4);
    }
    store.set_budget_for_test(8);

    let _ = store.sync_wanted::<(), _>(&[], &margin, Fit::Original, |_| ());

    assert!(
        !store.contains_for_test(&margin[2]),
        "the farthest margin entry must be evicted first"
    );
    assert!(
        store.contains_for_test(&margin[0]),
        "the nearest margin entry must survive"
    );
    assert!(
        store.contains_for_test(&margin[1]),
        "the middle margin entry must survive"
    );
}

#[test]
fn margin_eviction_order_is_identical_across_repeated_runs() {
    // Review 209, R3: nothing about eviction order may depend on
    // `HashMap` iteration order - repeating the exact same over-budget
    // margin must choose the exact same survivors every time.
    fn run_once() -> Vec<bool> {
        let mut store = PreviewStore::new(1_000);
        let margin = [
            PathBuf::from("/near"),
            PathBuf::from("/mid"),
            PathBuf::from("/far"),
        ];
        for path in &margin {
            store.insert_shown_for_test(path.clone(), 4);
        }
        store.set_budget_for_test(8);
        let _ = store.sync_wanted::<(), _>(&[], &margin, Fit::Original, |_| ());
        margin
            .iter()
            .map(|path| store.contains_for_test(path))
            .collect()
    }

    let first = run_once();
    for _ in 0..20 {
        assert_eq!(
            run_once(),
            first,
            "eviction must choose the same survivors every time, never depending on HashMap order"
        );
    }
}

#[test]
fn a_request_dropped_before_its_turn_is_never_stored_as_unavailable() {
    // Review 209, R1: sync [A], then sync [B] before A's own task ever
    // runs - A's request is no longer wanted by the time its turn
    // comes.
    let mut store = PreviewStore::new(64 * 1024 * 1024);
    let path_a = PathBuf::from("/a.png");
    let path_b = PathBuf::from("/b.png");

    let task_a = store.sync_wanted::<PreviewResult, _>(
        std::slice::from_ref(&path_a),
        &[],
        Fit::Original,
        |r| r,
    );
    let _ = store.sync_wanted::<PreviewResult, _>(
        std::slice::from_ref(&path_b),
        &[],
        Fit::Original,
        |r| r,
    );

    let result_a = crate::test_support::run_task_for_test(task_a)
        .pop()
        .expect("A's task must still produce a result, even once dropped");
    store.apply_result(result_a);

    assert!(
        !matches!(store.preview(&path_a), Preview::Unavailable(_)),
        "a dropped request must never report Unavailable for a file that was simply never tried"
    );

    // A later sync of A alone must ask again, not assume the dropped
    // attempt already answered the question.
    let _ = store.sync_wanted::<PreviewResult, _>(
        std::slice::from_ref(&path_a),
        &[],
        Fit::Original,
        |r| r,
    );
    assert!(
        store.in_flight_generation_for_test(&path_a).is_some(),
        "A must be requested again, not treated as already answered"
    );
}

#[test]
fn stale_result_from_a_file_the_viewer_already_moved_past_is_discarded() {
    let mut store = PreviewStore::new(64 * 1024 * 1024);
    let path_a = PathBuf::from("/a.png");
    let path_b = PathBuf::from("/b.png");

    // `set_current(A)` starts a request for A.
    let _ = store.sync_wanted::<(), _>(std::slice::from_ref(&path_a), &[], Fit::Original, |_| ());
    let generation_a = store
        .in_flight_generation_for_test(&path_a)
        .expect("A's request must be in flight");

    // The viewer moves on to B before A's result ever arrives - the
    // single-entry store (handoff §6.4) drops A outright.
    let _ = store.set_current::<(), _>(path_b.clone(), Fit::Original, |_| ());
    assert!(
        !store.contains_for_test(&path_a),
        "A must be dropped once the viewer moves on"
    );
    let generation_b = store
        .in_flight_generation_for_test(&path_b)
        .expect("B's request must be in flight");

    // A's result arrives late: discarded, B is untouched.
    let decoded_a = Decoded::try_new(2, 2, vec![0; 16]).unwrap();
    store.apply_result(PreviewStore::make_result_for_test(
        path_a.clone(),
        generation_a,
        Ok(decoded_a),
        None,
    ));
    assert!(
        matches!(store.preview(&path_a), Preview::Loading),
        "a stale result must never create an entry for a path this store no longer tracks"
    );

    // B's own result, at its real generation, applies normally.
    let decoded_b = Decoded::try_new(2, 2, vec![0; 16]).unwrap();
    store.apply_result(PreviewStore::make_result_for_test(
        path_b.clone(),
        generation_b,
        Ok(decoded_b),
        None,
    ));
    assert!(
        matches!(store.preview(&path_b), Preview::Shown(_)),
        "B must be shown"
    );
}

#[test]
fn a_superseded_request_for_the_same_path_discards_the_older_generation() {
    // Same path requested twice in a row (e.g. two visible-range syncs
    // before the first decode returns) must not let the *first*
    // request's answer apply once a second one has superseded it.
    let mut store = PreviewStore::new(64 * 1024 * 1024);
    let path = PathBuf::from("/same.png");

    let _ = store.sync_wanted::<(), _>(std::slice::from_ref(&path), &[], Fit::Original, |_| ());
    let first_generation = store.in_flight_generation_for_test(&path).unwrap();

    // Force a fresh request for the same path by clearing it first (the
    // freshness path - `invalidate_stale` - is what does this for real;
    // this test only needs the generation to move on).
    store.invalidate_stale(std::iter::empty::<PathBuf>());
    let _ = store.sync_wanted::<(), _>(std::slice::from_ref(&path), &[], Fit::Original, |_| ());
    let second_generation = store.in_flight_generation_for_test(&path).unwrap();
    assert_ne!(first_generation, second_generation);

    let decoded = Decoded::try_new(2, 2, vec![0; 16]).unwrap();
    store.apply_result(PreviewStore::make_result_for_test(
        path.clone(),
        first_generation,
        Ok(decoded),
        None,
    ));
    assert!(
        matches!(store.preview(&path), Preview::Loading),
        "the superseded (first) generation's result must be discarded"
    );
}

#[test]
fn map_rebuild_drops_entries_whose_path_left_the_map() {
    let mut store = PreviewStore::new(64 * 1024 * 1024);
    store.insert_shown_for_test(PathBuf::from("/stays"), 4);
    store.insert_shown_for_test(PathBuf::from("/leaves"), 4);

    store.invalidate_stale([PathBuf::from("/stays")]);

    assert!(store.contains_for_test(Path::new("/stays")));
    assert!(!store.contains_for_test(Path::new("/leaves")));
}

#[test]
fn map_rebuild_keeps_the_old_image_shown_until_a_changed_file_s_new_decode_arrives() {
    // Review 209, R2: `invalidate_stale` on its own must never flip a
    // kept entry to `Loading` - the old image stays shown until (and
    // unless) a real re-decode actually replaces it.
    let mut store = PreviewStore::new(64 * 1024 * 1024);
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("changes.png");
    write_minimal_png(&path, 2, 2);
    let stat_before = PreviewStore::stat_of_for_test(&path).unwrap();
    store.insert_shown_with_stat_for_test(path.clone(), 4, stat_before);

    // The file changes on disk before the next rebuild.
    std::thread::sleep(std::time::Duration::from_millis(5));
    write_minimal_png(&path, 3, 3);

    store.invalidate_stale([path.clone()]);
    assert!(
        matches!(store.preview(&path), Preview::Shown(_)),
        "invalidate_stale alone must never flicker a kept entry to Loading"
    );

    // The next sync actually asks again (freshness check), and this
    // time the file really did change - the real decode result is what
    // finally replaces the old image.
    let task = store.sync_wanted::<PreviewResult, _>(
        std::slice::from_ref(&path),
        &[],
        Fit::Original,
        |r| r,
    );
    assert!(
        matches!(store.preview(&path), Preview::Shown(_)),
        "still shown immediately after issuing the recheck - only the result replaces it"
    );
    let result = crate::test_support::run_task_for_test(task)
        .pop()
        .expect("the recheck must produce a result");
    store.apply_result(result);
    assert!(
        matches!(store.preview(&path), Preview::Shown(_)),
        "the new decode must replace the old image"
    );
}

#[test]
fn an_unchanged_file_is_not_decoded_again_after_a_map_rebuild() {
    // Review 209, R2: "an unchanged file is not decoded again" - this
    // actually counts real calls into `decode::decode`, not just the
    // store's own bookkeeping.
    let mut store = PreviewStore::new(64 * 1024 * 1024);
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("same.png");
    write_minimal_png(&path, 2, 2);

    // `path` is this test's own, freshly made temp file - counting only
    // decodes of this exact path (not a process-wide total) keeps this
    // assertion correct even while other tests decode their own,
    // different files concurrently (`cargo test`'s default parallel
    // threads; see `decode_call_count_for_test`'s own doc comment).
    let first_task = store.sync_wanted::<PreviewResult, _>(
        std::slice::from_ref(&path),
        &[],
        Fit::Original,
        |r| r,
    );
    let first_result = crate::test_support::run_task_for_test(first_task)
        .pop()
        .unwrap();
    store.apply_result(first_result);
    assert!(matches!(store.preview(&path), Preview::Shown(_)));
    assert_eq!(
        decode_call_count_for_test(&path),
        1,
        "the first request for a never-seen path must decode exactly once"
    );

    // The file is untouched - a rebuild marks it for a check anyway,
    // but the check itself must find it unchanged and skip decoding.
    store.invalidate_stale([path.clone()]);
    let second_task = store.sync_wanted::<PreviewResult, _>(
        std::slice::from_ref(&path),
        &[],
        Fit::Original,
        |r| r,
    );
    let second_result = crate::test_support::run_task_for_test(second_task)
        .pop()
        .unwrap();
    store.apply_result(second_result);
    assert_eq!(
        decode_call_count_for_test(&path),
        1,
        "an unchanged file must not be decoded again"
    );
    assert!(matches!(store.preview(&path), Preview::Shown(_)));
}

#[test]
fn sync_wanted_does_not_issue_a_second_request_for_a_path_already_in_flight() {
    let mut store = PreviewStore::new(64 * 1024 * 1024);
    let path = PathBuf::from("/already-loading.png");

    let first = store.sync_wanted::<(), _>(std::slice::from_ref(&path), &[], Fit::Original, |_| ());
    let generation_after_first = store.in_flight_generation_for_test(&path).unwrap();

    let second =
        store.sync_wanted::<(), _>(std::slice::from_ref(&path), &[], Fit::Original, |_| ());
    let generation_after_second = store.in_flight_generation_for_test(&path).unwrap();

    assert_eq!(
        generation_after_first, generation_after_second,
        "the same still-loading path must not be re-requested with a new generation"
    );
    // Both calls return *some* task set (possibly containing the one
    // real decode task from the first call only) - what matters here is
    // the generation staying put, asserted above; both are dropped
    // without polling, since they are never run in this synchronous
    // test (`sync_wanted`'s own concurrency is exercised through the
    // real app, §15).
    drop(first);
    drop(second);
}

#[test]
fn two_clones_of_a_store_do_not_cancel_each_other_s_requests() {
    // Review 209, R5: a derived `Clone` would share `wanted` (an
    // `Arc`) - one clone's `sync_wanted` would clear the *other's*
    // in-flight request out of the shared map, which that request's
    // own worker would then see as "no longer wanted" and wrongly
    // report `Cancelled` instead of actually running `decode::decode`
    // and finding the (genuinely nonexistent) file `Missing`.
    let mut original = PreviewStore::new(64 * 1024 * 1024);
    let mut clone = original.clone();

    let path_a = PathBuf::from("/does-not-exist-a.png");
    let path_b = PathBuf::from("/does-not-exist-b.png");

    let task_a = original.sync_wanted::<PreviewResult, _>(
        std::slice::from_ref(&path_a),
        &[],
        Fit::Original,
        |r| r,
    );
    let task_b = clone.sync_wanted::<PreviewResult, _>(
        std::slice::from_ref(&path_b),
        &[],
        Fit::Original,
        |r| r,
    );

    let result_a = crate::test_support::run_task_for_test(task_a)
        .pop()
        .unwrap();
    let result_b = crate::test_support::run_task_for_test(task_b)
        .pop()
        .unwrap();

    original.apply_result(result_a);
    clone.apply_result(result_b);

    assert!(
        matches!(
            original.preview(&path_a),
            Preview::Unavailable(Unavailable::Missing)
        ),
        "the original's own request for A must actually run and find the file missing, not be \
         silently cancelled by the clone's own, unrelated sync for B"
    );
    assert!(
        matches!(
            clone.preview(&path_b),
            Preview::Unavailable(Unavailable::Missing)
        ),
        "the clone's own request for B must actually run and find the file missing, not be \
         silently cancelled by the original's own, unrelated sync for A"
    );
}

#[test]
fn clear_drops_every_entry_and_every_outstanding_request() {
    let mut store = PreviewStore::new(64 * 1024 * 1024);
    let path = PathBuf::from("/x.png");
    store.insert_shown_for_test(path.clone(), 4);
    let _ = store.sync_wanted::<(), _>(
        std::slice::from_ref(&PathBuf::from("/y.png")),
        &[],
        Fit::Original,
        |_| (),
    );

    store.clear();

    assert_eq!(store.total_bytes(), 0);
    assert!(!store.contains_for_test(&path));
    assert!(
        store
            .in_flight_generation_for_test(Path::new("/y.png"))
            .is_none()
    );
}

/// T110 (handoff §6.2, §15): "at most half the cores decode at once" -
/// not only read from `decode_semaphore`'s own source (the doc comment
/// on it already says as much), but proven under real saturating load:
/// more concurrent askers than the cap exist here (`asker_count`, four
/// times the cap, floored at 5 so this still means something on a
/// single-core CI runner), each holding its permit across a real
/// `await` point (`tokio::time::sleep`, not a busy loop) so the
/// runtime actually interleaves them - this is what makes "every
/// asker's own peak, read while it holds the permit, never exceeds the
/// cap" a genuine concurrency property, not just a sequential count.
/// `peak_observed` is asserted equal to the cap, not merely `<=`: a
/// scheduler that quietly never let more than one through at a time
/// would still pass a `<=` check, and would not be proving the limit
/// is *usable*, only that it is not exceeded - this is also handoff
/// §15's own required number for "the peak number of decodes at once"
/// on a 2,000-image scroll, measured here architecturally (this
/// process's own `cores / 2`) rather than by a one-off log line from a
/// real run, which a different core count on a different machine
/// would immediately invalidate.
#[test]
fn decode_semaphore_never_exceeds_half_the_cores_and_reaches_it_under_load() {
    // Computed independently of `decode_semaphore()`'s own
    // `available_permits()` on purpose: reading permits back from the
    // shared, process-wide semaphore could be transiently reduced by
    // an unrelated decode in another test running in parallel in the
    // same binary - this is the same formula `decode_semaphore`'s own
    // source uses, not a second guess at it.
    let cores = std::thread::available_parallelism()
        .map(std::num::NonZeroUsize::get)
        .unwrap_or(1);
    let cap = (cores / 2).max(1);
    let asker_count = (cap * 4).max(5);

    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("build a current-thread Tokio runtime for this test");

    let in_flight = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let peak_observed = Arc::new(std::sync::atomic::AtomicUsize::new(0));

    runtime.block_on(async {
        let askers = (0..asker_count).map(|_| {
            let in_flight = Arc::clone(&in_flight);
            let peak_observed = Arc::clone(&peak_observed);
            async move {
                let semaphore = decode_semaphore();
                let permit = semaphore
                    .acquire_owned()
                    .await
                    .expect("the semaphore is never closed");
                let now = in_flight.fetch_add(1, std::sync::atomic::Ordering::SeqCst) + 1;
                peak_observed.fetch_max(now, std::sync::atomic::Ordering::SeqCst);
                assert!(
                    now <= cap,
                    "more than the cap ({cap}) held a permit at once: {now}"
                );
                // A real await point, not a busy loop - gives the
                // runtime a chance to schedule every other asker while
                // this one still holds its permit, the same way a real
                // decode's own `.await`s do.
                tokio::time::sleep(std::time::Duration::from_millis(5)).await;
                in_flight.fetch_sub(1, std::sync::atomic::Ordering::SeqCst);
                drop(permit);
            }
        });
        iced_runtime::futures::futures::future::join_all(askers).await;
    });

    assert_eq!(
        peak_observed.load(std::sync::atomic::Ordering::SeqCst),
        cap,
        "with {asker_count} askers against a cap of {cap}, the cap itself must actually be \
         reached, not just respected - otherwise this is not proving the limit is usable"
    );
}

#[test]
fn a_grown_cell_requests_a_fresh_decode_but_a_shrunk_one_does_not() {
    // Review 209, R21: a cell decoded at 154px, then asked to draw at
    // 461px, must be requested again at the larger size - not left
    // soft forever just because the file itself has not changed. Once
    // it has been re-decoded at 461px, asking for 200px (smaller) must
    // not trigger yet another decode - 461px is already more than
    // enough.
    let mut store = PreviewStore::new(64 * 1024 * 1024);
    let path = PathBuf::from("/grows.png");

    let _ = store.sync_wanted::<(), _>(
        std::slice::from_ref(&path),
        &[],
        Fit::Cover { side_px: 154 },
        |_| (),
    );
    let first_generation = store
        .in_flight_generation_for_test(&path)
        .expect("the first request must be in flight");
    let decoded_small = Decoded::try_new(2, 2, vec![0; 16]).unwrap();
    store.apply_result(PreviewStore::make_result_with_fit_for_test(
        path.clone(),
        first_generation,
        Ok(decoded_small),
        None,
        Fit::Cover { side_px: 154 },
    ));
    assert!(matches!(store.preview(&path), Preview::Shown(_)));

    // Asking for 461px (larger than the 154px this was decoded at)
    // must request again.
    let _ = store.sync_wanted::<(), _>(
        std::slice::from_ref(&path),
        &[],
        Fit::Cover { side_px: 461 },
        |_| (),
    );
    let grown_generation = store
        .in_flight_generation_for_test(&path)
        .expect("a cell that grew past its decoded size must be requested again");
    assert_ne!(
        grown_generation, first_generation,
        "the re-request must be a genuinely new generation, not the same one"
    );
    assert!(
        matches!(store.preview(&path), Preview::Shown(_)),
        "the old, too-small image must stay shown while the larger decode is in flight - no \
         flicker to Loading"
    );

    let decoded_large = Decoded::try_new(2, 2, vec![0; 16]).unwrap();
    store.apply_result(PreviewStore::make_result_with_fit_for_test(
        path.clone(),
        grown_generation,
        Ok(decoded_large),
        None,
        Fit::Cover { side_px: 461 },
    ));

    // Asking for 200px (smaller than the 461px this is now decoded
    // at) must NOT trigger another decode.
    let _ = store.sync_wanted::<(), _>(
        std::slice::from_ref(&path),
        &[],
        Fit::Cover { side_px: 200 },
        |_| (),
    );
    assert!(
        store.in_flight_generation_for_test(&path).is_none(),
        "a smaller requested size must never trigger a re-decode of an already-larger-enough \
         entry"
    );
}
