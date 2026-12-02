use arama_cache::{LookupResult, UpsertVideoRequest};

use crate::helpers::{TempFile, video_writer};

#[test]
fn video_upsert_and_lookup_hit_with_both_vectors() {
    let (writer, _db) = video_writer();
    let file = TempFile::new(b"video data");

    writer
        .upsert(
            UpsertVideoRequest {
                path: file.path().to_path_buf(),
                clip_vector: Some(vec![1.0, 2.0]),
                wav2vec2_vector: Some(vec![3.0, 4.0]),
            },
            None,
        )
        .unwrap();

    match writer.lookup(file.path()).unwrap() {
        LookupResult::Hit(entry) => {
            let feat = entry.features.expect("features should be Some");
            assert_eq!(feat.clip_vector, Some(vec![1.0f32, 2.0]));
            assert_eq!(feat.wav2vec2_vector, Some(vec![3.0f32, 4.0]));
        }
        other => panic!("expected Hit, got {:?}", other),
    }
}

#[test]
fn video_upsert_partial_vectors_preserved_via_coalesce() {
    let (writer, _db) = video_writer();
    let file = TempFile::new(b"video partial");

    // Write CLIP only.
    writer
        .upsert(
            UpsertVideoRequest {
                path: file.path().to_path_buf(),
                clip_vector: Some(vec![0.5]),
                wav2vec2_vector: None,
            },
            None,
        )
        .unwrap();
    // Add wav2vec2 only — the CLIP vector must be preserved (coalesce).
    writer
        .upsert(
            UpsertVideoRequest {
                path: file.path().to_path_buf(),
                clip_vector: None,
                wav2vec2_vector: Some(vec![0.9]),
            },
            None,
        )
        .unwrap();

    match writer.lookup(file.path()).unwrap() {
        LookupResult::Hit(entry) => {
            let feat = entry.features.unwrap();
            assert_eq!(feat.clip_vector, Some(vec![0.5f32]));
            assert_eq!(feat.wav2vec2_vector, Some(vec![0.9f32]));
        }
        other => panic!("expected Hit, got {:?}", other),
    }
}

#[test]
fn video_lookup_miss_on_unregistered_file() {
    let (writer, _db) = video_writer();
    let file = TempFile::new(b"unregistered video");
    assert!(matches!(
        writer.lookup(file.path()).unwrap(),
        LookupResult::Miss
    ));
}

#[test]
fn video_lookup_invalidated_on_file_change() {
    let (writer, _db) = video_writer();
    let file = TempFile::new(b"original video");
    writer
        .upsert(
            UpsertVideoRequest {
                path: file.path().to_path_buf(),
                clip_vector: Some(vec![1.0]),
                wav2vec2_vector: None,
            },
            None,
        )
        .unwrap();
    // Different byte length — detection is unambiguous via size change.
    file.overwrite(b"modified video!");
    assert!(matches!(
        writer.lookup(file.path()).unwrap(),
        LookupResult::Invalidated
    ));
}
