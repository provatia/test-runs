//! References to files under an `xml:base`, resolved in a package and in a
//! document read outside one.

use provatia_qti::{AssessmentItem, xml};
use provatia_qti_package::{AssetReference, Limits, package_path, resolve_bases};

use crate::support;

/// A manifest that declares the item `item.xml` with `images`.
fn manifest(images: &[&str]) -> String {
    let files = images.join(r#""/><file href=""#);
    support::manifest(&format!(
        r#"<resource identifier="item" type="imsqti_item_xmlv3p0" href="item.xml"><file href="item.xml"/><file href="{files}"/></resource>"#
    ))
}

/// The package paths of `assets`.
fn paths(assets: &[AssetReference]) -> Vec<&str> {
    assets.iter().map(|asset| asset.path.as_str()).collect()
}

#[test]
fn each_reference_under_a_base_names_its_file_from_the_document() {
    let body = |base: &str, inner: &str, moons: &str, mars: &str, other: &str| {
        format!(
            r#"<div xml:base="{base}"><p><img src="{moons}#phobos" alt="Moons"/></p><p xml:base="{inner}"><picture><source srcset="{mars} 1x, {other} 2x"/><img src="{mars}" alt="Mars"/></picture></p></div>"#
        )
    };
    let written = body(
        "images/",
        "../maps/",
        "moons.svg",
        "mars.svg",
        "../images/moons.svg",
    );
    let resolved = body(
        "",
        "",
        "images/moons.svg",
        "maps/mars.svg",
        "images/moons.svg",
    );
    let item = |body: &str| support::item("mars", "", body, "");
    let image = r#"<svg xmlns="http://www.w3.org/2000/svg"/>"#;
    let package = support::read(&[
        (
            "imsmanifest.xml",
            &manifest(&["images/moons.svg", "maps/mars.svg"]),
        ),
        ("item.xml", &item(&written)),
        ("images/moons.svg", image),
        ("maps/mars.svg", image),
    ]);
    let read = AssessmentItem::read(&item(&resolved)).expect("the item reads");
    assert_eq!(package.item("item.xml").as_ref(), Some(&read));
    assert_eq!(
        paths(&package.items()["item.xml"].assets),
        [
            "images/moons.svg",
            "maps/mars.svg",
            "images/moons.svg",
            "maps/mars.svg"
        ]
    );

    let mut tree = xml::parse(&item(&written)).expect("the item parses");
    let path = package_path("item.xml").expect("a package path");
    resolve_bases(&mut tree, &path).expect("each reference names a path");
    assert_eq!(AssessmentItem::read_tree(&tree), Ok(read));
}

/// qti/content-packages#Reference to no directory of the package
#[test]
fn a_reference_whose_base_names_no_directory_of_the_package_is_rejected() {
    let refused = |body: &str| {
        let item = support::item("mars", "", body, "");
        let archive = support::text_archive(&[
            ("imsmanifest.xml", &manifest(&["mars.png"])),
            ("item.xml", &item),
            ("mars.png", "PNG"),
        ]);
        let mut tree = xml::parse(&item).expect("the item parses");
        let path = package_path("item.xml").expect("a package path");
        let error = resolve_bases(&mut tree, &path).err();
        (
            support::rejections(&archive, Limits::default()),
            error.map(|error| error.to_string()),
        )
    };
    let unresolved = "item.xml: mars.png does not resolve to a file of the package";
    let image = |src: &str| format!(r#"<p><img src="{src}" alt="Mars"/></p>"#);
    assert_eq!(
        refused(&format!(
            r#"<div xml:base="https://example.org/">{}</div>"#,
            image("mars.png")
        )),
        (vec![unresolved.to_owned()], Some(unresolved.to_owned()))
    );
    let absolute = "https://example.org/mars.png";
    assert_eq!(
        refused(&format!(
            r#"<div xml:base="images/">{}</div>"#,
            image(absolute)
        )),
        (
            vec![format!(
                "item.xml: {absolute} is an absolute URL, and every asset is a file of the package"
            )],
            None
        ),
        "an absolute URL is told as it is written"
    );
}
