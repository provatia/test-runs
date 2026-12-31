//! The ZIP archive of a package: its entries read as files by package path,
//! within limits on how far they expand, and files written as its entries.

mod file;

pub use file::PackagedFile;

use std::collections::BTreeMap;
use std::error::Error;
use std::io::{Cursor, Write};

use bytes::Bytes;
use zip::result::ZipResult;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

use crate::path::{self, PackagePath};
use crate::rejection::{PackageFailure, Rejections};

/// The signature that begins the central directory header of an entry
/// (PKWARE APPNOTE, version 6.3.10, section 4.3.12).
const ENTRY_SIGNATURE: &[u8; 4] = b"PK\x01\x02";

/// The bytes of a file that [`pack`] writes at a time.
const WRITTEN_CHUNK_BYTES: usize = 64 * 1024;

/// How far a package may expand when it is read. The limit on one file
/// bounds the memory that expanding it takes, the limit on a package the
/// work of expanding every file, and the limit on memory what is held of
/// its documents once they are parsed, up to hundreds of times their text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    /// The maximum size of one file, uncompressed, in bytes.
    pub file_bytes: u64,
    /// The maximum size of all files together, uncompressed, in bytes, each
    /// section document counted again for each test that includes it
    /// ([`Package::read`](crate::Package::read)).
    pub package_bytes: u64,
    /// The maximum number of entries in the archive: files, directories,
    /// and links, and those of an archive it stores uncompressed.
    pub entries: usize,
    /// The maximum memory for the package's documents, in bytes, beside the
    /// archive: what is held of every document, and what reading the largest
    /// takes. It is estimated from the text of each document, at no less
    /// than it takes, before the document is parsed.
    pub document_memory_bytes: u64,
}

impl Limits {
    /// No limit, for what was read within limits before.
    pub(crate) const NONE: Self = Self {
        file_bytes: u64::MAX,
        package_bytes: u64::MAX,
        entries: usize::MAX,
        document_memory_bytes: u64::MAX,
    };
}

impl Default for Limits {
    /// The limits `qti/content-packages` sets unless the caller sets others
    /// ("Archive limits", "Limit on all files", and "Memory for the
    /// documents"): 100 MB a file, 500 MB a package, 65,535 entries,
    /// the maximum a ZIP archive holds without the ZIP64 extension, and 1 GB
    /// of memory for documents.
    fn default() -> Self {
        Self {
            file_bytes: 100_000_000,
            package_bytes: 500_000_000,
            entries: 65_535,
            document_memory_bytes: 1_000_000_000,
        }
    }
}

/// Reads the entries of a ZIP archive by package path, rejecting every entry
/// that cannot be a file of the package. A directory entry holds no file,
/// but is rejected too when its path leaves the package. Reading stops at an
/// archive that cannot be read or holds more entries than `limits` allow,
/// and at an entry that expands beyond `limits`.
pub(crate) fn unpack(
    archive: &Bytes,
    limits: Limits,
) -> Result<BTreeMap<PackagePath, PackagedFile>, Rejections> {
    let unreadable = |cause: Box<dyn Error + Send + Sync>| {
        Rejections::one(None, PackageFailure::UnreadableArchive { cause })
    };
    // `ZipArchive::new` keeps a record of every entry, which takes up to
    // nine times the bytes the entry adds to the archive, so the limit is
    // checked before it runs. The signature begins the header of each.
    let headers = archive
        .windows(ENTRY_SIGNATURE.len())
        .filter(|window| *window == ENTRY_SIGNATURE)
        .count();
    if headers > limits.entries {
        return Err(Rejections::one(
            None,
            PackageFailure::TooManyEntries {
                limit: limits.entries,
            },
        ));
    }
    let mut zip = ZipArchive::new(Cursor::new(archive.clone()))
        .map_err(|error| unreadable(Box::new(error)))?;
    // `ZipArchive` keeps the last of the entries of one name alone.
    if zip.has_duplicate_names() {
        return Err(unreadable("two of its entries have one name".into()));
    }
    // Entries that share data would each expand it again, so that the work
    // of expanding them would pass any multiple of the archive's size.
    if zip
        .has_overlapping_files()
        .map_err(|error| unreadable(Box::new(error)))?
    {
        return Err(unreadable("two of its entries share data".into()));
    }
    // An entry that is read borrows `zip`. A clone shares its list of entries.
    let listed = zip.clone();
    let mut files = BTreeMap::new();
    let mut names = BTreeMap::new();
    let mut rejections = Rejections::new();
    let mut expanded: u64 = 0;
    for (index, name) in listed.file_names().enumerate() {
        let name = name.map_err(|error| unreadable(Box::new(error)))?;
        let mut entry = match zip.by_index(index) {
            Ok(entry) => entry,
            Err(error) => {
                rejections.push(Some(&name), unreadable_entry(error));
                continue;
            }
        };
        if entry.is_symlink() {
            rejections.push(Some(&name), PackageFailure::SymbolicLink);
            continue;
        }
        if path::is_unportable(&name) {
            rejections.push(Some(&name), PackageFailure::UnportableName);
            continue;
        }
        if entry.is_dir() {
            if !path::is_inside_package(&name) {
                rejections.push(Some(&name), PackageFailure::OutsidePackage);
            }
            continue;
        }
        let Some(path) = path::package_path(&name) else {
            rejections.push(Some(&name), PackageFailure::OutsidePackage);
            continue;
        };
        if let Some(earlier) = names.get(&path) {
            rejections.push(
                Some(&name),
                PackageFailure::DuplicatePath {
                    earlier: String::clone(earlier),
                },
            );
            continue;
        }
        let remaining = limits.package_bytes.saturating_sub(expanded);
        let limit = limits.file_bytes.min(remaining);
        let file = match file::read(archive, &mut entry, limit, &mut expanded) {
            Ok(Some(file)) => file,
            Ok(None) => {
                rejections.push(Some(&name), beyond(limits, remaining));
                return Err(rejections);
            }
            Err(error) => {
                rejections.push(Some(&name), unreadable_entry(error));
                continue;
            }
        };
        names.insert(path.clone(), name.into_owned());
        files.insert(path, file);
    }
    if rejections.is_empty() {
        Ok(files)
    } else {
        Err(rejections)
    }
}

fn unreadable_entry(cause: impl Error + Send + Sync + 'static) -> PackageFailure {
    PackageFailure::UnreadableEntry {
        cause: Box::new(cause),
    }
}

/// The failure of a file that passes the smaller of the limit on one file
/// and the `remaining` bytes of the limit on a package.
fn beyond(limits: Limits, remaining: u64) -> PackageFailure {
    if limits.file_bytes <= remaining {
        PackageFailure::FileTooLarge {
            limit_bytes: limits.file_bytes,
        }
    } else {
        PackageFailure::PackageTooLarge {
            limit_bytes: limits.package_bytes,
        }
    }
}

/// The ZIP archive of `files`, each a package path and the file there, in
/// their order. A file is written a part at a time, so that writing holds no
/// more of it than reading did.
pub(crate) fn pack<'f>(
    files: impl IntoIterator<Item = (&'f str, &'f PackagedFile)>,
) -> ZipResult<Bytes> {
    let deflated = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    for (path, file) in files {
        let large = u32::try_from(file.size()).is_err();
        writer.start_file(path, deflated.large_file(large))?;
        for chunk in file.chunks(WRITTEN_CHUNK_BYTES) {
            writer.write_all(&chunk)?;
        }
    }
    Ok(Bytes::from(writer.finish()?.into_inner()))
}
