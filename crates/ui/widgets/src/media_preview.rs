//! T110 (handoff: "arama decodes the images it shows, and says in
//! words when a file can't be shown"): arama's own off-UI-thread image
//! decoding, in place of handing iced a path or bytes and letting it
//! decode.
//!
//! **Why.** `iced_graphics` 0.14's own decode path panics the software
//! renderer (tiny-skia) on the *second* lookup of a handle whose first
//! decode failed (upstream iced #3554, item 2; unfixed in any released
//! 0.14 - `decode`'s own doc comment has the mechanism). On the GPU
//! renderer the same failure just draws nothing, with no explanation.
//! After this module, arama decodes every image it shows itself, so it
//! always knows *before* handing iced anything whether that image can
//! be shown, and says why in words when it cannot (`view`, §6.6).
//!
//! **EXIF orientation and the RGBA length rule**: see [`decode`]'s own
//! doc comment - both are rules `iced_graphics` already enforced that
//! this module now enforces itself, in the same places.
//!
//! **Module boundaries (handoff §11).** This module knows nothing
//! about the gallery or the dialogs that use it: a caller gets
//! [`Preview`], [`PreviewStore`] and the two `view` functions, and
//! nothing else. [`decode::decode`] knows nothing about iced except
//! through [`decode::Decoded::into_handle`].
//!
//! **The budgets** (measured in T110's own review-request package,
//! §15): the gallery's `PreviewStore` is given 256 MiB, each dialog
//! list's 64 MiB, and the media viewer's main image one entry. See
//! `store`'s own doc comment for why those particular numbers.

pub mod decode;
pub mod store;
pub mod view;
pub mod visible_range;

pub use decode::{Decoded, Fit, Unavailable, side_px};
pub use store::{Preview, PreviewResult, PreviewStore};
pub use visible_range::{Viewport, visible_item_range, wanted_item_range};

#[cfg(test)]
mod tests;
