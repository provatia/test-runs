//! The files of questions and passages: pictures, sounds, videos, and
//! captions, recognised by their bytes, that a request stores in a root of
//! the kernel and a question or a passage of the same root then shows
//! (`specs/platform/questions` "Files of a question").

use std::collections::BTreeMap;

use axum::Json;
use axum::body::{Body, Bytes};
use axum::extract::rejection::{PathRejection, QueryRejection};
use axum::extract::{Path, Query, State};
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};

use provatia_api::{
    InvalidField, MAX_BODY_READ_TIME, RequestError, fingerprint, from_path, held_length,
    next_chunk, read_limited,
};
use provatia_authoring::questions::Obstacle;
use provatia_kernel_client::{Client, Download, ProblemCode};
use provatia_qti::{visit_asset_references, xml};
use provatia_qti_package::{PackagePath, resolve_href};
use provatia_service::log;
use serde::{Deserialize, Serialize};
use serde_json::json;
use utoipa::ToSchema;

use crate::access::Scope;
use crate::api::authenticated::Authenticated;
use crate::api::idempotency::{IdempotencyKey, Once, reused};
use crate::api::kernel;
use crate::api::problem::{ApiError, KernelProblems};
use crate::content::packages::room_for;
use crate::content::questions::places::{Place, no_root};
use crate::content::questions::storing::Written;
use crate::database::organization_transaction;
use crate::id::{OrganizationId, RootId};
use crate::pictures::{
    MAX_PICTURE_BYTES, PictureError, from_jpeg, from_png, jpeg_of, made, png_of,
};
use crate::state::ApiState;

/// The bytes of a mebibyte.
const MIB: usize = 1024 * 1024;

/// The bytes of a sound at most: 50 MiB.
const MAX_SOUND_BYTES: usize = 50 * MIB;

/// The bytes of a video at most, the most of any file: 95 MiB, the whole MiB
/// in the 100 MB that the kernel takes of an asset.
const MAX_VIDEO_BYTES: usize = 95 * MIB;

/// The bytes of captions at most: 1 MiB.
const MAX_CAPTIONS_BYTES: usize = MIB;

/// A format of a file of a question.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Format {
    /// A JPEG picture.
    Jpeg,
    /// A PNG picture.
    Png,
    /// An MP3 sound.
    Mp3,
    /// An M4A sound: an MP4 file whose brand says that it holds sound alone.
    M4a,
    /// A WAV sound.
    Wav,
    /// An MP4 video.
    Mp4,
    /// Captions as `WebVTT`.
    WebVtt,
}

impl Format {
    /// The format of the file that begins with `bytes`, by the signature its
    /// standard gives it; `None` for one that no question takes.
    pub(crate) fn of(bytes: &[u8]) -> Option<Self> {
        match bytes {
            [0xff, 0xd8, 0xff, ..] => Some(Self::Jpeg),
            [0x89, b'P', b'N', b'G', b'\r', b'\n', 0x1a, b'\n', ..] => Some(Self::Png),
            [
                b'R',
                b'I',
                b'F',
                b'F',
                _,
                _,
                _,
                _,
                b'W',
                b'A',
                b'V',
                b'E',
                ..,
            ] => Some(Self::Wav),
            [
                _,
                _,
                _,
                _,
                b'f',
                b't',
                b'y',
                b'p',
                b'M',
                b'4',
                b'A' | b'B',
                b' ',
                ..,
            ] => Some(Self::M4a),
            // An MP4 file of another brand that the MP4 Registration Authority
            // lists for a version of the format or of its video.
            [_, _, _, _, b'f', b't', b'y', b'p', brand @ ..]
                if ["iso", "mp41", "mp42", "avc1", "M4V "]
                    .iter()
                    .any(|known| brand.starts_with(known.as_bytes())) =>
            {
                Some(Self::Mp4)
            }
            _ if is_web_vtt(bytes) => Some(Self::WebVtt),
            [b'I', b'D', b'3', ..] => Some(Self::Mp3),
            // The header of a frame of layer III: its synchronisation, a
            // version, the layer, and a bit rate and a sampling rate that
            // are not reserved.
            [0xff, second, third, ..]
                if second & 0xe6 == 0xe2
                    && second & 0x18 != 0x08
                    && third & 0xf0 != 0xf0
                    && third & 0x0c != 0x0c =>
            {
                Some(Self::Mp3)
            }
            _ => None,
        }
    }

    /// The media type the kernel serves the file in.
    const fn media_type(self) -> &'static str {
        match self {
            Self::Jpeg => "image/jpeg",
            Self::Png => "image/png",
            Self::Mp3 => "audio/mpeg",
            Self::M4a => "audio/mp4",
            Self::Wav => "audio/wav",
            Self::Mp4 => "video/mp4",
            Self::WebVtt => "text/vtt",
        }
    }

    /// The end of the file's name.
    const fn extension(self) -> &'static str {
        match self {
            Self::Jpeg => "jpg",
            Self::Png => "png",
            Self::Mp3 => "mp3",
            Self::M4a => "m4a",
            Self::Wav => "wav",
            Self::Mp4 => "mp4",
            Self::WebVtt => "vtt",
        }
    }

    /// What a file of the format is called, and the MiB that one has at most.
    const fn bounds(self) -> (&'static str, usize) {
        match self {
            Self::Jpeg | Self::Png => ("a picture", MAX_PICTURE_BYTES / MIB),
            Self::Mp3 | Self::M4a | Self::Wav => ("a sound", MAX_SOUND_BYTES / MIB),
            Self::Mp4 => ("a video", MAX_VIDEO_BYTES / MIB),
            Self::WebVtt => ("captions", MAX_CAPTIONS_BYTES / MIB),
        }
    }
}

/// Whether `bytes` begin as the parser of `WebVTT` asks: with `WEBVTT`, after
/// a byte order mark if there is one, and then the end, a space, a tab, or
/// the end of a line.
fn is_web_vtt(bytes: &[u8]) -> bool {
    let text = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes);
    text.strip_prefix(b"WEBVTT")
        .is_some_and(|rest| matches!(rest, [] | [b' ' | b'\t' | b'\n' | b'\r', ..]))
}

/// The pixels of the longer side of the copy stored of a picture at most.
const STORED_SIDE_PIXELS: u32 = 2_000;
/// The quality of a JPEG stored, of 100: a grade above that of a candidate's
/// photo, since a question may ask what a detail shows.
const JPEG_QUALITY: u8 = 90;

/// The copy stored of the JPEG `file`, a JPEG as well.
///
/// # Errors
///
/// Refuses a file that is not taken as a picture.
pub fn jpeg_copy(file: &[u8]) -> Result<Vec<u8>, PictureError> {
    jpeg_of(from_jpeg(file, STORED_SIDE_PIXELS)?, JPEG_QUALITY)
}

/// The copy stored of the PNG `file`, a PNG as well, with its transparency.
///
/// # Errors
///
/// Refuses a file that is not taken as a picture.
pub fn png_copy(file: &[u8]) -> Result<Vec<u8>, PictureError> {
    png_of(&from_png(file, STORED_SIDE_PIXELS)?)
}

/// Where a file is stored.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct QuestionFile {
    /// The root in the kernel that holds it, and in which further files, and
    /// the question or the passage that shows them, are stored.
    root: RootId,
    /// Its path in the root, by which a text refers to it.
    path: String,
}

/// The root to store a file in.
#[derive(Debug, Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub(crate) struct RootQuery {
    /// The root of the files stored before it for the same question or
    /// passage, or of the question itself; a new one when absent.
    #[param(nullable = false)]
    root: Option<RootId>,
}

#[utoipa::path(
    post,
    path = "/question-files",
    operation_id = "store_question_file",
    tag = "content",
    summary = "Store a file of a question",
    description = "Stores a picture, a sound, a video, or captions for a question or a passage, recognised by its bytes, whatever media \
                   type the request declares. Of a picture a copy is stored, of 2,000 pixels at most on its longer \
                   side and without the file's metadata; any other file is stored as it is. It is recorded nowhere and \
                   shown to nobody until a question or a passage of its root refers to its path.",
    params(IdempotencyKey, RootQuery),
    request_body(content = Vec<u8>, content_type = "application/octet-stream", description = "A JPEG or PNG picture of at most 10 MiB and 10,000 pixels on a side, an MP3, M4A, or WAV sound of at most 50 MiB, an MP4 video of at most 95 MiB, or WebVTT captions of at most 1 MiB. A PNG and a progressive JPEG, which are held whole while they are copied, take at most 96 MiB then: 25 million pixels of a PNG with transparency"),
    responses(
        (status = 201, description = "Where the file is stored", body = QuestionFile),
        (status = 413, description = "The body is longer than 95 MiB: `body_too_large`; or has not arrived within 10 minutes: `body_too_slow`"),
        (status = 422, description = "The file is of no format taken or beyond its bounds, naming `/file`, the root is none of the organisation's, naming `/root`: `invalid_request`"),
        KernelProblems,
        (status = 503, description = "The kernel did not answer, or failed: `kernel_unavailable`; or the database was unavailable, or other files leave no room for this one: `temporarily_unavailable`; the request may be repeated"),
    ),
    security(("staff_session" = ["content:write"]), ("platform_credential" = ["content:write"])),
)]
pub(crate) async fn store(
    State(state): State<ApiState>,
    authenticated: Authenticated,
    key: IdempotencyKey,
    root: Result<Query<RootQuery>, QueryRejection>,
    body: Body,
) -> Result<(StatusCode, Json<QuestionFile>), ApiError> {
    let organization = authenticated.organization();
    let actor = authenticated.actor();
    let root = root?.0.root;
    let client = kernel::authorized(&state, organization, actor, Scope::ContentWrite).await?;
    let _held = room_for(&state, held_length(&body, MAX_VIDEO_BYTES)).await?;
    let file = read_limited(body, MAX_VIDEO_BYTES, MAX_BODY_READ_TIME).await?;
    // Off the asynchronous workers, as hashing large input is.
    let (hashed, of_root) = (file.clone(), root.map(|root| root.to_string()));
    let digest = tokio::task::spawn_blocking(move || {
        fingerprint(
            "store question file",
            &[of_root.unwrap_or_default().as_bytes(), &hashed],
        )
    })
    .await
    .map_err(|error| failed(&error))?;
    let once = key.of(digest);
    if let Some(stored) = once.earlier(state.pool(), organization).await? {
        return answer(&stored);
    }
    let format = Format::of(&file).ok_or_else(|| {
        refused(
            "/file",
            "must be a JPEG or PNG picture, an MP3, M4A, or WAV sound, an MP4 video, or WebVTT \
             captions",
        )
    })?;
    let (called, most) = format.bounds();
    if file.len() > most * MIB {
        let size = file.len().div_ceil(MIB);
        return Err(refused(
            "/file",
            &format!(
                "is {called} of {size} MiB, and at most {most} MiB are taken: make it smaller"
            ),
        ));
    }
    let file = match format {
        Format::Jpeg => made(&state.making_pictures, jpeg_copy, file, "/file").await?,
        Format::Png => made(&state.making_pictures, png_copy, file, "/file").await?,
        Format::Mp3 | Format::M4a | Format::Wav | Format::Mp4 | Format::WebVtt => file,
    };
    let kernel_key = |purpose: &str| once.kernel_key(organization, purpose);
    let root = match root {
        Some(root) => provatia_kernel_client::RootId::from(root.to_string()),
        None => {
            client
                .create_root(&[], &[], &kernel_key("question file root"))
                .await
                .map_err(|error| kernel::failure(&error))?
                .id
        }
    };
    let key = kernel_key("question file");
    let path = own_name(&key, format.extension());
    client
        .create_asset(&root, &path, format.media_type(), file, &key)
        .await
        .map_err(|error| match error.problem().map(|problem| &problem.code) {
            Some(ProblemCode::InvalidRequest) => no_root("/root"),
            Some(ProblemCode::IdempotencyKeyReused) => reused(),
            _ => kernel::failure(&error),
        })?;
    // The kernel holds the file, and nothing else is to be recorded of it.
    let stored = format!("{root}/{path}");
    let mut transaction = organization_transaction(state.pool(), organization).await?;
    let stored = if let Some(earlier) = once.claim(&mut transaction, organization).await? {
        earlier
    } else {
        once.settle(&mut transaction, &stored).await?;
        stored
    };
    transaction.commit().await?;
    answer(&stored)
}

#[utoipa::path(
    get,
    path = "/question-files/{root}/{*path}",
    operation_id = "get_question_file",
    tag = "content",
    summary = "Read a file of a question",
    description = "A file at a path of a root of the item bank, such as a picture a question shows, in its media type.",
    params(
        ("root" = RootId, Path, description = "The root"),
        ("path" = String, Path, description = "The path of the file in the root, with its slashes"),
    ),
    responses(
        (status = 200, description = "The file", content(("*/*")), headers(
            ("X-Content-Type-Options" = String, description = "`nosniff`"),
        )),
        (status = 404, description = "The organisation has no such root, or no file at the path but a document, such as that of a question: `not_found`"),
        KernelProblems,
    ),
    security(("staff_session" = ["content:read"]), ("platform_credential" = ["content:read"])),
)]
pub(crate) async fn get(
    State(state): State<ApiState>,
    authenticated: Authenticated,
    path: Result<Path<(String, String)>, PathRejection>,
) -> Result<Response, ApiError> {
    let Path((root, path)) = path?;
    let root: RootId = from_path(&root)?;
    let organization = authenticated.organization();
    let actor = authenticated.actor();
    let client = kernel::authorized(&state, organization, actor, Scope::ContentRead).await?;
    let nothing = || ApiError::not_found("no file of the item bank is at the path");
    let root = provatia_kernel_client::RootId::from(root.to_string());
    let file = file_at(&client, &root, &path).await?.ok_or_else(nothing)?;
    // A document or a part of one, which no question shows as a file, and
    // whose reading is recorded where the item bank returns it.
    if file.media_type == "application/xml" {
        return Err(nothing());
    }
    let headers = [
        (header::CONTENT_TYPE, file.media_type),
        (header::X_CONTENT_TYPE_OPTIONS, "nosniff".to_owned()),
    ];
    Ok((headers, Body::new(file.body)).into_response())
}

/// Stores in the root of `latest` each file that `written`, a change begun at
/// the place `begun`, names and the root of `begun` holds, such as a picture
/// added before an import stored a later version in a root of its own: at its
/// path, or beside the document where another file is there. Returns the names
/// of the latter, each by the one that `written` has for the file.
///
/// # Errors
///
/// Refuses a file for which other files leave no room, or returns the failure
/// of the kernel.
pub(super) async fn bring_along(
    (state, client, organization, once): (&ApiState, &Client, OrganizationId, &Once),
    (begun, latest): (&Place, &Place),
    written: Written<'_>,
) -> Result<BTreeMap<String, String>, ApiError> {
    let mut renamed = BTreeMap::new();
    if begun.root == latest.root {
        return Ok(renamed);
    }
    let document = written.document(&latest.identifier);
    for (href, [from, to]) in files_named(&document, [begun, latest]) {
        let Some(file) = file_at(client, &begun.root, from.as_str()).await? else {
            continue;
        };
        let body = Body::new(file.body);
        let _held = room_for(state, held_length(&body, MAX_VIDEO_BYTES)).await?;
        let bytes = read_limited(body, MAX_VIDEO_BYTES, MAX_BODY_READ_TIME).await?;
        let bytes = (file.media_type.as_str(), &bytes);
        let key_at = |path: &str| {
            let purpose = format!("question file brought to {}/{path}", latest.root);
            once.kernel_key(organization, &purpose)
        };
        let key = key_at(to.as_str());
        if is_held(client, (&latest.root, to.as_str()), bytes, &key).await? {
            continue;
        }
        let extension = to.as_str().rsplit_once('.');
        let name = own_name(&key, extension.map_or("bin", |(_, extension)| extension));
        // No other request makes the name, so that nothing else is there.
        let path = format!("{}{name}", latest.directory());
        is_held(client, (&latest.root, &path), bytes, &key_at(&path)).await?;
        let fragment = href.find('#').map_or("", |start| &href[start..]);
        renamed.insert(href.clone(), format!("{name}{fragment}"));
    }
    Ok(renamed)
}

/// Whether `path` of `root` holds `bytes`, of the media type beside them,
/// which are stored there under `key` where it holds nothing.
async fn is_held(
    client: &Client,
    (root, path): (&provatia_kernel_client::RootId, &str),
    (media_type, bytes): (&str, &Bytes),
    key: &str,
) -> Result<bool, ApiError> {
    if let Some(held) = file_at(client, root, path).await? {
        let mut held = Body::new(held.body);
        let mut left = &bytes[..];
        while let Some(chunk) = next_chunk(&mut held).await {
            let Some(rest) = left.strip_prefix(&chunk?[..]) else {
                return Ok(false);
            };
            left = rest;
        }
        return Ok(left.is_empty());
    }
    let stored = client.create_asset(root, path, media_type, bytes.clone(), key);
    match stored.await {
        Ok(()) => Ok(true),
        Err(error) if error.is_refused_with(&ProblemCode::PathInUse) => Ok(false),
        Err(error) => Err(kernel::failure(&error)),
    }
}

/// The name of the file stored under `key`, which it is derived from, so that a
/// repeat names the path the first did.
fn own_name(key: &str, extension: &str) -> String {
    let name = fingerprint("path of a question file", &[key.as_bytes()]);
    let name = base16ct::lower::encode_string(&name[..16]);
    format!("file-{name}.{extension}")
}

/// Each file that `document` names, as it does, with its path resolved from
/// each of `places`.
fn files_named(document: &str, places: [&Place; 2]) -> BTreeMap<String, [PackagePath; 2]> {
    let mut named = BTreeMap::new();
    if let Ok(document) = xml::parse(document) {
        visit_asset_references(&document, &mut |_, href| {
            if let [Some(from), Some(to)] = places.map(|place| resolve_href(&place.path, href)) {
                named.insert(href.to_owned(), [from, to]);
            }
        });
    }
    named
}

/// The file at `path` of `root`, or `None` where the kernel holds none there.
async fn file_at(
    client: &Client,
    root: &provatia_kernel_client::RootId,
    path: &str,
) -> Result<Option<Download>, ApiError> {
    match client.get_root_file(root, path).await {
        Ok(file) => Ok(Some(file)),
        Err(error) => match error.problem().map(|problem| &problem.code) {
            Some(ProblemCode::NotFound | ProblemCode::InvalidRequest) => Ok(None),
            _ => Err(kernel::failure(&error)),
        },
    }
}

/// The answer that names the file `stored`, written `<root>/<path>`.
fn answer(stored: &str) -> Result<(StatusCode, Json<QuestionFile>), ApiError> {
    let place = stored
        .split_once('/')
        .and_then(|(root, path)| Some((root.parse().ok()?, path.to_owned())));
    let (root, path) = place.ok_or_else(|| {
        ApiError::internal(
            "an idempotency key holds no file of a question",
            [("resource", json!(stored))],
        )
    })?;
    Ok((StatusCode::CREATED, Json(QuestionFile { root, path })))
}

/// The refusal of `field`, which `detail` says is wrong.
fn refused(field: &str, detail: &str) -> ApiError {
    RequestError::Invalid(vec![InvalidField::new(field, detail)]).into()
}

/// The failure to name the files of a change as [`bring_along`] stored them,
/// for `obstacles`, though it was read before.
#[expect(clippy::needless_pass_by_value, reason = "`map_err` passes it so")]
pub(super) fn not_renamed(obstacles: Vec<Obstacle>) -> ApiError {
    let named: Vec<String> = obstacles.iter().map(ToString::to_string).collect();
    ApiError::internal(
        "a change cannot be read once its files are renamed",
        [("obstacles", json!(named))],
    )
}

/// The failure of the work on a file.
fn failed(error: &tokio::task::JoinError) -> ApiError {
    ApiError::internal(
        "the work on a question's file did not end",
        [("error", json!(log::chain(error)))],
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_is_recognised_by_its_first_bytes() {
        let cases: [(&[u8], Option<Format>); 19] = [
            (b"\xff\xd8\xff\xe0\0\x10JFIF", Some(Format::Jpeg)),
            (b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR", Some(Format::Png)),
            (b"RIFF\x24\0\0\0WAVEfmt ", Some(Format::Wav)),
            (b"\0\0\0\x20ftypM4A \0\0\0\0", Some(Format::M4a)),
            (b"ID3\x04\0\0", Some(Format::Mp3)),
            (b"\xff\xfb\x90\x64", Some(Format::Mp3)),
            (b"\xff\xf3\x40\xc4", Some(Format::Mp3)),
            (b"\0\0\0\x20ftypisom\0\0\0\0", Some(Format::Mp4)),
            (b"\0\0\0\x20ftypmp42\0\0\0\0", Some(Format::Mp4)),
            (
                b"WEBVTT\n\n00:01.000 --> 00:02.000\nMars",
                Some(Format::WebVtt),
            ),
            (b"\xef\xbb\xbfWEBVTT", Some(Format::WebVtt)),
            // AAC frames, a reserved bit rate, another RIFF file, a picture
            // in the container of videos, a text, a drawing that can run a
            // script, and nothing.
            (b"\xff\xf1\x50\x80", None),
            (b"\xff\xfb\xf0\x64", None),
            (b"RIFF\x24\0\0\0WEBPVP8 ", None),
            (b"\0\0\0\x20ftypheic\0\0\0\0", None),
            (b"WEBVTTS", None),
            (b"<svg xmlns=\"http://www.w3.org/2000/svg\">", None),
            (b"GIF89a", None),
            (b"", None),
        ];
        for (bytes, expected) in cases {
            assert_eq!(Format::of(bytes), expected, "{bytes:?}");
        }
    }
}
