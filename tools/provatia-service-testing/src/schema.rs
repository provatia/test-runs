//! The validation of a document against an XSD.

use std::path::Path;
use std::process::Command;

use crate::output_with_input;

/// Validates `document` with `xmllint`, offline, as
/// `conformance/validate-documents.sh` does, against the XSD `schema` of
/// the QTI 3 schemas, such as `imsqti_asiv3p0p1_v1p0.xsd`, which
/// `conformance/fetch-sources.sh` fetches with those it imports.
///
/// # Panics
///
/// Panics with `xmllint`'s report when the document is invalid, or when
/// `xmllint` does not run.
pub fn validate_against_schema(schema: &str, document: &str) {
    let conformance = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../conformance");
    let schemas = conformance.join("sources/purl.imsglobal.org/spec/qti/v3p0/schema/xsd");
    let output = output_with_input(
        Command::new("xmllint")
            .args(["--noout", "--nonet", "--schema"])
            .arg(schemas.join(schema))
            .arg("-")
            .env("XML_CATALOG_FILES", conformance.join("catalog.xml")),
        document.as_bytes().to_vec(),
    )
    .expect("xmllint runs; install libxml2's xmllint and run conformance/fetch-sources.sh");
    assert!(
        output.status.success(),
        "the document does not validate:\n{}\n{document}",
        String::from_utf8_lossy(&output.stderr),
    );
}
