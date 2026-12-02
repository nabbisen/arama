use super::{scanning_text, truncation_notice_text};

#[test]
fn no_notice_when_nothing_was_truncated() {
    assert_eq!(truncation_notice_text(50, 50), None);
    assert_eq!(truncation_notice_text(3, 3), None);
    assert_eq!(truncation_notice_text(0, 0), None);
}

#[test]
fn notice_names_both_counts_when_truncated() {
    let notice = truncation_notice_text(50, 287).expect("287 > 50 must produce a notice");
    assert!(notice.contains("50"), "{notice}");
    assert!(notice.contains("287"), "{notice}");
    assert!(!notice.contains('{'), "{notice}");
}

#[test]
fn scanning_text_is_generic_before_a_total_is_known() {
    let text = scanning_text(0, 0);
    assert!(!text.contains('0'), "{text}");
    assert!(!text.contains('{'), "{text}");
}

#[test]
fn scanning_text_names_both_counts_once_a_total_is_known() {
    let text = scanning_text(37, 120);
    assert!(text.contains("37"), "{text}");
    assert!(text.contains("120"), "{text}");
    assert!(!text.contains('{'), "{text}");
}
