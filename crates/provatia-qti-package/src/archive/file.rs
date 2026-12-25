//! A file of a package, and how its bytes are held.

use std::io::{self, Cursor, Read};

use bytes::Bytes;
use zip::read::ZipFile;
use zip::{CompressionMethod, ZipArchive};

/// A file of a package. One that compressing made smaller stays compressed
/// in memory, as the package's archive holds it, and is expanded each time
/// its bytes are asked for, so that a package takes the memory of its
/// archive and not of every file it expands to.
#[derive(Debug, Clone)]
pub struct PackagedFile(Held);

/// How the bytes of a [`PackagedFile`] are held.
#[derive(Debug, Clone)]
enum Held {
    /// As they are, or as a slice of the archive that stores them so.
    Expanded(Bytes),
    /// As the entry at `index` of `archive`, which expands to `size` bytes.
    /// A clone of an archive shares its bytes and the list of its entries.
    Compressed {
        archive: ZipArchive<Cursor<Bytes>>,
        index: usize,
        size: u64,
    },
}

impl PackagedFile {
    /// The bytes of the file, those of a compressed one expanded anew at
    /// each call.
    ///
    /// # Panics
    ///
    /// Never: reading the package expanded the entry, whose bytes have not
    /// changed since.
    #[must_use]
    pub fn bytes(&self) -> Bytes {
        match &self.0 {
            Held::Expanded(bytes) => bytes.clone(),
            Held::Compressed {
                archive,
                index,
                size,
            } => {
                let mut expanded = Vec::with_capacity(usize::try_from(*size).unwrap_or_default());
                archive
                    .clone()
                    .by_index(*index)
                    .map_err(io::Error::from)
                    .and_then(|mut entry| entry.read_to_end(&mut expanded))
                    .expect("an entry that was read once is read again");
                Bytes::from(expanded)
            }
        }
    }

    /// The first `length` bytes of the file, or all it has.
    #[must_use]
    pub fn head(&self, length: usize) -> Bytes {
        let mut head = Bytes::new();
        // The error of the first chunk ends the reading.
        let _ = self.read_chunks(length, |chunk| {
            head = chunk;
            Err(io::ErrorKind::Interrupted.into())
        });
        head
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
        mut each: impl FnMut(Bytes) -> io::Result<()>,
    ) -> io::Result<()> {
        match &self.0 {
            Held::Expanded(bytes) => {
                let mut rest = bytes.clone();
                while !rest.is_empty() {
                    each(rest.split_to(length.min(rest.len())))?;
                }
                Ok(())
            }
            Held::Compressed { archive, index, .. } => {
                let mut archive = archive.clone();
                let mut entry = archive.by_index(*index).map_err(io::Error::from)?;
                let limit = u64::try_from(length).unwrap_or(u64::MAX);
                loop {
                    let mut chunk = Vec::with_capacity(length);
                    entry.by_ref().take(limit).read_to_end(&mut chunk)?;
                    if chunk.is_empty() {
                        return Ok(());
                    }
                    each(Bytes::from(chunk))?;
                }
            }
        }
    }

    /// The length of the file's bytes, of which none is expanded.
    #[must_use]
    pub fn size(&self) -> u64 {
        match &self.0 {
            // A length beyond `u64` cannot be held in memory.
            Held::Expanded(bytes) => u64::try_from(bytes.len()).unwrap_or(u64::MAX),
            Held::Compressed { size, .. } => *size,
        }
    }
}

impl From<Bytes> for PackagedFile {
    fn from(bytes: Bytes) -> Self {
        Self(Held::Expanded(bytes))
    }
}

/// The file that `entry` holds, the entry at `index` of `archive`, whose
/// bytes are `bytes`, or `None` when it expands beyond `limit` bytes. The
/// entry is expanded once, and what it expands to is dropped, to learn its
/// size and to check it against its CRC-32. One that its compressed form is
/// no smaller than is held expanded, so that what its bytes cost each time
/// they are asked for never passes their number.
pub(super) fn read(
    (archive, bytes): (&ZipArchive<Cursor<Bytes>>, &Bytes),
    index: usize,
    entry: &mut ZipFile<'_, Cursor<Bytes>>,
    limit: u64,
) -> io::Result<Option<PackagedFile>> {
    // One byte past the limit shows that the entry exceeds it without
    // expanding any further.
    let size = io::copy(
        &mut entry.by_ref().take(limit.saturating_add(1)),
        &mut io::sink(),
    )?;
    if size > limit {
        return Ok(None);
    }
    let stored_at = entry
        .data_start()
        .filter(|_| entry.compression() == CompressionMethod::Stored);
    let Some(start) = stored_at else {
        let file = PackagedFile(Held::Compressed {
            archive: archive.clone(),
            index,
            size,
        });
        return Ok(Some(if entry.compressed_size() >= size {
            PackagedFile::from(file.bytes())
        } else {
            file
        }));
    };
    // An offset or size beyond `usize` lies outside the archive in memory,
    // the error returned below.
    usize::try_from(start)
        .ok()
        .zip(usize::try_from(size).ok())
        .and_then(|(start, size)| bytes.get(start..start.checked_add(size)?))
        .map(|data| Some(PackagedFile::from(bytes.slice_ref(data))))
        .ok_or_else(|| io::Error::other("the entry's data lies outside the archive"))
}
