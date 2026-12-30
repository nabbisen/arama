use arama_ui_layout::header;
use arama_ui_widgets::context_menu::ContextMenuState;
use arama_ui_widgets::dialog::settings_dialog;
use iced::Task;
use iced::widget::operation;

use super::super::{App, Dialog, NavPage, message::Message};

impl App {
    pub(super) fn handle_toggle_aside(&mut self) -> Task<Message> {
        self.aside_open = !self.aside_open;
        // When opening, expand the tree to the current directory so
        // the user immediately sees their location in the hierarchy.
        if self.aside_open {
            let current = std::path::PathBuf::from(&self.settings.root_dir_path);
            let expand_task = self.aside.expand_to(&current);
            return expand_task.map(Message::AsideMessage);
        }
        Task::none()
    }

    pub(super) fn handle_nav_to(&mut self, page: NavPage) -> Task<Message> {
        let reload = match page {
            NavPage::Cache => self.cache_page.load_task().map(Message::CachePageMessage),
            // T089 F1 (review 191): Settings is a page, not a dialog
            // (review 189) - navigating back to it does not re-select
            // its File system tab, so that tab's own `TabSelect` refresh
            // point (settings_dialog/update.rs) never fires on return.
            // Refreshing here, on every arrival regardless of which tab
            // is showing, covers every way the disk could have changed
            // while the user was elsewhere - including the Cache page's
            // own Clear/Prune actions, which land nowhere near this tab.
            NavPage::Settings => self
                .settings_page
                .update(settings_dialog::message::Message::RefreshFileSystemInfo)
                .map(Message::SettingsDialogMessage),
            _ => Task::none(),
        };
        // T110 (review 209 round 4, R17): the gallery's own view is not
        // drawn at all while on Cache or Settings, so none of its
        // sensors can fire an `on_hide` while away, however long
        // indexing or a map rebuild takes in the meantime - clearing
        // here means returning to Explorer finds both sets empty, so
        // every cell actually on screen fires its own `on_show` fresh,
        // from scratch, on the very next redraw, rather than trusting
        // whatever the sets happened to hold before the user left
        // (`Gallery::clear_visibility`'s own doc comment).
        if self.nav_page == NavPage::Explorer && page != NavPage::Explorer {
            self.gallery.clear_visibility();
        }
        self.nav_page = page;
        reload
    }

    pub(super) fn handle_context_menu_message(
        &mut self,
        message: arama_ui_widgets::context_menu::message::Message,
    ) -> Task<Message> {
        self.context_menu
            .update(message)
            .map(Message::ContextMenuMessage)
    }

    pub(super) fn handle_dialog_close(&mut self) -> Task<Message> {
        // T086 (RFC 054 §3.3): focus returns to the control that opened
        // the dialog that is about to close - checked before `self.dialog`
        // is cleared, since only this call still knows which one that was.
        // The media focus dialog has no opener id yet (handoff §2: it is
        // opened from a gallery cell, not a control), so it has nowhere
        // to send focus and is left out, per snora's own rule.
        let refocus = match &self.dialog {
            Some(Dialog::SimilarPairsDialog(_)) => {
                operation::focus(header::Header::SIMILAR_PAIRS_BUTTON_ID)
            }
            Some(Dialog::Confirm(_)) => {
                operation::focus(settings_dialog::FileSystemSettings::CACHE_DELETE_BUTTON_ID)
            }
            _ => Task::none(),
        };
        self.dialog = None;
        // Review 161 #2: the similar-pairs scan must actually be
        // interruptible, and closing its dialog is the only control
        // surface it has for that - there is no separate Cancel button.
        // `cancel()` on the shared `ScanControl`, not a `Task::abortable`
        // `Handle` (which cannot stop a `spawn_blocking` closure once it
        // is running - see `ScanControl`'s own doc comment). A `None`
        // scan (none in flight, or a different dialog was open) makes
        // this a no-op.
        if let Some(control) = self.similar_pairs_scan.take() {
            control.cancel();
        }
        refocus
    }

    /// T087 rework (review 202 R2): if the context menu this closes was
    /// opened by Shift+F10/Menu, focus returns to the gallery's current
    /// item (RFC 054 §3.3) - the same pattern `handle_dialog_close`
    /// already uses for dialogs. Without this, Escape on a
    /// keyboard-opened menu left focus nowhere, which review 202 found
    /// was consistent with (though not proven to be the whole story
    /// behind) the walk's Down/Right/Shift+F10/Escape/Enter sequence
    /// producing no visible effect.
    pub(super) fn handle_close_menus(&mut self) -> Task<Message> {
        let restore_gallery_focus = self.context_menu.close();
        // T086 (RFC 054 §3.2): the media focus dialog's cache-lookup
        // `select` has no channel of its own - it closes through this one
        // engine-wide `on_close_menus` message, same as the context menu.
        if let Some(Dialog::MediaFocusDialog(dialog)) = &mut self.dialog {
            dialog.close_menus();
        }
        if restore_gallery_focus {
            operation::focus(arama_ui_main::views::gallery::Gallery::CURRENT_ITEM_ID)
        } else {
            Task::none()
        }
    }

    /// T102 (snora 0.70 -> 0.74, RFC-148): removes exactly that toast.
    /// `Message::ToastDismiss` is published by a toast's own × and, for
    /// a transient toast, by the stack itself once its own kept time
    /// runs out - arama keeps no toast time of its own any more.
    /// Dismissing an id not present (already removed, e.g. by a race
    /// between the × and the stack's own expiry) removes nothing.
    pub(super) fn handle_toast_dismiss(&mut self, id: u64) -> Task<Message> {
        self.toasts.retain(|t| t.id != id);
        Task::none()
    }

    pub(super) fn handle_cursor_move(&mut self, point: iced::Point) -> Task<Message> {
        if let ContextMenuState::None = self.context_menu.state {
            self.context_menu.update_point(point)
        };
        Task::none()
    }
}
