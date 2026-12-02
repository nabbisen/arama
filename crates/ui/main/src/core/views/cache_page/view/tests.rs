use super::*;
use arama_i18n::{Locale, set_locale};

#[test]
fn relative_timestamp_formats_ranges_and_locales() {
    set_locale(Locale::En);
    let now = 1_700_000_000;

    assert_eq!(format_relative_timestamp_at(0, now), "\u{2014}");
    assert_eq!(format_relative_timestamp_at(now - 30, now), "just now");
    assert_eq!(format_relative_timestamp_at(now - 60, now), "1 minute ago");
    assert_eq!(
        format_relative_timestamp_at(now - 2 * 60, now),
        "2 minutes ago"
    );
    assert_eq!(
        format_relative_timestamp_at(now - 60 * 60, now),
        "1 hour ago"
    );
    assert_eq!(
        format_relative_timestamp_at(now - 2 * 60 * 60, now),
        "2 hours ago"
    );
    assert_eq!(
        format_relative_timestamp_at(now - 2 * 60 * 60 * 24, now),
        "2 days ago"
    );

    set_locale(Locale::Ja);
    assert_eq!(
        format_relative_timestamp_at(now - 2 * 60 * 60 * 24, now),
        "2\u{65e5}\u{524d}"
    );
    set_locale(Locale::En);
}
