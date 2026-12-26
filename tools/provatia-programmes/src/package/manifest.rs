//! The manifest of the package.

use std::collections::BTreeSet;
use std::iter;

use super::element::{Element, document, element, empty, line};
use super::media::Media;
use super::{PackageItem, Stimulus, TEST, stimulus_path};

/// The manifest of the test, of the `items` and the `stimuli`, and of the
/// `media` they show, play, and load.
pub(super) fn manifest(
    name: &str,
    items: &[PackageItem<'_>],
    stimuli: &[Stimulus],
    media: &BTreeSet<Media>,
) -> String {
    let mut resources = vec![resource(
        "test",
        "imsqti_test_xmlv3p0",
        TEST,
        items.iter().map(|item| item.identifier.clone()),
    )];
    resources.extend(items.iter().map(|item| {
        let media = Media::of(item.kind).map(Media::identifier);
        let needed = media.chain(item.stimuli.iter().cloned());
        resource(&item.identifier, "imsqti_item_xmlv3p0", &item.path, needed)
    }));
    resources.extend(stimuli.iter().map(|stimulus| {
        let recording = stimulus
            .recording
            .map(|of| Media::Recording(of).identifier());
        let path = stimulus_path(&stimulus.identifier);
        resource(
            &stimulus.identifier,
            "imsqti_stimulus_xmlv3p0",
            &path,
            recording,
        )
    }));
    resources.extend(
        media
            .iter()
            .map(|media| resource(&media.identifier(), "webcontent", &media.path(), None)),
    );
    let metadata = [
        line("schema", "QTI Package"),
        line("schemaversion", "3.0.0"),
    ];
    let root = element(
        format!(
            r#"manifest xmlns="http://www.imsglobal.org/xsd/qti/qtiv3p0/imscp_v1p1"
    xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance"
    xsi:schemaLocation="http://www.imsglobal.org/xsd/qti/qtiv3p0/imscp_v1p1 https://purl.imsglobal.org/spec/qti/v3p0/schema/xsd/imsqtiv3p0_imscpv1p2_v1p0.xsd"
    identifier="{name}-package""#
        ),
        [
            element("metadata", metadata),
            empty("organizations"),
            element("resources", resources),
        ],
    );
    document(&root)
}

/// The resource `identifier` of the type `kind`, the file `path`, which
/// needs the resources `needed`.
fn resource(
    identifier: &str,
    kind: &str,
    path: &str,
    needed: impl IntoIterator<Item = String>,
) -> Element {
    let file = empty(format!(r#"file href="{path}""#));
    let needed = needed
        .into_iter()
        .map(|identifier| empty(format!(r#"dependency identifierref="{identifier}""#)));
    let tag = format!(r#"resource identifier="{identifier}" type="{kind}" href="{path}""#);
    element(tag, iter::once(file).chain(needed))
}
