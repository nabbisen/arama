use super::*;

#[test]
fn status_line_is_empty_when_neither_applies() {
    assert!(status_line_text(false, false).is_empty());
}

#[test]
fn status_line_has_one_sentence_for_read_error_alone() {
    assert_eq!(status_line_text(true, false).len(), 1);
}

#[test]
fn status_line_has_one_sentence_for_ffmpeg_missing_alone() {
    assert_eq!(status_line_text(false, true).len(), 1);
}

#[test]
fn status_line_combines_both_as_exactly_two_sentences() {
    let sentences = status_line_text(true, true);
    assert_eq!(
        sentences.len(),
        2,
        "a failure and a missing toolchain together must be two sentences, not one merged mechanism"
    );
}

#[test]
fn absence_message_key_distinguishes_not_indexed_from_no_results() {
    assert_eq!(absence_message_key(true), "similarity.nothing_indexed");
    assert_eq!(absence_message_key(false), "similarity.no_results");
}
