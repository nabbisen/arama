use std::path::Path;

use arama_i18n::{Locale, current_locale, t};
use chrono::{Local, TimeZone};
use iced::{
    Element,
    Length::{Fill, FillPortion, Fixed},
    widget::{column, container, row, scrollable, text, text_input},
};
use lucide_icons::iced::{icon_circle_stop, icon_refresh_cw, icon_scissors, icon_trash_2};

use super::{
    CachePage, DirRow,
    message::{Event, Internal, Message},
};

/// T100 (handoff §6.3): which activity a deferred indexing request is
/// waiting on, for the one-line reason shown while it waits ("Waiting
/// for the cache to finish being deleted."/"…pruned."). A value derived
/// from `App::CacheActivity` each frame - this page never stores its
/// own copy of what's blocking it (handoff §11).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PendingIndexingReason {
    Deleting,
    Pruning,
}

impl PendingIndexingReason {
    /// Review 201 R2: the one localized "waiting" line this maps to -
    /// the single place this mapping is made, so the Cache page, the
    /// Explorer's footer and Settings -> General (the three places a
    /// deferred indexing request can be waiting while its cause is
    /// shown) all render the exact same sentence, never a second,
    /// independent derivation of what the wait means.
    pub fn text(self) -> String {
        match self {
            PendingIndexingReason::Deleting => t("cache.waiting_for_indexing.after_delete"),
            PendingIndexingReason::Pruning => t("cache.waiting_for_indexing.after_prune"),
        }
    }
}

impl CachePage {
    /// `idle`/`indexing_path` are supplied by the caller (`App`) every
    /// frame, derived from the one `CacheActivity` state - this page
    /// never stores its own copy of "what is running" (T100, handoff
    /// §11; replaces this page's own `active_run`/`prune_busy` fields).
    /// `pending_reason` is `Some` only while a deferred indexing request
    /// (§6.3) is waiting for `Pruning`/`Deleting` to finish.
    pub fn view(
        &self,
        idle: bool,
        indexing_path: Option<&Path>,
        pending_reason: Option<PendingIndexingReason>,
    ) -> Element<'_, Message> {
        // T100: "Cache this dir" (and each row's own re-index, which
        // today is the same control) replaces a run already in flight
        // rather than being blocked by it (handoff §6.2) - only
        // `Pruning`/`Deleting` disable it.
        let cache_this_dir_enabled = CachePage::cache_this_dir_enabled(idle, indexing_path);
        // The per-row clear button's own long-standing guard (RFC 004):
        // unaffected by this task - blocked only while some directory is
        // actively indexing, same as before, just derived from the
        // state passed in instead of this page's own former
        // `active_run` field.
        let indexing_active = indexing_path.is_some();
        let tokens = arama_theme::tokens();

        // ── Add-directory form ────────────────────────────────────────
        let add_form = row![
            text_input(&t("cache.form.placeholder"), &self.dir_input)
                .on_input(|s| Message::Internal(Internal::DirInput(s)))
                .on_submit(Message::Internal(Internal::CachePressed)),
            snora::design::control(
                &tokens,
                text(t("cache.form.button")),
                arama_theme::direction(),
            )
            .style(arama_theme::primary)
            .on_press_maybe(if cache_this_dir_enabled {
                Some(Message::Internal(Internal::CachePressed))
            } else {
                None
            }),
        ]
        .spacing(10);

        // ── Footprint and explicit prune controls ─────────────────────
        let footprint = self
            .footprint
            .map(|f| human_size(f.total_bytes))
            .unwrap_or_else(|| t("cache.footprint.unavailable"));
        // T064: the side-bar rail now shows names beneath its icons
        // (snora's own, replacing three hand-built icon-only buttons),
        // which is wider than before - at `ja`/Larger/760x520 this row
        // no longer had enough width left for all four elements on one
        // line, and the prune button's own label ("削減") wrapped to
        // zero width. `.wrap()` (same fix as the settings dialog's
        // button rows and the footer's status group, T063) moves
        // whichever element does not fit onto its own row instead.
        let prune_row = row![
            text(format!("{}: {footprint}", t("cache.footprint"))),
            text_input(&t("cache.prune.placeholder"), &self.prune_target_input)
                .id(CachePage::PRUNE_TARGET_INPUT_ID)
                .on_input(|s| Message::Internal(Internal::PruneTargetInput(s)))
                .width(Fixed(120.0)),
            text(t("cache.prune.unit_mib")).style(text::secondary),
            snora::design::control(
                &tokens,
                row![
                    icon_scissors().size(arama_theme::scaled(14.0)),
                    text(t("cache.prune.button"))
                ]
                .spacing(4),
                arama_theme::direction(),
            )
            .id(CachePage::PRUNE_BUTTON_ID)
            .style(arama_theme::primary)
            // T100 (handoff §6.2): Prune is enabled only when `Idle` and
            // its target is valid - no longer "no run active", which
            // left it wrongly enabled while pruning/deleting was itself
            // the thing in progress (and, before this task, while a
            // Settings-triggered run was indexing too - handoff §2).
            .on_press_maybe(if self.prune_enabled(idle) {
                Some(Message::Internal(Internal::PrunePressed))
            } else {
                None
            }),
        ]
        .spacing(10)
        .wrap();

        let prune_result: Element<'_, Message> = self
            .last_prune_report
            .as_ref()
            .map(|report| {
                text(prune_report_text(report))
                    .style(text::secondary)
                    .into()
            })
            .unwrap_or_else(|| text("").into());

        // ── Deferred-indexing reason (T100, handoff §6.3) ──────────────
        // Reuses the same empty-`text("")` placeholder pattern as
        // `prune_result`/`load_error` just above and below - no layout
        // change (handoff §5).
        let pending_indexing_line: Element<'_, Message> = match pending_reason {
            Some(reason) => text(reason.text()).style(text::secondary).into(),
            None => text("").into(),
        };

        let load_error: Element<'_, Message> = self
            .load_error
            .as_ref()
            .map(|message| {
                let prefix = if self.rows.is_empty() {
                    t("cache.load_error")
                } else {
                    t("cache.load_error.stale")
                };
                // Arbitrary-length underlying error, same reasoning as
                // the other dynamic error sites in this RFC's pass.
                text(format!("{prefix}: {message}"))
                    .size(arama_theme::body_size())
                    .line_height(arama_theme::body_line_height())
                    .into()
            })
            .unwrap_or_else(|| text("").into());

        // ── Filter row ────────────────────────────────────────────────
        let filter_row = row![
            text_input(&t("cache.filter.placeholder"), &self.filter)
                .id(CachePage::FILTER_INPUT_ID)
                .on_input(|s| Message::Internal(Internal::FilterInput(s))),
            snora::design::control(&tokens, icon_refresh_cw(), arama_theme::direction(),)
                .id(CachePage::REFRESH_BUTTON_ID)
                // T102 §6.11: a mark alone - an icon, no words.
                .mark_alone()
                .style(arama_theme::primary)
                .on_press_maybe(if self.busy {
                    None
                } else {
                    Some(Message::Internal(Internal::RefreshPressed))
                }),
        ]
        .spacing(10);

        // ── Table ─────────────────────────────────────────────────────
        let filter = self.filter.to_lowercase();
        let visible: Vec<&DirRow> = self
            .rows
            .iter()
            .filter(|r| filter.is_empty() || r.dir_path.to_lowercase().contains(&filter))
            .collect();

        let table: Element<'_, Message> = if self.rows.is_empty() {
            container(text(t("cache.empty")).style(text::secondary))
                .padding(20)
                .into()
        } else if visible.is_empty() {
            container(text(t("cache.no_match")).style(text::secondary))
                .padding(20)
                .into()
        } else {
            let header = table_header();
            let body = visible.iter().fold(column![].spacing(2), |acc, r| {
                acc.push(self.table_row(r, indexing_active, indexing_path))
            });
            column![header, scrollable(body).height(Fill)]
                .spacing(4)
                .into()
        };

        // ── Summary (unfiltered totals) ───────────────────────────────
        let total_files: usize = self.rows.iter().map(|r| r.file_count).sum();
        let total_size: u64 = self.rows.iter().map(|r| r.total_size).sum();
        let summary = text(format!(
            "{} {} · {} {} · {} {}",
            self.rows.len(),
            t("cache.summary.directories"),
            total_files,
            t("cache.summary.files"),
            human_size(total_size),
            t("cache.summary.total"),
        ))
        .style(text::secondary);

        // T063: the whole page used to be a plain, unscrollable column
        // inside the app body's `Fill`-height container
        // (`app/src/core/view.rs`) - fine while every row fit, but
        // Larger text at the 760x520 minimum window could overflow the
        // available height before reaching `table`, starving it to
        // `height: 0.0` (same mechanism review 177 found in
        // `settings_page`). `table`'s own inner `scrollable` for a
        // populated list is unaffected - it scrolls within whatever
        // height this outer one gives it.
        scrollable(
            column![
                add_form,
                prune_row,
                prune_result,
                pending_indexing_line,
                load_error,
                filter_row,
                table,
                summary
            ]
            .spacing(15)
            .padding(20),
        )
        .height(Fill)
        .into()
    }

    fn table_row<'a>(
        &self,
        r: &'a DirRow,
        indexing_active: bool,
        indexing_path: Option<&Path>,
    ) -> Element<'a, Message> {
        let tokens = arama_theme::tokens();
        let is_running = indexing_path
            .map(|p| p.to_string_lossy() == r.dir_path)
            .unwrap_or(false);

        let cached_at_col: Element<'_, Message> = if is_running {
            // ⏳ caching… + stop button
            row![
                text(t("cache.row.caching")),
                snora::design::control(
                    &tokens,
                    icon_circle_stop().size(arama_theme::scaled(14.0)),
                    arama_theme::direction(),
                )
                .padding(arama_theme::scaled(4.0))
                // T102 §6.11: a mark alone - an icon, no words.
                .mark_alone()
                .style(arama_theme::danger)
                .on_press(Message::Event(Event::StopRequest)),
            ]
            .spacing(6)
            .into()
        } else {
            text(format_relative_timestamp(r.latest_cached_at)).into()
        };

        let clear = snora::design::control(
            &tokens,
            icon_trash_2().size(arama_theme::scaled(14.0)),
            arama_theme::direction(),
        )
        .padding(arama_theme::scaled(4.0))
        // T102 §6.11: a mark alone - an icon, no words.
        .mark_alone()
        .style(arama_theme::primary)
        .on_press_maybe(if indexing_active {
            None
        } else {
            Some(Message::Event(Event::ClearRequest(
                r.dir_path.clone().into(),
            )))
        });

        // RFC 043: a path is the one string where a misread character
        // changes the meaning - `body_small` over the old 13px literal,
        // with a line-height since a long path can still wrap in this
        // fixed-portion column.
        row![
            container(
                text(&r.dir_path)
                    .size(arama_theme::body_small_size())
                    .line_height(arama_theme::body_small_line_height())
            )
            .width(FillPortion(5)),
            container(text(r.file_count)).width(FillPortion(1)),
            container(text(human_size(r.total_size))).width(FillPortion(1)),
            container(cached_at_col).width(FillPortion(2)),
            clear,
        ]
        .spacing(10)
        .padding([4, 0])
        .into()
    }
}

fn table_header<'a>() -> Element<'a, Message> {
    row![
        container(text(t("cache.column.directory")).style(text::secondary)).width(FillPortion(5)),
        container(text(t("cache.column.files")).style(text::secondary)).width(FillPortion(1)),
        container(text(t("cache.column.size")).style(text::secondary)).width(FillPortion(1)),
        container(text(t("cache.column.cached_at")).style(text::secondary)).width(FillPortion(2)),
        container(text("")).width(30),
    ]
    .spacing(10)
    .into()
}

/// `41.2 MB`-style humanised size (binary-1024 units).
fn human_size(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut value = bytes as f64;
    let mut unit = 0;
    while 1024.0 <= value && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{} {}", bytes, UNITS[unit])
    } else {
        format!("{:.1} {}", value, UNITS[unit])
    }
}

fn prune_report_text(report: &arama_cache::CachePruneReport) -> String {
    if report.target_reached {
        format!(
            "{}: {} {} · {} {}",
            t("cache.prune.done"),
            report.removed_entries,
            t("cache.prune.entries"),
            t("cache.footprint"),
            human_size(report.after.total_bytes),
        )
    } else {
        format!(
            "{}: {} {} · {} {} · {} {}",
            t("cache.prune.partial"),
            report.removed_entries,
            t("cache.prune.entries"),
            t("cache.footprint"),
            human_size(report.after.total_bytes),
            t("cache.prune.unreclaimable"),
            human_size(report.unreclaimable_bytes),
        )
    }
}

/// Relative local time, such as `2 days ago`.
fn format_relative_timestamp(unix_secs: i64) -> String {
    format_relative_timestamp_at(unix_secs, Local::now().timestamp())
}

fn format_relative_timestamp_at(unix_secs: i64, now_unix_secs: i64) -> String {
    if unix_secs <= 0 || Local.timestamp_opt(unix_secs, 0).single().is_none() {
        return "\u{2014}".to_owned();
    }

    let elapsed_secs = now_unix_secs.saturating_sub(unix_secs);
    if elapsed_secs < 60 {
        return t("cache.time.just_now");
    }

    let (value, singular_key, plural_key) = if elapsed_secs < 60 * 60 {
        (elapsed_secs / 60, "cache.time.minute", "cache.time.minutes")
    } else if elapsed_secs < 60 * 60 * 24 {
        (
            elapsed_secs / (60 * 60),
            "cache.time.hour",
            "cache.time.hours",
        )
    } else if elapsed_secs < 60 * 60 * 24 * 30 {
        (
            elapsed_secs / (60 * 60 * 24),
            "cache.time.day",
            "cache.time.days",
        )
    } else if elapsed_secs < 60 * 60 * 24 * 365 {
        (
            elapsed_secs / (60 * 60 * 24 * 30),
            "cache.time.month",
            "cache.time.months",
        )
    } else {
        (
            elapsed_secs / (60 * 60 * 24 * 365),
            "cache.time.year",
            "cache.time.years",
        )
    };

    let unit = if value == 1 {
        t(singular_key)
    } else {
        t(plural_key)
    };
    let ago = t("cache.time.ago");

    match current_locale() {
        Locale::Ja => format!("{value}{unit}{ago}"),
        Locale::En => format!("{value} {unit} {ago}"),
    }
}

#[cfg(test)]
mod tests;
