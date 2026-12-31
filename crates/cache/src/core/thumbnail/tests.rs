//! Review 209 round 5 / round 5 addendum, R25: the handoff's §2 says
//! `generate_image_thumbnail` uses `image::open`, which "does not apply EXIF
//! orientation, and the JPEG it writes carries no EXIF" - a pre-existing
//! finding, not something this task was asked to fix. Round 5's own capture
//! of it (`15-row3-gallery-cell.png`) could not tell whether the gallery cell
//! it showed had decoded the cached *thumbnail* or the *original* file, since
//! a cell falls back to the original when no thumbnail exists yet. This test
//! answers that headlessly: it runs the real `generate_image_thumbnail` on a
//! fixture with a real EXIF orientation tag and decodes what it wrote.
//!
//! The fixture reuses round 5's own method
//! (`round5-evidence/fff_exif_orientation_6.jpg`, described in the review
//! request's round 5 write-up): a flat body with a stripe spanning one full
//! edge, so a 90 degree rotation moves the stripe to a *different* full edge
//! rather than just softening or cropping it - the same property that made
//! round 5's gallery-cell/viewer pair legible. That fixture was produced by
//! encoding a plain JPEG with the `image` crate and then writing a real
//! `Exif.Image.Orientation = 6` tag into it with `exiv2` (confirmed via
//! `exiv2 -pa` and Python `PIL.Image.getexif().get(274) == 6` - ImageMagick's
//! own `-set exif:Orientation` on a PNG source does not write a readable
//! tag). This test reproduces the same bytes without shelling out to
//! `exiv2`: `EXIF_ORIENTATION_6_APP1` below is that exact JPEG APP1 marker
//! segment, copied byte-for-byte from `fff_exif_orientation_6.jpg` (`xxd`),
//! spliced in by hand after the `image` crate's own APP0/JFIF segment.

use std::io::Cursor;

use image::{Rgb, RgbImage};
use tempfile::TempDir;

use super::generate_image_thumbnail;

/// Un-rotated source dimensions (landscape). EXIF orientation 6 means
/// "rotate 90 deg clockwise to display", so a viewer honoring the tag shows
/// this as a `SRC_HEIGHT` x `SRC_WIDTH` portrait image.
const SRC_WIDTH: u32 = 400;
const SRC_HEIGHT: u32 = 300;

/// Rows `0..STRIPE_HEIGHT` of the un-rotated source are the orange stripe,
/// spanning the full width; the rest of the body is gray. Chosen generously
/// relative to `SRC_HEIGHT` so the stripe survives the thumbnail's Lanczos3
/// downscale without being resampled away.
const STRIPE_HEIGHT: u32 = 40;

const GRAY: Rgb<u8> = Rgb([128, 128, 128]);
const ORANGE: Rgb<u8> = Rgb([255, 140, 0]);

/// The exact `Exif\0\0` + minimal TIFF/IFD0 bytes `exiv2` wrote for
/// `Exif.Image.Orientation = 6` into round 5's `fff_exif_orientation_6.jpg`
/// fixture, as a complete JPEG APP1 marker segment (marker + big-endian
/// length + data): `FF E1 00 22` then `Exif\0\0`, a little-endian TIFF
/// header, and an IFD0 with the one Orientation entry. Reused byte-for-byte
/// (`xxd`-confirmed) rather than re-derived, so this is the same real tag
/// round 5's capture used, not a lookalike.
#[rustfmt::skip]
const EXIF_ORIENTATION_6_APP1: &[u8] = &[
    0xff, 0xe1, 0x00, 0x22,                         // APP1, length 34 (incl. these 2 length bytes)
    0x45, 0x78, 0x69, 0x66, 0x00, 0x00,             // "Exif\0\0"
    0x49, 0x49, 0x2a, 0x00,                         // TIFF header: "II" (little-endian), magic 42
    0x08, 0x00, 0x00, 0x00,                         // offset to IFD0 (8, right after this header)
    0x01, 0x00,                                     // IFD0: 1 entry
    0x12, 0x01, 0x03, 0x00, 0x01, 0x00, 0x00, 0x00, // tag 0x0112 Orientation, type SHORT, count 1
    0x06, 0x00, 0x00, 0x00,                         // value = 6
    0x00, 0x00, 0x00, 0x00,                         // next IFD offset = 0 (none)
];

/// Build the un-rotated source image: gray body, orange stripe along the
/// full top edge.
fn stripe_source_image() -> RgbImage {
    RgbImage::from_fn(SRC_WIDTH, SRC_HEIGHT, |_x, y| {
        if y < STRIPE_HEIGHT { ORANGE } else { GRAY }
    })
}

/// Encode `img` as a plain JPEG (no EXIF - matching what the `image` crate's
/// own encoder writes) and splice `EXIF_ORIENTATION_6_APP1` in right after
/// its APP0/JFIF segment, which every JPEG the `image` crate encodes starts
/// with.
fn encode_with_exif_orientation_6(img: &RgbImage) -> Vec<u8> {
    let mut plain = Vec::new();
    image::DynamicImage::ImageRgb8(img.clone())
        .write_to(&mut Cursor::new(&mut plain), image::ImageFormat::Jpeg)
        .expect("encode fixture JPEG");

    assert_eq!(&plain[0..2], &[0xff, 0xd8], "expected a leading SOI marker");
    assert_eq!(
        &plain[2..4],
        &[0xff, 0xe0],
        "expected the image crate's own APP0/JFIF segment right after SOI"
    );
    let app0_len = u16::from_be_bytes([plain[4], plain[5]]) as usize;
    let insert_at = 4 + app0_len;

    let mut spliced = Vec::with_capacity(plain.len() + EXIF_ORIENTATION_6_APP1.len());
    spliced.extend_from_slice(&plain[..insert_at]);
    spliced.extend_from_slice(EXIF_ORIENTATION_6_APP1);
    spliced.extend_from_slice(&plain[insert_at..]);
    spliced
}

/// How close `p` is to `target`, summed over channels - smaller is closer.
fn color_distance(p: Rgb<u8>, target: Rgb<u8>) -> u32 {
    p.0.iter()
        .zip(target.0.iter())
        .map(|(&a, &b)| (a as i32 - b as i32).unsigned_abs())
        .sum()
}

fn closer_to_orange_than_gray(p: Rgb<u8>) -> bool {
    color_distance(p, ORANGE) < color_distance(p, GRAY)
}

#[test]
fn thumbnail_of_an_exif_oriented_source_does_not_apply_the_orientation() {
    let dir = TempDir::new().expect("create temp dir");
    let src = dir.path().join("fixture.jpg");
    let dest = dir.path().join("thumbnail.jpg");

    let fixture = encode_with_exif_orientation_6(&stripe_source_image());
    std::fs::write(&src, &fixture).expect("write fixture JPEG");

    generate_image_thumbnail(&src, &dest).expect("generate thumbnail");

    let thumb = image::open(&dest)
        .expect("decode generated thumbnail")
        .to_rgb8();
    let (w, h) = thumb.dimensions();
    assert!(w > 4 && h > 4, "thumbnail too small to sample: {w}x{h}");

    // A sample near the top edge, mid-width: orange if the stripe is still
    // on top (the source's orientation was not applied).
    let top_sample = *thumb.get_pixel(w / 2, 1);
    // A sample near the right edge, mid-height: orange if orientation 6 (90
    // deg clockwise) was applied, moving the stripe to the right edge - the
    // same geometry round 5's `15-row3-gallery-cell.png` and
    // `15-row3-viewer.png` captures showed for the *original* file and the
    // media viewer.
    let right_sample = *thumb.get_pixel(w - 2, h / 2);

    let stripe_on_top = closer_to_orange_than_gray(top_sample);
    let stripe_on_right = closer_to_orange_than_gray(right_sample);
    assert_ne!(
        stripe_on_top, stripe_on_right,
        "expected the stripe on exactly one of the two edges sampled, \
         got top={top_sample:?} (orange={stripe_on_top}), \
         right={right_sample:?} (orange={stripe_on_right}); \
         thumbnail dimensions were {w}x{h}"
    );

    // The handoff's §2 finding: `generate_image_thumbnail` uses
    // `image::open`, which does not apply EXIF orientation. If this ever
    // flips (e.g. a future `image` upgrade starts honoring orientation on
    // open), that is the finding being disproved, and this assertion is the
    // one to update along with striking the finding from the handoff.
    assert!(
        stripe_on_top,
        "generate_image_thumbnail's cached thumbnail is now EXIF-oriented \
         (stripe moved to the right edge); the handoff's §2 finding no \
         longer holds and should be struck, not patched around here"
    );
}
