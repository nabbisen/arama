use arama_env::target_media_type::TargetMediaType;
use arama_env::{TextScale, ThemePreset};
use arama_i18n::{Locale, t};
use iced::{
    Element,
    widget::{column, container, row, text},
};
use lucide_icons::iced::{icon_arrow_down, icon_arrow_up};

use super::{GeneralSettings, message::Message};

/// T086 (RFC 054 §3.2): `snora::design::radio_group` takes any
/// `ToString + PartialEq + Clone` option type - this pairs one of
/// arama's own setting enums with the already-translated label its
/// button row used to draw, so the group's own-drawn label text is
/// unchanged. `PartialEq`/`Clone` compare and copy the wrapped value only
/// (the label is derived from it, never compared) - correct here since
/// every option distinct by this type's own `Eq` always carries a
/// distinct label of its own; it is not a general-purpose `Labeled` for
/// values that could share a label with different meaning.
#[derive(Clone)]
struct Labeled<T>(T, String);

impl<T: PartialEq> PartialEq for Labeled<T> {
    fn eq(&self, other: &Self) -> bool {
        self.0 == other.0
    }
}

impl<T> std::fmt::Display for Labeled<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.1)
    }
}

impl GeneralSettings {
    /// Review 201 R2: `pending_indexing_wait_reason`, supplied by the
    /// caller (`App`) every frame - the single source
    /// (`App::pending_indexing_wait_reason`) this never re-derives.
    /// `Some` for as long as a change to *Media* or *Sub-folders*,
    /// the two controls on this tab that can start indexing, is
    /// deferred waiting for a delete/prune already in progress to
    /// finish - shown directly under them, where the change was made.
    pub fn view(&self, pending_indexing_wait_reason: Option<&str>) -> Element<'_, Message> {
        let tokens = arama_theme::tokens();

        let target_media_types = row![
            snora::design::checkbox(
                &tokens,
                self.target_media_type.include_image,
                arama_theme::direction()
            )
            .label(t("settings.general.include_image"))
            .on_toggle(|x| {
                Message::TargetMediaTypeChanged(TargetMediaType {
                    include_image: x,
                    include_video: self.target_media_type.include_video,
                })
            }),
            snora::design::checkbox(
                &tokens,
                self.target_media_type.include_video,
                arama_theme::direction()
            )
            .label(t("settings.general.include_video"))
            .on_toggle(|x| {
                Message::TargetMediaTypeChanged(TargetMediaType {
                    include_image: self.target_media_type.include_image,
                    include_video: x,
                })
            })
        ]
        .spacing(10)
        .wrap();

        // T105 (RFC 054 §3.3; snora 0.69 `Control::keeps_focus`, handoff
        // §6.2-§6.3): whether pressing ↓/↑ *right now* (at the current
        // depth) leaves that same button enabled afterward - the only
        // case `.keeps_focus` is correct for (a control that disables
        // itself registers no focus target at all, so the declaration
        // would do nothing there - handoff §10's own prohibited
        // shortcut). ↓ stays enabled after a press only at depth 2 (2 ->
        // 1, ↓ remains > 0); ↑ stays enabled after a press only at depth
        // 0 (0 -> 1, ↑ remains < 2). The other direction for each (↓ at
        // depth 1 -> 0, ↑ at depth 1 -> 2) disables the pressed button
        // itself - a replacement, fixed in `update.rs` instead by
        // explicitly focusing the other arrow.
        let down_stays_enabled_after_press =
            self.sub_dir_depth_limit == GeneralSettings::SUB_DIR_DEPTH_MAX;
        let up_stays_enabled_after_press = self.sub_dir_depth_limit == 0;

        let mut down_arrow = snora::design::control(
            &tokens,
            icon_arrow_down().size(arama_theme::scaled(12.0)),
            arama_theme::direction(),
        )
        .padding(arama_theme::scaled(2.0))
        // T102 §6.11: a mark alone - an icon, no words.
        .mark_alone()
        .style(arama_theme::primary)
        .id(Self::SUB_DIR_DEPTH_DECREASE_ID)
        .on_press_maybe(if 0 < self.sub_dir_depth_limit {
            Some(Message::SubDirDepthLimitChanged(
                self.sub_dir_depth_limit - 1,
            ))
        } else {
            None
        });
        if down_stays_enabled_after_press {
            down_arrow = down_arrow.keeps_focus(Self::SUB_DIR_DEPTH_DECREASE_ID);
        }

        let mut up_arrow = snora::design::control(
            &tokens,
            icon_arrow_up().size(arama_theme::scaled(12.0)),
            arama_theme::direction(),
        )
        .padding(arama_theme::scaled(2.0))
        // T102 §6.11: a mark alone - an icon, no words.
        .mark_alone()
        .style(arama_theme::primary)
        .id(Self::SUB_DIR_DEPTH_INCREASE_ID)
        .on_press_maybe(
            if self.sub_dir_depth_limit < GeneralSettings::SUB_DIR_DEPTH_MAX {
                Some(Message::SubDirDepthLimitChanged(
                    self.sub_dir_depth_limit + 1,
                ))
            } else {
                None
            },
        );
        if up_stays_enabled_after_press {
            up_arrow = up_arrow.keeps_focus(Self::SUB_DIR_DEPTH_INCREASE_ID);
        }

        let sub_dir_depth_limit = row![
            text(t("settings.general.sub_dir_depth")),
            down_arrow,
            text(self.sub_dir_depth_limit),
            up_arrow,
        ]
        .spacing(5);

        // Review 201 R2: the one place a deferred Media/Sub-folders
        // change is explained, directly under the two controls that
        // can cause it - no layout change when nothing is deferred
        // (the same empty-`text("")` placeholder pattern used
        // elsewhere, e.g. the Cache page's own pending-indexing line).
        let pending_indexing_line: Element<'_, Message> = match pending_indexing_wait_reason {
            Some(reason) => text(reason.to_owned()).style(text::secondary).into(),
            None => text("").into(),
        };

        let threshold_slider = row![
            text(t("settings.general.similarity")),
            text("0.50").style(text::secondary),
            snora::design::slider(
                &tokens,
                0.50_f32..=1.00_f32,
                self.similarity_threshold,
                |v| { Message::SimilarityThresholdChanged((v * 100.0).round() / 100.0) },
                arama_theme::direction(),
            )
            .step(0.01_f32),
            text("1.00").style(text::secondary),
            text(format!("{:.2}", self.similarity_threshold)),
        ]
        .spacing(8);

        let locale_options: Vec<Labeled<Locale>> = Locale::all()
            .iter()
            .map(|locale| Labeled(*locale, locale.display_name().to_string()))
            .collect();
        let locale_radio_group = row![
            text(t("settings.general.language")),
            snora::design::radio_group(
                &tokens,
                locale_options,
                Some(&Labeled(
                    self.locale,
                    self.locale.display_name().to_string()
                )),
                |option| Message::LocaleChanged(option.0),
                arama_theme::direction(),
            )
        ]
        .spacing(8)
        .wrap();

        let theme_options: Vec<Labeled<ThemePreset>> = ThemePreset::all()
            .iter()
            .map(|preset| {
                let label = match preset {
                    ThemePreset::Light => t("settings.general.theme.light"),
                    ThemePreset::Dark => t("settings.general.theme.dark"),
                    ThemePreset::HighContrastLight => t("settings.general.theme.hc_light"),
                    ThemePreset::HighContrastDark => t("settings.general.theme.hc_dark"),
                };
                Labeled(*preset, label)
            })
            .collect();
        let selected_theme_label = theme_options
            .iter()
            .find(|o| o.0 == self.theme)
            .map(|o| o.1.clone())
            .unwrap_or_default();
        let theme_radio_group = row![
            text(t("settings.general.theme")),
            snora::design::radio_group(
                &tokens,
                theme_options,
                Some(&Labeled(self.theme, selected_theme_label)),
                |option| Message::ThemeChanged(option.0),
                arama_theme::direction(),
            )
        ]
        .spacing(8)
        .wrap();

        // RFC 043 §2: this note explains the high-contrast themes, so
        // rendering it at 12px with reduced contrast worked against the
        // accessibility feature it describes. `body_small` fits its role
        // (secondary, skimmable help text) without compounding that with
        // `text::secondary`'s own contrast reduction on top.
        let theme_note = text(t("settings.general.theme.hc_note"))
            .size(arama_theme::body_small_size())
            .line_height(arama_theme::body_small_line_height());

        let text_scale_options: Vec<Labeled<TextScale>> = TextScale::all()
            .iter()
            .map(|scale| {
                let label = match scale {
                    TextScale::Default => t("settings.general.text_size.default"),
                    TextScale::Large => t("settings.general.text_size.large"),
                    TextScale::Larger => t("settings.general.text_size.larger"),
                };
                Labeled(*scale, label)
            })
            .collect();
        let selected_text_scale_label = text_scale_options
            .iter()
            .find(|o| o.0 == self.text_scale)
            .map(|o| o.1.clone())
            .unwrap_or_default();
        let text_scale_radio_group = row![
            text(t("settings.general.text_size")),
            snora::design::radio_group(
                &tokens,
                text_scale_options,
                Some(&Labeled(self.text_scale, selected_text_scale_label)),
                |option| Message::TextScaleChanged(option.0),
                arama_theme::direction(),
            )
        ]
        .spacing(8)
        .wrap();

        // RFC 052 §2.2: text size is read once at startup
        // (`App::settings()`'s `default_text_size`), unlike theme and
        // locale, which both take effect immediately - so a changed
        // choice needs its own, visible notice. `body_small` for the
        // same reason as `theme_note` just above: this note states a
        // real behavior the reader needs to act on, not filler.
        let text_scale_note = text(t("settings.general.text_size.restart_notice"))
            .size(arama_theme::body_small_size())
            .line_height(arama_theme::body_small_line_height());

        container(
            column![
                target_media_types,
                sub_dir_depth_limit,
                pending_indexing_line,
                threshold_slider,
                locale_radio_group,
                theme_radio_group,
                theme_note,
                text_scale_radio_group,
                text_scale_note
            ]
            .spacing(10),
        )
        .into()
    }
}
