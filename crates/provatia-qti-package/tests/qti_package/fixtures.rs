use std::collections::BTreeMap;

use provatia_qti::{
    AssessmentSection, ExtensionElement, ExtensionNode, Identifier, SectionMember, TestPartSection,
};
use provatia_qti_package::{
    AssetReference, Limits, ModuleLocation, ModuleLocations, Package, PackagePath, PackagedFile,
    QtiMetadata, Resource, ResourceIdentifier, ResourceType,
};
use serde_json::{Map, Value, json};

use crate::support;

/// The `href` of each item or section reference of a test or a section, by
/// the reference's identifier.
type Hrefs<'d> = BTreeMap<&'d Identifier, &'d str>;

/// What `package` yields, in the form of the `expect` of a package
/// fixture.
fn yielded(package: &Package) -> Value {
    let resources = &package.manifest().resources;
    let documents: Vec<Value> = resources
        .iter()
        .filter_map(|resource| document(package, resource))
        .collect();
    let mut expect = json!({
        "schema": package.manifest().metadata.schema.token(),
        "documents": documents,
    });
    let metadata = &package.manifest().metadata;
    add_kept(
        &mut expect,
        metadata.lom.as_ref(),
        metadata.curriculum_standards.as_ref(),
    );
    let external_metadata: Vec<Value> = package
        .external_metadata()
        .iter()
        .map(|metadata| {
            let describes: Vec<&str> = metadata
                .describes
                .iter()
                .map(ResourceIdentifier::as_str)
                .collect();
            let mut value = json!({
                "resource": metadata.source.resource.as_str(),
                "path": metadata.source.path.as_str(),
                "describes": describes,
            });
            if let Some(qti) = &metadata.qti {
                value["qtiMetadata"] = qti_metadata(qti);
            }
            value
        })
        .collect();
    let lti_links: Vec<Value> = resources
        .iter()
        .filter_map(|resource| {
            let link = package.lti_links().get(resource.main_file()?)?;
            Some(json!({
                "resource": link.source.resource.as_str(),
                "path": link.source.path.as_str(),
            }))
        })
        .collect();
    let variants: Vec<Value> = resources
        .iter()
        .flat_map(|resource| {
            resource.variants.iter().map(|variant| {
                json!({
                    "resource": resource.identifier.as_str(),
                    "identifier": variant.identifier.as_str(),
                    "variant": variant.resource.as_str(),
                })
            })
        })
        .collect();
    for (member, values) in [
        ("externalMetadata", external_metadata),
        ("ltiLinks", lti_links),
        ("variants", variants),
    ] {
        if !values.is_empty() {
            expect[member] = Value::Array(values);
        }
    }
    expect
}

/// The document of `resource` in `package`, in the form of a document of a
/// package fixture, if it is a test, a section, an item, or a stimulus.
fn document(package: &Package, resource: &Resource) -> Option<Value> {
    let path = resource.main_file()?;
    let (kind, identifier, references) = match resource.resource_type {
        ResourceType::Test => {
            let test = package
                .tests()
                .iter()
                .find(|test| &test.source.path == path)?;
            let mut items = Hrefs::new();
            let mut sections = Hrefs::new();
            for section in test.test.test_parts.iter().flat_map(|part| &part.sections) {
                match section {
                    TestPartSection::Section(section) => {
                        add_hrefs(section, &mut items, &mut sections);
                    }
                    TestPartSection::SectionRef(section_ref) => {
                        sections.insert(&section_ref.identifier, &section_ref.href);
                    }
                }
            }
            let mut targets = test.item_paths.clone();
            targets.extend(test.linked_item_paths.clone());
            let references = resolved(&items, &targets)
                .chain(resolved(&sections, &test.section_paths))
                .chain(assets(&test.assets));
            ("test", &test.test.identifier, collect(references))
        }
        ResourceType::Section => {
            let section = &package.sections()[path];
            let mut items = Hrefs::new();
            let mut sections = Hrefs::new();
            add_hrefs(&section.section, &mut items, &mut sections);
            let mut targets = section.item_paths.clone();
            targets.extend(section.linked_item_paths.clone());
            let references = resolved(&items, &targets)
                .chain(resolved(&sections, &section.section_paths))
                .chain(assets(&section.assets));
            ("section", &section.section.identifier, collect(references))
        }
        ResourceType::Item => {
            let item = &package.items()[path];
            let read = package.item(path.as_str())?;
            let stimuli: Hrefs<'_> = read
                .stimulus_refs
                .iter()
                .map(|stimulus_ref| (&stimulus_ref.identifier, stimulus_ref.href.as_str()))
                .collect();
            let references = resolved(&stimuli, &item.stimulus_paths).chain(assets(&item.assets));
            ("item", &item.identifier, collect(references))
        }
        ResourceType::Stimulus => {
            let stimulus = &package.stimuli()[path];
            let references = assets(&stimulus.assets);
            ("stimulus", &stimulus.identifier, collect(references))
        }
        _ => return None,
    };
    let mut document = json!({
        "resource": resource.identifier.as_str(),
        "kind": kind,
        "path": path.as_str(),
        "identifier": identifier.as_str(),
    });
    if !references.is_empty() {
        document["references"] = Value::Object(references);
    }
    if let Some(item) = package.items().get(path)
        && !item.modules.is_empty()
    {
        let modules = item
            .modules
            .iter()
            .map(|(module, locations)| (module.as_str().to_owned(), module_locations(locations)));
        document["modules"] = Value::Object(modules.collect());
    }
    if let Some(metadata) = &resource.metadata {
        if let Some(qti) = &metadata.qti {
            document["qtiMetadata"] = qti_metadata(qti);
        }
        add_kept(
            &mut document,
            metadata.lom.as_ref(),
            metadata.curriculum_standards.as_ref(),
        );
    }
    Some(document)
}

/// Adds to `expect` the text of the metadata that the library keeps as
/// written, where there is any.
fn add_kept(
    expect: &mut Value,
    lom: Option<&ExtensionElement>,
    curriculum_standards: Option<&ExtensionElement>,
) {
    for (member, element) in [("lom", lom), ("curriculumStandards", curriculum_standards)] {
        if let Some(element) = element {
            let text = text(element);
            expect[member] = json!(text.split_whitespace().collect::<Vec<_>>().join(" "));
        }
    }
}

/// The text of `element` and of all it holds.
fn text(element: &ExtensionElement) -> String {
    let text = |node: &ExtensionNode| match node {
        ExtensionNode::Element(element) => text(element),
        ExtensionNode::Text(text) => text.clone(),
    };
    element.content.iter().map(text).collect()
}

/// Adds the `href` of each item and section reference of `section`, and of
/// the sections inline in it.
fn add_hrefs<'s>(section: &'s AssessmentSection, items: &mut Hrefs<'s>, sections: &mut Hrefs<'s>) {
    for member in &section.members {
        match member {
            SectionMember::ItemRef(item_ref) => {
                items.insert(&item_ref.identifier, &item_ref.href);
            }
            SectionMember::Section(inline) => add_hrefs(inline, items, sections),
            SectionMember::SectionRef(section_ref) => {
                sections.insert(&section_ref.identifier, &section_ref.href);
            }
            SectionMember::Include(_) => panic!("a section read from a package holds no inclusion"),
        }
    }
}

/// Each reference of `hrefs`, as written, with the package path `paths`
/// gives it.
fn resolved<'a>(
    hrefs: &'a Hrefs<'a>,
    paths: &'a BTreeMap<Identifier, PackagePath>,
) -> impl Iterator<Item = (&'a str, &'a PackagePath)> {
    hrefs
        .iter()
        .map(|(identifier, href)| (*href, &paths[*identifier]))
}

/// Each of `assets`, as written, with the package path it resolves to.
fn assets(assets: &[AssetReference]) -> impl Iterator<Item = (&str, &PackagePath)> {
    assets
        .iter()
        .map(|asset| (asset.href.as_str(), &asset.path))
}

/// Each reference of `references`, as written, with the package path it
/// resolves to.
fn collect<'a>(references: impl Iterator<Item = (&'a str, &'a PackagePath)>) -> Map<String, Value> {
    references
        .map(|(href, path)| (href.to_owned(), json!(path.as_str())))
        .collect()
}

/// The locations of a module in the form of the `modules` of a package
/// fixture.
fn module_locations(locations: &ModuleLocations) -> Value {
    let location = |location: &Option<ModuleLocation>| match location {
        Some(location) => json!({
            "file": location.file.as_str(),
            "waitSeconds": location.wait_seconds,
        }),
        None => Value::Null,
    };
    json!({ "primary": location(&locations.primary), "fallback": location(&locations.fallback) })
}

/// QTI metadata in the form of the `qtiMetadata` of a package fixture.
fn qti_metadata(metadata: &QtiMetadata) -> Value {
    let tokens = |tokens: Vec<&str>| (!tokens.is_empty()).then(|| json!(tokens));
    let context = metadata
        .portable_custom_interaction_context
        .as_ref()
        .map(|context| {
            let members = [
                ("customTypeIdentifier", &context.custom_type_identifier),
                ("interactionKind", &context.interaction_kind),
            ];
            let members = members
                .into_iter()
                .filter_map(|(name, member)| Some((name.to_owned(), json!(member.as_ref()?))));
            Value::Object(members.collect())
        });
    let members = [
        ("itemTemplate", metadata.item_template.map(Value::from)),
        ("timeDependent", metadata.time_dependent.map(Value::from)),
        ("composite", metadata.composite.map(Value::from)),
        (
            "interactionType",
            tokens(
                metadata
                    .interaction_types
                    .iter()
                    .map(|kind| kind.token())
                    .collect(),
            ),
        ),
        ("portableCustomInteractionContext", context),
        (
            "feedbackType",
            metadata.feedback_type.map(|kind| json!(kind.token())),
        ),
        (
            "solutionAvailable",
            metadata.solution_available.map(Value::from),
        ),
        (
            "scoringMode",
            tokens(
                metadata
                    .scoring_modes
                    .iter()
                    .map(|mode| mode.token())
                    .collect(),
            ),
        ),
        (
            "toolName",
            metadata.tool_name.as_ref().map(|name| json!(name)),
        ),
        (
            "toolVersion",
            metadata.tool_version.as_ref().map(|version| json!(version)),
        ),
        (
            "toolVendor",
            metadata.tool_vendor.as_ref().map(|vendor| json!(vendor)),
        ),
    ];
    let members = members
        .into_iter()
        .filter_map(|(name, member)| Some((name.to_owned(), member?)));
    Value::Object(members.collect())
}

/// qti/content-packages#Test package
/// qti/content-packages#Item-only package
#[test]
fn the_reader_yields_what_each_package_fixture_expects() {
    for directory in support::package_fixtures() {
        let expected: Value = serde_json::from_slice(
            &std::fs::read(directory.join("fixture.json")).expect("the fixture reads"),
        )
        .expect("the fixture is JSON");
        let package = support::read_fixture(&directory);
        assert_eq!(
            yielded(&package),
            expected["expect"],
            "{}",
            directory.display()
        );
    }
}

/// qti/content-packages#QTI metadata round trip
#[test]
fn each_package_fixture_is_written_back_to_an_equal_package() {
    for directory in support::package_fixtures() {
        let fixture = directory.display();
        let package = support::read_fixture(&directory);
        let written = Package::read(&package.write(), Limits::default())
            .unwrap_or_else(|error| panic!("{fixture}: {error}"));
        assert_eq!(written.manifest(), package.manifest(), "{fixture}");
        assert_eq!(written.tests(), package.tests(), "{fixture}");
        assert_eq!(written.sections(), package.sections(), "{fixture}");
        assert_eq!(written.items(), package.items(), "{fixture}");
        assert_eq!(written.stimuli(), package.stimuli(), "{fixture}");
        let files = package
            .manifest()
            .resources
            .iter()
            .flat_map(|resource| &resource.files);
        for file in files {
            let path = file.path.as_str();
            let bytes = |package: &Package| package.file(path).map(PackagedFile::bytes);
            assert_eq!(bytes(&written), bytes(&package), "{fixture}: {path}");
        }
    }
}
