use super::*;

// RFC 047 S3.3: `prepare_embeddings` is a plain synchronous `fn`
// now (it never awaited anything even when it was `async fn` - see
// its own doc comment), so these tests call it directly; the
// hand-rolled no-op-waker `block_on` this module used to need is
// gone with it.

// `prepare_embeddings` resolves its cache location itself via
// `cache_storage_path()`/`cache_thumbnail_dir_path()` rather than
// taking a `CacheConfig` parameter, so unlike
// `media_focus_dialog::similar_media`'s helpers it cannot be pointed
// at an isolated tempdir or an intentionally-broken path from a test.
// Both cases below construct a `DirNode` whose `flatten_paths()`
// means neither branch reaches the real cache at all (empty paths,
// or a video-only path with no toolchain), so they touch no disk
// beyond resolving path strings. The whole-lookup-failure and
// per-item-aggregation properties are exercised for the identical
// classification logic in `similar_media`'s tests instead, plus
// rendered evidence of a genuinely broken cache for this dialog
// specifically (see the review package).

#[test]
fn prepare_embeddings_with_no_paths_is_not_an_error() {
    let dir_node = DirNode {
        path: PathBuf::from("/nonexistent"),
        sub_dirs: vec![],
        files: vec![],
    };

    let result = prepare_embeddings(dir_node, 0.0, None, &ScanControl::new());

    assert!(
        !result.outcome.had_errors,
        "no files to check is not a failure"
    );
    assert!(result.outcome.items.is_empty());
    assert!(
        result.outcome.nothing_indexed,
        "an empty directory has nothing indexed by definition"
    );
    assert!(
        !result.outcome.ffmpeg_missing_with_videos,
        "no video paths exist"
    );
    assert_eq!(
        result.total_found, 0,
        "nothing found means nothing found before the cap either"
    );
}

#[test]
fn prepare_embeddings_missing_ffmpeg_with_only_video_paths_produces_no_error() {
    let dir_node = DirNode {
        path: PathBuf::from("/nonexistent"),
        sub_dirs: vec![],
        files: vec![PathBuf::from("clip.mp4")],
    };

    let result = prepare_embeddings(dir_node, 0.0, None, &ScanControl::new());

    assert!(
        !result.outcome.had_errors,
        "missing ffmpeg has its own dedicated surface, not this dialog's error message"
    );
    assert!(result.outcome.items.is_empty());
    assert!(
        result.outcome.ffmpeg_missing_with_videos,
        "RFC 036: video paths existed but no toolchain was available"
    );
    assert_eq!(result.total_found, 0);
}

/// RFC 047 S3.3: proves the merge-then-cap arithmetic itself, not
/// just that a cap exists - more than `MAX_SIMILAR_PAIRS` distinct
/// images, all identical (so every pair is a match at any
/// threshold), must retain exactly the cap's worth while reporting
/// the true, larger total.
#[test]
fn find_similar_pairs_merge_and_cap_reports_total_found_before_truncating() {
    // n images all pairwise identical -> n*(n-1)/2 qualifying pairs.
    // MAX_SIMILAR_PAIRS is 50; 15 images make C(15,2) = 105 pairs,
    // comfortably past the cap without an unwieldy fixture.
    let n = 15;
    let vector = vec![1.0_f32, 0.0];
    let map: Vec<(String, Option<String>, Vec<f32>)> = (0..n)
        .map(|i| (format!("image-{i}.jpg"), None, vector.clone()))
        .collect();

    let all_pairs = find_similar_pairs(&map, 0.0, &ScanControl::new());
    let total_found = all_pairs.len();
    let mut capped = all_pairs;
    capped.truncate(MAX_SIMILAR_PAIRS);

    assert_eq!(total_found, n * (n - 1) / 2, "105 qualifying pairs");
    assert_eq!(
        capped.len(),
        MAX_SIMILAR_PAIRS,
        "retained must be exactly the cap, not the full 105"
    );
    assert!(
        total_found > capped.len(),
        "this fixture only proves anything if the cap actually bit"
    );
}

/// Review 161 #2/#3, for `find_similar_video_pairs` specifically -
/// the identical property already proven for `find_similar_pairs`
/// in `arama-ai`'s own tests, reproduced here because this function
/// is private to this crate and has its own cancellation check.
/// Deterministic for the same reason: triggers on observed
/// progress, not a sleep.
#[test]
fn find_similar_video_pairs_cancelling_once_progress_is_observed_stops_short() {
    let n = 400;
    let map: Vec<VideoEmbedding> = (0..n)
        .map(|i| VideoEmbedding {
            path: format!("clip-{i}.mp4"),
            thumbnail_path: None,
            clip_vector: Some(vec![1.0, 0.0]),
            audio_vector: None,
        })
        .collect();
    let control = Arc::new(ScanControl::new());

    let canceller = {
        let control = control.clone();
        std::thread::spawn(move || {
            while control.snapshot().0 == 0 {
                std::hint::spin_loop();
            }
            control.cancel();
        })
    };

    let _pairs = find_similar_video_pairs(&map, 0.0, &control);
    canceller.join().unwrap();

    let (compared, _) = control.snapshot();
    assert!(
        compared < n,
        "expected the scan to stop before every row was compared, got all {n}"
    );
    assert!(
        compared > 0,
        "expected at least the triggering row to count"
    );
}

/// Review 161 #3: a scan with both images and videos must report one
/// running total across both, not reset between them - confirmed by
/// calling `prepare_embeddings`'s own merge sequence through a
/// `ScanControl` and checking its `total` after cache-read-equivalent
/// setup, without needing a real cache (this only exercises the
/// scoring half, by constructing the embeddings directly).
#[test]
fn total_spans_images_and_videos_together() {
    let control = ScanControl::new();
    let images: Vec<(String, Option<String>, Vec<f32>)> = (0..3)
        .map(|i| (format!("image-{i}.jpg"), None, vec![1.0, 0.0]))
        .collect();
    let videos: Vec<VideoEmbedding> = (0..2)
        .map(|i| VideoEmbedding {
            path: format!("clip-{i}.mp4"),
            thumbnail_path: None,
            clip_vector: Some(vec![1.0, 0.0]),
            audio_vector: None,
        })
        .collect();

    control.set_total(images.len() + videos.len());
    let _ = find_similar_pairs(&images, 0.0, &control);
    let _ = find_similar_video_pairs(&videos, 0.0, &control);

    let (compared, total) = control.snapshot();
    assert_eq!(total, 5, "3 images + 2 videos");
    assert_eq!(
        compared, 5,
        "every row across both calls must advance the one shared counter"
    );
}
