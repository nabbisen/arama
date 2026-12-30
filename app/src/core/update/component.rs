use std::path::PathBuf;

use arama_i18n::{set_locale, t};
use arama_ui_layout::{aside, footer, header};
use arama_ui_main::{components::gallery::image_cell, views::gallery};
use arama_ui_widgets::dialog::{
    confirm_dialog, media_focus_dialog, settings_dialog, similar_pairs_dialog,
};
use iced::Task;
use iced::widget::operation;

use super::super::{
    ActivityRefused, App, Dialog,
    message::{FfmpegRequestIntent, Message},
    setup_became_complete, setup_complete,
};
use arama_ui_widgets::context_menu::ContextMenuState;

fn setup_message_refreshes_ai(message: &arama_ui_main::views::setup::message::Message) -> bool {
    matches!(
        message,
        arama_ui_main::views::setup::message::Message::DownloaderMessage(
            arama_ui_main::components::setup::downloader::message::Message::AiModelProgressUpdated(
                _,
                _
            )
        )
    )
}

impl App {
    pub(super) fn handle_setup_message(
        &mut self,
        message: arama_ui_main::views::setup::message::Message,
    ) -> Task<Message> {
        if matches!(
            message,
            arama_ui_main::views::setup::message::Message::FfmpegRecheckRequested
        ) {
            return self.request_current_ffmpeg(FfmpegRequestIntent::Recheck);
        }
        if matches!(
            message,
            arama_ui_main::views::setup::message::Message::FfmpegSelectRequested
        ) {
            return self.pick_ffmpeg_directory();
        }
        let refresh_ai = setup_message_refreshes_ai(&message);
        let was_ready = setup_complete(self.setup.finished, self.setup.ready());
        let task = self
            .setup
            .update(message.clone())
            .map(Message::SetupMessage);
        let refresh_task = if refresh_ai {
            Task::done(Message::SettingsDialogMessage(
                settings_dialog::message::Message::RefreshAiCapabilities,
            ))
        } else {
            Task::none()
        };
        if setup_became_complete(was_ready, self.setup.finished, self.setup.ready()) {
            // T100: nothing else can be `Pruning`/`Deleting` this early
            // (setup has not even finished until now), so this always
            // starts at once in practice - routed through the same
            // guarded transition regardless, rather than assuming it.
            let path = PathBuf::from(&self.settings.root_dir_path);
            let indexing_task = self.begin_or_defer_indexing_reuse(path);
            Task::batch([task, refresh_task, indexing_task])
        } else {
            Task::batch([task, refresh_task])
        }
    }

    pub(super) fn handle_gallery_message(
        &mut self,
        message: gallery::message::Message,
    ) -> Task<Message> {
        let task = self
            .gallery
            .update(message.clone())
            .map(Message::GalleryMessage);

        match message {
            gallery::message::Message::FilterChanged { .. }
            | gallery::message::Message::FilterClear { .. } => (),
            gallery::message::Message::ImageCellMessage(message) => match message {
                image_cell::message::Message::ImageCellEnter(path) => {
                    self.image_cell_path_update(Some(path));
                }
                // T087 (handoff §6.2): a click set `self.gallery.current`
                // (via `Gallery::update`, already run above, through
                // `task`) - nothing left to do at this level. Compatibility
                // §12: this is `on_release`, not `on_press` - it never
                // opens anything, same as before this task.
                image_cell::message::Message::SelectCurrent(_) => (),
                image_cell::message::Message::ImageSelect => {
                    if let Some(path) = &self.image_cell_path {
                        let mut media_focus_dialog = media_focus_dialog::MediaFocusDialog::new(
                            path,
                            self.settings.cache_lookup_strategy,
                            self.settings.similarity_threshold,
                            self.ffmpeg_authority.toolchain().cloned(),
                            self.window_scale_factor,
                        );
                        let default_task = media_focus_dialog.default_task();
                        let dialog = Dialog::MediaFocusDialog(media_focus_dialog);

                        self.dialog = Some(dialog);

                        return Task::batch([
                            task,
                            default_task.map(Message::MediaFocusDialogMessage),
                            // T086 (RFC 054 §3.3): opens focused on
                            // Close. The opener here is a gallery cell,
                            // which has no stable id yet (handoff §2) -
                            // so unlike Confirm/Similar pairs, closing
                            // this dialog has nowhere of its own to
                            // return focus to.
                            operation::focus(media_focus_dialog::MediaFocusDialog::CLOSE_BUTTON_ID),
                        ]);
                    }
                }
                // T087 rework (review 202 R2): `open_via_mouse`/`close`
                // rather than setting `state` directly - a right click
                // never moves keyboard focus in the first place, so it
                // must not record the keyboard-opened flag either (the
                // flag is what `handle_close_menus` reads to decide
                // whether to return focus to the gallery's current
                // item on close).
                image_cell::message::Message::ContextMenuOpen => match self.context_menu.state {
                    ContextMenuState::None => {
                        if let Some(path) = &self.image_cell_path {
                            self.context_menu.open_via_mouse(path.to_owned());
                        }
                    }
                    _ => {
                        self.context_menu.close();
                    }
                },
            },
            gallery::message::Message::CursorExit => self.image_cell_path_update(None),
            // T087 (handoff §6.2, §6.7): `Gallery::update` already moved
            // `current` and asked for scroll+refocus (through `task`
            // above) - nothing to do for a plain arrow/Home/End.
            gallery::message::Message::Move { .. } => (),
            // T110 (handoff §6.4, R9; review 209 round 3, R12/R13):
            // `Gallery::update` already did everything these three
            // need - recorded the new viewport and asked its own
            // `PreviewStore` for whatever is now wanted (`Scrolled`,
            // `Remeasured`), or applied a decode's result
            // (`PreviewResult`) - all entirely through `task` above.
            gallery::message::Message::Scrolled { .. }
            | gallery::message::Message::Remeasured { .. }
            | gallery::message::Message::PreviewResult(_) => (),
            // T087 (handoff §6.2): Enter (or Space) on the current item -
            // opens the same dialog a double click would, reading the
            // path from `Gallery`'s own current-item state rather than
            // `self.image_cell_path` (which only `ImageCellEnter`/pointer
            // hover ever set, and arrow-key navigation never touches).
            gallery::message::Message::Activate => {
                if let Some(path) = self.gallery.current_item_path() {
                    let mut media_focus_dialog = media_focus_dialog::MediaFocusDialog::new(
                        &path,
                        self.settings.cache_lookup_strategy,
                        self.settings.similarity_threshold,
                        self.ffmpeg_authority.toolchain().cloned(),
                        self.window_scale_factor,
                    );
                    let default_task = media_focus_dialog.default_task();
                    let dialog = Dialog::MediaFocusDialog(media_focus_dialog);

                    self.dialog = Some(dialog);

                    return Task::batch([
                        task,
                        default_task.map(Message::MediaFocusDialogMessage),
                        operation::focus(media_focus_dialog::MediaFocusDialog::CLOSE_BUTTON_ID),
                    ]);
                }
            }
        }

        task
    }

    pub(super) fn handle_header_message(
        &mut self,
        message: header::message::Message,
    ) -> Task<Message> {
        let task = self
            .header
            .update(message.clone())
            .map(Message::HeaderMessage);

        match message {
            header::message::Message::Event(message) => match message {
                header::message::Event::DirSelect(path) => {
                    let expand_task = self.aside.update_dir_tree(&path);
                    return Task::batch([
                        self.on_dir_changed(path, task),
                        expand_task.map(Message::AsideMessage),
                    ]);
                }
                header::message::Event::SimilarPairsDialogOpen => {
                    let Some(dir_node) = self.dir_node.clone() else {
                        self.push_error_toast(
                            t("toast.similarity_pairs.title"),
                            t("toast.similarity_pairs.select_dir_first.body"),
                        );
                        return task;
                    };
                    let dialog = similar_pairs_dialog::SimilarPairsDialog::new(
                        dir_node,
                        None,
                        self.settings.similarity_threshold,
                        self.ffmpeg_authority.toolchain().cloned(),
                        self.window_scale_factor,
                    );
                    // Review 162: a new scan, a new generation - before the
                    // scan starts, so the task it spawns captures the value
                    // this scan is identified by for the rest of its life.
                    self.similar_pairs_scan_generation += 1;
                    // Review 161 #2: kept so the scan can actually be
                    // cancelled if the dialog closes before it finishes
                    // (`handle_dialog_close`) - a `Task::abortable`
                    // `Handle` cannot do this for a `spawn_blocking` task
                    // (see `ScanControl`'s own doc comment). Also read
                    // by `subscription()` below to poll progress.
                    //
                    // T110 (review 209, R5): `default_task` only needs
                    // `&dialog`, so it runs here, before `dialog` moves
                    // into `self.dialog` below - no `.clone()` of
                    // `dialog` any more. A clone would have started
                    // with an empty `preview_store` (no requests in
                    // flight, `PreviewStore::clone`'s own doc comment),
                    // leaving the dialog actually shown with no way to
                    // ever decode its first screen until its own next
                    // scroll - see `two_clones_of_a_store_do_not_
                    // cancel_each_other_s_requests` for why a clone's
                    // own, separate `wanted` map is otherwise correct.
                    let (scan_task, control) =
                        dialog.default_task(self.similar_pairs_scan_generation);
                    self.similar_pairs_scan = Some(control);
                    self.dialog = Some(Dialog::SimilarPairsDialog(dialog));
                    return Task::batch([
                        scan_task.map(Message::SimilarPairsDialogMessage),
                        // T086 (RFC 054 §3.3): opens focused on Close.
                        operation::focus(similar_pairs_dialog::SimilarPairsDialog::CLOSE_BUTTON_ID),
                    ]);
                }
            },
            header::message::Message::Internal(_) => (),
        }

        task
    }

    pub(super) fn handle_aside_message(
        &mut self,
        message: aside::message::Message,
    ) -> Task<Message> {
        let task = self
            .aside
            .update(message.clone())
            .map(Message::AsideMessage);

        match message {
            aside::message::Message::Event(message) => match message {
                aside::message::Event::DirSelect(path) => {
                    return self.on_dir_changed(path, task);
                }
            },
            aside::message::Message::Internal(_) => (),
        }

        task
    }

    pub(super) fn handle_footer_message(
        &mut self,
        message: footer::message::Message,
    ) -> Task<Message> {
        let task = self
            .footer
            .update(message.clone())
            .map(Message::FooterMessage);

        if let footer::message::Message::ThumbnailSizeChanged(value) = message {
            self.thumbnail_size_update(value);
            // T110 (review 209 round 3, R13): a new thumbnail size
            // changes every cell's own slot height, so which cells are
            // actually on screen changes too - ask the gallery again
            // right away, rather than waiting for a scroll or some
            // other trigger to happen to fire afterward.
            let remeasure_task = self
                .gallery
                .refresh_visible(false, self.settings.thumbnail_size, self.window_scale_factor)
                .map(Message::GalleryMessage);
            return Task::batch([task, remeasure_task]);
        }

        task
    }

    pub(super) fn handle_media_focus_dialog_message(
        &mut self,
        message: media_focus_dialog::message::Message,
    ) -> Task<Message> {
        if let Some(Dialog::MediaFocusDialog(x)) = &mut self.dialog {
            let task = x
                .update(message.clone())
                .map(Message::MediaFocusDialogMessage);

            // T087 (handoff §6.4): Enter (or Space) on the current strip
            // item - opens it, by re-publishing the same
            // `SimilarMediaItemDoubleClicked` a double click already
            // uses, rather than duplicating what it does here.
            let open_path = match &message {
                media_focus_dialog::message::Message::Activate => x.current_strip_item_path(),
                _ => None,
            };

            match message {
                media_focus_dialog::message::Message::CloseClick => self.dialog = None,
                media_focus_dialog::message::Message::CacheLookupStrategyChanged(x) => {
                    self.settings.cache_lookup_strategy = x;
                    self.save_settings();
                }
                _ => (),
            }

            if let Some(path) = open_path {
                return Task::batch([
                    task,
                    Task::done(Message::MediaFocusDialogMessage(
                        media_focus_dialog::message::Message::SimilarMediaItemDoubleClicked(path),
                    )),
                ]);
            }

            return task;
        }
        Task::none()
    }

    /// RFC 047 S6 / review 161 #3: reads the live `ScanControl` snapshot,
    /// the one place with `&self` access to it, and forwards it into the
    /// dialog as an ordinary `Progress` message. A `None` scan (the
    /// result already arrived, or the dialog was closed since the tick
    /// was scheduled) makes this a no-op; `subscription()` also stops
    /// scheduling further ticks once that happens.
    pub(super) fn handle_similar_pairs_progress_tick(&mut self) -> Task<Message> {
        let Some(control) = &self.similar_pairs_scan else {
            return Task::none();
        };
        let (compared, total) = control.snapshot();
        self.handle_similar_pairs_dialog_message(similar_pairs_dialog::message::Message::Progress(
            compared, total,
        ))
    }

    pub(super) fn handle_similar_pairs_dialog_message(
        &mut self,
        message: similar_pairs_dialog::message::Message,
    ) -> Task<Message> {
        // T086: this dialog's own Close button (§3.3) closes it exactly
        // like Escape or a backdrop click would - same cancellation and
        // refocus, reused rather than duplicated.
        if let similar_pairs_dialog::message::Message::CloseClick = &message {
            return self.handle_dialog_close();
        }

        // Review 162 (T061's second rework): a result from a scan that is
        // no longer current - closed and reopened, so a new scan and a
        // new generation are now running - is dropped here, before it
        // touches anything. `ScanControl` cannot abort the old scan (its
        // own doc comment explains why), so its eventual, partial result
        // still arrives; accepting it would clear `similar_pairs_scan`
        // out from under the *new* scan (so closing the new dialog would
        // no longer cancel it) and hand the new dialog the old scan's
        // partial pairs as if they were its own - RFC 047 S3.3 and RFC
        // 036 both exist to prevent exactly a result that looks complete
        // and is not.
        if let similar_pairs_dialog::message::Message::EmbeddingsReady(generation, _) = &message
            && *generation != self.similar_pairs_scan_generation
        {
            return Task::none();
        }

        // The scan has produced its final result, whether it ran to
        // completion or stopped early after `cancel()` - either way
        // there is nothing left to poll progress from or to cancel.
        if let similar_pairs_dialog::message::Message::EmbeddingsReady(_, _) = &message {
            self.similar_pairs_scan = None;
        }

        if let Some(Dialog::SimilarPairsDialog(x)) = &mut self.dialog {
            let task = x
                .update(message.clone())
                .map(Message::SimilarPairsDialogMessage);

            // T087 (handoff §6.4): Enter (or Space) on the current pair -
            // opens its left item, the same as a double click on the
            // left image (`x.current_pair_left_path()`'s own doc comment
            // explains why the left side specifically).
            let open_path = match &message {
                similar_pairs_dialog::message::Message::MediaItemDoubleClicked(path) => {
                    Some(path.clone())
                }
                similar_pairs_dialog::message::Message::Activate => x.current_pair_left_path(),
                _ => None,
            };

            if let Some(path) = open_path {
                let mut media_focus_dialog = media_focus_dialog::MediaFocusDialog::new(
                    path,
                    self.settings.cache_lookup_strategy,
                    self.settings.similarity_threshold,
                    self.ffmpeg_authority.toolchain().cloned(),
                    self.window_scale_factor,
                );
                let default_task = media_focus_dialog.default_task();
                let dialog = Dialog::MediaFocusDialog(media_focus_dialog);

                self.dialog = Some(dialog);

                return Task::batch([
                    task,
                    default_task.map(Message::MediaFocusDialogMessage),
                    operation::focus(media_focus_dialog::MediaFocusDialog::CLOSE_BUTTON_ID),
                ]);
            }

            return task;
        }
        Task::none()
    }

    pub(super) fn handle_settings_dialog_message(
        &mut self,
        message: settings_dialog::message::Message,
    ) -> Task<Message> {
        match &message {
            settings_dialog::message::Message::FfmpegRecheckRequested => {
                return self.request_current_ffmpeg(FfmpegRequestIntent::Recheck);
            }
            settings_dialog::message::Message::FfmpegSelectRequested => {
                return self.pick_ffmpeg_directory();
            }
            settings_dialog::message::Message::FfmpegClearRequested => {
                return self.clear_ffmpeg_selection();
            }
            settings_dialog::message::Message::CacheDeleteRequested => {
                self.dialog = Some(Dialog::Confirm(confirm_dialog::ConfirmDialog::new(
                    t("confirm.cache_delete.title"),
                    t("confirm.cache_delete.body"),
                    t("confirm.cache_delete.confirm"),
                )));
                // T086 (RFC 054 §3.3, §13): opens focused on Cancel, never
                // on the destructive action - no key pressed before the
                // dialog appeared can confirm it.
                return operation::focus(confirm_dialog::ConfirmDialog::CANCEL_BUTTON_ID);
            }
            _ => {}
        }
        let task = self
            .settings_page
            .update(message.clone())
            .map(Message::SettingsDialogMessage);

        match message {
            settings_dialog::message::Message::TargetMediaTypeChanged(x) => {
                self.settings.target_media_type = x;
                self.save_settings();

                // T100 (handoff §2/§6.3): this used to call
                // `processing_on()` directly, which never went through
                // `run_started` - the bug the handoff names. Now goes
                // through the same guarded transition Explorer folder
                // selection uses (`begin_or_defer_indexing_from_settings`),
                // which also defers while `Pruning`/`Deleting` instead of
                // silently doing nothing.
                let indexing_task = self.begin_or_defer_indexing_from_settings();
                return Task::batch([task, indexing_task]);
            }
            settings_dialog::message::Message::SubDirDepthLimitChanged(x) => {
                self.settings.sub_dir_depth_limit = x;
                self.save_settings();

                // T100: same fix as `TargetMediaTypeChanged` above.
                let indexing_task = self.begin_or_defer_indexing_from_settings();
                return Task::batch([task, indexing_task]);
            }
            settings_dialog::message::Message::SimilarityThresholdChanged(v) => {
                self.settings.similarity_threshold = v;
                self.save_settings();
            }
            settings_dialog::message::Message::LocaleChanged(l) => {
                self.settings.locale = l;
                set_locale(l);
                self.save_settings();
            }
            settings_dialog::message::Message::ThemeChanged(theme) => {
                self.settings.theme = theme;
                arama_theme::set_theme(theme);
                self.save_settings();
            }
            // RFC 052 §2.2: unlike theme and locale above, text size is
            // read once at startup (`App::settings()`'s
            // `default_text_size`) and never again - calling
            // `arama_theme::set_text_scale` here would re-scale only the
            // `snora` chrome that reads `tokens()` on every render,
            // producing the half-scaled interface RFC 052 §1 rejected.
            // Persist the choice and let the settings page's own notice
            // say a restart is needed.
            settings_dialog::message::Message::TextScaleChanged(scale) => {
                self.settings.text_scale = scale;
                self.save_settings();
            }
            _ => (),
        }

        task
    }

    /// Task 039: the confirm dialog only ever reports `Confirm`/`Cancel` -
    /// both close it; `Confirm` additionally starts the delete.
    ///
    /// T100 (handoff §6.4/§6.6): `Confirm` re-checks `cache_activity` at
    /// the moment it fires, not only at the moment the dialog opened -
    /// something else (only Explorer navigation can, since it is never
    /// refused) may have started indexing while the dialog was open. A
    /// refusal here pushes a toast instead of silently doing nothing.
    ///
    /// Focus: T086 (RFC 054 §3.3) always refocused *Cache delete*, the
    /// control that opened this dialog - correct when the button stayed
    /// enabled afterward, which was always true before this task. Now it
    /// is not: after `Confirm`, whether it started a real delete or was
    /// refused, the button ends up disabled either way, and a disabled
    /// control is not a Tab stop at all (confirmed against this crate's
    /// own `tab_order` probe) - `operation::focus` on its id then finds
    /// nothing and focus is simply lost. `Cancel` leaves `cache_activity`
    /// untouched (`Idle`), so the button stays enabled and today's
    /// refocus still lands correctly there; only `Confirm`'s refocus
    /// target moves, to the File system tab's own button (§6.6).
    pub(super) fn handle_confirm_dialog_message(
        &mut self,
        message: confirm_dialog::message::Message,
    ) -> Task<Message> {
        self.dialog = None;
        let (action, refocus_id) = match message {
            confirm_dialog::message::Message::Cancel => (
                Task::none(),
                settings_dialog::FileSystemSettings::CACHE_DELETE_BUTTON_ID,
            ),
            confirm_dialog::message::Message::Confirm => {
                let action = match self.cache_activity.begin_deleting() {
                    Ok(()) => super::cache::delete_cache_task(),
                    Err(ActivityRefused) => {
                        self.push_cache_activity_refused_toast(
                            "toast.cache_delete_refused.title",
                            "toast.cache_delete_refused.body",
                        );
                        Task::none()
                    }
                };
                (action, settings_dialog::Tab::FILE_SYSTEM_TAB_BUTTON_ID)
            }
        };
        let refocus = operation::focus(refocus_id);
        Task::batch([refocus, action])
    }
}

#[cfg(test)]
mod tests;
