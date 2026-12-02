use super::{cross_max_similarity, score_mean_vectors};

#[test]
fn cross_max_similarity_returns_zero_for_empty_inputs() {
    assert_eq!(cross_max_similarity(&[], &[vec![1.0, 0.0]], 0.5), 0.0);
    assert_eq!(cross_max_similarity(&[vec![1.0, 0.0]], &[], 0.5), 0.0);
}

#[test]
fn cross_max_similarity_applies_threshold_to_best_matches() {
    let a = vec![vec![1.0, 0.0]];
    let b = vec![vec![0.8, 0.6]];

    assert_eq!(cross_max_similarity(&a, &b, 0.9), 0.0);
    assert!((cross_max_similarity(&a, &b, 0.8) - 0.8).abs() < f32::EPSILON);
}

#[test]
fn cross_max_similarity_averages_both_directions() {
    let a = vec![vec![1.0, 0.0]];
    let b = vec![vec![1.0, 0.0], vec![0.0, 1.0]];

    let score = cross_max_similarity(&a, &b, 0.5);

    assert!((score - (2.0 / 3.0)).abs() < f32::EPSILON);
}

#[test]
fn score_mean_vectors_uses_weighted_score_for_full_entries() {
    let left_image = [1.0, 0.0];
    let left_audio = [0.0, 1.0];
    let right_image = [0.5, 0.0];
    let right_audio = [0.0, 0.25];

    let score = score_mean_vectors(
        Some(&left_image),
        Some(&left_audio),
        Some(&right_image),
        Some(&right_audio),
        0.6,
        0.4,
    )
    .unwrap();

    assert!((score - 0.4).abs() < f32::EPSILON);
}

#[test]
fn score_mean_vectors_compares_image_only_matrix_rows() {
    let image_a = [1.0, 0.0];
    let image_b = [0.75, 0.0];
    let audio = [0.0, 1.0];

    assert_eq!(
        score_mean_vectors(Some(&image_a), None, Some(&image_b), None, 0.6, 0.4),
        Some(0.75)
    );
    assert_eq!(
        score_mean_vectors(Some(&image_a), None, Some(&image_b), Some(&audio), 0.6, 0.4),
        Some(0.75)
    );
    assert_eq!(
        score_mean_vectors(Some(&image_b), Some(&audio), Some(&image_a), None, 0.6, 0.4),
        Some(0.75)
    );
}

#[test]
fn score_mean_vectors_compares_audio_only_matrix_rows() {
    let audio_a = [1.0, 0.0];
    let audio_b = [0.25, 0.0];
    let image = [0.0, 1.0];

    assert_eq!(
        score_mean_vectors(None, Some(&audio_a), None, Some(&audio_b), 0.6, 0.4),
        Some(0.25)
    );
    assert_eq!(
        score_mean_vectors(None, Some(&audio_a), Some(&image), Some(&audio_b), 0.6, 0.4),
        Some(0.25)
    );
    assert_eq!(
        score_mean_vectors(Some(&image), Some(&audio_b), None, Some(&audio_a), 0.6, 0.4),
        Some(0.25)
    );
}

#[test]
fn score_mean_vectors_rejects_entries_without_shared_valid_modality() {
    let image = [1.0, 0.0];
    let audio = [0.0, 1.0];
    let zero = [0.0, 0.0];

    assert_eq!(
        score_mean_vectors(Some(&image), None, None, Some(&audio), 0.6, 0.4),
        None
    );
    assert_eq!(
        score_mean_vectors(Some(&zero), None, Some(&image), None, 0.6, 0.4),
        None
    );
    assert_eq!(
        score_mean_vectors(None, None, Some(&image), Some(&audio), 0.6, 0.4),
        None
    );
}
