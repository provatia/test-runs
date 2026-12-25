//! The hash sources of the scripts the frame of a portable custom
//! interaction runs inline, which a bundle of the player's elements carries
//! in `frame-script-hashes.json` and the content security policy of a page
//! that shows them allows: the frame is a `srcdoc` document, which keeps
//! the policy of the page around it as well as its own.

use std::path::Path;

use reqwest::Url;
use thiserror::Error;

/// The file of a bundle that holds the hash sources, a JSON array of
/// strings, which the bundle's build writes.
const FILE: &str = "frame-script-hashes.json";

/// The longest file read, in bytes: a few hash sources, each of 53
/// characters.
const MAX_FILE_BYTES: u64 = 4096;

/// The hash sources of the frame's inline scripts, each `'sha256-<base64>'`
/// (Content Security Policy Level 3, section 2.3.1), checked to be so.
#[derive(Debug)]
pub struct FrameScriptHashes(Vec<String>);

impl FrameScriptHashes {
    /// The hash sources, separated by spaces, as a source list writes them.
    #[must_use]
    pub fn sources(&self) -> String {
        self.0.join(" ")
    }
}

/// Reads the hash sources from the bundle in `directory`, off the
/// asynchronous runtime's workers, since file reads block.
///
/// # Errors
///
/// Returns why the file cannot be read, is longer than `MAX_FILE_BYTES`,
/// or holds anything but an array of SHA-256 hash sources.
pub async fn read(directory: &Path) -> Result<FrameScriptHashes, FrameScriptsError> {
    let path = directory.join(FILE);
    let bytes = tokio::task::spawn_blocking(move || {
        let length = std::fs::metadata(&path)?.len();
        if length > MAX_FILE_BYTES {
            return Ok(None);
        }
        std::fs::read(&path).map(Some)
    })
    .await
    .unwrap_or_else(|error| std::panic::resume_unwind(error.into_panic()))
    .map_err(FrameScriptsError::Read)?
    .ok_or(FrameScriptsError::TooLong)?;
    let sources: Vec<String> = serde_json::from_slice(&bytes).map_err(FrameScriptsError::Json)?;
    if sources.is_empty() || !sources.iter().all(|source| is_sha256_source(source)) {
        return Err(FrameScriptsError::NotHashes);
    }
    Ok(FrameScriptHashes(sources))
}

/// The kernel's asset route, below the kernel's base URL `kernel`, as a
/// source expression of a content security policy, whose path has `;` and
/// `,` percent-encoded (Content Security Policy Level 3, section 2.3.1):
/// every delivery's asset prefix lies below it, while a page outlives the
/// grant in any one of them. A page that shows the player's elements
/// allows the frame of a portable custom interaction to load from it.
///
/// # Panics
///
/// Never: a relative path joins any `http://` or `https://` base URL.
#[must_use]
pub fn asset_route(kernel: &Url) -> String {
    let route = kernel
        .join("v1/assets/")
        .expect("a relative path joins any http:// or https:// base URL");
    route.as_str().replace(';', "%3B").replace(',', "%2C")
}

/// The hash sources of a bundle, its `frame-script-hashes.json`, cannot be
/// read.
#[derive(Debug, Error)]
pub enum FrameScriptsError {
    /// A read of the file failed.
    #[error("the bundle's {} cannot be read", FILE)]
    Read(#[source] std::io::Error),
    /// Longer than `MAX_FILE_BYTES`.
    #[error("the bundle's {} is longer than {} bytes", FILE, MAX_FILE_BYTES)]
    TooLong,
    /// No JSON array of strings.
    #[error("the bundle's {} is no JSON array of strings", FILE)]
    Json(#[source] serde_json::Error),
    /// An empty array, or a string in it that is no SHA-256 hash source.
    #[error("the bundle's {} holds no list of SHA-256 hash sources", FILE)]
    NotHashes,
}

/// Whether `source` is a SHA-256 hash source: `'sha256-`, the 44
/// characters of a 32-byte digest in base64, ending in one `=`, and `'`.
fn is_sha256_source(source: &str) -> bool {
    source
        .strip_prefix("'sha256-")
        .and_then(|rest| rest.strip_suffix("='"))
        .is_some_and(|digest| {
            digest.len() == 43
                && digest
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || byte == b'+' || byte == b'/')
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sha256_hash_source_is_recognized_and_anything_else_is_not() {
        let digest = "MTNVHnvhlTK7xn5Qnw/i4+ADAoIGxB/RUqyE7FXDPZw";
        assert!(is_sha256_source(&format!("'sha256-{digest}='")));
        for source in [
            format!("sha256-{digest}="),
            format!("'sha384-{digest}='"),
            format!("'sha256-{digest}'"),
            format!("'sha256-{digest};='"),
            "'unsafe-inline'".to_owned(),
        ] {
            assert!(!is_sha256_source(&source), "{source}");
        }
    }
}
