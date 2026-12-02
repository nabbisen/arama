use std::path::{Path, PathBuf};

use super::*;

#[derive(Clone, Copy)]
struct TestImageFormat {
    name: &'static str,
    suffix: &'static str,
    format: image::ImageFormat,
}

const ACCEPTED_IMAGE_FORMATS: &[TestImageFormat] = &[
    TestImageFormat {
        name: "PNG",
        suffix: ".png",
        format: image::ImageFormat::Png,
    },
    TestImageFormat {
        name: "JPEG",
        suffix: ".jpg",
        format: image::ImageFormat::Jpeg,
    },
    TestImageFormat {
        name: "WebP",
        suffix: ".webp",
        format: image::ImageFormat::WebP,
    },
    TestImageFormat {
        name: "GIF",
        suffix: ".gif",
        format: image::ImageFormat::Gif,
    },
    TestImageFormat {
        name: "BMP",
        suffix: ".bmp",
        format: image::ImageFormat::Bmp,
    },
];

#[test]
fn load_image_as_tensor_supports_accepted_formats() {
    for format in ACCEPTED_IMAGE_FORMATS {
        let source_dir = tempfile::TempDir::new().unwrap();
        let file = write_test_image(source_dir.path(), format);
        let tensor = load_image_as_tensor(
            file.to_str().expect("test path should be UTF-8"),
            8,
            &Device::Cpu,
        )
        .unwrap_or_else(|err| panic!("{} CLIP tensor load failed: {err}", format.name));

        assert_eq!(
            tensor.dims(),
            &[1, 3, 8, 8],
            "{} CLIP tensor shape changed",
            format.name
        );
    }
}

fn write_test_image(dir: &Path, format: &TestImageFormat) -> PathBuf {
    let path = dir.join(format!("fixture{}", format.suffix));
    let image = image::RgbImage::from_fn(4, 4, |x, y| {
        image::Rgb([
            (x * 31 + y * 17) as u8,
            (x * 13 + y * 47) as u8,
            (x * 19 + y * 23) as u8,
        ])
    });
    image
        .save_with_format(&path, format.format)
        .unwrap_or_else(|err| panic!("{} fixture write failed: {err}", format.name));
    path
}

fn well_formed_frame(size: u32) -> RawVideoFrame {
    RawVideoFrame {
        timestamp_secs: 0.0,
        width: size,
        height: size,
        data: vec![128u8; (size * size * 3) as usize],
    }
}

/// Task 040 (audit A4): a truncated buffer must be excluded, not
/// indexed into - the whole point of the fix is that this no longer
/// panics.
#[test]
fn build_frame_batch_excludes_a_truncated_frame_and_keeps_the_good_ones() {
    let good = well_formed_frame(4);
    let truncated = RawVideoFrame {
        timestamp_secs: 1.0,
        width: 4,
        height: 4,
        data: vec![128u8; 10], // needs 4*4*3 = 48.
    };

    let batch = build_frame_batch(&[good, truncated], &Device::Cpu)
        .expect("one well-formed frame is enough to build a batch");

    assert_eq!(
        batch.dims(),
        &[1, 3, 4, 4],
        "the truncated frame must be excluded from the batch, not indexed into"
    );
}

/// The audit's `width != height` case, plus the "do not trust
/// `frames[0]`" case: the first frame here is well-formed but at a
/// different size than the rest of a real batch would be, which
/// `build_frame_batch` must not blindly propagate to every frame.
#[test]
fn build_frame_batch_excludes_a_frame_whose_width_and_height_disagree() {
    let good = well_formed_frame(4);
    let non_square = RawVideoFrame {
        timestamp_secs: 1.0,
        width: 4,
        height: 3,
        data: vec![128u8; (4 * 3 * 3) as usize], // internally consistent, just not square.
    };

    let batch = build_frame_batch(&[good, non_square], &Device::Cpu).unwrap();

    assert_eq!(batch.dims(), &[1, 3, 4, 4]);
}

/// When every frame is malformed, this must return a real `Err`, not
/// index into an empty selection.
#[test]
fn build_frame_batch_errors_when_no_frame_is_well_formed() {
    let truncated = RawVideoFrame {
        timestamp_secs: 0.0,
        width: 4,
        height: 4,
        data: vec![128u8; 10],
    };

    assert!(build_frame_batch(&[truncated], &Device::Cpu).is_err());
}
