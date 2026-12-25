//! The copy stored of a picture, whether a question shows it or it is a
//! candidate's photo: as small as its use asks for, and holding nothing of
//! the file but its pixels.

use std::io::Cursor;
use std::sync::Arc;

use axum::body::Bytes;
use image::codecs::jpeg::JpegEncoder;
use image::codecs::png::{PngDecoder, PngEncoder};
use image::imageops::FilterType;
use image::metadata::Orientation;
use image::{DynamicImage, ImageDecoder, ImageError, Limits, RgbImage};
use provatia_api::{InvalidField, RequestError};
use provatia_service::log;
use serde_json::json;
use thiserror::Error;
use tokio::sync::Semaphore;
use zune_jpeg::errors::DecodeErrors;
use zune_jpeg::zune_core::bytestream::ZCursor;
use zune_jpeg::zune_core::options::DecoderOptions;
use zune_jpeg::{JpegDecoder, JpegScale};

use crate::api::problem::ApiError;
use crate::turns::{TURN_WAIT, turn};

/// The bytes of a picture's file at most: 10 MiB.
pub const MAX_PICTURE_BYTES: usize = 10 * 1024 * 1024;
/// The pixels of a picture on a side at most.
const MAX_SIDE_PIXELS: u32 = 10_000;
/// The bytes held of a picture while it is decoded at most: 96 MiB.
const MAX_HELD_BYTES: u64 = 96 * 1024 * 1024;

/// The bytes a PNG's text and colour profile, which may be compressed, unfold
/// to at most: 10 MiB.
const MAX_METADATA_BYTES: u64 = 10 * 1024 * 1024;

/// A file that is not taken as a picture.
#[derive(Debug, Error)]
pub enum PictureError {
    /// The bytes do not decode as the PNG they begin as.
    #[error("is damaged: export the picture again")]
    Png(#[from] ImageError),
    /// The bytes do not decode as the JPEG they begin as.
    #[error("is damaged: export the picture again")]
    Jpeg(#[from] DecodeErrors),
    /// The picture is too wide or too high.
    #[error(
        "is a picture of {width} by {height} pixels, and at most {MAX_SIDE_PIXELS} on a side are \
         taken: make it smaller"
    )]
    TooWide {
        /// Its pixels from left to right.
        width: u32,
        /// Its pixels from top to bottom.
        height: u32,
    },
    /// The picture would take more than 96 MiB while it is copied.
    #[error(
        "is a picture of {width} by {height} pixels, {} million, and at most {taken} million are \
         taken in its format: make it smaller",
        (u64::from(*width) * u64::from(*height)).div_ceil(1_000_000)
    )]
    TooManyPixels {
        /// Its pixels from left to right.
        width: u32,
        /// Its pixels from top to bottom.
        height: u32,
        /// The pixels taken of a picture that holds as much for each, in
        /// millions.
        taken: u64,
    },
}

/// Refuses a picture of `width` by `height` pixels beyond the bounds, of
/// which its decoder holds `held` bytes.
fn within_bounds(width: u32, height: u32, held: u64) -> Result<(), PictureError> {
    if width.max(height) > MAX_SIDE_PIXELS {
        return Err(PictureError::TooWide { width, height });
    }
    if held > MAX_HELD_BYTES {
        let pixels = u64::from(width) * u64::from(height);
        return Err(PictureError::TooManyPixels {
            width,
            height,
            taken: pixels * MAX_HELD_BYTES / held / 1_000_000,
        });
    }
    Ok(())
}

/// The turn of the picture an instance makes: one at a time, since one takes
/// more memory than anything else a request asks for.
#[derive(Debug, Clone)]
pub struct Making(Arc<Semaphore>);

impl Default for Making {
    fn default() -> Self {
        Self(Arc::new(Semaphore::new(1)))
    }
}

/// The copy that `copy` makes of the picture `file`, in its turn and off the
/// asynchronous workers.
///
/// # Errors
///
/// Refuses `file` as the member `member` of the request where it is not
/// taken, and any while others take every turn.
pub(crate) async fn made(
    making: &Making,
    copy: impl FnOnce(&[u8]) -> Result<Vec<u8>, PictureError> + Send + 'static,
    file: Bytes,
    member: &str,
) -> Result<Bytes, ApiError> {
    let turn = turn(&making.0).await.ok_or_else(|| {
        ApiError::no_room(
            "other pictures are being stored; the request may be repeated",
            TURN_WAIT,
        )
    })?;
    let copied = tokio::task::spawn_blocking(move || {
        let _turn = turn;
        copy(&file)
    })
    .await
    .map_err(|error| {
        ApiError::internal(
            "a picture was not made",
            [("error", json!(log::chain(&error)))],
        )
    })?;
    copied.map(Bytes::from).map_err(|error| {
        RequestError::Invalid(vec![InvalidField::new(member, error.to_string())]).into()
    })
}

/// `picture` as a JPEG of the `quality`, of 100, without its transparency.
///
/// # Errors
///
/// Returns the encoder's error.
pub(crate) fn jpeg_of(picture: DynamicImage, quality: u8) -> Result<Vec<u8>, PictureError> {
    let mut file = Vec::new();
    JpegEncoder::new_with_quality(&mut file, quality).encode_image(&picture.into_rgb8())?;
    Ok(file)
}

/// `picture` as a PNG, with its transparency.
///
/// # Errors
///
/// Returns the encoder's error.
pub(crate) fn png_of(picture: &DynamicImage) -> Result<Vec<u8>, PictureError> {
    let mut file = Vec::new();
    picture.write_with_encoder(PngEncoder::new(&mut file))?;
    Ok(file)
}

/// The picture of the JPEG `file`, of at most `side` pixels on its longer
/// side.
///
/// # Errors
///
/// Refuses a file that does not decode, or one beyond the bounds, before any
/// of its pixels is read.
pub(crate) fn from_jpeg(file: &[u8], side: u32) -> Result<DynamicImage, PictureError> {
    let options = DecoderOptions::default()
        .set_strict_mode(false)
        .set_max_width(usize::MAX)
        .set_max_height(usize::MAX);
    let mut decoder = JpegDecoder::new_with_options(ZCursor::new(file), options);
    decoder.decode_headers()?;
    let unknown = DecodeErrors::FormatStatic("the header states no size");
    let (width, height, orientation) = match decoder.info() {
        Some(info) if info.width > 0 && info.height > 0 => (
            u32::from(info.width),
            u32::from(info.height),
            info.exif_data
                .as_deref()
                .and_then(Orientation::from_exif_chunk),
        ),
        _ => return Err(unknown.into()),
    };
    within_bounds(width, height, held_coefficients(&mut decoder, file)?)?;
    let scale = least_scale(width.max(height), side);
    decoder.set_options(options.jpeg_set_scale(scale));
    let pixels = decoder.decode()?;
    let picture = decoder
        .output_dimensions()
        .and_then(|(width, height)| Some((width.try_into().ok()?, height.try_into().ok()?)))
        .and_then(|(width, height)| RgbImage::from_raw(width, height, pixels))
        .ok_or(unknown)?;
    // Its planes, before the picture is copied.
    drop(decoder);
    let orientation = orientation.unwrap_or(Orientation::NoTransforms);
    Ok(reduced(picture.into(), side, orientation))
}

/// The bytes `decoder`, which has read the headers of `file`, holds of the
/// whole picture while it decodes: none when the first scan holds every
/// component, as a camera writes it, and otherwise, as in a progressive
/// JPEG, a coefficient of 2 bytes for each sample.
fn held_coefficients(
    decoder: &mut JpegDecoder<ZCursor<&[u8]>>,
    file: &[u8],
) -> Result<u64, DecodeErrors> {
    let sequential = decoder
        .info()
        .is_some_and(|info| info.sof.is_sequential_dct());
    // The headers end with that of the first scan: its length, of 6 bytes
    // and 2 for each component, the number of components, and the rest. With
    // 1 to 3 components, a scan of fewer has other bytes at that place.
    let end = usize::try_from(decoder.inner_reader().position()?).unwrap_or(usize::MAX);
    let raw = decoder.raw_output();
    let whole_scan = match raw.num_components() {
        Some(components @ 1..=3) => {
            let length = 6 + 2 * components;
            let header = [0, length, components].map(|byte| u8::try_from(byte).unwrap_or(0));
            end.checked_sub(length)
                .and_then(|start| file.get(start..))
                .is_some_and(|scan| scan.starts_with(&header))
        }
        _ => false,
    };
    if sequential && whole_scan {
        return Ok(0);
    }
    let planes = raw
        .layout()
        .ok_or(DecodeErrors::FormatStatic("the header states no samples"))?;
    Ok(planes.iter().map(|plane| 2 * plane.byte_size as u64).sum())
}

/// The least scale at which a JPEG whose longer side has `held` pixels
/// decodes to one of `side` or more; `None` for its own size.
fn least_scale(held: u32, side: u32) -> Option<JpegScale> {
    match (8 * side).div_ceil(held) {
        0 | 1 => Some(JpegScale::Eighth),
        2 => Some(JpegScale::Quarter),
        3 => Some(JpegScale::ThreeEighths),
        4 => Some(JpegScale::Half),
        5 => Some(JpegScale::FiveEighths),
        6 => Some(JpegScale::ThreeQuarters),
        7 => Some(JpegScale::SevenEighths),
        _ => None,
    }
}

/// The picture of the PNG `file`, of at most `side` pixels on its longer
/// side, with its transparency.
///
/// # Errors
///
/// As for [`from_jpeg`].
pub(crate) fn from_png(file: &[u8], side: u32) -> Result<DynamicImage, PictureError> {
    let mut limits = Limits::no_limits();
    limits.max_alloc = Some(MAX_METADATA_BYTES);
    let mut decoder = PngDecoder::with_limits(Cursor::new(file), limits)?;
    let (width, height) = decoder.dimensions();
    within_bounds(width, height, decoder.total_bytes())?;
    let orientation = decoder.orientation().unwrap_or(Orientation::NoTransforms);
    let picture = DynamicImage::from_decoder(decoder)?;
    Ok(reduced(picture, side, orientation))
}

/// `picture` at 8 bits a sample, of at most `side` pixels on its longer side,
/// turned as `orientation` says.
fn reduced(mut picture: DynamicImage, side: u32, orientation: Orientation) -> DynamicImage {
    // The filter holds 16 bytes for each pixel of its first pass, so averages
    // bring a large picture near the copy's size before it.
    let near = side * 5 / 4;
    if picture.width().max(picture.height()) > near {
        picture = picture.thumbnail(near, near);
    }
    picture = if picture.color().has_alpha() {
        picture.into_rgba8().into()
    } else {
        picture.into_rgb8().into()
    };
    if picture.width().max(picture.height()) > side {
        picture = picture.resize(side, side, FilterType::Triangle);
    }
    picture.apply_orientation(orientation);
    picture
}
