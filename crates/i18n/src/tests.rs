use super::*;

#[test]
fn locale_round_trip() {
    assert_eq!(Locale::En.code(), "en");
    assert_eq!(Locale::Ja.code(), "ja");
    assert_eq!(Locale::all().len(), 2);
}

// Locale state is global (AtomicU8), so all switching assertions live in
// one test to keep them ordered and free of cross-test interference.
#[test]
fn translation_and_fallback() {
    // English (default explicit).
    set_locale(Locale::En);
    assert_eq!(t("settings.tab.general"), "General");

    // Japanese.
    set_locale(Locale::Ja);
    assert_eq!(t("settings.tab.general"), "\u{4e00}\u{822c}");

    // Unknown key falls back to the key string itself, in any locale.
    assert_eq!(t("no.such.key"), "no.such.key");
    set_locale(Locale::En);
    assert_eq!(t("no.such.key"), "no.such.key");
}

#[test]
fn t_with_substitutes_named_placeholders_and_leaves_none_behind() {
    set_locale(Locale::En);
    assert_eq!(
        t_with("startup.scan_errors_total", &[("{count}", "3")]),
        "3 total scan errors"
    );

    set_locale(Locale::Ja);
    let ja = t_with("startup.scan_errors_total", &[("{count}", "3")]);
    assert!(ja.contains('3'), "the substituted value must appear: {ja}");
    assert!(
        !ja.contains("{count}"),
        "the placeholder token must not survive substitution: {ja}"
    );
    set_locale(Locale::En);
}

/// Task 034: every interpolated key it added, verified in both
/// locales in one place - not spread across the `app` crate's own
/// (much larger, much more parallel) test binary, where a
/// locale-mutating test was found to race pre-existing tests that
/// assert English text without expecting the locale to move under
/// them. `arama-i18n`'s own suite is small and already follows the
/// "one test, ordered" discipline (see the comment above
/// `translation_and_fallback`), which is what makes mutating the
/// global locale here safe. `app`'s own tests for the functions that
/// call these keys (`settings_error_message`, `walk_errors_summary`,
/// `cache_prune_complete_body`/`cache_prune_partial_body`,
/// `embedding_report_summary`, `migrate_directory`) stay locale-
/// neutral (English/default only) for the same reason.
///
/// Some keys reach `app/src/core/data_locations.rs`'s two failure
/// branches that a unit test cannot easily drive (the old settings
/// manager reads from the process's current directory, not an
/// injectable path) - verified directly against the key here
/// instead, same as `notice.migration_failed.body` below.
#[test]
fn task_034_interpolated_keys_substitute_correctly_in_both_locales() {
    for locale in Locale::all() {
        set_locale(*locale);

        let write_error = t_with(
            "notice.settings_migration_failed.write_error.body",
            &[("{path}", "/new/settings.json"), ("{err}", "disk full")],
        );
        assert!(
            write_error.contains("/new/settings.json"),
            "{locale:?}: {write_error}"
        );
        assert!(
            write_error.contains("disk full"),
            "{locale:?}: {write_error}"
        );
        assert!(!write_error.contains('{'), "{locale:?}: {write_error}");

        let read_error = t_with(
            "notice.settings_migration_failed.read_error.body",
            &[("{err}", "permission denied")],
        );
        assert!(
            read_error.contains("permission denied"),
            "{locale:?}: {read_error}"
        );
        assert!(!read_error.contains('{'), "{locale:?}: {read_error}");

        let migration = t_with(
            "notice.migration_failed.body",
            &[
                ("{kind}", &t("notice.migration.kind_cache")),
                ("{legacy}", "/old/cache"),
                ("{new}", "/new/cache"),
                ("{err}", "disk full"),
            ],
        );
        assert!(migration.contains("/old/cache"), "{locale:?}: {migration}");
        assert!(migration.contains("/new/cache"), "{locale:?}: {migration}");
        assert!(migration.contains("disk full"), "{locale:?}: {migration}");
        assert!(!migration.contains('{'), "{locale:?}: {migration}");

        let prune_complete = t_with(
            "toast.cache_prune_complete.body",
            &[("{count}", "42"), ("{size}", "1.2 GB")],
        );
        assert!(
            prune_complete.contains("42"),
            "{locale:?}: {prune_complete}"
        );
        assert!(
            prune_complete.contains("1.2 GB"),
            "{locale:?}: {prune_complete}"
        );
        assert!(
            !prune_complete.contains('{'),
            "{locale:?}: {prune_complete}"
        );

        let prune_partial = t_with(
            "toast.cache_prune_partial.body",
            &[("{count}", "7"), ("{size}", "300.0 MB")],
        );
        assert!(prune_partial.contains('7'), "{locale:?}: {prune_partial}");
        assert!(
            prune_partial.contains("300.0 MB"),
            "{locale:?}: {prune_partial}"
        );
        assert!(!prune_partial.contains('{'), "{locale:?}: {prune_partial}");
    }
    set_locale(Locale::En);
}

/// Every plain (non-interpolated) key Task 034 added must resolve to
/// real translated text, not fall back to the raw key string, in
/// both locales - the same guarantee
/// `similarity_absence_state_keys_resolve_to_real_text_in_both_locales`
/// below already gives the pre-existing similarity keys.
#[test]
fn task_034_plain_keys_resolve_to_real_text_in_both_locales() {
    let keys = [
        "startup.location_error.settings_resolve",
        "startup.location_error.settings_create",
        "startup.location_error.data_resolve",
        "startup.location_error.data_create",
        "startup.location_error.cache_resolve",
        "startup.location_error.cache_create",
        "notice.settings_migration_failed.title",
        "notice.data_migration_failed.title",
        "notice.cache_migration_failed.title",
        "notice.migration.kind_data",
        "notice.migration.kind_cache",
        "notice.setup_init_failed.title",
        "notice.setup_init_failed.body",
        "toast.ffmpeg_settings.title",
        "toast.ffmpeg_settings.folder_unsafe.body",
        "toast.ffmpeg_settings.auto_save_failed.body",
        "toast.ffmpeg_settings.validated_save_failed.body",
        "toast.ffmpeg_settings.worker_stopped.body",
        "toast.similarity_pairs.title",
        "toast.similarity_pairs.select_dir_first.body",
        "toast.cache_error.title",
        "toast.cache_reload_failed.title",
        "toast.cache_reload_failed.image_reader.body",
        "toast.cache_reload_failed.video_reader.body",
        "toast.cache_reload_failed.storage_path.body",
        "toast.indexing_unavailable.title",
        "toast.indexing_unavailable.storage_path.body",
        "toast.indexing_unavailable.writer.body",
        "toast.indexed_with_warnings.title",
        "toast.embedding_error.title",
        "toast.embedding_error.body",
        "toast.cache_clear_failed.title",
        "toast.cache_prune_complete.title",
        "toast.cache_prune_partial.title",
        "toast.cache_prune_failed.title",
        "toast.invalid_directory.title",
        "toast.invalid_directory.body",
        "cache.summary_report.files_skipped",
        "cache.summary_report.cache_writes_failed",
        "cache.summary_report.files_indexed",
        "settings.error.io",
        "settings.error.serialize",
        "settings.error.deserialize",
        "settings.error.invalid_path_component",
        "settings.error.platform",
        "settings.error.generic",
        "context_menu.open_with_default",
        "context_menu.file_manager",
        "header.dir_nav.folder_select_title",
        "header.similarity_pairs",
        "header.similarity_pairs.unavailable",
    ];

    for locale in Locale::all() {
        set_locale(*locale);
        for key in keys {
            let resolved = t(key);
            assert_ne!(
                resolved, key,
                "{locale:?}: {key} must resolve to translated text, not the raw key"
            );
            assert!(!resolved.is_empty(), "{locale:?}: {key} resolved empty");
        }
    }
    set_locale(Locale::En);
}

/// Task 043 (audit B7): moved here from `arama-ui-layout`'s
/// `footer::view` tests, which found this exact shape of race -
/// `arama-ui-layout`'s test binary runs several other footer tests in
/// parallel that assert exact English text without expecting the
/// global locale to move under them, the same discipline
/// `app/src/core/tests.rs` and `app/src/core/update/cache.rs` already
/// document for their own crates. `arama-i18n`'s own suite is small
/// and already ordered (see the comment above
/// `translation_and_fallback`), which is what makes mutating the
/// global locale here safe. Checks the two keys directly rather than
/// through `footer::view`'s `files_line`/`dirs_line` formatting
/// functions: this crate is a dependency of `arama-ui-layout`, not the
/// other way around, and the original test's only real assertion was
/// that these two keys resolve to real text, not the formatting
/// wrapper around them.
#[test]
fn task_043_footer_keys_resolve_to_real_text_in_both_locales() {
    for locale in Locale::all() {
        set_locale(*locale);
        assert_ne!(t("footer.files_count"), "footer.files_count");
        assert_ne!(t("footer.dirs_scanned"), "footer.dirs_scanned");
    }
    set_locale(Locale::En);
}

#[test]
fn t_with_substitutes_a_placeholder_that_repeats() {
    // notice.migration_failed.body uses {kind} twice - both must
    // resolve, not just the first occurrence.
    set_locale(Locale::En);
    let resolved = t_with(
        "notice.migration_failed.body",
        &[
            ("{kind}", "data"),
            ("{legacy}", "/old"),
            ("{new}", "/new"),
            ("{err}", "disk full"),
        ],
    );
    assert_eq!(resolved.matches("data").count(), 2);
    assert!(
        !resolved.contains('{'),
        "no placeholder token may remain: {resolved}"
    );
}

#[test]
fn setup_ffmpeg_select_resolves_to_real_text_in_both_locales() {
    for get in [en::get, ja::get] {
        let resolved = get("setup.ffmpeg.select").expect("setup.ffmpeg.select must exist");
        assert_ne!(
            resolved, "setup.ffmpeg.select",
            "must resolve to translated text, not the raw key"
        );
        assert!(!resolved.is_empty());
    }
}

#[test]
fn similarity_read_error_resolves_to_real_text_in_both_locales() {
    for get in [en::get, ja::get] {
        let resolved = get("similarity.read_error").expect("similarity.read_error must exist");
        assert_ne!(
            resolved, "similarity.read_error",
            "must resolve to translated text, not the raw key"
        );
        assert!(!resolved.is_empty());
    }
}

#[test]
fn similarity_absence_state_keys_resolve_to_real_text_in_both_locales() {
    for key in [
        "similarity.nothing_indexed",
        "similarity.no_results",
        "similarity.video_unavailable",
    ] {
        for get in [en::get, ja::get] {
            let resolved = get(key).unwrap_or_else(|| panic!("{key} must exist"));
            assert_ne!(
                resolved, key,
                "{key} must resolve to translated text, not the raw key"
            );
            assert!(!resolved.is_empty());
        }
    }
}

/// RFC 047 S3.3: the two new similar-pairs-dialog keys - "it is running"
/// (no placeholders) and "N of M matches" (two placeholders) - resolve
/// correctly in both locales.
#[test]
fn similarity_scanning_and_truncation_keys_resolve_correctly_in_both_locales() {
    for locale in Locale::all() {
        set_locale(*locale);

        let scanning = t("similarity.scanning");
        assert_ne!(
            scanning, "similarity.scanning",
            "{locale:?}: must resolve to translated text, not the raw key"
        );
        assert!(!scanning.is_empty(), "{locale:?}");

        let truncated = t_with(
            "similarity.pairs_truncated",
            &[("{retained}", "50"), ("{total}", "287")],
        );
        assert!(truncated.contains("50"), "{locale:?}: {truncated}");
        assert!(truncated.contains("287"), "{locale:?}: {truncated}");
        assert!(!truncated.contains('{'), "{locale:?}: {truncated}");

        // RFC 047 S6 / review 161 #3: the determinate progress key.
        let progress = t_with(
            "similarity.scan_progress",
            &[("{compared}", "37"), ("{total}", "120")],
        );
        assert!(progress.contains("37"), "{locale:?}: {progress}");
        assert!(progress.contains("120"), "{locale:?}: {progress}");
        assert!(!progress.contains('{'), "{locale:?}: {progress}");
    }
    set_locale(Locale::En);
}

/// Task 019: the two `FilesystemUnavailable` messages must stay
/// distinct and neither must read as the other's advice — Auto mode has
/// no single folder to check permissions on, Selected mode has nothing
/// resembling a `PATH` scan.
#[test]
fn ffmpeg_filesystem_unavailable_keys_resolve_and_stay_distinct_in_both_locales() {
    for get in [en::get, ja::get] {
        let auto = get("settings.ai.ffmpeg_filesystem_unavailable_auto")
            .expect("settings.ai.ffmpeg_filesystem_unavailable_auto must exist");
        let selected = get("settings.ai.ffmpeg_filesystem_unavailable_selected")
            .expect("settings.ai.ffmpeg_filesystem_unavailable_selected must exist");
        assert!(!auto.is_empty());
        assert!(!selected.is_empty());
        assert_ne!(
            auto, selected,
            "Auto and Selected filesystem-unavailable text must differ"
        );
    }
    assert_eq!(en::get("settings.ai.ffmpeg_filesystem_unavailable"), None);
}

/// T100 (RFC 055 §6 Q5): every new key this task adds, resolved in
/// both locales - the disabled-*Cache delete*-button reasons and the
/// deferred-indexing waiting lines.
#[test]
fn task_100_new_keys_resolve_to_real_text_in_both_locales() {
    for key in [
        "settings.fs.cache_delete_disabled.indexing",
        "settings.fs.cache_delete_disabled.pruning",
        "cache.waiting_for_indexing.after_delete",
        "cache.waiting_for_indexing.after_prune",
        "toast.cache_delete_refused.title",
        "toast.cache_prune_refused.title",
    ] {
        for get in [en::get, ja::get] {
            let resolved = get(key).unwrap_or_else(|| panic!("{key} must exist"));
            assert_ne!(
                resolved, key,
                "{key} must resolve to translated text, not the raw key"
            );
            assert!(!resolved.is_empty());
        }
    }
}

/// Review 201 R3: `activity.*` is gone entirely - the `{activity}`
/// fragment-substitution pattern it existed to support (including
/// `activity.idle`, which existed only so the substitution could never
/// panic) is removed too. Confirms removal, not just absence by
/// coincidence: each of the four old keys must now fall back to
/// returning the raw key itself (`t`'s own documented last resort),
/// never resolve to real text.
#[test]
fn review_201_r3_activity_fragment_keys_no_longer_exist() {
    for key in [
        "activity.idle",
        "activity.indexing",
        "activity.pruning",
        "activity.deleting",
    ] {
        for get in [en::get, ja::get] {
            assert_eq!(
                get(key),
                None,
                "{key} must no longer be a real translation key"
            );
        }
    }
}

/// Review 201 R3: one complete, dedicated sentence per (action, cause)
/// pair - never a sentence with a lowercase fragment (`{activity}`)
/// inserted at runtime, which could not carry either language's
/// grammar. Every cause that can actually reach each action
/// (`begin_deleting`/`begin_pruning` refuse only from `Indexing`,
/// `Pruning` or `Deleting` - never from `Idle`, which is why there is
/// no `idle` cause here) is checked, in both locales, for its exact
/// resulting sentence.
#[test]
fn review_201_r3_refusal_sentences_are_exact_and_complete_in_both_locales() {
    let cases: &[(&str, &[(&str, &str)])] = &[
        (
            "toast.cache_delete_refused.body",
            &[
                (
                    "indexing",
                    "The cache was not deleted: indexing started first.",
                ),
                (
                    "pruning",
                    "The cache was not deleted: pruning started first.",
                ),
                (
                    "deleting",
                    "The cache was not deleted: a delete is already in progress.",
                ),
            ],
        ),
        (
            "toast.cache_prune_refused.body",
            &[
                (
                    "indexing",
                    "The cache was not pruned: indexing started first.",
                ),
                (
                    "deleting",
                    "The cache was not pruned: a delete is in progress.",
                ),
                (
                    "pruning",
                    "The cache was not pruned: a prune is already in progress.",
                ),
            ],
        ),
    ];

    set_locale(Locale::En);
    for (prefix, causes) in cases {
        for (cause, expected) in *causes {
            let key = format!("{prefix}.{cause}");
            assert_eq!(t(&key), *expected, "{key} (en)");
        }
    }

    // Japanese: every key must resolve to real, distinct text - not
    // the English fallback, and not a leftover placeholder - without
    // asserting the exact Japanese wording (the same convention this
    // file already uses elsewhere for non-literal-checked locales).
    set_locale(Locale::Ja);
    for (prefix, causes) in cases {
        for (cause, english) in *causes {
            let key = format!("{prefix}.{cause}");
            let body = t(&key);
            assert_ne!(
                body, key,
                "{key} (ja) must exist, not fall back to the raw key"
            );
            assert_ne!(
                body, *english,
                "{key} (ja) must be a real Japanese translation, not the English fallback"
            );
            assert!(!body.contains('{'), "{key} (ja): {body}");
        }
    }
    set_locale(Locale::En);
}

/// T100 §6.5: the Confirm body keeps its existing "Your original files
/// are not affected." sentence and gains "AI models are kept." - true
/// because models live under `local_dir()`, and the delete empties only
/// `cache_dir()` (handoff §6.5's own justification).
#[test]
fn task_100_confirm_cache_delete_body_mentions_models_are_kept_in_both_locales() {
    set_locale(Locale::En);
    let body = t("confirm.cache_delete.body");
    assert!(
        body.contains("Your original files are not affected."),
        "{body}"
    );
    assert!(body.contains("AI models are kept."), "{body}");

    set_locale(Locale::Ja);
    let body = t("confirm.cache_delete.body");
    assert!(!body.is_empty());
    assert!(
        body.contains("AI") || body.contains("モデル"),
        "the Japanese body must mention the models being kept too: {body}"
    );
    set_locale(Locale::En);
}

#[test]
fn ffmpeg_guidance_is_external_platform_neutral_and_has_no_managed_keys() {
    for get in [en::get, ja::get] {
        for key in ["settings.ai.ffmpeg_external", "setup.ffmpeg.external_help"] {
            let guidance = get(key).expect("external ffmpeg guidance must exist");
            assert!(!guidance.contains("brew install"));
        }
        for removed in [
            "settings.ai.ffmpeg_missing",
            "settings.ai.ffmpeg_get",
            "settings.ai.ffmpeg_fetching",
        ] {
            assert_eq!(get(removed), None);
        }
    }
}
