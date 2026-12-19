use iced::Task;
use iced::widget::operation::focus;

use super::{GeneralSettings, message::Message};

impl GeneralSettings {
    pub fn update(&mut self, message: Message) -> Task<Message> {
        let mut task = Task::none();
        match message {
            Message::TargetMediaTypeChanged(x) => {
                self.target_media_type = x;
            }
            Message::SubDirDepthLimitChanged(value) => {
                let previous = self.sub_dir_depth_limit;
                self.sub_dir_depth_limit = value;
                // T105 (RFC 054 §3.3; snora 0.69 `Control::keeps_focus`,
                // handoff §6.3): the two transitions where the pressed
                // arrow disables *itself* - a replacement, not a
                // disclosure (`.keeps_focus` would do nothing for a
                // control with no handler, handoff §10). ↑ pressed at
                // depth 1 reaches the limit (2) and disables itself -
                // focus ↓ instead. ↓ pressed at depth 1 reaches 0 and
                // disables itself - focus ↑ instead. Every other
                // transition leaves the pressed arrow enabled
                // (`view.rs`'s own `.keeps_focus` handles those).
                task = match (previous, value) {
                    (1, GeneralSettings::SUB_DIR_DEPTH_MAX) => {
                        focus(GeneralSettings::SUB_DIR_DEPTH_DECREASE_ID)
                    }
                    (1, 0) => focus(GeneralSettings::SUB_DIR_DEPTH_INCREASE_ID),
                    _ => Task::none(),
                };
            }
            Message::SimilarityThresholdChanged(v) => self.similarity_threshold = v,
            Message::LocaleChanged(l) => self.locale = l,
            Message::ThemeChanged(t) => self.theme = t,
            Message::TextScaleChanged(s) => self.text_scale = s,
        }
        task
    }
}
