//! T110 (handoff §6.1): the one function that turns a file path into
//! pixels arama can hand iced, or into a reason it cannot. Pure: no
//! iced, no UI state, no app types. The only iced it ever touches is
//! through [`Decoded::into_handle`], the single `Handle::from_rgba`
//! call in the workspace (`clippy.toml`, §6.7).
//!
//! **Why this exists at all** (T110 handoff §2, review 208 round 2):
//! `iced_graphics` 0.14's own `image::load` decodes a path or bytes
//! handle itself, on the UI thread, and on the software renderer
//! (tiny-skia) a decode failure is cached as "no image" and the next
//! lookup of that same handle panics (`Image should be allocated`,
//! upstream iced #3554 item 2 - unfixed in any released 0.14). arama
//! cannot hand iced a handle it has not already decoded and checked.
//!
//! **EXIF orientation.** `iced_graphics`'s own decode path applies the
//! file's EXIF orientation (the `image` crate's `orientation()` +
//! `apply_orientation`), so a phone photo stored sideways is shown
//! upright. This module reads the decoder's own `orientation()`
//! *before* decoding pixels (some decoders, e.g. JPEG, only know it
//! once headers are parsed) and applies it after, so arama keeps that
//! behaviour exactly.
//!
//! **The RGBA length rule.** `iced_graphics`'s `Handle::Rgba` branch
//! builds an `ImageBuffer::from_raw(width, height, pixels)`, which is
//! an error (and, on tiny-skia, a cached-then-panicking one) unless
//! `pixels.len() == width * height * 4`; a zero width or height
//! returns `Err` without caching (no panic, but nothing drawn either).
//! [`Decoded`]'s constructor checks both before anything reaches iced.

use std::fs::File;
use std::io::{self, BufReader};
use std::path::Path;

use arama_env::VIDEO_EXTENSION_ALLOWLIST;
use image::{DynamicImage, ImageDecoder, ImageError, ImageFormat, ImageReader, Limits};

/// Why a file could not be shown as a preview. Each case has exactly
/// one meaning (handoff §6.1); the words shown for each live in
/// `media_preview::view` (§6.6), not here - this module knows nothing
/// about iced or text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unavailable {
    /// `io::ErrorKind::NotFound` opening the file.
    Missing,
    /// Any other I/O error: permission denied, a directory given as a
    /// file, a device error, or a read failure partway through.
    Unreadable,
    /// The bytes are not a decodable image, or decode to a zero-size
    /// image.
    NotAnImage,
    /// An `image` crate limit was hit (the crate's own default
    /// `Limits`, never raised - security constraints §13).
    TooLarge,
    /// `path`'s extension is in `arama_env::VIDEO_EXTENSION_ALLOWLIST`.
    /// The file is never opened for this case (handoff §6.1): a video
    /// path that does not exist on disk still reports `Video`, not
    /// `Missing`.
    Video,
}

/// How large to decode an image for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fit {
    /// Full size: the media viewer's main image, which has its own
    /// actual-size toggle.
    Original,
    /// Scaled down, **never up**, so the shorter edge is `side_px`
    /// (physical pixels: the cell's logical side × the window's scale
    /// factor). A list cell never holds more pixels than it can show,
    /// whatever its source's own size.
    Cover { side_px: u32 },
}

/// Review 209, R11: the one place `side_px` is computed, from a cell's
/// logical side (the thumbnail-size setting, or a dialog's own fixed
/// cell size) and the window's real scale factor
/// (`App::window_scale_factor`, R6) - every `Fit::Cover` caller uses
/// this, not its own `as f32 * scale as u32` arithmetic, so a rounding
/// choice is made once. Rounds **up** (`ceil`), never down: a cell
/// asking for fewer physical pixels than its own size would upscale a
/// `Cover`-fit image at draw time, which looks soft for no reason the
/// user can see - the same problem R6 exists to avoid in the first
/// place.
pub fn side_px(logical: u32, scale: f32) -> u32 {
    (logical as f32 * scale).ceil() as u32
}

/// A successfully decoded image: RGBA8 pixels, a non-zero size, and a
/// pixel count that matches that size exactly.
///
/// The constructor is `pub(crate)`, not fully private (review 209,
/// R7, correcting this comment's earlier claim that it was private) -
/// [`decode`] is the only *production* path that ever builds one, with
/// an already-measured width, height and pixel buffer; the
/// crate-internal visibility exists only so `media_preview::store`'s
/// own test-only helpers (a different module from this one) can build
/// a placeholder `Decoded` without a real file. `decode/tests.rs`'s
/// own test is still the one that shows the constructor itself
/// refusing a mismatched length, which is what makes a bad [`Decoded`]
/// impossible to reach [`into_handle`](Decoded::into_handle) through
/// any path, public or not.
#[derive(Clone, PartialEq, Eq)]
pub struct Decoded {
    width: u32,
    height: u32,
    pixels: Vec<u8>,
}

impl std::fmt::Debug for Decoded {
    /// Review 209, R7: a derived `Debug` would print every pixel - this
    /// prints only the size and byte count, which is all a failed
    /// assertion or a log line ever needs to say.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Decoded")
            .field("width", &self.width)
            .field("height", &self.height)
            .field("byte_size", &self.pixels.len())
            .finish()
    }
}

impl Decoded {
    /// `None` unless `width` and `height` are both non-zero and
    /// `pixels.len() == width * height * 4` exactly - the one check
    /// that keeps every `Decoded` safe to hand iced
    /// (`Handle::from_rgba`'s own failure mode, module doc comment
    /// above).
    ///
    /// `pub(crate)`, not `pub`: no crate outside `arama-ui-widgets` can
    /// call this - [`decode`] is the only *production* path that ever
    /// does, always with an already-measured width, height and pixel
    /// buffer. The crate-internal visibility also lets
    /// `media_preview::store`'s own test-only helpers build a
    /// placeholder `Decoded` without a real file (`store/tests.rs`);
    /// `decode/tests.rs`'s own test is still the one that shows this
    /// constructor itself rejects a mismatched length.
    pub(crate) fn try_new(width: u32, height: u32, pixels: Vec<u8>) -> Option<Self> {
        if width == 0 || height == 0 {
            return None;
        }
        let expected = u64::from(width) * u64::from(height) * 4;
        if u64::try_from(pixels.len()) != Ok(expected) {
            return None;
        }
        Some(Self {
            width,
            height,
            pixels,
        })
    }

    pub fn width(&self) -> u32 {
        self.width
    }

    pub fn height(&self) -> u32 {
        self.height
    }

    /// The resident bytes this preview holds once shown - what
    /// `PreviewStore`'s byte budget (§6.4) counts against.
    pub fn byte_size(&self) -> usize {
        self.pixels.len()
    }

    /// Turns this already-checked `Decoded` into a `Handle`. The
    /// **only** `Handle::from_rgba` call in the workspace
    /// (`clippy.toml`'s `disallowed-methods`, §6.7): every other call
    /// site gets a `Preview` from `media_preview::view`, never calls
    /// this itself.
    pub fn into_handle(self) -> iced::widget::image::Handle {
        #[expect(
            clippy::disallowed_methods,
            reason = "T110 handoff §6.1/§6.7: the one place in the workspace allowed \
                      to build a Handle. `Decoded::try_new` has already checked this \
                      image's width, height and pixel count, so this call cannot hit \
                      the `Handle::Rgba` failure path (`iced_graphics` 0.14 \
                      `image::load`) that panics the software renderer on a second \
                      lookup (upstream iced #3554 item 2)."
        )]
        iced::widget::image::Handle::from_rgba(self.width, self.height, self.pixels)
    }
}

/// Decodes `path` into RGBA8 pixels, or reports why it cannot be
/// decoded. Reads only `path`; never writes (security constraints
/// §13). Runs entirely on whatever thread calls it - callers keep this
/// off the UI thread themselves (`media_preview::store`, §6.2).
pub fn decode(path: &Path, fit: Fit) -> Result<Decoded, Unavailable> {
    if is_video(path) {
        return Err(Unavailable::Video);
    }

    let file = File::open(path).map_err(map_open_error)?;
    let reader = ImageReader::new(BufReader::new(file))
        .with_guessed_format()
        .map_err(map_open_error)?;
    let reader = with_extension_fallback(reader, path)?;

    let mut decoder = reader.into_decoder().map_err(map_image_error)?;
    let orientation = decoder
        .orientation()
        .unwrap_or(image::metadata::Orientation::NoTransforms);

    // Mirrors `ImageReader::decode`'s own two steps (`image`
    // 0.25.10's `io/image_reader_type.rs`): `reserve` is where the
    // crate's default 512 MiB `max_alloc` limit is actually enforced -
    // `set_limits`'s own default implementation only checks
    // `max_image_width`/`max_image_height`, which `Limits::default()`
    // leaves unset. Doing this by hand, rather than calling
    // `ImageReader::decode()` outright, is what lets `orientation()`
    // run first (above): that method needs the decoder itself, which
    // `decode()` never exposes.
    let mut limits = Limits::default();
    limits
        .reserve(decoder.total_bytes())
        .map_err(map_image_error)?;
    decoder.set_limits(limits).map_err(map_image_error)?;

    let mut image = DynamicImage::from_decoder(decoder).map_err(map_image_error)?;
    image.apply_orientation(orientation);

    let image = match fit {
        Fit::Original => image,
        Fit::Cover { side_px } => scale_down_to_cover(image, side_px),
    };

    let (width, height) = (image.width(), image.height());
    let pixels = image.into_rgba8().into_raw();
    Decoded::try_new(width, height, pixels).ok_or(Unavailable::NotAnImage)
}

fn is_video(path: &Path) -> bool {
    path.extension()
        .map(|ext| ext.to_string_lossy().to_lowercase())
        .is_some_and(|ext| VIDEO_EXTENSION_ALLOWLIST.contains(&ext.as_str()))
}

fn map_open_error(error: io::Error) -> Unavailable {
    if error.kind() == io::ErrorKind::NotFound {
        Unavailable::Missing
    } else {
        Unavailable::Unreadable
    }
}

fn map_image_error(error: ImageError) -> Unavailable {
    match error {
        ImageError::Limits(_) => Unavailable::TooLarge,
        // By the time an `ImageError` reaches here, `File::open` (the
        // only place `Missing`/`Unreadable` for a genuine open failure
        // can come from, above in `decode`) has already succeeded - an
        // `io::Error` surviving past that point comes from parsing the
        // file's own content, not from accessing it. `UnexpectedEof` is
        // overwhelmingly that case: the bytes ran out before forming a
        // complete image (an empty file, or one truncated partway
        // through a chunk a decoder needs just to find the image data -
        // `decode/tests.rs`'s own empty-file and crafted-oversized-PNG
        // fixtures both hit this), which is "not a decodable image"
        // (`NotAnImage`), not a file-access problem. Any other kind
        // (a real read failure, e.g. the file was readable but the
        // underlying device failed partway through) keeps `Unreadable`.
        ImageError::IoError(io_error) if io_error.kind() == io::ErrorKind::UnexpectedEof => {
            Unavailable::NotAnImage
        }
        ImageError::IoError(io_error) => map_open_error(io_error),
        // `decode` never encodes anything (it only reads and decodes -
        // security constraints §13), so `Encoding` cannot occur in
        // practice; it is still matched explicitly (never a wildcard
        // arm here) so a future `image` crate error variant fails this
        // match at compile time instead of silently folding into
        // `NotAnImage`.
        ImageError::Decoding(_)
        | ImageError::Encoding(_)
        | ImageError::Unsupported(_)
        | ImageError::Parameter(_) => Unavailable::NotAnImage,
    }
}

/// `image::ImageReader::with_guessed_format` leaves the format unset
/// when the content does not match a known signature (handoff §6.1:
/// "format by content... with the extension as fallback"). When that
/// happens, this falls back to the extension; if neither names a
/// format, the file is not a decodable image.
fn with_extension_fallback<R: io::BufRead + io::Seek>(
    mut reader: ImageReader<R>,
    path: &Path,
) -> Result<ImageReader<R>, Unavailable> {
    if reader.format().is_some() {
        return Ok(reader);
    }
    let extension = path.extension().ok_or(Unavailable::NotAnImage)?;
    let format = ImageFormat::from_extension(extension).ok_or(Unavailable::NotAnImage)?;
    reader.set_format(format);
    Ok(reader)
}

/// `Fit::Cover`: scales down, never up, so the shorter edge becomes
/// `side_px` - the longer edge keeps the same aspect ratio. A source
/// already no larger than `side_px` on its shorter edge is returned
/// unchanged. `Triangle` is `image`'s own linear filter: good enough
/// for a thumbnail-sized target, and fast enough to run on every
/// decode (handoff §6.2's concurrency budget, not a quality pass).
fn scale_down_to_cover(image: DynamicImage, side_px: u32) -> DynamicImage {
    let (width, height) = (image.width(), image.height());
    let shorter = width.min(height);
    if shorter == 0 || shorter <= side_px {
        return image;
    }
    let scale = f64::from(side_px) / f64::from(shorter);
    let new_width = ((f64::from(width) * scale).round() as u32).max(1);
    let new_height = ((f64::from(height) * scale).round() as u32).max(1);
    image.resize(new_width, new_height, image::imageops::FilterType::Triangle)
}

#[cfg(test)]
mod tests;
