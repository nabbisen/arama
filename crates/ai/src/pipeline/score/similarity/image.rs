use std::cmp::Ordering;

use rayon::{
    iter::{IntoParallelIterator, ParallelIterator},
    slice::ParallelSliceMut,
};

use super::scan_control::ScanControl;

// Assumption: vectors were L2-normalized when cached.
// Return: left (path, thumbnail_path), right (path, thumbnail_path), similarity.
pub type MediaRef = (String, Option<String>);
pub type SimilarImagePair = (MediaRef, MediaRef, f32);

/// All image pairs at or above `threshold`, globally sorted
/// (highest-similarity first). Deliberately uncapped, matching
/// `find_similar_video_pairs` - RFC 047 S3.3 moved truncation to the
/// caller so a *single* cap applies to the merged image-and-video list,
/// not one cap per media type (images used to be capped here at a fixed
/// 50 while videos had no cap at all, an asymmetry nobody chose). The
/// caller needs the honest pre-cap total to render retained-versus-total
/// counts, which an internal cap would have made impossible to recover.
///
/// `control` is checked once per outer row, before that row's O(n) inner
/// loop - review 161 #2: once cancelled, this turns the remaining work
/// from O(n) per row into O(1) per row, rather than merely stopping
/// *future* calls into this function the way an `.abortable()` `Task`
/// around a `spawn_blocking` call alone would (it would not - see
/// `ScanControl`'s own doc comment). Each row actually scored also
/// advances `control`'s progress count (review 161 #3).
pub fn find_similar_pairs(
    // path, thumbnail_path, features
    map: &[(String, Option<String>, Vec<f32>)],
    threshold: f32,
    control: &ScanControl,
) -> Vec<SimilarImagePair> {
    let n = map.len();
    if n == 0 {
        return vec![];
    }

    let mut ret: Vec<SimilarImagePair> = (0..n)
        .into_par_iter()
        .flat_map(|i| {
            if control.is_cancelled() {
                return Vec::new();
            }
            let (path_a, thumbnail_path_a, vec_a) = &map[i];
            let mut pairs = Vec::new();
            for (path_b, thumbnail_path_b, vec_b) in map.iter().skip(i + 1) {
                let Some(score) = cosine_dot(vec_a, vec_b) else {
                    continue;
                };
                if score >= threshold {
                    // Clone paths only when a pair is kept.
                    pairs.push((
                        (path_a.clone(), thumbnail_path_a.clone()),
                        (path_b.clone(), thumbnail_path_b.clone()),
                        score,
                    ));
                }
            }
            control.advance();
            pairs
        })
        .collect();

    sort_pairs(&mut ret);

    ret
}

fn cosine_dot(a: &[f32], b: &[f32]) -> Option<f32> {
    if a.is_empty() || a.len() != b.len() {
        return None;
    }

    let score: f32 = a.iter().zip(b).map(|(a, b)| a * b).sum();
    score.is_finite().then_some(score)
}

/// `pub` so a caller merging image and video pairs into one list (RFC
/// 047 S3.3's single shared cap) can re-sort the combined list with the
/// identical ordering, rather than reimplementing or approximating it.
pub fn sort_pairs(pairs: &mut [SimilarImagePair]) {
    pairs.par_sort_unstable_by(compare_pairs);
}

fn compare_pairs(a: &SimilarImagePair, b: &SimilarImagePair) -> Ordering {
    b.2.total_cmp(&a.2)
        .then_with(|| a.0.0.cmp(&b.0.0))
        .then_with(|| a.1.0.cmp(&b.1.0))
}

#[cfg(test)]
mod tests;
