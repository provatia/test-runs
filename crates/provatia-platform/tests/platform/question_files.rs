//! The copies stored of pictures of questions, and the pictures refused.

use std::io::Cursor;

use image::{GenericImageView, ImageFormat, ImageReader, Rgba, RgbaImage};
use provatia_platform::content::questions::files::{jpeg_copy, png_copy};

use crate::photos::{PLACE, telephone_photo};

/// The width and the height of the JPEG `file`.
fn jpeg_size(file: &[u8]) -> (u32, u32) {
    ImageReader::with_format(Cursor::new(file), ImageFormat::Jpeg)
        .into_dimensions()
        .expect("a JPEG")
}

/// A PNG of `width` by `height` pixels of one half transparent colour.
fn png(width: u32, height: u32) -> Vec<u8> {
    let mut file = Cursor::new(Vec::new());
    RgbaImage::from_pixel(width, height, Rgba([200, 10, 10, 64]))
        .write_to(&mut file, ImageFormat::Png)
        .expect("a PNG");
    file.into_inner()
}

/// platform/questions#Photograph with a place in it
#[test]
fn a_photograph_is_stored_smaller_and_without_the_place_it_was_taken() {
    let photo = telephone_photo(4000, 3000, 1);
    let place = |file: &[u8]| file.windows(PLACE.len()).any(|part| part == PLACE);
    assert!(place(&photo));

    let stored = jpeg_copy(&photo).expect("a picture");

    assert!(!place(&stored) && !stored.windows(4).any(|part| part == b"Exif"));
    assert_eq!(jpeg_size(&stored), (2000, 1500));
}

#[test]
fn a_photograph_of_any_size_keeps_its_shape_and_stands_upright() {
    for (width, height, orientation, stored) in [
        (400, 300, 6, (300, 400)),
        (2000, 10, 1, (2000, 10)),
        (2001, 1000, 1, (2000, 1000)),
        (3000, 1500, 3, (2000, 1000)),
        (10_000, 50, 1, (2000, 10)),
    ] {
        let photo = telephone_photo(width, height, orientation);
        let copy = jpeg_copy(&photo).expect("a picture");
        assert_eq!(jpeg_size(&copy), stored, "{width} by {height}");
    }
}

#[test]
fn a_drawing_stays_a_png_with_its_transparency() {
    let stored = png_copy(&png(5000, 100)).expect("a picture");

    let read = image::load_from_memory_with_format(&stored, ImageFormat::Png).expect("a PNG");
    assert_eq!(read.dimensions(), (2000, 40));
    assert_eq!(read.get_pixel(1000, 20), Rgba([200, 10, 10, 64]));
}

/// The bytes of `png`, whose header says that it has `side` pixels on each
/// side, and nothing else of which is true to that.
fn png_that_says(side: u32) -> Vec<u8> {
    let mut file = png(1, 1);
    file[16..20].copy_from_slice(&side.to_be_bytes());
    file[20..24].copy_from_slice(&side.to_be_bytes());
    let mut checksum = flate2::Crc::new();
    checksum.update(&file[12..29]);
    file[29..33].copy_from_slice(&checksum.sum().to_be_bytes());
    file
}

/// A JPEG of `side` pixels on each side, whose pixels are all missing, with
/// the marker `frame` of its frame and `scanned` of its three components in
/// its first scan.
fn jpeg_that_says(side: u16, frame: u8, scanned: u8) -> Vec<u8> {
    let [high, low] = side.to_be_bytes();
    let mut file = vec![0xff, 0xd8, 0xff, 0xdb, 0, 67, 0];
    file.extend([1; 64]);
    file.extend([0xff, frame, 0, 17, 8, high, low, high, low, 3]);
    file.extend([1, 0x11, 0, 2, 0x11, 0, 3, 0x11, 0]);
    file.extend([0xff, 0xda, 0, 6 + 2 * scanned, scanned]);
    file.extend((1..=scanned).flat_map(|component| [component, 0]));
    file.extend(if frame == 0xc2 { [0, 0, 0] } else { [0, 63, 0] });
    file
}

/// platform/questions#Picture that takes too much memory
#[test]
fn a_picture_is_refused_by_what_its_header_says_with_the_size_to_make_it() {
    let refusal = |copied: Result<Vec<u8>, _>| match copied {
        Ok(_) => panic!("the picture is taken"),
        Err(error) => format!("{error}"),
    };
    let too_wide = "is a picture of 10001 by 10001 pixels, and at most 10000 on a side are taken: \
                    make it smaller";
    assert_eq!(refusal(png_copy(&png_that_says(10_001))), too_wide);
    assert_eq!(
        refusal(jpeg_copy(&jpeg_that_says(10_001, 0xc0, 3))),
        too_wide
    );
    assert_eq!(
        refusal(png_copy(&png_that_says(10_000))),
        "is a picture of 10000 by 10000 pixels, 100 million, and at most 25 million are taken in \
         its format: make it smaller"
    );
    // Progressive, and with a scan for each component: held whole.
    for (frame, scanned) in [(0xc2, 3), (0xc0, 1)] {
        assert_eq!(
            refusal(jpeg_copy(&jpeg_that_says(10_000, frame, scanned))),
            "is a picture of 10000 by 10000 pixels, 100 million, and at most 16 million are taken \
             in its format: make it smaller"
        );
    }
}

#[test]
fn a_damaged_picture_is_refused() {
    let drawing = png(300, 200);
    let damaged = "is damaged: export the picture again";
    for refused in [
        png_copy(&drawing[..drawing.len() / 2]),
        png_copy(&png_that_says(3000)),
        jpeg_copy(b"\xff\xd8\xff\xe0"),
        jpeg_copy(&jpeg_that_says(0, 0xc0, 3)),
    ] {
        assert_eq!(refused.expect_err("a refusal").to_string(), damaged);
    }
}
