//! T110 handoff §7's `decode` tests. Every fixture is generated here,
//! into a `tempfile` directory - no binary files are committed
//! (handoff §10).

use std::fs;
use std::path::Path;

use image::{DynamicImage, ImageFormat, Rgba, RgbaImage, codecs::jpeg::JpegEncoder};

use super::*;

fn temp_dir() -> tempfile::TempDir {
    tempfile::tempdir().expect("tempdir")
}

fn solid_rgba(width: u32, height: u32, color: Rgba<u8>) -> RgbaImage {
    RgbaImage::from_pixel(width, height, color)
}

const WHITE: Rgba<u8> = Rgba([255, 255, 255, 255]);
const BLACK: Rgba<u8> = Rgba([0, 0, 0, 255]);

fn save_png(path: &Path, image: &RgbaImage) {
    DynamicImage::ImageRgba8(image.clone())
        .save_with_format(path, ImageFormat::Png)
        .expect("write png fixture");
}

/// A plain JPEG (no EXIF) at quality 100, so pixel round-tripping is
/// as exact as JPEG allows.
fn jpeg_bytes(image: &RgbaImage) -> Vec<u8> {
    let mut bytes = Vec::new();
    JpegEncoder::new_with_quality(&mut bytes, 100)
        .encode_image(&DynamicImage::ImageRgba8(image.clone()))
        .expect("encode jpeg fixture");
    bytes
}

/// Splices a minimal Exif APP1 segment (orientation only) right after
/// the JPEG's SOI marker - the same place a real camera places it.
/// `exif_orientation` is the raw Exif tag value (1-8).
fn jpeg_with_exif_orientation(image: &RgbaImage, exif_orientation: u8) -> Vec<u8> {
    let plain = jpeg_bytes(image);
    assert_eq!(
        &plain[0..2],
        &[0xFF, 0xD8],
        "fixture must start with JPEG SOI"
    );

    let mut spliced = plain[0..2].to_vec();
    spliced.extend_from_slice(&exif_app1_segment(exif_orientation));
    spliced.extend_from_slice(&plain[2..]);
    spliced
}

/// A minimal Exif APP1 marker segment carrying a single IFD0 entry:
/// tag 0x0112 (Orientation), type SHORT, one value - exactly what
/// `image::metadata::Orientation::from_exif_chunk` (via each decoder's
/// own `exif_metadata`) looks for.
fn exif_app1_segment(exif_orientation: u8) -> Vec<u8> {
    let mut tiff = Vec::new();
    tiff.extend_from_slice(b"II"); // little-endian TIFF
    tiff.extend_from_slice(&42u16.to_le_bytes());
    tiff.extend_from_slice(&8u32.to_le_bytes()); // IFD0 offset
    tiff.extend_from_slice(&1u16.to_le_bytes()); // one entry
    tiff.extend_from_slice(&0x0112u16.to_le_bytes()); // tag: Orientation
    tiff.extend_from_slice(&3u16.to_le_bytes()); // type: SHORT
    tiff.extend_from_slice(&1u32.to_le_bytes()); // count: 1
    tiff.extend_from_slice(&u16::from(exif_orientation).to_le_bytes());
    tiff.extend_from_slice(&0u16.to_le_bytes()); // pad value field to 4 bytes
    tiff.extend_from_slice(&0u32.to_le_bytes()); // no next IFD

    let mut payload = b"Exif\0\0".to_vec();
    payload.extend_from_slice(&tiff);

    let mut segment = vec![0xFF, 0xE1];
    let length = u16::try_from(payload.len() + 2).expect("tiny fixture fits in a u16 length");
    segment.extend_from_slice(&length.to_be_bytes());
    segment.extend_from_slice(&payload);
    segment
}

/// Standard PNG CRC-32 (ISO 3309 / ITU-T V.42), used only to build the
/// crafted, oversized-header PNG fixture below - no new dependency.
fn png_crc32(data: &[u8]) -> u32 {
    let mut crc: u32 = 0xFFFF_FFFF;
    for &byte in data {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !crc
}

fn png_chunk(chunk_type: &[u8; 4], data: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(&(u32::try_from(data.len()).unwrap()).to_be_bytes());
    out.extend_from_slice(chunk_type);
    out.extend_from_slice(data);
    let mut crc_input = chunk_type.to_vec();
    crc_input.extend_from_slice(data);
    out.extend_from_slice(&png_crc32(&crc_input).to_be_bytes());
    out
}

/// A PNG whose signature and `IHDR` are well-formed (correct CRC) but
/// declare a 60000x60000 RGBA image - 14.4 GB of pixels, far past the
/// `image` crate's default 512 MiB `max_alloc`. An empty `IDAT`
/// follows (no `IEND`) - `png` 0.18's own decoder reads chunk-by-chunk
/// up to (not into) the first `IDAT` before `into_decoder` returns at
/// all, so a header-only fixture with no `IDAT` fails at that read
/// (`UnexpectedEof`, `NotAnImage`) before the allocation-size check
/// downstream of it is ever reached; an empty `IDAT` is enough to let
/// `into_decoder` succeed on the header alone, while still never
/// containing (or requiring arama to allocate) a single pixel of the
/// 14.4 GB the header claims (handoff §7, §13).
fn crafted_oversized_png() -> Vec<u8> {
    let mut bytes = vec![137, 80, 78, 71, 13, 10, 26, 10];
    let mut ihdr = Vec::new();
    ihdr.extend_from_slice(&60_000u32.to_be_bytes());
    ihdr.extend_from_slice(&60_000u32.to_be_bytes());
    ihdr.push(8); // bit depth
    ihdr.push(6); // color type: RGBA
    ihdr.push(0); // compression
    ihdr.push(0); // filter
    ihdr.push(0); // interlace
    bytes.extend_from_slice(&png_chunk(b"IHDR", &ihdr));
    bytes.extend_from_slice(&png_chunk(b"IDAT", &[]));
    bytes
}

#[test]
fn png_decodes_ok_with_right_size_and_pixel_count() {
    let dir = temp_dir();
    let path = dir.path().join("plain.png");
    save_png(&path, &solid_rgba(6, 5, WHITE));

    let decoded = decode(&path, Fit::Original).expect("a well-formed PNG decodes");
    assert_eq!(decoded.width(), 6);
    assert_eq!(decoded.height(), 5);
    assert_eq!(decoded.byte_size(), 6 * 5 * 4);
}

#[test]
fn jpeg_decodes_ok_with_right_size_and_pixel_count() {
    let dir = temp_dir();
    let path = dir.path().join("plain.jpg");
    fs::write(&path, jpeg_bytes(&solid_rgba(6, 5, WHITE))).expect("write jpeg fixture");

    let decoded = decode(&path, Fit::Original).expect("a well-formed JPEG decodes");
    assert_eq!(decoded.width(), 6);
    assert_eq!(decoded.height(), 5);
    assert_eq!(decoded.byte_size(), 6 * 5 * 4);
}

/// Luma close to 0: the fixture's marked (black) corner, surviving
/// JPEG's lossy round trip at quality 100 with margin to spare.
fn is_dark(pixel: [u8; 4]) -> bool {
    u32::from(pixel[0]) + u32::from(pixel[1]) + u32::from(pixel[2]) < 150
}

fn is_light(pixel: [u8; 4]) -> bool {
    u32::from(pixel[0]) + u32::from(pixel[1]) + u32::from(pixel[2]) > 600
}

fn pixel_at(decoded: &Decoded, x: u32, y: u32) -> [u8; 4] {
    let row = decoded.width() as usize * 4;
    let start = y as usize * row + x as usize * 4;
    decoded.pixels[start..start + 4].try_into().unwrap()
}

/// A 4x2 source, black only at (0, 0), white everywhere else - small
/// enough that JPEG pads it to one 8x8 MCU, but the corner stays far
/// enough from white to survive quality-100 compression.
fn marked_corner_source() -> RgbaImage {
    let mut image = solid_rgba(4, 2, WHITE);
    image.put_pixel(0, 0, BLACK);
    image
}

#[test]
fn exif_orientation_1_leaves_the_image_unchanged() {
    let dir = temp_dir();
    let path = dir.path().join("orientation-1.jpg");
    fs::write(
        &path,
        jpeg_with_exif_orientation(&marked_corner_source(), 1),
    )
    .unwrap();

    let decoded = decode(&path, Fit::Original).expect("decodes");
    assert_eq!((decoded.width(), decoded.height()), (4, 2));
    assert!(is_dark(pixel_at(&decoded, 0, 0)));
    assert!(is_light(pixel_at(&decoded, 3, 1)));
}

#[test]
fn exif_orientation_6_rotates_90_and_resizes_4x2_to_2x4() {
    let dir = temp_dir();
    let path = dir.path().join("orientation-6.jpg");
    fs::write(
        &path,
        jpeg_with_exif_orientation(&marked_corner_source(), 6),
    )
    .unwrap();

    let decoded = decode(&path, Fit::Original).expect("decodes");
    // `image::imageops::rotate90`: source (x, y) -> dest (h0 - 1 - y, x).
    // Source is 4x2 (h0 = 2), so the marked (0, 0) corner lands at (1, 0)
    // in a 2x4 result.
    assert_eq!((decoded.width(), decoded.height()), (2, 4));
    assert!(is_dark(pixel_at(&decoded, 1, 0)));
}

#[test]
fn exif_orientation_3_rotates_180_and_keeps_4x2() {
    let dir = temp_dir();
    let path = dir.path().join("orientation-3.jpg");
    fs::write(
        &path,
        jpeg_with_exif_orientation(&marked_corner_source(), 3),
    )
    .unwrap();

    let decoded = decode(&path, Fit::Original).expect("decodes");
    assert_eq!((decoded.width(), decoded.height()), (4, 2));
    // rotate180: source (x, y) -> dest (w0 - 1 - x, h0 - 1 - y); (0, 0) -> (3, 1).
    assert!(is_dark(pixel_at(&decoded, 3, 1)));
}

#[test]
fn missing_file_reports_missing() {
    let dir = temp_dir();
    let path = dir.path().join("does-not-exist.png");
    assert_eq!(decode(&path, Fit::Original), Err(Unavailable::Missing));
}

#[test]
fn a_directory_given_as_a_path_reports_unreadable() {
    let dir = temp_dir();
    assert_eq!(
        decode(dir.path(), Fit::Original),
        Err(Unavailable::Unreadable)
    );
}

#[cfg(unix)]
#[test]
fn a_file_with_no_permission_reports_unreadable() {
    use std::os::unix::fs::PermissionsExt;

    let dir = temp_dir();
    let path = dir.path().join("no-permission.png");
    save_png(&path, &solid_rgba(2, 2, WHITE));
    fs::set_permissions(&path, fs::Permissions::from_mode(0o000)).unwrap();

    let result = decode(&path, Fit::Original);
    // Restore permissions so the TempDir can clean itself up.
    fs::set_permissions(&path, fs::Permissions::from_mode(0o644)).unwrap();

    assert_eq!(result, Err(Unavailable::Unreadable));
}

#[test]
fn random_bytes_named_jpg_report_not_an_image() {
    let dir = temp_dir();
    let path = dir.path().join("garbage.jpg");
    fs::write(&path, [1u8, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12]).unwrap();
    assert_eq!(decode(&path, Fit::Original), Err(Unavailable::NotAnImage));
}

#[test]
fn an_empty_file_reports_not_an_image() {
    let dir = temp_dir();
    let path = dir.path().join("empty.png");
    fs::write(&path, []).unwrap();
    assert_eq!(decode(&path, Fit::Original), Err(Unavailable::NotAnImage));
}

#[test]
fn a_crafted_oversized_png_header_reports_too_large_without_allocating() {
    let dir = temp_dir();
    let path = dir.path().join("huge.png");
    fs::write(&path, crafted_oversized_png()).unwrap();
    assert_eq!(decode(&path, Fit::Original), Err(Unavailable::TooLarge));
}

#[test]
fn a_video_extension_reports_video_without_opening_the_file() {
    let dir = temp_dir();
    // Never created: `decode` must never try to open it.
    let path = dir.path().join("does-not-exist.mp4");
    assert!(!path.exists());
    assert_eq!(decode(&path, Fit::Original), Err(Unavailable::Video));
}

#[test]
fn fit_cover_scales_down_to_the_shorter_edge() {
    let dir = temp_dir();
    let path = dir.path().join("wide.png");
    save_png(&path, &solid_rgba(1000, 500, WHITE));

    let decoded = decode(&path, Fit::Cover { side_px: 100 }).expect("decodes");
    assert_eq!((decoded.width(), decoded.height()), (200, 100));
}

#[test]
fn fit_cover_never_scales_up() {
    let dir = temp_dir();
    let path = dir.path().join("small.png");
    save_png(&path, &solid_rgba(50, 50, WHITE));

    let decoded = decode(&path, Fit::Cover { side_px: 100 }).expect("decodes");
    assert_eq!((decoded.width(), decoded.height()), (50, 50));
}

#[test]
fn decoded_try_new_rejects_a_pixel_count_that_does_not_match() {
    // `Decoded::try_new` is private - this test (inside `decode`'s own
    // `tests` submodule) is the one place outside `decode` itself that
    // may call it, to show the invariant is enforced at its single
    // choke point (handoff §7: "the constructor is private, and a test
    // shows the public path rejects it").
    assert!(
        Decoded::try_new(2, 2, vec![0; 15]).is_none(),
        "one byte short of 2*2*4"
    );
    assert!(
        Decoded::try_new(2, 2, vec![0; 17]).is_none(),
        "one byte long"
    );
    assert!(Decoded::try_new(0, 2, vec![]).is_none(), "zero width");
    assert!(Decoded::try_new(2, 0, vec![]).is_none(), "zero height");
    assert!(
        Decoded::try_new(2, 2, vec![0; 16]).is_some(),
        "exactly right"
    );
}

#[test]
fn side_px_rounds_up_from_logical_times_scale() {
    // Review 209, R11's own three required cases.
    assert_eq!(side_px(224, 1.0), 224);
    assert_eq!(side_px(224, 1.2), 269); // 268.8 -> 269
    assert_eq!(side_px(128, 2.0), 256);
}

#[test]
fn debug_output_never_contains_the_pixel_bytes() {
    // Review 209, R7: `Decoded`'s manual `Debug` impl must print only
    // the size and byte count, never the pixels themselves - a 2x2
    // image whose every byte is the sentinel 0x5A makes this easy to
    // check for directly: the sentinel byte value must not appear in
    // the formatted output at all (it isn't part of any digit, "width",
    // "height" or "byte_size" string).
    const SENTINEL: u8 = 0x5A;
    let decoded = Decoded::try_new(2, 2, vec![SENTINEL; 2 * 2 * 4]).unwrap();

    let debug_output = format!("{decoded:?}");

    assert!(
        !debug_output.contains(&SENTINEL.to_string()),
        "Debug output must not contain pixel bytes: {debug_output:?}"
    );
    assert!(debug_output.contains("width"), "{debug_output:?}");
    assert!(debug_output.contains("height"), "{debug_output:?}");
    assert!(debug_output.contains("byte_size"), "{debug_output:?}");
}

#[test]
fn into_handle_consumes_a_decoded_image_of_the_expected_size() {
    let decoded = Decoded::try_new(2, 2, vec![0; 16]).unwrap();
    let handle = decoded.into_handle();
    // `Handle` carries no public pixel accessor; reaching this line
    // without panicking is the assertion - `from_rgba` never panics by
    // itself (only a later raster-cache lookup on tiny-skia can, which
    // the headless tests in `media_preview/tests.rs` exercise).
    drop(handle);
}
