//! Response bodies from learning platforms and tools, read up to a limit so
//! that a party sending a body without end cannot exhaust the reader's
//! memory.

use reqwest::Response;

/// The first bytes of a response body.
pub(crate) struct Body {
    /// The bytes read, at most the limit.
    pub(crate) bytes: Vec<u8>,
    /// Whether the body holds more than the limit.
    pub(crate) truncated: bool,
}

/// Reads at most `limit` bytes of `response`'s body.
pub(crate) async fn read(mut response: Response, limit: usize) -> Result<Body, reqwest::Error> {
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await? {
        let room = limit - bytes.len();
        if chunk.len() > room {
            bytes.extend_from_slice(&chunk[..room]);
            return Ok(Body {
                bytes,
                truncated: true,
            });
        }
        bytes.extend_from_slice(&chunk);
    }
    Ok(Body {
        bytes,
        truncated: false,
    })
}
