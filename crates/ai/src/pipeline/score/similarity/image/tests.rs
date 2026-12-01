use super::find_similar_pairs;
use crate::pipeline::score::similarity::scan_control::ScanControl;

fn item(path: &str, vector: &[f32]) -> (String, Option<String>, Vec<f32>) {
    (path.to_owned(), None, vector.to_vec())
}

#[test]
fn empty_input_returns_no_pairs() {
    let pairs = find_similar_pairs(&[], 0.5, &ScanControl::new());

    assert!(pairs.is_empty());
}

#[test]
fn threshold_is_inclusive_and_pairs_are_unique() {
    let map = vec![
        item("a.jpg", &[1.0, 0.0]),
        item("b.jpg", &[0.8, 0.6]),
        item("c.jpg", &[0.0, 1.0]),
    ];

    let pairs = find_similar_pairs(&map, 0.8, &ScanControl::new());

    assert_eq!(pairs.len(), 1);
    assert_eq!(pairs[0].0.0, "a.jpg");
    assert_eq!(pairs[0].1.0, "b.jpg");
    assert!((pairs[0].2 - 0.8).abs() < f32::EPSILON);
}

/// RFC 047 S3.3: this used to also prove truncation to `max_pairs`
/// (the third argument this function no longer takes) - capping is
/// now the caller's job, applied once to a merged image+video list,
/// so this only has global sort order and stable tie-breaking left
/// to prove.
#[test]
fn output_is_globally_sorted_with_stable_tie_ordering() {
    let map = vec![
        item("b.jpg", &[1.0, 0.0]),
        item("a.jpg", &[1.0, 0.0]),
        item("c.jpg", &[1.0, 0.0]),
        item("d.jpg", &[0.0, 1.0]),
    ];

    let pairs = find_similar_pairs(&map, 0.0, &ScanControl::new());

    let keys = pairs
        .iter()
        .map(|pair| (pair.0.0.as_str(), pair.1.0.as_str(), pair.2))
        .collect::<Vec<_>>();
    assert_eq!(
        keys,
        vec![
            ("a.jpg", "c.jpg", 1.0),
            ("b.jpg", "a.jpg", 1.0),
            ("b.jpg", "c.jpg", 1.0),
            ("a.jpg", "d.jpg", 0.0),
            ("b.jpg", "d.jpg", 0.0),
            ("c.jpg", "d.jpg", 0.0),
        ]
    );
}

#[test]
fn invalid_vectors_are_skipped() {
    let map = vec![
        item("a.jpg", &[1.0, 0.0]),
        item("b.jpg", &[1.0]),
        item("c.jpg", &[f32::NAN, 0.0]),
    ];

    let pairs = find_similar_pairs(&map, 0.0, &ScanControl::new());

    assert!(pairs.is_empty());
}

#[test]
fn a_pre_cancelled_control_returns_no_pairs_and_advances_nothing() {
    let map = vec![
        item("a.jpg", &[1.0, 0.0]),
        item("b.jpg", &[1.0, 0.0]),
        item("c.jpg", &[1.0, 0.0]),
    ];
    let control = ScanControl::new();
    control.cancel();

    let pairs = find_similar_pairs(&map, 0.0, &control);

    assert!(pairs.is_empty());
    assert_eq!(
        control.snapshot().0,
        0,
        "a row skipped for cancellation must not count as compared"
    );
}

/// T090 (review 193's flake): the previous version of this test raced a
/// second thread that polled `ScanControl::snapshot` and cancelled once it
/// saw real progress, against the real parallel scan below - a thread-
/// scheduling race, not a timing one, but still a race: under a loaded
/// `cargo test --workspace` the scan could finish before the OS ever
/// scheduled the polling thread, so nothing got cancelled and the
/// assertion failed at random (confirmed in T088's rework run).
///
/// The fix removes the second thread entirely. `ScanControl::new_
/// cancelling_after(1)` (test-only) makes the scan cancel itself, from
/// inside `advance()`, on the very call that makes `compared` reach 1 -
/// there is nothing left to schedule. Running the scan on a single-
/// threaded rayon pool (built just for this test) removes the remaining
/// source of non-determinism: with real parallelism, several rows can
/// already be past their own `is_cancelled()` check, and mid-comparison,
/// by the time the first one finishes and cancels - how many varies with
/// OS scheduling, so `compared` would not land on a fixed number. With one
/// thread there is no row "already running" when cancellation fires:
/// `compared` is deterministically exactly 1, every run, which is exactly
/// what the per-row check (`if control.is_cancelled() { return Vec::new();
/// }`, checked once per row before that row's own `advance()`) implies for
/// a scan that cancels on its first counted row.
#[test]
fn cancelling_once_progress_is_observed_stops_short_of_the_full_scan() {
    let n = 5;
    let map: Vec<(String, Option<String>, Vec<f32>)> = (0..n)
        .map(|i| item(&format!("image-{i}.jpg"), &[1.0, 0.0]))
        .collect();

    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(1)
        .build()
        .expect("a single-threaded pool for a deterministic test");
    let control = ScanControl::new_cancelling_after(1);

    let pairs = pool.install(|| find_similar_pairs(&map, 0.0, &control));

    assert_eq!(
        control.snapshot().0,
        1,
        "exactly the triggering row must count as compared - deterministic \
         with one thread, no row already in flight when cancel() fires"
    );
    // Every row that *was* compared still produced correct pairs -
    // cancellation must not corrupt the rows it did not skip.
    for (left, right, score) in &pairs {
        assert!(left.0 != right.0, "{left:?}/{right:?}");
        assert!((*score - 1.0).abs() < f32::EPSILON);
    }
}

#[test]
#[ignore = "release-mode performance smoke for RFC 022 review evidence"]
fn performance_smoke_exact_search_600_by_512() {
    let map = (0..600)
        .map(|i| {
            let vector = (0..512)
                .map(|j| {
                    let value = ((i * 31 + j * 17) % 97) as f32 / 97.0;
                    value - 0.5
                })
                .collect::<Vec<_>>();
            item(&format!("image-{i:04}.jpg"), &vector)
        })
        .collect::<Vec<_>>();

    let started = std::time::Instant::now();
    let pairs = find_similar_pairs(&map, 0.0, &ScanControl::new());
    let elapsed = started.elapsed();

    println!(
        "exact image similarity smoke: {} vectors x 512 dims, {} pairs found (uncapped), \
         {:?}",
        map.len(),
        pairs.len(),
        elapsed
    );
}
