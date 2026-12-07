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
    /// T087 (RFC 054 §3.3, handoff §6.7): a stable id for every other
    /// tab's own button too. Before this, only `FileSystem` had one;
    /// `TabSelect`'s own update could not refocus the button that was
    /// just pressed for the other three, which is exactly the loss
    /// `app/src/core/tests/focus_continuity_after_activation.rs` proves
    /// headlessly against the real `App::view()`/`App::update()` (and
    /// which review 198's real-window walk found first). Confirmed by
    /// the same test, headlessly, that the *rail*'s own equivalent loss
    /// does not reproduce once the `UserInterface::Cache` is carried
    /// correctly across the simulated frame boundary - see that test's
    /// doc comment, and the review package - so only this half needed a
    /// fix.
    pub const GENERAL_TAB_BUTTON_ID: &'static str = "settings-tab-general-button";
    pub const AI_TAB_BUTTON_ID: &'static str = "settings-tab-ai-button";
    pub const ABOUT_TAB_BUTTON_ID: &'static str = "settings-tab-about-button";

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

    /// The stable id this tab's own menu button renders with. Every
    /// tab has one (T087); before this task only `FileSystem` did.
    pub fn button_id(&self) -> Option<&'static str> {
        match self {
            Tab::General => Some(Self::GENERAL_TAB_BUTTON_ID),
            Tab::Ai => Some(Self::AI_TAB_BUTTON_ID),
            Tab::FileSystem => Some(Self::FILE_SYSTEM_TAB_BUTTON_ID),
            Tab::About => Some(Self::ABOUT_TAB_BUTTON_ID),
        }
    }
}
