use arama_i18n::t;
use iced::Element;
use iced::widget::{container, space, text};

/// Result of a similarity-dialog cache read (RFC 035): the items obtained,
/// plus whether any read failed along the way. `had_errors` with a
/// non-empty `items` is a partial result; with an empty `items` it is a
/// failed lookup, and must not be presented as an absence of matches.
///
/// RFC 036 extends this to distinguish *why* `items` is empty when it is
/// not a failure: nothing indexed yet, versus a search that ran and found
/// nothing; and separately, whether video comparison did not run because
/// no ffmpeg/ffprobe pair was available. These are ordinary states, not
/// failures, but a dialog that renders nothing for any of them is
/// indistinguishable from one still loading or misfiring.
#[derive(Clone, Debug, Default)]
pub struct SimilarityReadOutcome<T> {
    pub items: Vec<T>,
    pub had_errors: bool,
    /// True when the search space (the target item, or the whole
    /// directory) had nothing indexed to compare against. Meaningful only
    /// when `items` is empty.
    pub nothing_indexed: bool,
    /// True when video paths were part of the search but no ffmpeg/ffprobe
    /// pair was available, so video comparison did not run. Independent
    /// of `had_errors` (RFC 035 §3.1: missing ffmpeg is not a read
    /// failure) and independent of `items`/`nothing_indexed`.
    pub ffmpeg_missing_with_videos: bool,
}

/// RFC 036: the ordered sentences for the dialogs' shared top status line —
/// at most two, a read failure (RFC 035, unchanged wording) and/or a
/// missing-ffmpeg statement — never merged into one sentence and never
/// repeated per item.
pub fn status_line_text(had_errors: bool, ffmpeg_missing_with_videos: bool) -> Vec<String> {
    let mut sentences = Vec::new();
    if had_errors {
        sentences.push(t("similarity.read_error"));
    }
    if ffmpeg_missing_with_videos {
        sentences.push(t("similarity.video_unavailable"));
    }
    sentences
}

/// Renders [`status_line_text`] as a single element. Literal empty space,
/// not an empty text widget, when neither condition applies — an empty
/// text widget still reserves a line of height.
pub fn status_line<Message: 'static>(
    had_errors: bool,
    ffmpeg_missing_with_videos: bool,
) -> Element<'static, Message> {
    let sentences = status_line_text(had_errors, ffmpeg_missing_with_videos);
    if sentences.is_empty() {
        container(space()).into()
    } else {
        // RFC 043: up to two joined sentences - genuinely wrapping prose
        // in either dialog this is shared by.
        text(sentences.join(" "))
            .size(arama_theme::body_size())
            .line_height(arama_theme::body_line_height())
            .into()
    }
}

/// RFC 036: which i18n key explains an empty, non-failed result —
/// distinguishes "nothing indexed yet" from "searched and found nothing".
/// Callers must only use this when `items.is_empty() && !had_errors`; a
/// read failure already has its own explanation via [`status_line`].
pub fn absence_message_key(nothing_indexed: bool) -> &'static str {
    if nothing_indexed {
        "similarity.nothing_indexed"
    } else {
        "similarity.no_results"
    }
}

/// Renders [`absence_message_key`] as a single element.
pub fn absence_message<Message: 'static>(nothing_indexed: bool) -> Element<'static, Message> {
    text(t(absence_message_key(nothing_indexed)))
        .size(arama_theme::body_size())
        .line_height(arama_theme::body_line_height())
        .into()
}

#[cfg(test)]
mod tests;
