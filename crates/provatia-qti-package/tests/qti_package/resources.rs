//! The resources of a package beside its tests, sections, items, and
//! stimuli: response processing templates, outcome declarations, the files of
//! an adaptive section, and external metadata.

use provatia_qti::{ResponseProcessing, StandardTemplate};
use provatia_qti_package::{Limits, Package, ResourceType};
use std::fmt::Write as _;

use crate::support::{
    self, CURRICULUM_STANDARDS, QTI, adaptive_package, half_credit, hrefs_and_paths,
};

/// The files of a package of the item `items/item.xml`, whose response
/// processing is `processing`, and of `templates`, each a resource type,
/// a path, and the text of the file.
fn package_with_templates(
    processing: &str,
    templates: &[(ResourceType, &str, &str)],
) -> Vec<(String, String)> {
    let mut resources = String::from(
        r#"<resource identifier="item" type="imsqti_item_xmlv3p0" href="items/item.xml"><file href="items/item.xml"/></resource>"#,
    );
    for (index, (resource_type, path, _)) in templates.iter().enumerate() {
        write!(
            resources,
            r#"<resource identifier="template-{index}" type="{resource_type}" href="{path}"><file href="{path}"/></resource>"#
        )
        .expect("writing to a string succeeds");
    }
    let mut files = vec![
        ("imsmanifest.xml".to_owned(), support::manifest(&resources)),
        (
            "items/item.xml".to_owned(),
            support::item("item", "", "    <p>Mars</p>", processing),
        ),
    ];
    files.extend(
        templates
            .iter()
            .map(|(_, path, text)| ((*path).to_owned(), (*text).to_owned())),
    );
    files
}

/// qti/content-packages#Template supplied by the package
#[test]
fn a_template_the_package_supplies_is_resolved_from_its_location() {
    let processing = r#"  <qti-response-processing template="https://example.org/rptemplates/half_credit.xml" template-location="../rptemplates/half_credit.xml"/>
"#;
    let files = package_with_templates(
        processing,
        &[(
            ResourceType::ResponseProcessingTemplate,
            "rptemplates/half_credit.xml",
            &half_credit(),
        )],
    );
    let package = Package::read(&support::owned_text_archive(&files), Limits::default())
        .expect("the package reads");
    let item = &package.items()["items/item.xml"];
    let template = item.template.as_ref().expect("the item names a template");
    assert_eq!(template.as_str(), "rptemplates/half_credit.xml");
    assert_eq!(package.templates()[template].processing.rules.len(), 1);
}

/// The test of interpretation INT-027 of the conformance suite.
#[test]
fn a_response_processing_resource_is_read_as_a_template() {
    let processing = r#"  <qti-response-processing template="https://example.org/rptemplates/half_credit.xml" template-location="../rptemplates/half_credit.xml"/>
"#;
    let files = package_with_templates(
        processing,
        &[(
            ResourceType::ResponseProcessing,
            "rptemplates/half_credit.xml",
            &half_credit(),
        )],
    );
    let package = Package::read(&support::owned_text_archive(&files), Limits::default())
        .expect("the package reads");
    let template = package.items()["items/item.xml"].template.as_ref();
    assert_eq!(
        template.map(|path| package.templates()[path].source.resource.as_str()),
        Some("template-0")
    );
}

/// The test of interpretation INT-027 of the conformance suite.
#[test]
fn the_response_processing_token_of_the_guide_is_no_resource_type() {
    let files = package_with_templates(
        "",
        &[(
            ResourceType::ResponseProcessing,
            "rptemplates/half_credit.xml",
            &half_credit(),
        )],
    );
    let files: Vec<(String, String)> = files
        .into_iter()
        .map(|(path, text)| {
            let text = text.replace(
                "imsqti_resprocessing_xmlv3p0",
                "imsqti_responseprocessing_xmlv3p0",
            );
            (path, text)
        })
        .collect();
    assert_eq!(
        support::rejections(&support::owned_text_archive(&files), Limits::default()),
        [format!(
            "imsmanifest.xml: 5:152: attribute type of resource is \"imsqti_responseprocessing_xmlv3p0\"; expected {}",
            ResourceType::EXPECTED
        )]
    );
}

/// qti/content-packages#Template the package lacks
#[test]
fn a_template_that_is_not_standard_and_has_no_location_is_rejected() {
    let processing = r#"  <qti-response-processing template="https://example.org/rptemplates/half_credit.xml"/>
"#;
    let files = package_with_templates(processing, &[]);
    assert_eq!(
        support::rejections(&support::owned_text_archive(&files), Limits::default()),
        [
            "items/item.xml: response processing names the template https://example.org/rptemplates/half_credit.xml, which is not standard, and no template-location"
        ]
    );
    let located = r#"  <qti-response-processing template="https://example.org/rptemplates/half_credit.xml" template-location="../rptemplates/half_credit.xml"/>
"#;
    let files = package_with_templates(located, &[]);
    assert_eq!(
        support::rejections(&support::owned_text_archive(&files), Limits::default()),
        [
            "items/item.xml: response processing names the template https://example.org/rptemplates/half_credit.xml at ../rptemplates/half_credit.xml, which is not a response processing template of the package"
        ]
    );
}

/// qti/content-packages#Item with rules of its own that names a template the package lacks
#[test]
fn a_template_beside_the_rules_of_an_item_need_not_be_in_the_package() {
    let processing = r#"  <qti-response-processing template="https://example.org/rptemplates/half_credit.xml">
    <qti-set-outcome-value identifier="SCORE"><qti-base-value base-type="float">2</qti-base-value></qti-set-outcome-value>
  </qti-response-processing>
"#;
    let files = package_with_templates(processing, &[]);
    let package = Package::read(&support::owned_text_archive(&files), Limits::default())
        .expect("the package reads");
    assert_eq!(package.items()["items/item.xml"].template, None);
}

/// qti/content-packages#Standard template with a location
#[test]
fn a_standard_template_is_used_whatever_its_location() {
    let processing = r#"  <qti-response-processing template="https://www.imsglobal.org/question/qti_v3p0/rptemplates/match_correct.xml" template-location="../rptemplates/match_correct.xml"/>
"#;
    let files = package_with_templates(processing, &[]);
    let package = Package::read(&support::owned_text_archive(&files), Limits::default())
        .expect("the package reads");
    let item = &package.items()["items/item.xml"];
    assert_eq!(item.template, None);
    let read = package
        .item("items/item.xml")
        .expect("the package holds the item");
    let processing = read.response_processing.as_ref();
    assert_eq!(
        processing.and_then(ResponseProcessing::standard_template),
        Some(StandardTemplate::MatchCorrect)
    );
}

/// qti/content-packages#Outcome declaration with curriculum metadata
#[test]
fn an_outcome_declaration_resource_is_read_and_written_with_its_metadata() {
    let resources = format!(
        r#"<resource identifier="Outcome_01" type="imsqti_outcomes_xmlv3p0" href="testoutcome01.xml">
  <metadata>{CURRICULUM_STANDARDS}</metadata>
  <file href="testoutcome01.xml"/>
</resource>"#
    );
    let declaration = format!(
        r#"<qti-outcome-declaration {QTI} identifier="SCORE" cardinality="single" base-type="float"><qti-default-value><qti-value>0.0</qti-value></qti-default-value></qti-outcome-declaration>"#
    );
    let package = support::read(&[
        ("imsmanifest.xml", &support::manifest(&resources)),
        ("testoutcome01.xml", &declaration),
    ]);
    let [outcome] = package.outcome_declarations() else {
        panic!("the package declares one outcome")
    };
    assert_eq!(
        (
            outcome.source.path.as_str(),
            outcome.declaration.identifier.as_str()
        ),
        ("testoutcome01.xml", "SCORE")
    );

    let written =
        Package::read(&package.write(), Limits::default()).expect("the written package reads");
    let [resource] = written.manifest().resources.as_slice() else {
        panic!("the written manifest declares one resource")
    };
    assert_eq!(resource, &package.manifest().resources[0]);
    assert_eq!(
        (
            resource.identifier.as_str(),
            resource.resource_type,
            resource
                .metadata
                .as_ref()
                .map(|metadata| metadata.curriculum_standards.is_some())
        ),
        ("Outcome_01", ResourceType::OutcomeDeclaration, Some(true))
    );
    assert_eq!(
        written.outcome_declarations(),
        package.outcome_declarations()
    );
}

/// qti/content-packages#Adaptive section settings
#[test]
fn the_settings_file_of_an_adaptive_section_resolves_to_a_file_of_the_package() {
    let files = adaptive_package(
        r#"        <qti-adaptive-settings-ref identifier="settings" href="cat/settings.json"/>"#,
        &[("tests/cat/settings.json", r#"{"maximumItems": 1}"#)],
    );
    let package = Package::read(&support::owned_text_archive(&files), Limits::default())
        .expect("the package reads");
    let [test] = package.tests() else {
        panic!("the package holds one test")
    };
    assert_eq!(
        hrefs_and_paths(&test.assets),
        [("cat/settings.json", "tests/cat/settings.json")]
    );
    assert!(package.file("tests/cat/settings.json").is_some());
}

/// qti/content-packages#Adaptive section usage data and metadata
#[test]
fn the_usage_data_and_metadata_of_an_adaptive_section_resolve_to_files_of_the_package() {
    let references = r#"        <qti-usagedata-ref identifier="usage" href="cat/usage.xml"/>
        <qti-metadata-ref identifier="metadata" href="cat/metadata.xml"/>"#;
    let files = adaptive_package(
        references,
        &[
            (
                "tests/cat/usage.xml",
                r#"<usageData xmlns="http://www.imsglobal.org/xsd/imsqti_usagedata_v3p0"/>"#,
            ),
            (
                "tests/cat/metadata.xml",
                r#"<qtiMetadata xmlns="http://www.imsglobal.org/xsd/imsqti_metadata_v3p0"/>"#,
            ),
        ],
    );
    let package = Package::read(&support::owned_text_archive(&files), Limits::default())
        .expect("the package reads");
    assert_eq!(
        hrefs_and_paths(&package.tests()[0].assets),
        [
            ("cat/usage.xml", "tests/cat/usage.xml"),
            ("cat/metadata.xml", "tests/cat/metadata.xml")
        ]
    );
}

#[test]
fn a_file_of_an_adaptive_section_the_package_lacks_is_rejected() {
    let files = adaptive_package(
        r#"        <qti-usagedata-ref identifier="usage" href="cat/usage.xml"/>"#,
        &[],
    );
    assert_eq!(
        support::rejections(&support::owned_text_archive(&files), Limits::default()),
        ["tests/test.xml: cat/usage.xml does not resolve to a file of the package"]
    );
}

#[test]
fn ims_metadata_whose_root_is_not_lom_is_rejected() {
    let resources = r#"<resource identifier="item-metadata" type="resourcemetadata/xml" href="metadata/item.lom"><file href="metadata/item.lom"/></resource>"#;
    assert_eq!(
        support::rejections(
            &support::text_archive(&[
                ("imsmanifest.xml", &support::manifest(resources)),
                (
                    "metadata/item.lom",
                    r#"<metadata xmlns="urn:example:other"/>"#
                ),
            ]),
            Limits::default()
        ),
        [
            "metadata/item.lom: 1:1: the root element is metadata in the namespace urn:example:other; expected lom in the namespace http://ltsc.ieee.org/xsd/LOM"
        ]
    );
}

/// qti/content-packages#LTI resource link
#[test]
fn an_lti_resource_link_is_rejected_naming_the_resource() {
    for kind in ["imsbasiclti_xmlv1p3", "imslti_xmlv1p1", "imsltia_xmlv1p0"] {
        let resource = format!(
            r#"<resource identifier="europa" type="{kind}" href="europa.lti"><file href="europa.lti"/></resource>"#
        );
        let archive = support::text_archive(&[
            ("imsmanifest.xml", &support::manifest(&resource)),
            ("europa.lti", "<cartridge_basiclti_link/>"),
        ]);
        let rejections = support::rejections(&archive, Limits::default());
        let [rejection] = rejections.as_slice() else {
            panic!("{rejections:?}");
        };
        assert!(
            rejection.ends_with(
                "resource europa is an LTI resource link: take it out of the package, with each reference to it"
            ),
            "{rejection}"
        );
    }
}
