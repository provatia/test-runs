//! The planets package, `content/planets`, as the tests of several
//! crates read it, and the other packages of `content/` read whole. A file
//! is named by its path in its package: its path under the package's
//! directory, with `/` between segments.

use std::io::{Cursor, Read, Write};
use std::path::{Path, PathBuf};

use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

/// The files of the planets package, each its path and its bytes, in order of
/// path.
///
/// # Panics
///
/// Panics if a file of the package cannot be read.
#[must_use]
pub fn files() -> Vec<(String, Vec<u8>)> {
    package_files("planets")
}

/// The files of the package `content/<package>`, each its path and its
/// bytes, in order of path.
///
/// # Panics
///
/// Panics if a file of the package cannot be read.
#[must_use]
pub fn package_files(package: &str) -> Vec<(String, Vec<u8>)> {
    files_under(&content().join(package))
}

/// The files under `root`, a package's directory, each its path below it
/// and its bytes, in order of path.
///
/// # Panics
///
/// Panics if a file cannot be read.
#[must_use]
pub fn files_under(root: &Path) -> Vec<(String, Vec<u8>)> {
    let mut files = Vec::new();
    let mut directories = vec![root.to_path_buf()];
    while let Some(directory) = directories.pop() {
        for entry in std::fs::read_dir(&directory).expect("the package directory reads") {
            let path = entry.expect("the directory entry reads").path();
            if path.is_dir() {
                directories.push(path);
            } else {
                let name = path
                    .strip_prefix(root)
                    .expect("the file is in the package")
                    .to_string_lossy()
                    .replace('\\', "/");
                files.push((name, std::fs::read(&path).expect("the file reads")));
            }
        }
    }
    files.sort();
    files
}

/// The bytes of the file at `path`.
///
/// # Panics
///
/// Panics if the package has no file at `path`.
#[must_use]
pub fn file(path: &str) -> Vec<u8> {
    let path = root().join(path);
    std::fs::read(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

/// The files of the package, with `old` replaced by `new` in the text of
/// the file at `path`.
///
/// # Panics
///
/// Panics if the file at `path` is not UTF-8 or does not contain `old`.
#[must_use]
pub fn edited(path: &str, old: &str, new: &str) -> Vec<(String, Vec<u8>)> {
    files()
        .into_iter()
        .map(|(name, bytes)| {
            if name == path {
                let text = String::from_utf8(bytes).expect("the file is UTF-8");
                assert!(text.contains(old), "{path} contains {old}");
                (name, text.replace(old, new).into_bytes())
            } else {
                (name, bytes)
            }
        })
        .collect()
}

/// `files`, those of a package, with a comment behind the root element of each
/// XML file but the manifest, so that an import where the package is held
/// stores a version of each document.
#[must_use]
pub fn revised(mut files: Vec<(String, Vec<u8>)>) -> Vec<(String, Vec<u8>)> {
    for (path, bytes) in &mut files {
        let is_xml = Path::new(path).extension().is_some_and(|it| it == "xml");
        if is_xml && path != "imsmanifest.xml" {
            bytes.extend_from_slice(b"<!-- Revised. -->");
        }
    }
    files
}

/// A ZIP archive of `files`, each a path and its bytes, compressed with
/// Deflate, in the order given.
///
/// # Panics
///
/// Panics if the archive cannot be written.
#[must_use]
pub fn archive(files: &[(String, Vec<u8>)]) -> Vec<u8> {
    let deflated = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    writer(files, deflated)
        .finish()
        .expect("the archive is written")
        .into_inner()
}

/// The files of `archive`, a ZIP archive, each a path and its bytes, in the
/// order it holds them.
///
/// # Panics
///
/// Panics if the archive or an entry cannot be read.
#[must_use]
pub fn unpacked(archive: &[u8]) -> Vec<(String, Vec<u8>)> {
    let mut archive = ZipArchive::new(Cursor::new(archive)).expect("the archive is read");
    (0..archive.len())
        .map(|index| {
            let mut entry = archive.by_index(index).expect("the entry is read");
            let mut bytes = Vec::new();
            entry.read_to_end(&mut bytes).expect("the entry is read");
            let name = entry.name().expect("the entry has a name");
            (name.into_owned(), bytes)
        })
        .collect()
}

/// A ZIP writer holding `files`, each a path and its bytes, written with
/// `options` in the order given, to which a test may add entries of other
/// kinds before it finishes the archive.
///
/// # Panics
///
/// Panics if an entry cannot be written.
#[must_use]
pub fn writer(
    files: &[(String, Vec<u8>)],
    options: SimpleFileOptions,
) -> ZipWriter<Cursor<Vec<u8>>> {
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    for (name, bytes) in files {
        writer
            .start_file(name.as_str(), options)
            .expect("the entry starts");
        writer.write_all(bytes).expect("the entry is written");
    }
    writer
}

/// The package's directory, `content/planets`.
fn root() -> PathBuf {
    content().join("planets")
}

/// The directory of the content packages.
fn content() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content")
}
