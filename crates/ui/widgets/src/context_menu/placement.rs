//! T087 rework (review 202 round 2, R9): the context menu's own
//! placement, measured from the real window and the real menu content -
//! not a spacer pushed down from the item's bottom edge
//! (`r2-menu-after-real-scroll.png` showed the menu cut off by the
//! window's bottom edge), and not a hardcoded "does it fit" threshold.
//!
//! One small widget, built on its own [`Widget::layout`] - the one tool
//! the handoff allows beyond an `Operation` for this. `limits.max()`,
//! inside `layout`, is the real space available to this layer (the
//! `stack!` layer `snora::render` gives the context menu is sized to
//! the window - confirmed by reading `snora-0.65.0/src/render.rs`'s
//! `render_with_style`, which lays out every layer, including this one,
//! against the same limits as the skeleton beneath it). The content's
//! own real size comes from laying it out directly
//! (`self.content.as_widget_mut().layout(..)`), not from a second,
//! guessed-at copy of its dimensions. No `iced_runtime` dependency, no
//! `Operation` round-trip, no second frame: both numbers are real and
//! both are known in the same `layout` call that decides where to put
//! the menu.

use iced::advanced::widget::Tree;
use iced::advanced::widget::tree;
use iced::advanced::{Clipboard, Shell, Widget, layout, mouse, overlay, renderer};
use iced::{Element, Event, Length, Point, Rectangle, Size, Vector};

/// Positions `content` from `anchor` (its own top-left corner), opening
/// down and to the right as a context menu normally does - unless the
/// content would not fit the available space that way, in which case
/// that axis opens up and/or to the left instead. Each axis is decided
/// independently, from the content's own measured size and the real
/// space available at layout time.
pub(crate) struct Placed<'a, Message> {
    content: Element<'a, Message>,
    anchor: Point,
}

impl<'a, Message> Placed<'a, Message> {
    pub(crate) fn new(content: impl Into<Element<'a, Message>>, anchor: Point) -> Self {
        Self {
            content: content.into(),
            anchor,
        }
    }
}

impl<'a, Message> Widget<Message, iced::Theme, iced::Renderer> for Placed<'a, Message> {
    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fill)
    }

    fn size_hint(&self) -> Size<Length> {
        self.size()
    }

    fn tag(&self) -> tree::Tag {
        tree::Tag::stateless()
    }

    fn state(&self) -> tree::State {
        tree::State::None
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.content)]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_ref(&self.content));
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &iced::Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        // The real window (or, more precisely, the real space this
        // stack layer was given - the same as the skeleton beneath it,
        // per this module's own doc comment).
        let available = limits.max();

        // The content's own real, measured size - loose limits, so it
        // reports what it actually needs rather than being stretched to
        // fill `available`.
        let content_limits = layout::Limits::new(Size::ZERO, available).loose();
        let content_node =
            self.content
                .as_widget_mut()
                .layout(&mut tree.children[0], renderer, &content_limits);
        let content_size = content_node.size();

        let x = if self.anchor.x + content_size.width <= available.width {
            self.anchor.x
        } else {
            (self.anchor.x - content_size.width).max(0.0)
        };
        let y = if self.anchor.y + content_size.height <= available.height {
            self.anchor.y
        } else {
            (self.anchor.y - content_size.height).max(0.0)
        };

        layout::Node::with_children(available, vec![content_node.move_to(Point::new(x, y))])
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut iced::Renderer,
        theme: &iced::Theme,
        style: &renderer::Style,
        layout: layout::Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let Some(content_layout) = layout.children().next() else {
            return;
        };
        self.content.as_widget().draw(
            &tree.children[0],
            renderer,
            theme,
            style,
            content_layout,
            cursor,
            viewport,
        );
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: layout::Layout<'_>,
        renderer: &iced::Renderer,
        operation: &mut dyn iced::advanced::widget::Operation,
    ) {
        let Some(content_layout) = layout.children().next() else {
            return;
        };
        self.content.as_widget_mut().operate(
            &mut tree.children[0],
            content_layout,
            renderer,
            operation,
        );
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: layout::Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &iced::Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        let Some(content_layout) = layout.children().next() else {
            return;
        };
        self.content.as_widget_mut().update(
            &mut tree.children[0],
            event,
            content_layout,
            cursor,
            renderer,
            clipboard,
            shell,
            viewport,
        );
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: layout::Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &iced::Renderer,
    ) -> mouse::Interaction {
        let Some(content_layout) = layout.children().next() else {
            return mouse::Interaction::None;
        };
        self.content.as_widget().mouse_interaction(
            &tree.children[0],
            content_layout,
            cursor,
            viewport,
            renderer,
        )
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: layout::Layout<'b>,
        renderer: &iced::Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, Message, iced::Theme, iced::Renderer>> {
        let content_layout = layout.children().next()?;
        self.content.as_widget_mut().overlay(
            &mut tree.children[0],
            content_layout,
            renderer,
            viewport,
            translation,
        )
    }
}

impl<'a, Message: 'a> From<Placed<'a, Message>> for Element<'a, Message> {
    fn from(widget: Placed<'a, Message>) -> Self {
        Element::new(widget)
    }
}

#[cfg(test)]
mod tests;
