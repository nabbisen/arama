mod cache;
mod component;
pub(super) mod ffmpeg;
mod keyboard;
mod ui;

use iced::Task;

use super::{App, message::Message};

impl App {
    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            // --- navigation ---
            Message::NavTo(page) => self.handle_nav_to(page),

            // --- cache pipeline ---
            Message::CacheRequire { target, run } => self.handle_cache_require(target, run),
            Message::ThumbnailCacheFinished(ret, run) => {
                self.handle_thumbnail_cache_finished(ret, run)
            }
            Message::EmbeddingCacheFinished(err, run) => {
                self.handle_embedding_cache_finished(err, run)
            }
            Message::CachePageMessage(message) => self.handle_cache_page_message(message),
            Message::CacheClearFinished(result) => self.handle_cache_clear_finished(result),
            Message::CachePruneFinished(result) => self.handle_cache_prune_finished(result),

            // --- component delegation ---
            Message::SetupMessage(message) => self.handle_setup_message(message),
            Message::GalleryMessage(message) => self.handle_gallery_message(message),
            Message::HeaderMessage(message) => self.handle_header_message(message),
            Message::AsideMessage(message) => self.handle_aside_message(message),
            Message::FooterMessage(message) => self.handle_footer_message(message),
            Message::MediaFocusDialogMessage(message) => {
                self.handle_media_focus_dialog_message(message)
            }
            Message::SimilarPairsDialogMessage(message) => {
                self.handle_similar_pairs_dialog_message(message)
            }
            Message::SettingsDialogMessage(message) => self.handle_settings_dialog_message(message),
            Message::ConfirmDialogMessage(message) => self.handle_confirm_dialog_message(message),
            Message::CacheDeleteFinished(result) => self.handle_cache_delete_finished(result),
            Message::FfmpegDiscoveryEvent {
                epoch,
                ticket,
                event,
            } => self.handle_ffmpeg_discovery_event(epoch, ticket, event),
            Message::FfmpegDirectoryPicked {
                picker_epoch,
                directory,
            } => self.handle_ffmpeg_directory_picked(picker_epoch, directory),

            // --- ui housekeeping ---
            Message::ContextMenuMessage(message) => self.handle_context_menu_message(message),
            Message::ToggleAside => self.handle_toggle_aside(),
            Message::DialogClose => self.handle_dialog_close(),
            Message::CloseMenus => self.handle_close_menus(),
            Message::ToastDismiss(id) => self.handle_toast_dismiss(id),
            Message::SimilarPairsProgressTick => self.handle_similar_pairs_progress_tick(),
            Message::CursorMove(point) => self.handle_cursor_move(point),

            // --- keyboard (RFC 044, RFC 054 §3.5) ---
            Message::KeyPressed(key, modifiers) => self.handle_key_pressed(key, modifiers),
            Message::CollectionKeyRouted(result, key, modifiers) => {
                self.handle_collection_key_routed(result, key, modifiers)
            }
            Message::GalleryContextMenuKeyRouted(result) => {
                self.handle_gallery_context_menu_key_routed(result)
            }
            Message::WindowScaleFactorChanged(factor) => {
                self.window_scale_factor = factor;
                Task::none()
            }
            // Review 209, R11: ask the window that just opened for its
            // own real scale factor - see `Message::WindowOpened`'s doc
            // comment for why this replaces a boot-time guess.
            Message::WindowOpened(id) => {
                iced::window::scale_factor(id).map(Message::WindowScaleFactorChanged)
            }
            Message::NoOp => Task::none(),
        }
    }
}
