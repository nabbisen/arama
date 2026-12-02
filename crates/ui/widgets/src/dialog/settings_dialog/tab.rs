use arama_i18n::t;

pub(super) mod about;
pub(super) mod ai_settings;
pub(super) mod file_system_settings;
pub(super) mod general_settings;

#[derive(Clone, Debug, Default)]
pub enum Tab {
    #[default]
    General,
    Ai,
    FileSystem,
    About,
}

impl Tab {
    /// T100 (RFC 054 §3.3, handoff §6.6): a stable id for each tab's own
    /// menu button, so a refusal elsewhere in the dialog can refocus to
    /// one by name - specifically, the File system tab's button, where
    /// focus goes after a refused Confirm now that *Cache delete* can be
    /// disabled (and so is no longer a Tab stop to refocus to).
    pub const FILE_SYSTEM_TAB_BUTTON_ID: &'static str = "settings-tab-file-system-button";

    pub fn all() -> &'static [Tab] {
        &[Tab::General, Tab::Ai, Tab::FileSystem, Tab::About]
    }

    pub fn label(&self) -> String {
        match self {
            Tab::General => t("settings.tab.general"),
            Tab::Ai => t("settings.tab.ai"),
            Tab::FileSystem => t("settings.tab.filesystem"),
            Tab::About => t("settings.tab.about"),
        }
    }

    /// The stable id this tab's own menu button renders with - `None`
    /// for every tab but `FileSystem`, which is the only one anything
    /// outside this dialog needs to refocus to by name today.
    pub fn button_id(&self) -> Option<&'static str> {
        match self {
            Tab::FileSystem => Some(Self::FILE_SYSTEM_TAB_BUTTON_ID),
            Tab::General | Tab::Ai | Tab::About => None,
        }
    }
}
