use arama_ai::pipeline::encode::image::embeddings::{EmbeddingFileIssue, EmbeddingRunReport};

use crate::core::update::cache::{
    cache_prune_complete_body, cache_prune_partial_body, embedding_report_summary,
};

/// English-only, deliberately: this crate's own binary shares the
/// `app` crate's much larger test suite, most of which asserts exact
/// English text without expecting `arama_i18n`'s global locale to
/// move under it. An earlier version of this test looped over both
/// locales and was found to race those tests when the full workspace
/// suite ran repeatedly. `toast.cache_prune_complete.body` and
/// `toast.cache_prune_partial.body` - the two keys these functions
/// call `t_with` on - are verified in both locales in
/// `arama-i18n`'s own, much smaller test binary instead
/// (`crates/i18n/src/lib.rs`'s `task_034_*` tests), where mutating
/// the global locale is safe.
#[test]
fn cache_prune_bodies_substitute_correctly_in_english() {
    let complete = cache_prune_complete_body(42, "1.2 GB");
    assert!(complete.contains("42"), "{complete}");
    assert!(complete.contains("1.2 GB"), "{complete}");
    assert!(!complete.contains('{'), "{complete}");

    let partial = cache_prune_partial_body(7, "300.0 MB");
    assert!(partial.contains('7'), "{partial}");
    assert!(partial.contains("300.0 MB"), "{partial}");
    assert!(!partial.contains('{'), "{partial}");
}

#[test]
fn embedding_report_summary_reads_correctly_in_english() {
    let skipped_only = EmbeddingRunReport {
        processed: 0,
        skipped: vec![EmbeddingFileIssue {
            path: "a.jpg".into(),
            message: "unreadable".to_owned(),
        }],
        cache_write_failures: vec![],
    };
    let summary = embedding_report_summary(&skipped_only);
    assert!(summary.starts_with('1'), "{summary}");
    assert!(!summary.contains('{'), "{summary}");

    let indexed_only = EmbeddingRunReport {
        processed: 5,
        skipped: vec![],
        cache_write_failures: vec![],
    };
    let summary = embedding_report_summary(&indexed_only);
    assert!(summary.starts_with('5'), "{summary}");
    assert!(!summary.contains('{'), "{summary}");
}
