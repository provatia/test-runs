//! Helpers of the tests: archives of a package's files, written in ways
//! `provatia_service_testing::content` does not write them, packages written
//! for one test, the rejections of a package, and the files on disk, which
//! reading a package leaves unchanged.

use std::collections::BTreeMap;
use std::io::{Cursor, Write};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use bytes::Bytes;
use provatia_qti_package::{Limits, Package};
use provatia_service_testing::content::files_under;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

/// The namespace declaration of QTI 3 content, for the root of a document.
pub(crate) const QTI: &str = r#"xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0""#;

/// A ZIP archive of `files`, in the order given, each compressed.
pub(crate) fn archive(files: &[(String, Vec<u8>)]) -> Bytes {
    Bytes::from(provatia_service_testing::content::archive(files))
}

/// A ZIP archive of `files`, each a path and its text, in the order given.
pub(crate) fn text_archive(files: &[(&str, &str)]) -> Bytes {
    let files: Vec<(String, Vec<u8>)> = files
        .iter()
        .map(|(name, text)| ((*name).to_owned(), text.as_bytes().to_vec()))
        .collect();
    archive(&files)
}

/// A ZIP archive of `files`, each a path and its text held as a `String`,
/// in the order given.
pub(crate) fn owned_text_archive(files: &[(String, String)]) -> Bytes {
    let files: Vec<(&str, &str)> = files
        .iter()
        .map(|(path, text)| (path.as_str(), text.as_str()))
        .collect();
    text_archive(&files)
}

/// The curriculum standards metadata of the `qti-examples` package
/// `CASEWithOutcome`, in the form a resource's metadata holds it.
pub(crate) const CURRICULUM_STANDARDS: &str = r#"<csmd:curriculumStandardsMetadataSet xmlns:csmd="http://www.imsglobal.org/xsd/qti/qtiv3p0/imscsmd_v1p1" resourceLabel="Outcome (QTI 3.0)" resourcePartId="SCORE">
          <csmd:curriculumStandardsMetadata providerId="IMS_CASE_REGISTER">
            <csmd:setOfGUIDs region="Texas" version="1.0">
              <csmd:labelledGUID>
                <csmd:label>A learning standard addressed by this outcome.</csmd:label>
                <csmd:GUID>e57e4172-44ae-11e9-b210-d663bd873d93</csmd:GUID>
              </csmd:labelledGUID>
            </csmd:setOfGUIDs>
          </csmd:curriculumStandardsMetadata>
        </csmd:curriculumStandardsMetadataSet>"#;

/// The metadata a manifest holds where a test needs no other: the schema of
/// a package and its version, which the content package schema requires.
pub(crate) const METADATA: &str =
    "<metadata><schema>QTI Package</schema><schemaversion>3.0.0</schemaversion></metadata>";

/// The text of a manifest that declares `resources`, the XML of its
/// `resource` elements.
pub(crate) fn manifest(resources: &str) -> String {
    format!(
        r#"<manifest xmlns="http://www.imsglobal.org/xsd/qti/qtiv3p0/imscp_v1p1" identifier="package">
  {METADATA}
  <organizations/>
  <resources>
{resources}
  </resources>
</manifest>"#
    )
}

/// The text of the item `identifier`, which declares the response
/// `RESPONSE`, whose correct response is `A`, and the outcome `SCORE`, with
/// `before_body` before its body, `body` in its body, and `after_body`
/// after it.
pub(crate) fn item(identifier: &str, before_body: &str, body: &str, after_body: &str) -> String {
    format!(
        r#"<qti-assessment-item {QTI} xmlns:xi="http://www.w3.org/2001/XInclude"
    identifier="{identifier}" title="{identifier}" time-dependent="false">
  <qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="identifier"><qti-correct-response><qti-value>A</qti-value></qti-correct-response></qti-response-declaration>
  <qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float"/>
{before_body}  <qti-item-body>
{body}
  </qti-item-body>
{after_body}</qti-assessment-item>"#
    )
}

/// The package that `files`, each a path and its text, make.
pub(crate) fn read(files: &[(&str, &str)]) -> Package {
    Package::read(&text_archive(files), Limits::default()).expect("the package reads")
}

/// A ZIP archive of `files`, in the order given, each stored without
/// compression.
pub(crate) fn stored_archive(files: &[(String, Vec<u8>)]) -> Bytes {
    let stored = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
    finish(provatia_service_testing::content::writer(files, stored))
}

/// A ZIP archive of `files`, in the order given, each compressed, whose
/// end of central directory record is preceded by the ZIP64 end of central
/// directory record and its locator however few its entries. The writer
/// adds them for an extensible data sector, here an empty one, and the
/// locator's signature (PKWARE APPNOTE, section 4.3.15) is checked.
pub(crate) fn zip64_archive(files: &[(String, Vec<u8>)]) -> Bytes {
    let mut writer = provatia_service_testing::content::writer(files, SimpleFileOptions::default());
    writer.set_raw_zip64_extensible_data_sector(Box::new([]));
    let archive = finish(writer);
    let locator = archive.len() - 22 - 20;
    assert_eq!(
        archive.get(locator..locator + 4),
        Some(&[0x50, 0x4b, 0x06, 0x07][..]),
        "the ZIP64 end of central directory locator precedes the end record"
    );
    archive
}

/// A ZIP archive of `files`, and of an entry named `copy` whose headers give
/// the data of the entry `original` for its own.
pub(crate) fn archive_sharing_data(
    files: &[(String, Vec<u8>)],
    original: &str,
    copy: &str,
) -> Bytes {
    let mut writer = provatia_service_testing::content::writer(files, SimpleFileOptions::default());
    writer
        .shallow_copy_file(original, copy)
        .expect("the entry is written");
    finish(writer)
}

/// `archive` with each occurrence of `old` in its bytes replaced by `new`,
/// of the same length: the name of an entry in both of its headers.
pub(crate) fn patched(archive: &Bytes, old: &[u8], new: &[u8]) -> Bytes {
    assert_eq!(old.len(), new.len(), "the offsets of the archive hold");
    let mut bytes = archive.to_vec();
    let mut found = 0;
    for at in 0..bytes.len().saturating_sub(old.len()) {
        if bytes[at..].starts_with(old) {
            bytes[at..at + old.len()].copy_from_slice(new);
            found += 1;
        }
    }
    assert!(found > 0, "the archive holds the bytes replaced");
    Bytes::from(bytes)
}

/// The ZIP archive of `files`, then a symbolic link named `link` to
/// `target`, then the files of `after`.
pub(crate) fn archive_with_link(
    files: &[(String, Vec<u8>)],
    link: &str,
    target: &str,
    after: &[(String, Vec<u8>)],
) -> Bytes {
    let options = SimpleFileOptions::default();
    let mut writer = provatia_service_testing::content::writer(files, options);
    writer
        .add_symlink(link, target, options)
        .expect("the link is written");
    for (name, bytes) in after {
        writer.start_file(name, options).expect("the file starts");
        writer.write_all(bytes).expect("the file is written");
    }
    finish(writer)
}

/// The ZIP archive of `files` and, after them, a directory entry for each
/// of `directories`.
pub(crate) fn archive_with_directories(files: &[(String, Vec<u8>)], directories: &[&str]) -> Bytes {
    let mut writer = provatia_service_testing::content::writer(files, SimpleFileOptions::default());
    for directory in directories {
        writer
            .add_directory(*directory, SimpleFileOptions::default())
            .expect("the directory is written");
    }
    finish(writer)
}

/// The directory of each package fixture of the conformance suite, in
/// order of identifier.
pub(crate) fn package_fixtures() -> Vec<PathBuf> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../conformance/fixtures/package");
    let mut fixtures: Vec<PathBuf> = std::fs::read_dir(root)
        .expect("the package fixtures read")
        .map(|entry| entry.expect("the directory entry reads").path())
        .collect();
    assert!(
        !fixtures.is_empty(),
        "the conformance suite has package fixtures"
    );
    fixtures.sort();
    fixtures
}

/// The package of the package fixture in `directory`, read.
pub(crate) fn read_fixture(directory: &Path) -> Package {
    let archive = archive(&files_under(&directory.join("package")));
    Package::read(&archive, Limits::default())
        .unwrap_or_else(|error| panic!("{}: {error}", directory.display()))
}

/// The packages of the `qti-examples` corpus that read, those directly under
/// its directory of packaging examples.
pub(crate) fn public_examples() -> Vec<Package> {
    let root = repository().join("conformance/sources/qti-examples/qtiv3-examples/packaging");
    let mut directories: Vec<PathBuf> = std::fs::read_dir(root)
        .expect("conformance/fetch-sources.sh fetched the examples")
        .map(|entry| entry.expect("the directory entry reads").path())
        .filter(|path| path.join("imsmanifest.xml").is_file())
        .collect();
    directories.sort();
    directories
        .iter()
        .filter_map(|directory| {
            Package::read(&archive(&files_under(directory)), Limits::default()).ok()
        })
        .collect()
}

/// The rejections of a package that `archive` holds and `limits` bound, as
/// text.
pub(crate) fn rejections(archive: &Bytes, limits: Limits) -> Vec<String> {
    Package::read(archive, limits)
        .expect_err("the package is rejected")
        .rejections()
        .iter()
        .map(ToString::to_string)
        .collect()
}

/// Each file under the crate's directory, and each entry of the
/// repository's root, with its size and the time it was last changed: what
/// an archive's entry could reach by a relative path, `../../etc/passwd`
/// among them.
pub(crate) fn files_on_disk() -> BTreeMap<PathBuf, (u64, SystemTime)> {
    let crate_directory = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut found = BTreeMap::new();
    let mut directories = vec![crate_directory.to_path_buf()];
    while let Some(directory) = directories.pop() {
        for entry in std::fs::read_dir(&directory).expect("the directory reads") {
            let path = entry.expect("the directory entry reads").path();
            if path.is_dir() {
                directories.push(path.clone());
            }
            found.insert(path.clone(), state(&path));
        }
    }
    for entry in std::fs::read_dir(repository()).expect("the repository's root reads") {
        let path = entry.expect("the directory entry reads").path();
        found.insert(path.clone(), state(&path));
    }
    found
}

/// The repository's root directory.
pub(crate) fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The bytes of the archive `writer` holds.
fn finish(writer: ZipWriter<Cursor<Vec<u8>>>) -> Bytes {
    Bytes::from(
        writer
            .finish()
            .expect("the archive is written")
            .into_inner(),
    )
}

/// The size of the file at `path` and the time it was last changed.
fn state(path: &Path) -> (u64, SystemTime) {
    let metadata = std::fs::metadata(path).expect("the file's metadata reads");
    let modified = metadata.modified().expect("the platform records changes");
    (metadata.len(), modified)
}

/// A response processing template that gives half credit.
pub(crate) fn half_credit() -> String {
    format!(
        r#"<qti-response-processing {QTI}>
  <qti-set-outcome-value identifier="SCORE"><qti-base-value base-type="float">0.5</qti-base-value></qti-set-outcome-value>
</qti-response-processing>"#
    )
}

/// The files of a package of a test at `tests/test.xml` whose one section
/// is adaptive, its `qti-adaptive-selection` holding `references` after the
/// reference to its engine, with its item and the files of `files`, each a
/// path and its text, declared by the test's resource.
pub(crate) fn adaptive_package(references: &str, files: &[(&str, &str)]) -> Vec<(String, String)> {
    let declared: String = files
        .iter()
        .map(|(path, _)| format!(r#"<file href="{path}"/>"#))
        .collect::<Vec<_>>()
        .concat();
    let resources = format!(
        r#"<resource identifier="test" type="imsqti_test_xmlv3p0" href="tests/test.xml"><file href="tests/test.xml"/>{declared}</resource>
<resource identifier="ceres" type="imsqti_item_xmlv3p0" href="items/ceres.xml"><file href="items/ceres.xml"/></resource>"#
    );
    let test = format!(
        r#"<qti-assessment-test {QTI} identifier="dwarf-planets" title="Dwarf planets">
  <qti-test-part identifier="P" navigation-mode="linear" submission-mode="individual">
    <qti-assessment-section identifier="S" title="Dwarf planets" visible="true">
      <qti-adaptive-selection>
        <qti-adaptive-engine-ref identifier="engine" href="https://cat.example.org/engine"/>
{references}
      </qti-adaptive-selection>
      <qti-assessment-item-ref identifier="I1" href="../items/ceres.xml"/>
    </qti-assessment-section>
  </qti-test-part>
</qti-assessment-test>"#
    );
    let mut package = vec![
        ("imsmanifest.xml".to_owned(), manifest(&resources)),
        ("tests/test.xml".to_owned(), test),
        (
            "items/ceres.xml".to_owned(),
            item("ceres", "", "    <p>Ceres</p>", ""),
        ),
    ];
    package.extend(
        files
            .iter()
            .map(|(path, text)| ((*path).to_owned(), (*text).to_owned())),
    );
    package
}

/// The `href` and package path of each asset of `assets`.
pub(crate) fn hrefs_and_paths(
    assets: &[provatia_qti_package::AssetReference],
) -> Vec<(&str, &str)> {
    assets
        .iter()
        .map(|asset| (asset.href.as_str(), asset.path.as_str()))
        .collect()
}
