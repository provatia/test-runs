//! The manifest of the package.

use std::collections::BTreeSet;

use super::media::{
    FIGURE, OPTION_FIGURES, RECORDING_MODULE, recording_identifier, recording_path,
};
use super::{Resource, Stimulus, TEST, document, stimulus_path};
use crate::format_sheet::QuestionKind;

/// The manifest of the test, of the `items` and the `stimuli`, and of the
/// media they show, of which `recordings` are those that begin with as many
/// seconds of silence.
pub(super) fn manifest(
    name: &str,
    items: &[Resource<'_>],
    stimuli: &[Stimulus],
    recordings: &BTreeSet<u32>,
) -> String {
    let mut lines = vec![
        r#"<?xml version="1.0" encoding="UTF-8"?>"#.to_owned(),
        r#"<manifest xmlns="http://www.imsglobal.org/xsd/qti/qtiv3p0/imscp_v1p1""#.to_owned(),
        r#"    xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance""#.to_owned(),
        r#"    xsi:schemaLocation="http://www.imsglobal.org/xsd/qti/qtiv3p0/imscp_v1p1 https://purl.imsglobal.org/spec/qti/v3p0/schema/xsd/imsqtiv3p0_imscpv1p2_v1p0.xsd""#.to_owned(),
        format!(r#"    identifier="{name}-package">"#),
        "  <metadata>".to_owned(),
        "    <schema>QTI Package</schema>".to_owned(),
        "    <schemaversion>3.0.0</schemaversion>".to_owned(),
        "  </metadata>".to_owned(),
        "  <organizations/>".to_owned(),
        "  <resources>".to_owned(),
        format!(r#"    <resource identifier="test" type="imsqti_test_xmlv3p0" href="{TEST}">"#),
        format!(r#"      <file href="{TEST}"/>"#),
    ];
    lines.extend(
        items
            .iter()
            .map(|item| format!(r#"      <dependency identifierref="{}"/>"#, item.identifier)),
    );
    lines.push("    </resource>".to_owned());
    for item in items {
        lines.extend([
            format!(
                r#"    <resource identifier="{}" type="imsqti_item_xmlv3p0" href="{}">"#,
                item.identifier, item.path
            ),
            format!(r#"      <file href="{}"/>"#, item.path),
        ]);
        if item.kind.figure {
            lines.push(r#"      <dependency identifierref="figure"/>"#.to_owned());
        }
        if item.kind.recording {
            lines.push(format!(
                r#"      <dependency identifierref="{}"/>"#,
                recording_identifier(item.kind.silent_seconds)
            ));
        }
        if item.kind.has_option_figures() {
            lines.extend(option_figures().map(|(identifier, _)| {
                format!(r#"      <dependency identifierref="{identifier}"/>"#)
            }));
        }
        lines.extend(
            item.stimuli
                .iter()
                .map(|stimulus| format!(r#"      <dependency identifierref="{stimulus}"/>"#)),
        );
        if item.kind.is_spoken() {
            lines.push(r#"      <dependency identifierref="recording-module"/>"#.to_owned());
        }
        lines.push("    </resource>".to_owned());
    }
    for Stimulus {
        identifier,
        recording,
    } in stimuli
    {
        let path = stimulus_path(identifier);
        lines.extend([
            format!(
                r#"    <resource identifier="{identifier}" type="imsqti_stimulus_xmlv3p0" href="{path}">"#
            ),
            format!(r#"      <file href="{path}"/>"#),
        ]);
        if *recording {
            lines.push(r#"      <dependency identifierref="recording"/>"#.to_owned());
        }
        lines.push("    </resource>".to_owned());
    }
    let is_used = |by: fn(&QuestionKind) -> bool| items.iter().any(|item| by(item.kind));
    let mut media = Vec::new();
    if is_used(|kind| kind.figure) {
        media.push(("figure".to_owned(), FIGURE.to_owned()));
    }
    media.extend(
        recordings
            .iter()
            .map(|&silent| (recording_identifier(silent), recording_path(silent))),
    );
    if is_used(QuestionKind::is_spoken) {
        media.push(("recording-module".to_owned(), RECORDING_MODULE.to_owned()));
    }
    if is_used(QuestionKind::has_option_figures) {
        media.extend(
            option_figures().map(|(identifier, path)| (identifier.to_owned(), path.to_owned())),
        );
    }
    for (identifier, path) in media {
        lines.extend([
            format!(r#"    <resource identifier="{identifier}" type="webcontent" href="{path}">"#),
            format!(r#"      <file href="{path}"/>"#),
            "    </resource>".to_owned(),
        ]);
    }
    lines.extend(["  </resources>".to_owned(), "</manifest>".to_owned()]);
    document(&lines)
}

/// The identifier and the path of each figure of an option.
fn option_figures() -> impl Iterator<Item = (&'static str, &'static str)> {
    OPTION_FIGURES.iter().map(|(path, _, _)| {
        let name = path.rsplit('/').next().unwrap_or(path);
        (name.trim_end_matches(".svg"), *path)
    })
}
