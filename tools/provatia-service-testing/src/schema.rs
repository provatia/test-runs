//! The validation of documents against an XSD.

use std::fs;
use std::path::Path;
use std::process::Command;

use crate::output;

/// Validates `document` as [`validate_all_against_schema`] validates several.
///
/// # Panics
///
/// As that does.
pub fn validate_against_schema(schema: &str, document: &str) {
    validate_all_against_schema(schema, &[document]);
}

/// Validates `documents` with `xmllint`, offline, as
/// `conformance/validate-documents.sh` does, against the XSD `schema` of
/// the QTI 3 schemas, such as `imsqti_asiv3p0p1_v1p0.xsd`, which
/// `conformance/fetch-sources.sh` fetches with those it imports. One run
/// validates them all, since it reads the schema for seconds and a document
/// for a moment.
///
/// # Panics
///
/// Panics with `xmllint`'s report and each invalid document, or when
/// `xmllint` does not run.
pub fn validate_all_against_schema(schema: &str, documents: &[impl AsRef<str>]) {
    let conformance = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../conformance");
    let schemas = conformance.join("sources/purl.imsglobal.org/spec/qti/v3p0/schema/xsd");
    let directory = tempfile::tempdir().expect("the directory is created");
    let mut command = Command::new("xmllint");
    command
        .args(["--noout", "--nonet", "--schema"])
        .arg(schemas.join(schema))
        .env("XML_CATALOG_FILES", conformance.join("catalog.xml"));
    for (index, document) in documents.iter().enumerate() {
        let path = directory.path().join(format!("{index}.xml"));
        fs::write(&path, document.as_ref()).expect("the document is written");
        command.arg(path);
    }
    let output = output(&mut command)
        .expect("xmllint runs; install libxml2's xmllint and run conformance/fetch-sources.sh");
    let report = String::from_utf8_lossy(&output.stderr);
    let invalid: Vec<&str> = documents
        .iter()
        .enumerate()
        .filter(|(index, _)| report.contains(&format!("/{index}.xml fails to validate")))
        .map(|(_, document)| document.as_ref())
        .collect();
    assert!(
        output.status.success(),
        "documents do not validate:\n{report}\n{}",
        invalid.join("\n")
    );
}
