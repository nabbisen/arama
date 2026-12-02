use arama_env::{
    TextScale, ThemePreset, ffmpeg_location::FfmpegLocationPreference,
    target_media_type::TargetMediaType,
};
use arama_i18n::Locale;

use super::{Message, SettingsDialog};
use crate::dialog::settings_dialog::{Tab, tab::file_system_settings::FS_INFO_COMPUTE_COUNT};

fn dialog() -> SettingsDialog {
    SettingsDialog::new(
        &TargetMediaType::default(),
        0,
        0.5,
        Locale::default(),
        ThemePreset::default(),
        TextScale::default(),
        FfmpegLocationPreference::default(),
    )
}

/// T089 (RFC 048 §4) §6.2: "when the tab opens" is one of the two
/// named refresh points for the File system tab's disk-space figure.
#[test]
fn selecting_the_file_system_tab_refreshes_its_info() {
    let mut dialog = dialog();
    FS_INFO_COMPUTE_COUNT.with(|c| c.set(0));

    let _ = dialog.update(Message::TabSelect(Tab::FileSystem));

    assert_eq!(
        FS_INFO_COMPUTE_COUNT.with(|c| c.get()),
        1,
        "opening the File system tab must refresh its info exactly once"
    );
}

/// Selecting a different tab must not touch it.
#[test]
fn selecting_a_different_tab_does_not_refresh_file_system_info() {
    let mut dialog = dialog();
    FS_INFO_COMPUTE_COUNT.with(|c| c.set(0));

    let _ = dialog.update(Message::TabSelect(Tab::General));

    assert_eq!(FS_INFO_COMPUTE_COUNT.with(|c| c.get()), 0);
}

/// The other named refresh point: the app sends this once a cache
/// delete actually completes.
#[test]
fn refresh_file_system_info_message_refreshes_it() {
    let mut dialog = dialog();
    FS_INFO_COMPUTE_COUNT.with(|c| c.set(0));

    let _ = dialog.update(Message::RefreshFileSystemInfo);

    assert_eq!(FS_INFO_COMPUTE_COUNT.with(|c| c.get()), 1);
}
