//! A ZIP archive that is sent as it is written, a file at a time.

use std::error::Error;
use std::io::{self, Write};
use std::mem;
use std::sync::{Arc, Mutex, PoisonError};

use axum::body::Body;
use futures_util::{Stream, StreamExt, TryStreamExt, stream};
use provatia_service::transactions::unless_server_gone;
use serde_json::json;
use zip::write::{SimpleFileOptions, StreamWriter};
use zip::{CompressionMethod, ZipWriter};

use crate::api::problem::ApiError;

/// The archive of `files`, each a name with what it holds, as the body of an
/// answer. The first is read before the answer begins, so that a kernel that
/// serves no request is answered with its problem; a later failure ends the
/// answer before the directory of the archive.
///
/// # Errors
///
/// Returns the failure to read the first file, or to write it.
pub(crate) async fn archive(
    files: impl Stream<Item = Result<(String, Vec<u8>), ApiError>> + Send + 'static,
) -> Result<Body, ApiError> {
    let writing = Some((Zip::default(), Box::pin(files)));
    let mut parts = Box::pin(stream::try_unfold(writing, async |writing| {
        let Some((zip, mut files)) = writing else {
            return Ok(None);
        };
        let file = files.try_next().await?;
        // A long file takes a while to compress.
        let written = tokio::task::spawn_blocking(move || match file {
            Some((name, content)) => zip
                .with(&name, &content)
                .map(|(zip, part)| (Some(zip), part)),
            None => zip.finished().map(|end| (None, end)),
        });
        let (zip, part) = written
            .await
            .map_err(io::Error::other)
            .flatten()
            .map_err(|error| {
                ApiError::internal(
                    "an archive could not be written",
                    [("error", json!(error.to_string()))],
                )
            })?;
        Ok::<_, ApiError>(Some((part, zip.map(|zip| (zip, files)))))
    }));
    let first = parts.try_next().await?.unwrap_or_default();
    let first = stream::once(async { Ok::<_, Box<dyn Error + Send + Sync>>(first) });
    let rest = stream::unfold(Some(parts), async |parts| {
        let mut parts = parts?;
        match unless_server_gone(parts.try_next()).await {
            Ok(part) => part.map(|part| (Ok(part), Some(parts))),
            Err(_) => Some((Err("the archive ends before its last file".into()), None)),
        }
    });
    Ok(Body::from_stream(first.chain(rest)))
}

/// A ZIP archive whose bytes are taken as they are written.
struct Zip {
    writer: ZipWriter<StreamWriter<Written>>,
    written: Written,
}

impl Default for Zip {
    fn default() -> Self {
        let written = Written::default();
        Self {
            writer: ZipWriter::new_stream(written.clone()),
            written,
        }
    }
}

impl Zip {
    /// The archive with the file `name`, which holds `content`, and the bytes
    /// it adds.
    fn with(mut self, name: &str, content: &[u8]) -> io::Result<(Self, Vec<u8>)> {
        let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
        self.writer.start_file(name, options)?;
        self.writer.write_all(content)?;
        self.writer.flush()?;
        let part = self.written.take();
        Ok((self, part))
    }

    /// The last bytes of the archive, its directory among them.
    fn finished(self) -> io::Result<Vec<u8>> {
        self.writer.finish()?;
        Ok(self.written.take())
    }
}

/// The bytes written and not taken yet.
#[derive(Clone, Default)]
struct Written(Arc<Mutex<Vec<u8>>>);

impl Written {
    fn take(&self) -> Vec<u8> {
        mem::take(&mut *self.0.lock().unwrap_or_else(PoisonError::into_inner))
    }
}

impl Write for Written {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        let mut written = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        written.write(bytes)
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use axum::body::to_bytes;

    use super::*;
    use crate::api::problem::Code;

    /// Whoever takes it knows that it is not whole.
    #[tokio::test]
    async fn an_archive_one_of_whose_files_cannot_be_read_is_broken_off() {
        let files = stream::iter([
            Ok(("first.xml".to_owned(), b"<qti-assessment-item/>".to_vec())),
            Err(ApiError::new(Code::TemporarilyUnavailable, "no kernel")),
        ]);

        let archive = archive(files).await.expect("the first file is read");

        let read = to_bytes(archive, usize::MAX).await;
        assert!(read.is_err(), "{read:?}");
    }
}
