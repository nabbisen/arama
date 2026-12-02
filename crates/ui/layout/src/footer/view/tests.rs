use super::{dirs_line, files_line};

// English-only, deliberately: `arama-ui-layout`'s test binary runs
// these functions' tests in parallel and none of them expect
// `arama_i18n`'s global locale to move under them - the process
// default is already `Locale::En` (Task 043 / audit B7), so no
// `set_locale` call is needed here. A prior version of this module
// had a fourth test that looped over both locales and was found to
// race these three when the full workspace suite ran repeatedly -
// the same shape of race `app/src/core/tests.rs` and
// `app/src/core/update/cache.rs` each already document. That
// guarantee (`footer.files_count`/`footer.dirs_scanned` resolve to
// real text in both locales) now lives in `arama-i18n`'s own,
// much smaller and already-ordered test binary instead
// (`crates/i18n/src/tests.rs`'s
// `task_043_footer_keys_resolve_to_real_text_in_both_locales`),
// where mutating the global locale is safe.

#[test]
fn files_line_does_not_depend_on_dirs_count() {
    assert_eq!(files_line(27), "27 files");
    assert_eq!(files_line(1), "1 files");
    assert_eq!(files_line(0), "0 files");
}

#[test]
fn dirs_line_does_not_depend_on_files_count() {
    assert_eq!(dirs_line(1), "(1 dirs scanned)");
    assert_eq!(dirs_line(3), "(3 dirs scanned)");
    assert_eq!(dirs_line(0), "(0 dirs scanned)");
}

/// The exact case that previously read wrong: 1 file across 3
/// directories used to report "(3 dir scanned)" because the directory
/// label branched on `files_count`, not `dirs_count`.
#[test]
fn one_file_across_many_directories_reads_correctly() {
    assert_eq!(files_line(1), "1 files");
    assert_eq!(dirs_line(3), "(3 dirs scanned)");
}
