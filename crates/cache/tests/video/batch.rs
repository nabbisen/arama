use std::path::Path;

use arama_cache::{LookupResult, UpsertVideoRequest};

use crate::helpers::{TempFile, video_writer};

#[test]
fn video_upsert_all_registers_all_files() {
    let (writer, _db) = video_writer();
    let files: Vec<_> = (0..4)
        .map(|i| TempFile::new(format!("batch vid {i}").as_bytes()))
        .collect();

    let reqs: Vec<_> = files
        .iter()
        .map(|f| UpsertVideoRequest {
            path: f.path().to_path_buf(),
            clip_vector: Some(vec![0.1, 0.2]),
            wav2vec2_vector: Some(vec![0.3, 0.4]),
        })
        .collect();

    let results = writer.upsert_all(reqs, None);
    assert_eq!(results.len(), 4);
    for (_, r) in &results {
        assert!(r.is_ok(), "{r:?}");
    }
}

#[test]
fn video_upsert_all_partial_failure_continues() {
    let (writer, _db) = video_writer();
    let good = TempFile::new(b"good video");
    let bad = std::path::PathBuf::from("/no/such/video.mp4");

    let results = writer.upsert_all(
        vec![
            UpsertVideoRequest {
                path: good.path().to_path_buf(),
                clip_vector: None,
                wav2vec2_vector: None,
            },
            UpsertVideoRequest {
                path: bad,
                clip_vector: None,
                wav2vec2_vector: None,
            },
        ],
        None,
    );

    assert_eq!(results.len(), 2);
    assert!(results[0].1.is_ok());
    assert!(results[1].1.is_err());
}

#[test]
fn video_lookup_all_returns_hits_for_upserted_files() {
    let (writer, _db) = video_writer();
    let files: Vec<_> = (0..4)
        .map(|i| TempFile::new(format!("vid_lookup_all {i}").as_bytes()))
        .collect();

    let reqs: Vec<_> = files
        .iter()
        .map(|f| UpsertVideoRequest {
            path: f.path().to_path_buf(),
            clip_vector: Some(vec![1.0]),
            wav2vec2_vector: None,
        })
        .collect();
    writer.upsert_all(reqs, None);

    let paths: Vec<&Path> = files.iter().map(|f| f.path()).collect();
    let results = writer.as_reader().lookup_all(&paths);

    assert_eq!(results.len(), 4);
    for (_, r) in &results {
        assert!(matches!(r.as_ref().unwrap(), LookupResult::Hit(_)));
    }
}
