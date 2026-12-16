use crate::dialog::similarity_read_outcome::SimilarityReadOutcome;

#[derive(Clone, Debug)]
pub struct SimilarPair {
    pub left: SimilarPairItem,
    pub right: SimilarPairItem,
    pub similarity: f32,
}

/// RFC 047 S3.3: `prepare_embeddings`'s full result - the shared
/// [`SimilarityReadOutcome`] plus how many pairs matched the threshold
/// before `MAX_SIMILAR_PAIRS` truncated the list. Kept separate from
/// `SimilarityReadOutcome` itself (rather than adding a field to it)
/// because that type is shared with `media_focus_dialog`, which has no
/// cap or retained-versus-total concept at all.
#[derive(Clone, Debug)]
pub struct EmbeddingsReadyResult {
    pub outcome: SimilarityReadOutcome<SimilarPair>,
    pub total_found: usize,
}

// Written by hand rather than `#[derive(Default)]`: the derive macro
// adds a `SimilarPair: Default` bound ("imperfect derives") that this
// type does not actually need - `Vec<SimilarPair>::default()` is `vec![]`
// regardless of whether `SimilarPair` itself implements `Default`, and
// adding that impl just to satisfy the derive would be a wider promise
// than this type needs.
impl Default for EmbeddingsReadyResult {
    fn default() -> Self {
        Self {
            outcome: SimilarityReadOutcome {
                items: vec![],
                had_errors: false,
                nothing_indexed: false,
                ffmpeg_missing_with_videos: false,
            },
            total_found: 0,
        }
    }
}

impl EmbeddingsReadyResult {
    /// Test-only (T104, RFC 053's cross-crate layout matrix): `count`
    /// synthetic pairs, each with a distinct path and a fixed
    /// similarity - real content to lay out and scroll, which
    /// `Default`'s empty list cannot exercise. `SimilarPair` stays
    /// private to this crate (only this already-public result type
    /// crosses the boundary, same reasoning as T061 review 162's own
    /// `EmbeddingsReadyResult` re-export) - this lets `app`'s matrix
    /// drive a long-list state through the real `EmbeddingsReady`
    /// message, without widening `SimilarPair`'s own visibility for
    /// production code. Same pattern as `arama-sidecar`'s
    /// `FfmpegToolchain::for_test` (`test-util` feature).
    #[cfg(feature = "test-util")]
    pub fn for_test_long_list(count: usize) -> Self {
        let items = (0..count)
            .map(|i| SimilarPair {
                left: SimilarPairItem {
                    path: format!("/fixture/t104-long-list-{i}-left.jpg"),
                    thumbnail_path: None,
                },
                right: SimilarPairItem {
                    path: format!("/fixture/t104-long-list-{i}-right.jpg"),
                    thumbnail_path: None,
                },
                similarity: 0.9,
            })
            .collect();
        Self {
            outcome: SimilarityReadOutcome {
                items,
                had_errors: false,
                nothing_indexed: false,
                ffmpeg_missing_with_videos: false,
            },
            total_found: count,
        }
    }
}

#[derive(Clone, Debug)]
pub struct SimilarPairItem {
    pub path: String,
    pub thumbnail_path: Option<String>,
}
