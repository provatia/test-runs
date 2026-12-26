//! A file of a package, and how its bytes are held.

use std::io::{self, Cursor, Read};
use std::iter;

use bytes::Bytes;
use flate2::bufread::DeflateDecoder;
use zip::CompressionMethod;
use zip::read::ZipFile;

/// A file of a package, held as the package's archive holds it: one that is
/// compressed there is expanded each time its bytes are asked for, so that a
/// package takes the memory of its archive and not of every file it expands
/// to.
#[derive(Debug, Clone)]
pub struct PackagedFile {
    /// The bytes of the file, or what DEFLATE made of them.
    held: Bytes,
    /// The number of the file's bytes, if `held` is what DEFLATE made.
    expands_to: Option<u64>,
}

impl PackagedFile {
    /// The bytes of the file, those of a compressed one expanded anew at
    /// each call.
    #[must_use]
    pub fn bytes(&self) -> Bytes {
        self.head(usize::try_from(self.size()).unwrap_or(usize::MAX))
    }

    /// The first `length` bytes of the file, or all it has.
    #[must_use]
    pub fn head(&self, length: usize) -> Bytes {
        self.chunks(length).next().unwrap_or_default()
    }

    /// Gives `each` the bytes of the file in order, `length` at a time, which
    /// a compressed one is expanded to as it goes, so that no more of it is
    /// held at once.
    ///
    /// # Errors
    ///
    /// Returns the first error of `each`, which ends the reading.
    pub fn read_chunks(
        &self,
        length: usize,
        each: impl FnMut(Bytes) -> io::Result<()>,
    ) -> io::Result<()> {
        self.chunks(length).try_for_each(each)
    }

    /// The bytes of the file in order, `length` at a time, expanded as they
    /// are asked for.
    pub(super) fn chunks(&self, length: usize) -> impl Iterator<Item = Bytes> {
        let mut rest = self.held.clone();
        let mut expanding = self.expands_to.map(|size| {
            let most = usize::try_from(size).map_or(length, |size| length.min(size));
            (DeflateDecoder::new(self.held.as_ref()), most)
        });
        iter::from_fn(move || {
            let chunk = if let Some((decoder, most)) = &mut expanding {
                let mut chunk = Vec::with_capacity(*most);
                decoder
                    .take(u64::try_from(*most).unwrap_or(u64::MAX))
                    .read_to_end(&mut chunk)
                    .expect("a file that was expanded once expands again");
                Bytes::from(chunk)
            } else {
                rest.split_to(length.min(rest.len()))
            };
            (!chunk.is_empty()).then_some(chunk)
        })
    }

    /// The length of the file's bytes, of which none is expanded.
    #[must_use]
    pub fn size(&self) -> u64 {
        // A length beyond `u64` cannot be held in memory.
        self.expands_to
            .unwrap_or_else(|| u64::try_from(self.held.len()).unwrap_or(u64::MAX))
    }
}

impl From<Bytes> for PackagedFile {
    fn from(bytes: Bytes) -> Self {
        Self {
            held: bytes,
            expands_to: None,
        }
    }
}

/// The file that `entry` of `archive` holds, or `None` when it expands beyond
/// `limit` bytes. The entry is expanded once, and what it expands to is
/// dropped, to learn its size and to check it against its CRC-32, and counted
/// in `expanded`, whether it can be read or not.
pub(super) fn read(
    archive: &Bytes,
    entry: &mut ZipFile<'_, Cursor<Bytes>>,
    limit: u64,
    expanded: &mut u64,
) -> io::Result<Option<PackagedFile>> {
    // One byte past the limit shows that the entry exceeds it without
    // expanding any further.
    let most = limit.saturating_add(1);
    let mut within = entry.by_ref().take(most);
    let read = io::copy(&mut within, &mut io::sink());
    *expanded = expanded.saturating_add(most - within.limit());
    let size = read?;
    if size > limit {
        return Ok(None);
    }
    let start = entry.data_start().unwrap_or(u64::MAX);
    let end = start.saturating_add(entry.compressed_size());
    let held = usize::try_from(start)
        .ok()
        .zip(usize::try_from(end).ok())
        .and_then(|(start, end)| archive.get(start..end))
        .map(|data| archive.slice_ref(data))
        .ok_or_else(|| io::Error::other("the entry's data lies outside the archive"))?;
    let file = PackagedFile {
        held,
        expands_to: match entry.compression() {
            CompressionMethod::Stored => None,
            CompressionMethod::Deflated => Some(size),
            _ => return Err(io::ErrorKind::Unsupported.into()),
        },
    };
    // Each inclusion of a file expands it again and counts the bytes it
    // expands to, so reading its compressed form may not cost many times more.
    let costly = entry.compressed_size() > size.saturating_mul(2);
    Ok(Some(if costly { file.bytes().into() } else { file }))
}
