//! The hash sources of the scripts the frame of a portable custom
//! interaction runs inline, which a bundle of the player's elements carries
//! in `frame-script-hashes.json` and the content security policy of a page
//! that shows them allows: the frame is a `srcdoc` document, which keeps
//! the policy of the page around it as well as its own.

use std::path::{Path, PathBuf};

use reqwest::Url;
use thiserror::Error;

/// The file of a bundle that holds the hash sources, a JSON array of
/// strings, which the bundle's build writes.
const FILE: &str = "frame-script-hashes.json";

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

/// Reads the hash sources from the bundle in `directory`.
///
/// # Errors
///
/// Returns the file, and why it cannot be read, or that it holds anything but
/// an array of SHA-256 hash sources.
pub async fn read(directory: &Path) -> Result<FrameScriptHashes, FrameScriptsFailure> {
    let file = directory.join(FILE);
    let read = parse(tokio::fs::read(&file).await);
    read.map_err(|error| FrameScriptsFailure { file, error })
}

/// The hash sources that the file `read` holds.
fn parse(read: std::io::Result<Vec<u8>>) -> Result<FrameScriptHashes, FrameScriptsError> {
    let sources: Vec<String> = serde_json::from_slice(&read?)?;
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

/// The file of a bundle that its hash sources cannot be taken from, and why.
#[derive(Debug, Error)]
#[error("{}, which pnpm build writes, cannot be used", file.display())]
pub struct FrameScriptsFailure {
    file: PathBuf,
    #[source]
    error: FrameScriptsError,
}

/// Why no hash sources can be taken from the file of a bundle.
#[derive(Debug, Error)]
pub enum FrameScriptsError {
    /// A read of the file failed.
    #[error("it cannot be read")]
    Read(#[from] std::io::Error),
    /// No JSON array of strings.
    #[error("it is no JSON array of strings")]
    Json(#[from] serde_json::Error),
    /// An empty array, or a string in it that is no SHA-256 hash source.
    #[error("it holds no list of SHA-256 hash sources")]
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

    #[test]
    fn a_file_that_holds_anything_but_hash_sources_gives_none() {
        const HASH: &str = "'sha256-MTNVHnvhlTK7xn5Qnw/i4+ADAoIGxB/RUqyE7FXDPZw='";
        let read = |file: &str| parse(Ok(file.as_bytes().to_vec()));
        let list = read(&format!(r#"["{HASH}","{HASH}"]"#)).expect("a list of hash sources");
        assert_eq!(list.sources(), format!("{HASH} {HASH}"));
        for file in ["[]", &format!(r#"["{HASH}","'unsafe-inline'"]"#)] {
            let refused = read(file).expect_err(file);
            assert!(matches!(refused, FrameScriptsError::NotHashes), "{refused}");
        }
    }

    #[test]
    fn the_asset_route_lies_below_the_kernel_and_ends_no_directive() {
        let route = |kernel: &str| asset_route(&kernel.parse().expect("a URL"));
        assert_eq!(
            route("https://kernel.example.org/"),
            "https://kernel.example.org/v1/assets/"
        );
        assert_eq!(
            route("https://example.org/a;b,c/"),
            "https://example.org/a%3Bb%2Cc/v1/assets/"
        );
    }
}
