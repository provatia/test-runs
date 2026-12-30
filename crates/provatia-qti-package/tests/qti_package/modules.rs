use std::collections::BTreeMap;
use std::error::Error;

use bytes::Bytes;
use provatia_qti::{AssessmentItem, Identifier};
use provatia_qti_package::{
    Limits, ModuleLocation, ModuleLocations, ModuleResolution, Package, PackageBuilder,
    PackageError, PackagePath, PackagedFile, PackagedItem, ResourceType, package_path,
};

use crate::support;

/// The body of an item whose portable custom interaction names `module`,
/// with `declarations` as its `qti-interaction-modules`, if any.
fn interaction(module: &str, declarations: &str) -> String {
    format!(
        r#"    <qti-portable-custom-interaction response-identifier="RESPONSE" module="{module}"
        custom-interaction-type-identifier="urn:fdc:provatia.com:2026:pci:graph">
{declarations}      <qti-interaction-markup><div/></qti-interaction-markup>
    </qti-portable-custom-interaction>"#
    )
}

/// The files of a package of the item `item.xml`, whose body is `body`, and
/// of `files`, each a path and its text, declared by one resource of web
/// content.
fn package_files(body: &str, files: &[(&str, &str)]) -> Vec<(String, String)> {
    let declared: String = files
        .iter()
        .map(|(path, _)| format!(r#"<file href="{path}"/>"#))
        .collect::<Vec<_>>()
        .concat();
    let resources = format!(
        r#"<resource identifier="item" type="imsqti_item_xmlv3p0" href="item.xml"><file href="item.xml"/><dependency identifierref="modules"/></resource>
<resource identifier="modules" type="webcontent">{declared}</resource>"#
    );
    let mut package = vec![
        ("imsmanifest.xml".to_owned(), support::manifest(&resources)),
        (
            "item.xml".to_owned(),
            support::item("graphing", "", body, ""),
        ),
    ];
    package.extend(
        files
            .iter()
            .map(|(path, text)| ((*path).to_owned(), (*text).to_owned())),
    );
    package
}

/// The item `item.xml` of the package that `files` make.
fn item(files: &[(String, String)]) -> PackagedItem {
    let package = Package::read(&support::owned_text_archive(files), Limits::default())
        .expect("the package reads");
    package.items()["item.xml"].clone()
}

/// The location of the file at `path`.
fn file(path: &str) -> PackagePath {
    package_path(path).expect("the path is a package path")
}

/// The file at `path`, waited for `wait_seconds`.
fn located(path: &str, wait_seconds: u32) -> ModuleLocation {
    ModuleLocation {
        file: file(path),
        wait_seconds,
    }
}

/// The modules by identifier, each with its locations.
fn modules(entries: &[(&'static str, ModuleLocations)]) -> BTreeMap<Identifier, ModuleLocations> {
    entries
        .iter()
        .map(|(module, locations)| (Identifier::from_static(module), locations.clone()))
        .collect()
}

/// A module of the AMD format the portable custom interaction API loads.
const MODULE: &str = "define([], function () { return {}; });";

/// The test of interpretation INT-026 of the conformance suite.
/// The test of interpretation INT-073 of the conformance suite.
/// qti/content-packages#Package with a portable custom interaction
#[test]
fn a_module_resolves_through_the_resolution_files_at_their_default_paths() {
    let files = package_files(
        &interaction("graph", ""),
        &[
            ("modules/graph.js", MODULE),
            ("modules/fallback/graph.js", MODULE),
            (
                "modules/module_resolution.js",
                r#"{"waitSeconds": 15, "paths": {"graph": "modules/graph"}}"#,
            ),
            (
                "modules/fallback_module_resolution.js",
                r#"{"paths": {"graph": "modules/fallback/graph"}}"#,
            ),
        ],
    );
    let packaged = item(&files);
    assert_eq!(
        packaged.modules,
        modules(&[(
            "graph",
            ModuleLocations {
                primary: Some(located("modules/graph.js", 15)),
                fallback: Some(located("modules/fallback/graph.js", 7)),
            }
        )])
    );
    let package = Package::read(&support::owned_text_archive(&files), Limits::default())
        .expect("the package reads");
    assert_eq!(
        package.file("modules/graph.js").map(PackagedFile::bytes),
        Some(Bytes::from(MODULE))
    );
}

/// A location an item declares itself is waited for 7 seconds, whatever
/// the resolution file waits.
///
/// The test of interpretation INT-073 of the conformance suite.
#[test]
fn a_location_the_item_declares_waits_7_seconds() {
    let declarations = r#"      <qti-interaction-modules>
        <qti-interaction-module id="helpers" primary-path="modules/helpers"/>
      </qti-interaction-modules>
"#;
    let files = package_files(
        &interaction("graph", declarations),
        &[
            ("modules/graph.js", MODULE),
            ("modules/helpers.js", MODULE),
            (
                "modules/module_resolution.js",
                r#"{"waitSeconds": 0, "paths": {"graph": "modules/graph"}}"#,
            ),
        ],
    );
    let primary = |path, wait_seconds| ModuleLocations {
        primary: Some(located(path, wait_seconds)),
        fallback: None,
    };
    assert_eq!(
        item(&files).modules,
        modules(&[
            ("graph", primary("modules/graph.js", 0)),
            ("helpers", primary("modules/helpers.js", 7)),
        ])
    );
}

/// The test of interpretation INT-073 of the conformance suite.
#[test]
fn a_resolution_file_whose_wait_is_no_whole_number_of_seconds_is_rejected() {
    for wait in ["7.5", "-1", "\"7\""] {
        let files = package_files(
            &interaction("graph", ""),
            &[
                ("modules/graph.js", MODULE),
                (
                    "modules/module_resolution.js",
                    &format!(r#"{{"waitSeconds": {wait}, "paths": {{"graph": "modules/graph"}}}}"#),
                ),
            ],
        );
        assert_eq!(
            support::rejections(&support::owned_text_archive(&files), Limits::default()),
            [
                "modules/module_resolution.js: the file is not a module resolution file",
                "item.xml: module graph has no location that is a file of the package",
            ],
            "{wait}"
        );
    }
}

/// The test of interpretation INT-026 of the conformance suite.
/// qti/content-packages#Resolution file at another path
#[test]
fn a_module_resolves_through_the_resolution_file_the_item_names() {
    let declarations = r#"      <qti-interaction-modules primary-configuration="config/primary.js">
        <qti-interaction-module id="helpers"/>
      </qti-interaction-modules>
"#;
    let files = package_files(
        &interaction("graph", declarations),
        &[
            ("modules/graph.js", MODULE),
            ("modules/helpers.js", MODULE),
            (
                "config/primary.js",
                r#"{"paths": {"graph": "modules/graph", "helpers": "modules/helpers"}}"#,
            ),
        ],
    );
    let resolved = |path| ModuleLocations {
        primary: Some(located(path, 7)),
        fallback: None,
    };
    assert_eq!(
        item(&files).modules,
        modules(&[
            ("graph", resolved("modules/graph.js")),
            ("helpers", resolved("modules/helpers.js")),
        ])
    );
}

/// The test of interpretation INT-026 of the conformance suite.
/// qti/content-packages#Module declared by the item
#[test]
fn a_module_the_item_declares_resolves_to_its_own_path() {
    let declarations = r#"      <qti-interaction-modules>
        <qti-interaction-module id="graph" primary-path="modules/graph.js"/>
      </qti-interaction-modules>
"#;
    let files = package_files(
        &interaction("graph", declarations),
        &[("modules/graph.js", MODULE)],
    );
    assert_eq!(
        item(&files).modules,
        modules(&[(
            "graph",
            ModuleLocations {
                primary: Some(located("modules/graph.js", 7)),
                fallback: None,
            }
        )])
    );
}

/// The test of interpretation INT-026 of the conformance suite.
#[test]
fn a_location_naming_a_file_the_package_lacks_counts_as_absent() {
    // As `fractions1.xml` of the `qti-examples` package `pci` writes its
    // locations: a primary path the package lacks, and the fallback path
    // the module is loaded from.
    let declarations = r#"      <qti-interaction-modules>
        <qti-interaction-module id="graph" primary-path="modules/graphXX.js" fallback-path="modules/graph.js"/>
      </qti-interaction-modules>
"#;
    let files = package_files(
        &interaction("graph", declarations),
        &[("modules/graph.js", MODULE)],
    );
    assert_eq!(
        item(&files).modules,
        modules(&[(
            "graph",
            ModuleLocations {
                primary: None,
                fallback: Some(located("modules/graph.js", 7)),
            }
        )])
    );
}

/// qti/content-packages#Files that begin with a byte order mark
#[test]
fn a_resolution_file_may_begin_with_a_byte_order_mark() {
    let resolution = "\u{feff}{\"paths\": {\"graph\": \"modules/graph\"}}";
    let files = package_files(
        &interaction("graph", ""),
        &[
            ("modules/graph.js", MODULE),
            ("modules/module_resolution.js", resolution),
        ],
    );
    let locations = ModuleLocations {
        primary: Some(located("modules/graph.js", 7)),
        fallback: None,
    };
    assert_eq!(item(&files).modules, modules(&[("graph", locations)]));
}

/// qti/content-packages#Module that two interactions declare
#[test]
fn a_module_resolves_through_the_first_interaction_whose_locations_name_a_file() {
    let declared = |path: &str| {
        format!(
            r#"      <qti-interaction-modules>
        <qti-interaction-module id="graph" primary-path="{path}"/>
      </qti-interaction-modules>
"#
        )
    };
    let body = format!(
        "{}\n{}",
        interaction("graph", &declared("modules/absent.js")),
        interaction("graph", &declared("modules/graph.js")).replace("RESPONSE", "RESPONSE2")
    );
    let mut files = package_files(&body, &[("modules/graph.js", MODULE)]);
    let second = r#"<qti-response-declaration identifier="RESPONSE2" cardinality="single" base-type="string"/>
  <qti-outcome-declaration"#;
    files[1].1 = files[1].1.replacen("<qti-outcome-declaration", second, 1);
    assert_eq!(
        item(&files).modules,
        modules(&[(
            "graph",
            ModuleLocations {
                primary: Some(located("modules/graph.js", 7)),
                fallback: None,
            }
        )])
    );
}

/// qti/content-packages#Unresolved module
#[test]
fn a_module_nothing_resolves_is_rejected_with_its_item() {
    let files = package_files(
        &interaction("graph", ""),
        &[(
            "modules/module_resolution.js",
            r#"{"paths": {"graph": "modules/graph"}}"#,
        )],
    );
    assert_eq!(
        support::rejections(&support::owned_text_archive(&files), Limits::default()),
        [
            "item.xml: module graph has no location that is a file of the package: not modules/graph.js"
        ]
    );
}

#[test]
fn a_rejected_module_is_told_with_two_of_its_locations() {
    let mut item = support::item("graphing", "", "", "");
    for number in 1..=3 {
        let declared = format!(
            r#"<qti-interaction-modules><qti-interaction-module id="graph" primary-path="{number}/graph" fallback-path="https://cdn.example/{number}.js"/></qti-interaction-modules>"#
        );
        let response = format!("RESPONSE{number}");
        let interaction = interaction("graph", &declared).replace("RESPONSE", &response);
        let declaration = format!(
            r#"<qti-response-declaration identifier="{response}" cardinality="single" base-type="string"/>"#
        );
        item = item
            .replacen(
                "  <qti-outcome-declaration",
                &(declaration + "  <qti-outcome-declaration"),
                1,
            )
            .replacen(
                "  </qti-item-body>",
                &(interaction + "  </qti-item-body>"),
                1,
            );
    }
    let mut files = package_files("", &[("modules/graph.js", MODULE)]);
    files[1].1 = item;
    assert_eq!(
        support::rejections(&support::owned_text_archive(&files), Limits::default()),
        [
            "item.xml: module graph has no location that is a file of the package: not 1/graph.js nor https://cdn.example/1.js"
        ]
    );
}

/// The test of interpretation INT-026 of the conformance suite.
/// qti/content-packages#Module at an absolute URL with a fallback in the package
#[test]
fn a_module_at_an_absolute_url_loads_from_its_fallback_in_the_package() {
    let declarations = r#"      <qti-interaction-modules>
        <qti-interaction-module id="graph" primary-path="https://cdn.example/graph.js" fallback-path="modules/graph.js"/>
      </qti-interaction-modules>
"#;
    let files = package_files(
        &interaction("graph", declarations),
        &[("modules/graph.js", MODULE)],
    );
    assert_eq!(
        item(&files).modules,
        modules(&[(
            "graph",
            ModuleLocations {
                primary: None,
                fallback: Some(located("modules/graph.js", 7)),
            }
        )])
    );
}

/// qti/content-packages#Module only at an absolute URL
#[test]
fn a_module_only_at_an_absolute_url_is_rejected_naming_the_url() {
    for url in ["//cdn.example/modules/graph", "javascript:alert(1)"] {
        let files = package_files(
            &interaction("graph", ""),
            &[(
                "modules/module_resolution.js",
                &format!(r#"{{"paths": {{"graph": "{url}"}}}}"#),
            )],
        );
        assert_eq!(
            support::rejections(&support::owned_text_archive(&files), Limits::default()),
            [format!(
                "item.xml: module graph has no location that is a file of the package: not {url}"
            )]
        );
    }
}

#[test]
fn a_resolution_file_that_is_not_one_is_rejected() {
    let declarations = r#"      <qti-interaction-modules>
        <qti-interaction-module id="graph" fallback-path="modules/graph"/>
      </qti-interaction-modules>
"#;
    let files = package_files(
        &interaction("graph", declarations),
        &[
            ("modules/graph.js", MODULE),
            (
                "modules/module_resolution.js",
                r#"{"paths": ["modules/graph"]}"#,
            ),
        ],
    );
    let error = Package::read(&support::owned_text_archive(&files), Limits::default())
        .expect_err("the resolution file is rejected");
    let [rejection] = error.rejections() else {
        panic!("the resolution file is the one problem: {error}")
    };
    assert_eq!(
        rejection.to_string(),
        "modules/module_resolution.js: the file is not a module resolution file"
    );
    assert!(
        rejection.failure.source().is_some(),
        "the failure carries the error of the JSON reader"
    );
}

#[test]
fn an_item_depends_on_the_resolution_files_its_modules_resolve_through() {
    let files = package_files(
        &interaction("graph", ""),
        &[
            ("modules/graph.js", MODULE),
            (
                "modules/module_resolution.js",
                r#"{"paths": {"graph": "modules/graph"}}"#,
            ),
        ],
    );
    let read = item(&files);
    let resolution_files: Vec<&str> = read
        .resolution_files
        .iter()
        .map(PackagePath::as_str)
        .collect();
    assert_eq!(resolution_files, ["modules/module_resolution.js"]);

    let package = Package::read(&support::owned_text_archive(&files), Limits::default())
        .expect("the package reads");
    let mut builder = PackageBuilder::new(Identifier::from_static("graphing"));
    builder.typed_file(
        read.source.path.clone(),
        ResourceType::Item,
        package
            .item(read.source.path.as_str())
            .expect("the package holds the item")
            .to_xml()
            .into(),
    );
    for path in ["modules/graph.js", "modules/module_resolution.js"] {
        let file = package.file(path).expect("the package holds the file");
        builder.typed_file(
            package_path(path).expect("a package path"),
            ResourceType::WebContent,
            file.bytes(),
        );
    }
    let archive = builder
        .build(Limits::default())
        .expect("the package builds");
    let built = Package::read(&archive, Limits::default()).expect("the package reads");
    let dependencies: Vec<&str> = built.manifest().resources[0]
        .dependencies
        .iter()
        .map(|dependency| {
            let resource = built
                .manifest()
                .resources
                .iter()
                .find(|resource| &resource.identifier == dependency)
                .expect("the dependency is a resource");
            resource.files[0].path.as_str()
        })
        .collect();
    assert_eq!(
        dependencies,
        ["modules/graph.js", "modules/module_resolution.js"]
    );
}

#[test]
fn modules_and_their_resolution_files_are_written_back() {
    let files = package_files(
        &interaction("graph", ""),
        &[
            ("modules/graph.js", MODULE),
            (
                "modules/module_resolution.js",
                r#"{"paths": {"graph": "modules/graph"}}"#,
            ),
        ],
    );
    let package = Package::read(&support::owned_text_archive(&files), Limits::default())
        .expect("the package reads");
    let written =
        Package::read(&package.write(), Limits::default()).expect("the written package reads");
    assert_eq!(written.items(), package.items());
    for path in ["modules/graph.js", "modules/module_resolution.js"] {
        let bytes = |package: &Package| package.file(path).map(PackagedFile::bytes);
        assert_eq!(bytes(&written), bytes(&package), "{path}");
    }
}

/// The item whose body is `body`, kept outside a package.
fn kept_item(body: &str) -> AssessmentItem {
    AssessmentItem::read(&support::item("graphing", "", body, "")).expect("the item reads")
}

/// The rejections of `error`, each as its message.
fn messages(error: PackageError) -> Vec<String> {
    error
        .into_iter()
        .map(|rejection| rejection.to_string())
        .collect()
}

/// The test of interpretation INT-026 of the conformance suite.
#[test]
fn an_item_outside_a_package_resolves_its_modules_as_one_inside() {
    let declarations = r#"      <qti-interaction-modules secondary-configuration="config/fallback.js">
        <qti-interaction-module id="helpers" primary-path="https://cdn.example/helpers.js" fallback-path="lib/helpers.js"/>
      </qti-interaction-modules>
"#;
    let item = kept_item(&interaction("graph", declarations));
    assert_eq!(
        ModuleResolution::resolution_files(&item),
        [
            file("config/fallback.js"),
            file("modules/module_resolution.js")
        ]
        .into()
    );
    let read = BTreeMap::from([(
        file("modules/module_resolution.js"),
        Bytes::from_static(br#"{"paths": {"graph": "modules/graph"}}"#).into(),
    )]);
    let resolution = ModuleResolution::read(&item, &read);
    assert_eq!(
        resolution.files(),
        [file("lib/helpers.js"), file("modules/graph.js")].into(),
        "the absolute URL names no file to look for"
    );
    let held = [file("modules/graph.js"), file("lib/helpers.js")];
    let resolved = resolution
        .resolve(&file("items/item.xml"), |path| held.contains(path))
        .expect("each module resolves");
    assert_eq!(
        resolved,
        modules(&[
            (
                "graph",
                ModuleLocations {
                    primary: Some(located("modules/graph.js", 7)),
                    fallback: None,
                }
            ),
            (
                "helpers",
                ModuleLocations {
                    primary: None,
                    fallback: Some(located("lib/helpers.js", 7)),
                }
            ),
        ])
    );
}

#[test]
fn an_item_outside_a_package_is_rejected_for_a_module_nothing_resolves() {
    let item = kept_item(&interaction("graph", ""));
    let read = BTreeMap::from([(
        file("modules/module_resolution.js"),
        Bytes::from_static(br#"{"paths": {"graph": "//cdn.example/modules/graph"}}"#).into(),
    )]);
    let error = ModuleResolution::read(&item, &read)
        .resolve(&file("items/item.xml"), |_| true)
        .expect_err("the module has no location among the files");
    assert_eq!(
        messages(error),
        [
            "items/item.xml: module graph has no location that is a file of the package: not //cdn.example/modules/graph"
        ]
    );
}

#[test]
fn an_item_outside_a_package_is_rejected_for_a_resolution_file_that_is_not_one() {
    let item = kept_item(&interaction("graph", ""));
    let read = BTreeMap::from([(
        file("modules/module_resolution.js"),
        Bytes::from_static(b"define([], {});").into(),
    )]);
    let error = ModuleResolution::read(&item, &read)
        .resolve(&file("items/item.xml"), |_| true)
        .expect_err("the resolution file is rejected");
    assert_eq!(
        messages(error),
        [
            "modules/module_resolution.js: the file is not a module resolution file",
            "items/item.xml: module graph has no location that is a file of the package",
        ]
    );
}
