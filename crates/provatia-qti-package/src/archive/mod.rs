//! The ZIP archive of a package: its entries read as files by package path,
//! within limits on how far they expand.

mod file;

pub use file::PackagedFile;

use std::collections::BTreeMap;
use std::error::Error;
use std::io::Cursor;

use bytes::Bytes;
use zip::ZipArchive;

use crate::manifest::MANIFEST;
use crate::path::{self, PackagePath};
use crate::rejection::{PackageFailure, Rejections};

/// The signature that begins the central directory header of an entry
/// (PKWARE APPNOTE, version 6.3.10, section 4.3.12).
const ENTRY_SIGNATURE: &[u8; 4] = b"PK\x01\x02";

/// How far a package may expand when it is read. The limit on one file
/// bounds the memory that expanding it takes, the limit on a package the
/// work of expanding every file, and the limit on memory what is held of
/// its documents once they are parsed, up to hundreds of times their text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    /// The maximum size of one file, uncompressed, in bytes.
    pub file_bytes: u64,
    /// The maximum size of all files together, uncompressed, in bytes, and
    /// of what reading the package's documents expands again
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
    // Each file holds the archive, of which an entry read borrows `zip`.
    let shared = zip.clone();
    let mut files = BTreeMap::new();
    let mut names: BTreeMap<PackagePath, String> = BTreeMap::new();
    let mut rejections = Rejections::new();
    let mut expanded: u64 = 0;
    for index in 0..zip.len() {
        let unreadable =
            |cause: Box<dyn Error + Send + Sync>| PackageFailure::UnreadableEntry { index, cause };
        let mut entry = match zip.by_index(index) {
            Ok(entry) => entry,
            Err(error) => {
                rejections.push(None, unreadable(Box::new(error)));
                continue;
            }
        };
        let name = match entry.name() {
            Ok(name) => name.into_owned(),
            Err(error) => {
                rejections.push(None, unreadable(Box::new(error)));
                continue;
            }
        };
        if entry.is_symlink() {
            rejections.push(Some(name.as_str()), PackageFailure::SymbolicLink);
            continue;
        }
        if path::is_unportable(&name) {
            rejections.push(Some(name.as_str()), PackageFailure::UnportableName);
            continue;
        }
        if entry.is_dir() {
            if !path::is_inside_package(&name) {
                rejections.push(Some(name.as_str()), PackageFailure::OutsidePackage);
            }
            continue;
        }
        let Some(path) = path::package_path(&name) else {
            rejections.push(Some(name.as_str()), PackageFailure::OutsidePackage);
            continue;
        };
        if let Some(earlier) = names.get(&path) {
            rejections.push(
                Some(name.as_str()),
                PackageFailure::DuplicatePath {
                    earlier: earlier.clone(),
                },
            );
            continue;
        }
        let remaining = limits.package_bytes.saturating_sub(expanded);
        let limit = limits.file_bytes.min(remaining);
        let file = match file::read((&shared, archive), index, &mut entry, limit) {
            Ok(Some(file)) => file,
            Ok(None) => {
                rejections.push(Some(name.as_str()), beyond(limits, remaining));
                return Err(rejections);
            }
            Err(error) => {
                rejections.push(Some(name.as_str()), unreadable(Box::new(error)));
                continue;
            }
        };
        expanded += file.size();
        names.insert(path.clone(), name);
        files.insert(path, file);
    }
    if rejections.is_empty() {
        Ok(files)
    } else {
        Err(rejections)
    }
}

/// Checks that `files` and `manifest`, the files and the manifest of a
/// package built, would be read within `limits`: no more files than entries,
/// none larger than one file may be, and together, with the `expanded_again`
/// bytes that reading the package expands again, no larger than a package
/// may be, rejecting each file beyond a limit.
pub(crate) fn check(
    files: &BTreeMap<PackagePath, PackagedFile>,
    manifest: &str,
    expanded_again: u64,
    limits: Limits,
) -> Result<(), Rejections> {
    let mut rejections = Rejections::new();
    if files.len().saturating_add(1) > limits.entries {
        rejections.push(
            None,
            PackageFailure::TooManyEntries {
                limit: limits.entries,
            },
        );
    }
    let manifest = std::iter::once((MANIFEST, u64::try_from(manifest.len()).unwrap_or(u64::MAX)));
    let sizes = files
        .iter()
        .map(|(path, file)| (path.as_str(), file.size()));
    let mut expanded = expanded_again;
    for (file, size) in manifest.chain(sizes) {
        let remaining = limits.package_bytes.saturating_sub(expanded);
        if size > limits.file_bytes.min(remaining) {
            rejections.push(Some(file), beyond(limits, remaining));
        }
        expanded = expanded.saturating_add(size);
    }
    if rejections.is_empty() {
        Ok(())
    } else {
        Err(rejections)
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
