//! The rules that a file of a package keeps by itself, whatever else the
//! package holds.

use provatia_qti::xml::Element;

use super::BYTE_ORDER_MARK;
use super::stylesheet;
use crate::archive::PackagedFile;
use crate::rejection::{PackageError, PackageFailure, Rejections};

/// What an HTTP Live Streaming playlist begins with (RFC 8216, section
/// 4.3.1.1).
const PLAYLIST: &[u8] = b"#EXTM3U";

/// Checks that a package may hold `file` at `path`, for a caller that takes
/// files one by one and writes a package of them later. Of a file whose name
/// does not end in `.css`, the first ten bytes are enough.
///
/// ```
/// use bytes::Bytes;
/// use provatia_qti_package::{PackagedFile, check_file};
///
/// let css = Bytes::from_static(b"@import '//other.example/a.css';");
/// let error = check_file("planets.css", &PackagedFile::from(css)).expect_err("a URL is absolute");
/// assert_eq!(
///     error.to_string(),
///     "planets.css: //other.example/a.css is an absolute URL, and every asset is a file of the package"
/// );
/// ```
///
/// # Errors
///
/// Returns that the file is a playlist, and what is wrong with a stylesheet:
/// that it is too large or not in UTF-8, or each of its URLs by which a browser
/// may load from another host.
pub fn check_file(path: &str, file: &PackagedFile) -> Result<(), PackageError> {
    let mut rejections = Rejections::new();
    reject_file(path, file, &mut rejections, |_| {});
    outcome(rejections)
}

/// Checks that a package may hold the document at `path` whose element is
/// `root`, for a caller that takes documents one by one: that no style in
/// content it keeps as written loads from another host.
///
/// # Errors
///
/// Returns each URL at fault.
pub fn check_styles(path: &str, root: &Element) -> Result<(), PackageError> {
    let mut rejections = Rejections::new();
    stylesheet::check_styles(root, &mut |failure| rejections.push(Some(path), failure));
    outcome(rejections)
}

/// `rejections` as an error, if there are any.
fn outcome(rejections: Rejections) -> Result<(), PackageError> {
    if rejections.is_empty() {
        Ok(())
    } else {
        Err(rejections.into())
    }
}

/// Whether the file at `path` is a stylesheet, whose name ends in `.css`.
pub(super) fn is_stylesheet(path: &str) -> bool {
    has_extension(path, "css")
}

/// Whether the name of the file at `path` ends in `extension`, in any case.
fn has_extension(path: &str, extension: &str) -> bool {
    path.rsplit_once('.')
        .is_some_and(|(_, written)| written.eq_ignore_ascii_case(extension))
}

/// Records in `rejections` each rule of [`check_file`] that `file`, at `path`,
/// breaks, and passes to `named` each URL by which a stylesheet names a file.
pub(super) fn reject_file(
    path: &str,
    file: &PackagedFile,
    rejections: &mut Rejections,
    mut named: impl FnMut(&str),
) {
    let mut reject = |failure| rejections.push(Some(path), failure);
    let head = file.head(BYTE_ORDER_MARK.len() + PLAYLIST.len());
    let text = head.strip_prefix(BYTE_ORDER_MARK).unwrap_or(&head);
    // Chromium plays a file that begins as one, whatever its name and media
    // type, and WebKit one so named, whatever it begins with, or one a `type`
    // calls so, a byte order mark before it.
    if text.starts_with(PLAYLIST) || has_extension(path, "m3u8") || has_extension(path, "m3u") {
        reject(PackageFailure::Playlist);
    }
    if is_stylesheet(path) {
        stylesheet::read(file, |url| match url {
            Ok(url) => named(url),
            Err(failure) => reject(failure),
        });
    }
}
