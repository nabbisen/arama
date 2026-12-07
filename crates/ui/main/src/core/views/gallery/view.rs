use arama_i18n::t;
use iced::Length::Fill;
use iced::widget::{Responsive, column, container, mouse_area, row, scrollable, text, text_input};
use iced::{Element, Size};

use crate::components::gallery::image_cell::ImageCell;

use super::{Gallery, SPACING, filename_matches, geometry::grid_geometry, message::Message};

impl Gallery {
    pub fn view(&self, thumbnail_size: u16) -> Element<'_, Message> {
        // ── Filter row ────────────────────────────────────────────────
        let total_files: usize = self
            .dir_path_thumbnail_path_map
            .values()
            .map(|m| m.len())
            .sum();

        let filter_active = !self.filter.is_empty();
        let matching: usize = if filter_active {
            let lc = self.filter.to_lowercase();
            self.dir_path_thumbnail_path_map
                .values()
                .flat_map(|m| m.keys())
                .filter(|p| filename_matches(p, &lc))
                .count()
        } else {
            total_files
        };

        let filter_row = row![
            text_input(&t("gallery.filter.placeholder"), &self.filter)
                .on_input(Message::FilterChanged),
            snora::design::control(&arama_theme::tokens(), text(t("gallery.filter.clear")))
                .style(arama_theme::primary)
                .on_press_maybe(filter_active.then_some(Message::FilterClear)),
            text(if filter_active {
                format!(
                    "{} {} {}",
                    matching,
                    t("gallery.filter.count_of"),
                    total_files
                )
            } else {
                String::new()
            })
            .style(text::secondary),
        ]
        .spacing(8);

        // ── Thumbnail grid ────────────────────────────────────────────
        // T087 (handoff §6.3): `GRID_WIDTH_SENSOR_ID` names exactly the
        // container `Responsive` measures - the width inside the
        // scrollable, scrollbar already subtracted. The arrow-key math
        // (`update.rs`) reads this same width, by this same id, through
        // an `Operation` - never a second measurement of its own.
        let filter = self.filter.clone();
        let grid = container(Responsive::new(move |size| {
            self.grid(size, thumbnail_size, &filter)
                .unwrap_or_else(|| text(t("gallery.empty")).into())
        }))
        .id(Self::GRID_WIDTH_SENSOR_ID);

        let content = mouse_area(
            scrollable(container(grid).center_x(Fill).center_y(Fill)).id(Self::SCROLLABLE_ID),
        )
        .on_exit(Message::CursorExit);

        column![filter_row, content].spacing(8).into()
    }

    fn grid(
        &self,
        responsive_size: Size,
        thumbnail_size: u16,
        filter: &str,
    ) -> Option<Element<'_, Message>> {
        // T087 (handoff §6.3): the view's own column count comes from
        // `grid_geometry`, the one function the arrow keys also call -
        // never a second calculation (handoff §10).
        let geometry = grid_geometry(responsive_size.width, thumbnail_size, SPACING);
        self.columns_in_rows(geometry.columns, geometry.cell_width as u32, filter)
    }

    fn columns_in_rows(
        &self,
        num_of_columns_in_row: usize,
        thumbnail_size: u32,
        filter: &str,
    ) -> Option<Element<'_, Message>> {
        let filter_lc = filter.to_lowercase();
        let filter_active = !filter_lc.is_empty();

        let content = self
            .dir_path_thumbnail_path_map
            .iter()
            .map(|(dir_path, map)| {
                // Apply filter: keep only entries whose filename matches.
                let entries: Vec<_> = map
                    .iter()
                    .filter(|(path, _)| !filter_active || filename_matches(path, &filter_lc))
                    .collect();

                if entries.is_empty() {
                    return vec![];
                }

                let mut ret: Vec<Element<'_, Message>> =
                    vec![text(dir_path.to_string_lossy().to_string()).into()];

                let grid = entries
                    .chunks(num_of_columns_in_row)
                    .map(|chunk| {
                        row(chunk
                            .iter()
                            .map(|(path, thumbnail_path)| {
                                self.render_cell(path, thumbnail_path, thumbnail_size)
                            })
                            .collect::<Vec<_>>())
                        .spacing(SPACING as u32)
                        .into()
                    })
                    .collect::<Vec<Element<'_, Message>>>();

                ret.extend(grid);
                ret
            })
            .filter(|x| !x.is_empty())
            .collect::<Vec<_>>();

        if content.is_empty() {
            None
        } else {
            Some(
                content
                    .into_iter()
                    .fold(column![].spacing(SPACING as u32), |c, x| c.extend(x))
                    .into(),
            )
        }
    }

    /// T087 (RFC 054 §3.5, handoff §6.2, §10): **only the current
    /// item** is wrapped in one `snora::design::control`, with
    /// `CURRENT_ITEM_ID` - never one control per cell, whatever the
    /// library's size. Its own `on_press` is `Activate` (Enter opens
    /// the current item, the same as a double click) - safe only
    /// because `ImageCell::view`'s inner `mouse_area` captures a single
    /// pointer click first with its own `on_release` (`SelectCurrent`),
    /// so `Activate` is reached by Enter and Space in practice, not by
    /// a click (see that module's doc comment).
    fn render_cell<'a>(
        &self,
        path: &String,
        thumbnail_path: &String,
        thumbnail_size: u32,
    ) -> Element<'a, Message> {
        let cell = ImageCell::new(path, thumbnail_path, thumbnail_size)
            .view()
            .map(Message::ImageCellMessage);

        if self.current.as_deref() == Some(path.as_str()) {
            // `.padding(0)`: the control's default padding ([5, 10],
            // `button`'s own) would grow the cell past the slider's
            // size, which §5/§10 forbid ("no page-layout change", "no
            // second calculation of the grid's columns" - a padded cell
            // would silently disagree with `grid_geometry`'s own
            // `cell_width`).
            snora::design::control(&arama_theme::tokens(), cell)
                .id(iced::widget::Id::from(Self::CURRENT_ITEM_ID))
                .on_press(Message::Activate)
                .padding(0)
                .into()
        } else {
            cell
        }
    }
}
