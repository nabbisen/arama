//! T110 handoff §5/§15: a cell is the same size while loading, shown
//! or unavailable - nothing moves when a preview arrives.

use iced::Size;
use iced::advanced::layout::Limits;
use iced::advanced::renderer::Headless;
use iced::advanced::widget::Tree;

use super::*;
use crate::media_preview::decode::Decoded;

type Renderer = iced_test::renderer::Renderer;

fn headless_renderer() -> Renderer {
    iced_test::futures::futures::executor::block_on(Renderer::new(
        iced::Font::DEFAULT,
        iced::Pixels(16.0),
        std::env::var("ICED_TEST_BACKEND").ok().as_deref(),
    ))
    .expect("create a new headless renderer")
}

fn a_shown_preview() -> Preview {
    let decoded = Decoded::try_new(4, 4, vec![0u8; 4 * 4 * 4]).unwrap();
    Preview::Shown(decoded.into_handle())
}

fn measured_size(mut element: Element<'static, ()>, renderer: &Renderer) -> Size {
    let mut tree = Tree::new(&element);
    let limits = Limits::new(Size::ZERO, Size::new(1000.0, 1000.0));
    element
        .as_widget_mut()
        .layout(&mut tree, renderer, &limits)
        .size()
}

#[test]
fn compact_is_the_same_size_loading_shown_and_unavailable() {
    let renderer = headless_renderer();
    const SIZE_PX: u32 = 128;

    let loading = measured_size(compact(&Preview::Loading, SIZE_PX), &renderer);
    let shown = measured_size(compact(&a_shown_preview(), SIZE_PX), &renderer);
    let unavailable = measured_size(
        compact(&Preview::Unavailable(Unavailable::Missing), SIZE_PX),
        &renderer,
    );

    assert_eq!(loading, Size::new(SIZE_PX as f32, SIZE_PX as f32));
    assert_eq!(shown, loading);
    assert_eq!(
        unavailable, loading,
        "an unavailable cell must not grow or shrink the cell"
    );
}
