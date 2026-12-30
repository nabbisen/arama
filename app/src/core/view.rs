use arama_i18n::t;
use iced::{
    Element,
    Length::Fill,
    widget::{column, container, mouse_area, row, text, tooltip},
};
use lucide_icons::iced::{icon_panel_left_close, icon_panel_left_open};
use snora::{
    AppLayout, Dialog as SnoraDialog, Icon, SideBar, SideBarItem, ToastPosition,
    design::{
        self, render,
        widget::{SideBarLabels, app_side_bar_with},
    },
};

#[cfg(test)]
use super::ARAMA_DATA_HOME_TEST_LOCK;
use super::{App, CacheActivity, Dialog, NavPage, message::Message, setup_complete};

impl App {
    /// T105 (RFC 054 §3.3; snora 0.69 `Control::keeps_focus`, handoff §6):
    /// the folder-tree toggle's own id. Opening or closing the tree is a
    /// *disclosure* — the button itself never disables (it always has
    /// `on_press(Message::ToggleAside)`, handoff §14's own risk note
    /// confirms `handle_toggle_aside`'s expand task never takes focus
    /// itself), only the tree's own Tab stop appears or disappears after
    /// it. Before this task the button had no id and declared nothing, so
    /// opening the tree added a Tab stop snora could not explain, and
    /// focus was dropped entirely (T103 round 3's real-window walk,
    /// review 204). `view()` below declares `.keeps_focus(Self::
    /// FOLDER_TREE_TOGGLE_ID)` unconditionally - correct because the
    /// button is never the one that goes away.
    pub(super) const FOLDER_TREE_TOGGLE_ID: &'static str = "explorer-folder-tree-toggle-button";

    /// T100 (handoff §11): the value `FileSystemSettings`/`SettingsDialog`
    /// receive every frame instead of storing their own copy of "what is
    /// blocking Cache delete" - `None` means `CacheActivity::Idle`.
    pub(super) fn cache_activity_blocker(
        &self,
    ) -> Option<arama_ui_widgets::dialog::settings_dialog::CacheActivityBlocker> {
        use arama_ui_widgets::dialog::settings_dialog::CacheActivityBlocker;
        match self.cache_activity {
            CacheActivity::Idle => None,
            CacheActivity::Indexing { .. } => Some(CacheActivityBlocker::Indexing),
            CacheActivity::Pruning => Some(CacheActivityBlocker::Pruning),
            CacheActivity::Deleting => Some(CacheActivityBlocker::Deleting),
        }
    }

    /// T100 (handoff §6.3): which activity a deferred indexing request
    /// (if any) is waiting on - `None` whenever there is no deferred
    /// request, regardless of the current activity.
    pub(super) fn pending_indexing_reason(
        &self,
    ) -> Option<arama_ui_main::views::cache_page::PendingIndexingReason> {
        use arama_ui_main::views::cache_page::PendingIndexingReason;
        self.pending_indexing.as_ref()?;
        match self.cache_activity {
            CacheActivity::Deleting => Some(PendingIndexingReason::Deleting),
            CacheActivity::Pruning => Some(PendingIndexingReason::Pruning),
            CacheActivity::Idle | CacheActivity::Indexing { .. } => None,
        }
    }

    /// Review 201 R2: the one localized "waiting" line, derived from
    /// `pending_indexing_reason()` - the single source every one of
    /// this frame's three render sites (the Cache page, the Explorer's
    /// footer, and Settings -> General) reads from, rather than each
    /// re-deriving "is something deferred and why" from
    /// `cache_activity`/`pending_indexing` on its own.
    pub(super) fn pending_indexing_wait_reason(&self) -> Option<String> {
        self.pending_indexing_reason().map(|reason| reason.text())
    }

    pub fn view(&self) -> Element<'_, Message> {
        // RFC 041, RFC 017 Fatal-startup tier: no toast layer, no
        // AppLayout skeleton, nothing dismissible - arama has nowhere to
        // persist anything, so nothing behind this message is meaningful
        // to show. This is the first real implementation of this tier;
        // every previous "startup error" in this codebase was a
        // Recoverable-action toast (StartupNotice::error), dismissible
        // and overlaid on an otherwise-normal, otherwise-usable window.
        if let Some(message) = &self.fatal_startup_error {
            return fatal_startup_view(message);
        }

        // Setup screen: bypass the main skeleton, but keep the shared
        // toast layer so startup notices remain visible before setup
        // finishes.
        if !setup_complete(self.setup.finished, self.setup.ready()) {
            let setup = self.setup.view().map(Message::SetupMessage);
            return render(self.toast_layout(setup), &arama_theme::tokens());
        }

        // ── Side-bar nav rail ─────────────────────────────────────────
        // T064 (RFC 052 §3, decided 2026-11-16): snora's own rail
        // (`SideBarLabels::Beneath`) in place of three hand-built
        // `tooltip(button(...))` items - the names are drawn, not shown
        // only on hover, and the rail's items are keyboard focus targets
        // (iced 0.14 cannot focus a plain `button`). `tooltip` here is
        // the drawn name in this label mode, not a hover tooltip -
        // removing the old `tooltip()` wrapper is correct, not a
        // regression (handoff §5: "a tooltip repeating it is noise").
        let side_bar: Element<Message> = {
            let nav_side_bar = SideBar {
                items: vec![
                    SideBarItem {
                        view_id: NavPage::Explorer,
                        icon: Icon::Lucide(lucide_icons::Icon::Folder),
                        tooltip: t("nav.explorer"),
                        on_press: Message::NavTo(NavPage::Explorer),
                    },
                    SideBarItem {
                        view_id: NavPage::Cache,
                        icon: Icon::Lucide(lucide_icons::Icon::Database),
                        tooltip: t("nav.cache"),
                        on_press: Message::NavTo(NavPage::Cache),
                    },
                    SideBarItem {
                        view_id: NavPage::Settings,
                        icon: Icon::Lucide(lucide_icons::Icon::Settings),
                        tooltip: t("nav.settings"),
                        on_press: Message::NavTo(NavPage::Settings),
                    },
                ],
                active: self.nav_page.clone(),
            };

            app_side_bar_with(
                &arama_theme::tokens(),
                nav_side_bar,
                arama_theme::direction(),
                SideBarLabels::Beneath,
            )
        };

        // ── Page body ─────────────────────────────────────────────────
        let body: Element<Message> = match self.nav_page {
            NavPage::Explorer => {
                // Toggle button: opens/closes the aside tree pane.
                let toggle_icon = if self.aside_open {
                    icon_panel_left_close()
                } else {
                    icon_panel_left_open()
                };
                let toggle_tooltip = if self.aside_open {
                    t("aside.toggle.close")
                } else {
                    t("aside.toggle.open")
                };
                let toggle = tooltip(
                    design::control(
                        &arama_theme::tokens(),
                        toggle_icon,
                        arama_theme::direction(),
                    )
                    // T102 §6.11: a mark alone (the panel icon, no
                    // words) - keeps its own content's size, no
                    // room reserved for the disabled slash.
                    .mark_alone()
                    .style(if self.aside_open {
                        arama_theme::primary
                    } else {
                        arama_theme::ghost
                    })
                    .on_press(Message::ToggleAside)
                    // T105 (RFC 054 §3.3, handoff §6.1): a
                    // disclosure, not a replacement - the button
                    // itself stays enabled either way; only the
                    // tree's own Tab stop (aside::TREE_CONTROL_ID)
                    // appears or disappears after it. Without this,
                    // opening the tree added a Tab stop snora could
                    // not explain, and focus was dropped entirely
                    // (T103 round 3, review 204).
                    .keeps_focus(Self::FOLDER_TREE_TOGGLE_ID),
                    text(toggle_tooltip),
                    tooltip::Position::Right,
                );

                // Header row: toggle + dir input + action buttons.
                let header_row = row![toggle, self.header.view().map(Message::HeaderMessage),]
                    .spacing(4)
                    .align_y(iced::Alignment::Center);

                // Tiling row: optional tree pane + gallery.
                let gallery = self
                    .gallery
                    .view(self.footer.thumbnail_size(), self.window_scale_factor)
                    .map(Message::GalleryMessage);

                let content: iced::Element<Message> = if self.aside_open {
                    let aside = self.aside.view().map(Message::AsideMessage);
                    row![aside, gallery].into()
                } else {
                    gallery
                };

                let tiling = mouse_area(container(content).height(Fill).padding([0, 20]))
                    .on_move(Message::CursorMove);

                column![header_row, tiling].into()
            }
            NavPage::Cache => self
                .cache_page
                .view(
                    matches!(self.cache_activity, CacheActivity::Idle),
                    self.cache_activity.indexing_path(),
                    self.pending_indexing_reason(),
                )
                .map(Message::CachePageMessage),
            NavPage::Settings => container(
                self.settings_page
                    .view(
                        self.cache_activity_blocker(),
                        self.pending_indexing_wait_reason().as_deref(),
                    )
                    .map(Message::SettingsDialogMessage),
            )
            .padding(20)
            .into(),
        };
        let body: Element<Message> = container(body).width(Fill).height(Fill).into();

        // ── AppLayout skeleton ────────────────────────────────────────
        // Review 201 R2: the Explorer has no status line of its own
        // (confirmed by search) for the "waiting for the cache to
        // finish being deleted/pruned" line a folder selection made
        // during a delete/prune needs - shown in the footer instead,
        // the one place every screen already looks for the gallery's
        // own status.
        //
        // Review 201 R6: the footer belongs to `AppLayout` and renders
        // on every page, not only the Explorer - passing the wait
        // reason to it unconditionally (R2's own fix) made it appear
        // TWICE on the Cache page and on Settings -> General, which
        // each already show it in the page itself (RFC 055 principle
        // 7, "say it once"). Gated here, at the one site that builds
        // the footer, rather than inside `Footer::view` itself - the
        // footer has no way to know which page is currently showing
        // without this.
        let footer_wait_reason = match self.nav_page {
            NavPage::Explorer => self.pending_indexing_wait_reason(),
            NavPage::Cache | NavPage::Settings => None,
        };
        let footer: Element<Message> = container(
            self.footer
                .view(footer_wait_reason.as_deref())
                .map(Message::FooterMessage),
        )
        .into();

        let mut layout = self
            .toast_layout(body)
            .side_bar(side_bar)
            .footer(footer)
            .on_close_menus(Message::CloseMenus)
            .on_close_modals(Message::DialogClose);

        // Context menu: only populate when open so snora's backdrop is
        // active only then.
        if self.context_menu.is_open() {
            layout = layout.context_menu(self.context_menu.view().map(Message::ContextMenuMessage));
        }

        // Modal dialogs (MediaFocus, SimilarPairs, Confirm — Settings is
        // a page now).
        if let Some(dialog) = &self.dialog {
            let elem: Element<'_, Message> = match dialog {
                Dialog::MediaFocusDialog(x) => x.view().map(Message::MediaFocusDialogMessage),
                Dialog::SimilarPairsDialog(x) => x.view().map(Message::SimilarPairsDialogMessage),
                Dialog::Confirm(x) => x.view().map(Message::ConfirmDialogMessage),
            };
            layout = layout.dialog(SnoraDialog::new(elem));
        }

        render(layout, &arama_theme::tokens())
    }

    fn toast_layout<'a>(
        &'a self,
        body: Element<'a, Message>,
    ) -> AppLayout<Element<'a, Message>, Message> {
        // T102 (snora 0.70 -> 0.74, RFC-148): the toast stack keeps its
        // own time now. It holds a toast while the reader's pointer or
        // keyboard focus is on it, and publishes the toast's own
        // `on_dismiss` when a transient toast's time runs out - no
        // `on_toast_attention`/`ToastAttention` wiring needed here any
        // more; `Message::ToastDismiss` (set per-toast in `core.rs`'s
        // `push_toast`/`push_startup_notices`) is the only message a
        // toast ever sends.
        AppLayout::new(body)
            .toasts(self.toasts.clone())
            .toast_position(ToastPosition::BottomEnd)
    }
}

/// RFC 041, RFC 017 Fatal-startup tier: the whole window, nothing else -
/// no side bar, no toast layer, no dismiss affordance. `message` is the
/// specific resolution/creation failure (which location, which error),
/// appended below the fixed, translated explanation so a user can act on
/// it (or report it) without a debugger.
fn fatal_startup_view(message: &str) -> Element<'_, Message> {
    use iced::widget::{center, space};

    center(
        column![
            text(t("startup.fatal_error.title"))
                .size(arama_theme::title_size())
                .line_height(arama_theme::title_line_height()),
            space().height(12),
            text(t("startup.fatal_error.body"))
                .size(arama_theme::body_size())
                .line_height(arama_theme::body_line_height()),
            space().height(12),
            text(message.to_owned())
                .size(arama_theme::body_size())
                .line_height(arama_theme::body_line_height()),
        ]
        .max_width(560)
        .spacing(4),
    )
    .into()
}

#[cfg(test)]
mod tests;
