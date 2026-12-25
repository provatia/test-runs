//! Image files as their content identifies them: the formats a browser
//! shows, told apart by their first bytes rather than by the extension of
//! their names, and the size in pixels the file gives the image.

use std::collections::BTreeMap;

/// The namespace of SVG, of the root element of an SVG document.
const SVG: &str = "http://www.w3.org/2000/svg";

/// An image file of a format a browser shows, as its content identifies
/// it.
///
/// ```
/// use provatia_qti_runtime::{ImageFile, ImageSize};
///
/// // The signature and header of a PNG image 640 pixels wide, 480 high.
/// let mut png = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR".to_vec();
/// png.extend_from_slice(&640u32.to_be_bytes());
/// png.extend_from_slice(&480u32.to_be_bytes());
/// let file = ImageFile::identify(&png).expect("the file is an image");
/// assert_eq!(file.media_type, "image/png");
/// assert_eq!(file.size, Some(ImageSize { width: 640, height: 480 }));
/// assert_eq!(ImageFile::identify(b"GIF8"), None);
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImageFile {
    /// The media type of its format: `image/png`, `image/gif`,
    /// `image/jpeg`, `image/webp`, `image/bmp`, `image/avif`,
    /// `image/vnd.microsoft.icon`, or `image/svg+xml`.
    pub media_type: &'static str,
    /// The size of the image it holds as a browser lays it out, or `None`
    /// where its format leaves that to the browser: an AVIF image, whose
    /// transformations a browser applies; an icon, of which a browser
    /// chooses one of the images it holds; and an SVG image whose root
    /// gives no width and height in pixels.
    pub size: Option<ImageSize>,
}

impl ImageFile {
    /// An image file identified before, as a store of files kept
    /// [`ImageFile::identify`]'s answer: of the format of `media_type`,
    /// holding an image of `size`; `None` when `media_type` is not one of
    /// the formats `identify` tells apart.
    ///
    /// ```
    /// use provatia_qti_runtime::{ImageFile, ImageSize};
    ///
    /// let size = Some(ImageSize { width: 640, height: 480 });
    /// let file = ImageFile::of_type("image/png", size).expect("a format identify tells");
    /// assert_eq!(file, ImageFile { media_type: "image/png", size });
    /// assert_eq!(ImageFile::of_type("image/tiff", size), None);
    /// ```
    #[must_use]
    pub fn of_type(media_type: &str, size: Option<ImageSize>) -> Option<Self> {
        let media_type = MEDIA_TYPES.into_iter().find(|known| *known == media_type)?;
        Some(Self { media_type, size })
    }

    /// The image a file holds, from `bytes`, the file or as much of its
    /// beginning as it has, of which the first [`IMAGE_HEADER_BYTES`] are
    /// read; or `None` when they begin with the signature of no format a
    /// browser shows: those of the image types the WHATWG MIME Sniffing
    /// Standard, section 6.1, matches, with AVIF, told by the brand of its
    /// ISO base media file, and SVG, an XML document whose root is the
    /// `svg` element of the SVG namespace. A file whose signature matches
    /// but whose header ends beyond the bytes read holds an image of no
    /// known size.
    #[must_use]
    pub fn identify(bytes: &[u8]) -> Option<Self> {
        let bytes = bytes.get(..IMAGE_HEADER_BYTES).unwrap_or(bytes);
        let identified = |media_type, size| Some(Self { media_type, size });
        if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
            identified("image/png", png_size(bytes))
        } else if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
            identified("image/gif", gif_size(bytes))
        } else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
            identified("image/jpeg", jpeg_size(bytes))
        } else if bytes.starts_with(b"RIFF") && bytes.get(8..14) == Some(b"WEBPVP") {
            identified("image/webp", webp_size(bytes))
        } else if bytes.starts_with(b"BM") {
            identified("image/bmp", bmp_size(bytes))
        } else if bytes.starts_with(&[0, 0, 1, 0]) || bytes.starts_with(&[0, 0, 2, 0]) {
            identified("image/vnd.microsoft.icon", None)
        } else if is_avif(bytes) {
            identified("image/avif", None)
        } else {
            let root = root_tag(bytes).filter(|root| root.name.is(Some(SVG), "svg"))?;
            identified("image/svg+xml", svg_size(&root))
        }
    }
}

/// The width and height of an image, in pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ImageSize {
    /// The width.
    pub width: u32,
    /// The height.
    pub height: u32,
}

/// The bytes at the beginning of a file that [`ImageFile::identify`]
/// reads, 1 MiB, so that a client keeps no more of a file it receives to
/// identify it. A JPEG file whose metadata before its frame header
/// exceeds them holds an image of no known size.
pub const IMAGE_HEADER_BYTES: usize = 1 << 20;

/// The image files an item names, each by its URL as the item writes it.
pub type ItemImages = BTreeMap<String, ImageFile>;

/// The media types of the formats [`ImageFile::identify`] tells apart.
const MEDIA_TYPES: [&str; 8] = [
    "image/png",
    "image/gif",
    "image/jpeg",
    "image/webp",
    "image/bmp",
    "image/vnd.microsoft.icon",
    "image/avif",
    "image/svg+xml",
];

/// The root element of the XML document `bytes` begin, read from its start
/// tag alone, without its content: the start tag follows an optional byte
/// order mark, the XML declaration, comments, processing instructions, and
/// the document type declaration. `None` when the bytes begin no XML
/// document, or the start tag does not end within them.
fn root_tag(bytes: &[u8]) -> Option<provatia_qti::xml::Element> {
    let text = match std::str::from_utf8(bytes) {
        Ok(text) => text,
        // The bytes may end inside a character.
        Err(error) => std::str::from_utf8(bytes.get(..error.valid_up_to())?).ok()?,
    };
    let mut rest = text.strip_prefix('\u{feff}').unwrap_or(text);
    loop {
        rest = rest.trim_start();
        let end = if rest.starts_with("<?") {
            rest.find("?>")? + 2
        } else if rest.starts_with("<!--") {
            rest.find("-->")? + 3
        } else if rest.starts_with("<!DOCTYPE") {
            // An internal subset in brackets may hold `>`.
            let first = rest.find(['[', '>'])?;
            let subset_end = match rest.get(first..)?.strip_prefix('[') {
                Some(subset) => first + 1 + subset.find(']')?,
                None => first,
            };
            subset_end + rest.get(subset_end..)?.find('>')? + 1
        } else {
            break;
        };
        rest = rest.get(end..)?;
    }
    let name_end = rest.find(|character: char| {
        character.is_whitespace() || character == '/' || character == '>'
    })?;
    let name = rest.get(1..name_end).filter(|name| !name.is_empty())?;
    let mut quote = None;
    let tag_end = rest.char_indices().find_map(|(at, character)| {
        match (quote, character) {
            (None, '"' | '\'') => quote = Some(character),
            (Some(open), _) if open == character => quote = None,
            (None, '>') => return Some(at),
            _ => {}
        }
        None
    })?;
    let tag = rest.get(..=tag_end)?;
    let document = if tag.ends_with("/>") {
        tag.to_owned()
    } else {
        format!("{tag}</{name}>")
    };
    provatia_qti::xml::parse(&document).ok()
}

/// The 32-bit big-endian integer at `at` in `bytes`.
fn be32(bytes: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_be_bytes(bytes.get(at..at + 4)?.try_into().ok()?))
}

/// The 16-bit big-endian integer at `at` in `bytes`.
fn be16(bytes: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_be_bytes(bytes.get(at..at + 2)?.try_into().ok()?))
}

/// The 16-bit little-endian integer at `at` in `bytes`.
fn le16(bytes: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(bytes.get(at..at + 2)?.try_into().ok()?))
}

/// The 32-bit little-endian integer at `at` in `bytes`.
fn le32(bytes: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?))
}

/// The 24-bit little-endian integer at `at` in `bytes`.
fn le24(bytes: &[u8], at: usize) -> Option<u32> {
    let [a, b, c] = bytes.get(at..at + 3)?.try_into().ok()?;
    Some(u32::from_le_bytes([a, b, c, 0]))
}

/// The size a PNG file's first chunk, `IHDR`, gives (PNG, third edition,
/// section 11.2.1).
fn png_size(bytes: &[u8]) -> Option<ImageSize> {
    (bytes.get(12..16)? == b"IHDR").then_some(())?;
    Some(ImageSize {
        width: be32(bytes, 16)?,
        height: be32(bytes, 20)?,
    })
}

/// The size of the logical screen a GIF file describes (`GIF89a`, section
/// 18), in which a browser lays out its images.
fn gif_size(bytes: &[u8]) -> Option<ImageSize> {
    Some(ImageSize {
        width: le16(bytes, 6)?.into(),
        height: le16(bytes, 8)?.into(),
    })
}

/// The size of a JPEG file's frame, from the header of its first frame
/// (ITU-T T.81), its width and height exchanged where the
/// orientation of its Exif data turns it a quarter, as a browser shows it
/// (CSS Images Level 3, `image-orientation: from-image`).
fn jpeg_size(bytes: &[u8]) -> Option<ImageSize> {
    let mut at = 2;
    let mut turned = false;
    loop {
        // Markers may be preceded by any number of fill bytes 0xFF.
        (*bytes.get(at)? == 0xFF).then_some(())?;
        while *bytes.get(at)? == 0xFF {
            at += 1;
        }
        let marker = *bytes.get(at)?;
        at += 1;
        if marker == 0x01 || (0xD0..=0xD7).contains(&marker) {
            continue;
        }
        let length = usize::from(be16(bytes, at)?);
        match marker {
            0xE1 => turned |= exif_turns(bytes.get(at + 2..at + length)?),
            // A start of frame: every 0xCn but the Huffman and arithmetic
            // coding tables (0xC4, 0xCC) and the reserved 0xC8.
            0xC0..=0xCF if !matches!(marker, 0xC4 | 0xC8 | 0xCC) => {
                let height = u32::from(be16(bytes, at + 3)?);
                let width = u32::from(be16(bytes, at + 5)?);
                let (width, height) = if turned {
                    (height, width)
                } else {
                    (width, height)
                };
                return Some(ImageSize { width, height });
            }
            // The image data begins, or the image ends, before a frame.
            0xDA | 0xD9 => return None,
            _ => {}
        }
        at += length;
    }
}

/// Whether the Exif data `segment`, an `APP1` segment's content, gives an
/// orientation that turns the image a quarter: the values 5 to 8 of its
/// `Orientation` tag, 0x0112, of its first image file directory.
fn exif_turns(segment: &[u8]) -> bool {
    let orientation = || -> Option<u16> {
        let tiff = segment.strip_prefix(b"Exif\0\0")?;
        let big = match tiff.get(0..2)? {
            b"MM" => true,
            b"II" => false,
            _ => return None,
        };
        let u16_at = |at| if big { be16(tiff, at) } else { le16(tiff, at) };
        let u32_at = |at| if big { be32(tiff, at) } else { le32(tiff, at) };
        let directory = usize::try_from(u32_at(4)?).ok()?;
        let entries = usize::from(u16_at(directory)?);
        // The count may exceed the entries the segment holds.
        (directory + 2..tiff.len())
            .step_by(12)
            .take(entries)
            .find(|&entry| u16_at(entry) == Some(0x0112))
            .and_then(|entry| u16_at(entry + 8))
    };
    orientation().is_some_and(|orientation| (5..=8).contains(&orientation))
}

/// The size of the canvas of a WebP file: the dimensions of its lossy
/// frame, of its lossless image, or of the canvas of its extended header
/// (RFC 9649, sections 2.5, 2.6, and 2.7).
fn webp_size(bytes: &[u8]) -> Option<ImageSize> {
    match bytes.get(12..16)? {
        b"VP8 " => Some(ImageSize {
            width: u32::from(le16(bytes, 26)? & 0x3FFF),
            height: u32::from(le16(bytes, 28)? & 0x3FFF),
        }),
        b"VP8L" => {
            (*bytes.get(20)? == 0x2F).then_some(())?;
            let bits = le32(bytes, 21)?;
            Some(ImageSize {
                width: (bits & 0x3FFF) + 1,
                height: ((bits >> 14) & 0x3FFF) + 1,
            })
        }
        b"VP8X" => Some(ImageSize {
            width: le24(bytes, 24)? + 1,
            height: le24(bytes, 27)? + 1,
        }),
        _ => None,
    }
}

/// The size a BMP file's information header gives: 16-bit lengths in the
/// 12-byte core header, 32-bit ones in every later header, whose height is
/// negative for an image stored from the top down.
fn bmp_size(bytes: &[u8]) -> Option<ImageSize> {
    if le32(bytes, 14)? == 12 {
        return Some(ImageSize {
            width: le16(bytes, 18)?.into(),
            height: le16(bytes, 20)?.into(),
        });
    }
    let length = |at| le32(bytes, at).map(|value| value.cast_signed().unsigned_abs());
    Some(ImageSize {
        width: length(18)?,
        height: length(22)?,
    })
}

/// Whether `bytes` begin with the `ftyp` box of an AVIF file: its major
/// brand or one of its compatible brands is `avif` or `avis`, the brands
/// of the AV1 Image File Format.
fn is_avif(bytes: &[u8]) -> bool {
    let brands = || -> Option<bool> {
        (bytes.get(4..8)? == b"ftyp").then_some(())?;
        let length = usize::try_from(be32(bytes, 0)?).ok()?;
        let boxed = bytes.get(8..length.min(bytes.len()))?;
        let brands = std::iter::once(boxed.get(0..4)?).chain(
            boxed
                .get(8..)?
                .as_chunks::<4>()
                .0
                .iter()
                .map(<[u8; 4]>::as_slice),
        );
        Some(
            brands
                .into_iter()
                .any(|brand| brand == b"avif" || brand == b"avis"),
        )
    };
    brands().unwrap_or(false)
}

/// The size the root `svg` element gives: its `width` and `height`, each a
/// number with no unit or the unit `px`, the lengths in pixels that size
/// the outermost element of SVG 2.
fn svg_size(root: &provatia_qti::xml::Element) -> Option<ImageSize> {
    let pixels = |name| {
        let value = root.attribute(None, name)?.value.trim();
        let number: f64 = value.strip_suffix("px").unwrap_or(value).parse().ok()?;
        (number.is_finite() && number >= 0.0).then(|| {
            // The value is finite and at least 0, so the cast saturates
            // only above the range of a 32-bit integer.
            #[expect(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "a finite length of at least 0, rounded"
            )]
            let rounded = number.round() as u32;
            rounded
        })
    };
    Some(ImageSize {
        width: pixels("width")?,
        height: pixels("height")?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn size(width: u32, height: u32) -> ImageSize {
        ImageSize { width, height }
    }

    /// The test of interpretation INT-035 of the conformance suite.
    #[test]
    fn each_format_is_told_by_its_signature_with_the_size_its_header_gives() {
        let mut gif = b"GIF89a".to_vec();
        gif.extend_from_slice(&[0x40, 0x01, 0xC8, 0x00]);
        let mut jpeg = vec![0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x04, 0x00, 0x00];
        jpeg.extend_from_slice(&[0xFF, 0xC2, 0x00, 0x0B, 0x08, 0x00, 0xC8, 0x01, 0x40]);
        let mut lossy = b"RIFF\0\0\0\0WEBPVP8 \0\0\0\0".to_vec();
        lossy.extend_from_slice(&[0x9D, 0x01, 0x2A, 0, 0, 0]);
        lossy.extend_from_slice(&[0x40, 0x01, 0xC8, 0x00]);
        let mut lossless = b"RIFF\0\0\0\0WEBPVP8L\0\0\0\0\x2F".to_vec();
        lossless.extend_from_slice(&(0x013F_u32 | (0x00C7 << 14)).to_le_bytes());
        let mut extended = b"RIFF\0\0\0\0WEBPVP8X\0\0\0\0\0\0\0\0".to_vec();
        extended.extend_from_slice(&[0x3F, 0x01, 0x00, 0xC7, 0x00, 0x00]);
        let mut bmp = b"BM".to_vec();
        bmp.extend_from_slice(&[0; 12]);
        bmp.extend_from_slice(&40u32.to_le_bytes());
        bmp.extend_from_slice(&320i32.to_le_bytes());
        bmp.extend_from_slice(&(-200i32).to_le_bytes());
        let avif = b"\0\0\0\x18ftypmif1\0\0\0\0mif1avif".to_vec();
        let svg = br#"<?xml version="1.0"?><svg xmlns="http://www.w3.org/2000/svg" width="320px" height="200"/>"#;
        let unsized_svg = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 4 3"/>"#;
        let mut core_bmp = b"BM".to_vec();
        core_bmp.extend_from_slice(&[0; 12]);
        core_bmp.extend_from_slice(&12u32.to_le_bytes());
        core_bmp.extend_from_slice(&[0x40, 0x01, 0xC8, 0x00]);
        let cases: [(&[u8], &str, Option<ImageSize>); 14] = [
            (&gif, "image/gif", Some(size(320, 200))),
            (&jpeg, "image/jpeg", Some(size(320, 200))),
            (&lossy, "image/webp", Some(size(320, 200))),
            (&lossless, "image/webp", Some(size(320, 200))),
            (&extended, "image/webp", Some(size(320, 200))),
            (&bmp, "image/bmp", Some(size(320, 200))),
            (&[0, 0, 1, 0, 1, 0], "image/vnd.microsoft.icon", None),
            (&[0, 0, 2, 0, 1, 0], "image/vnd.microsoft.icon", None),
            (&core_bmp, "image/bmp", Some(size(320, 200))),
            (&avif, "image/avif", None),
            (b"\0\0\0\x10ftypavif\0\0\0\0", "image/avif", None),
            (b"\0\0\0\x14ftypmif1\0\0\0\0avis", "image/avif", None),
            (svg, "image/svg+xml", Some(size(320, 200))),
            (unsized_svg, "image/svg+xml", None),
        ];
        for (bytes, media_type, size) in cases {
            assert_eq!(
                ImageFile::identify(bytes),
                Some(ImageFile { media_type, size }),
                "{media_type}"
            );
        }
    }

    /// A JPEG file of the segments `segments`, each a marker and its
    /// content, before a frame 320 pixels wide and 200 high.
    fn jpeg(segments: &[(u8, &[u8])]) -> Vec<u8> {
        let frame: &[u8] = &[0x08, 0x00, 0xC8, 0x01, 0x40];
        let mut file = vec![0xFF, 0xD8];
        for (marker, content) in segments.iter().copied().chain([(0xC0, frame)]) {
            file.extend_from_slice(&[0xFF, marker]);
            let length = u16::try_from(content.len() + 2).expect("a segment is short");
            file.extend_from_slice(&length.to_be_bytes());
            file.extend_from_slice(content);
        }
        file
    }

    #[test]
    fn a_jpeg_turned_a_quarter_by_its_exif_orientation_is_as_wide_as_it_is_high() {
        // The orientation is the second entry of the directory.
        let exif = |order: &[u8], orientation: u8| {
            let pair = |value: u8| {
                if order == b"MM" {
                    [0, value]
                } else {
                    [value, 0]
                }
            };
            let tag = if order == b"MM" {
                [0x01, 0x12]
            } else {
                [0x12, 0x01]
            };
            let directory = if order == b"MM" {
                [0, 0, 0, 8]
            } else {
                [8, 0, 0, 0]
            };
            [
                b"Exif\0\0",
                order,
                &pair(0x2A),
                &directory,
                &pair(2),
                &[0; 12],
                &tag,
                &[0; 6],
                &pair(orientation),
                &[0; 2],
            ]
            .concat()
        };
        for (order, orientation, expected) in [
            (b"MM", 1, size(320, 200)),
            (b"MM", 4, size(320, 200)),
            (b"MM", 5, size(200, 320)),
            (b"II", 6, size(200, 320)),
            (b"II", 8, size(200, 320)),
            (b"II", 9, size(320, 200)),
        ] {
            let segment = exif(order, orientation);
            assert_eq!(
                ImageFile::identify(&jpeg(&[(0xE1, &segment)])).and_then(|file| file.size),
                Some(expected),
                "{orientation}"
            );
        }
        assert_eq!(
            ImageFile::identify(&jpeg(&[(0xE1, b"http://ns.adobe.com/xap/1.0/\0")]))
                .and_then(|file| file.size),
            Some(size(320, 200)),
            "a segment of other data turns nothing"
        );
    }

    #[test]
    fn the_size_of_a_jpeg_is_that_of_its_first_frame() {
        let size_of = |file: &[u8]| ImageFile::identify(file).and_then(|file| file.size);
        let table: &[u8] = &[0x08, 0x00, 0x01, 0x00, 0x01];
        for marker in [0xC4, 0xC8, 0xCC, 0xFE] {
            assert_eq!(
                size_of(&jpeg(&[(marker, table)])),
                Some(size(320, 200)),
                "{marker:#x} is no frame"
            );
        }
        for alone in [0x01, 0xD0, 0xD7] {
            let mut file = jpeg(&[]);
            file.splice(2..2, [0xFF, alone, 0xFF]);
            assert_eq!(
                size_of(&file),
                Some(size(320, 200)),
                "{alone:#x} has no length"
            );
        }
        assert_eq!(size_of(&jpeg(&[(0xDA, table)])), None, "the image data");
        let mut garbled = jpeg(&[(0xFE, table)]);
        garbled.splice(2..3, [0x00]);
        assert_eq!(size_of(&garbled), None, "no marker");
    }

    #[test]
    fn a_file_of_no_format_a_browser_shows_is_no_image() {
        for bytes in [
            &b"II*\0"[..],
            b"%PDF-1.7",
            b"RIFF\0\0\0\0WAVEfmt ",
            b"\0\0\0\x10freeavif\0\0\0\0",
            b"\0\0\0\x10ftypisom\0\0\0\0avif",
            b"<html xmlns=\"http://www.w3.org/1999/xhtml\"/>",
            b"",
        ] {
            assert_eq!(ImageFile::identify(bytes), None);
        }
    }

    #[test]
    fn an_svg_image_is_told_by_the_start_tag_of_its_root_alone() {
        let spaced = br#"<?xml version="1.0"?>
            <!-- A planet -->
            <!DOCTYPE svg [<!ENTITY ring "&#62;">]>
            <s:svg xmlns:s="http://www.w3.org/2000/svg" title='a > b' width="64" height="32px"><s:circle"#;
        let compact = br#"<?xml version="1.0"?><!-- A planet --><!DOCTYPE svg><svg xmlns="http://www.w3.org/2000/svg" width="64" height="32"/>"#;
        for svg in [&spaced[..], compact] {
            assert_eq!(
                ImageFile::identify(svg),
                Some(ImageFile {
                    media_type: "image/svg+xml",
                    size: Some(size(64, 32))
                })
            );
        }
        assert_eq!(
            ImageFile::identify(br#"<svg xmlns="http://www.w3.org/2000/svg" width="64""#),
            None
        );
    }

    #[test]
    fn a_header_that_gives_no_size_leaves_it_unknown() {
        let png = |chunk: &[u8]| [b"\x89PNG\r\n\x1a\n\0\0\0\x0d", chunk].concat();
        let svg = |size: &str| {
            format!(r#"<svg xmlns="http://www.w3.org/2000/svg" {size}/>"#).into_bytes()
        };
        for (bytes, media_type) in [
            (png(b"IHDR\0\0"), "image/png"),
            (png(b"cICP\0\0\0\x01\0\0\0\x01"), "image/png"),
            (
                b"RIFF\0\0\0\0WEBPVP8L\0\0\0\0\x2E\0\0\0\0".to_vec(),
                "image/webp",
            ),
            (svg(r#"width="-5" height="5""#), "image/svg+xml"),
            (svg(r#"width="inf" height="5""#), "image/svg+xml"),
            (svg(r#"width="5em" height="5""#), "image/svg+xml"),
        ] {
            assert_eq!(
                ImageFile::identify(&bytes),
                Some(ImageFile {
                    media_type,
                    size: None
                })
            );
        }
    }
}
