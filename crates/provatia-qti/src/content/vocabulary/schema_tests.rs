//! The declarations of `mathml` and `ssml` against the schemas they state,
//! those the QTI 3.0.1 XSD imports, as `conformance/fetch-sources.sh`
//! fetches them: elements of both vocabularies, right and wrong where a
//! declaration decides, are valid here exactly where `xmllint` finds them
//! valid.

use std::collections::BTreeSet;
use std::fs;
use std::num::NonZero;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::thread;

use super::{global_element, mathml, ssml, validation};
use crate::element::read::Reporter;
use crate::xml::{self, Element};

/// The schema documents, below `conformance/sources/purl.imsglobal.org/spec/`.
const SCHEMAS: [&str; 8] = [
    "mathml/v3p0/schema/xsd/mathml3.xsd",
    "mathml/v3p0/schema/xsd/mathml3-common.xsd",
    "mathml/v3p0/schema/xsd/mathml3-content.xsd",
    "mathml/v3p0/schema/xsd/mathml3-presentation.xsd",
    "mathml/v3p0/schema/xsd/mathml3-strict-content.xsd",
    "ssml/v1p1/schema/xsd/ssmlv1p1-core.xsd",
    "ssml/v1p1/schema/xsd/synthesis-nonamespace.xsd",
    "w3/2001/schema/xsd/xml.xsd",
];

/// A schema whose one element holds elements that the schemas declare.
const PROBES: &str = r###"<xs:schema xmlns:xs="http://www.w3.org/2001/XMLSchema">
<xs:import namespace="http://www.w3.org/1998/Math/MathML" schemaLocation="https://purl.imsglobal.org/spec/mathml/v3p0/schema/xsd/mathml3.xsd"/>
<xs:import namespace="http://www.w3.org/2001/10/synthesis" schemaLocation="https://purl.imsglobal.org/spec/ssml/v1p1/schema/xsd/ssmlv1p1-core.xsd"/>
<xs:element name="probes"><xs:complexType><xs:sequence>
<xs:any namespace="##other" processContents="strict" minOccurs="0" maxOccurs="unbounded"/>
</xs:sequence></xs:complexType></xs:element>
</xs:schema>"###;

/// Values on either side of the bounds of the types, separated by `|`,
/// beside those the schemas name themselves.
const VALUES: &str = "| |x|x y|1| 1 |-1|+1|0|-0|1.5|-.5|5.|1 2|1e3|18446744073709551615|\
    18446744073709551616|a:b|a:b:c|1a|en|en-GB|en_GB|toolonglanguage|2em|-2.ex|.5in|5%|2 em|2xx|\
    -.em|thinmathspace|negativethickmathspace|veryverythinmathspace|veryveryverythinmathspace|\
    verymediummathspace|1em 2em|1em 2em 3em|auto 1em|+20% height|-2em depth|20 %|#fff|#FfF000|\
    #ffff|#ggg|Red| teal |reds|{left}|{left  decimalpoint} {center}|{left|{}|top 1|axis -3|top1|\
    250ms|+2.5s|-3s|3 s|10Hz|+10Hz|1x5Hz|Hz|+10%|10st|-2st|+6dB|-.5dB|6db|x-sampa|xsampa|\
    (0%,+20Hz)|(0%,+20Hz) (50%,high)|(0%,20)|(1%,-2st)|name age|name x|left right|\
    top axis|solid none|true false| high";

/// Values `xmllint` judges otherwise than the library, by the attributes
/// that take them: it holds an `anyURI` to the syntax of a URI and a `QName`
/// to a declared prefix, which the library leaves to a validator; it takes
/// `NMTOKENS` without a token, unlike XML Schema Part 2, section 3.3.5; and
/// it refuses whitespace around an `unsignedLong`, which the type's
/// `whiteSpace` facet collapses (section 4.3.6), and a sign, which the
/// library reads as `nonNegativeInteger`, its base type, writes it
/// (sections 2.4.2 and 3.3.20.1), though section 3.3.21.1 writes an
/// `unsignedLong` as digits alone.
fn is_judged_otherwise(attribute: &str, value: &str) -> bool {
    match attribute {
        "altimg" | "cdgroup" | "definitionURL" | "href" | "src" | "uri" | "xml:base" => {
            value.contains(['%', ':', '#', '{'])
        }
        "class" | "languages" => value == " " || (value.is_empty() && attribute == "class"),
        "length" => matches!(value, " 1 " | "+1" | "-0"),
        "role" => value == "a:b",
        _ => false,
    }
}

/// The elements whose content model has an order, and the elements such a
/// model tells apart.
const ORDERED: &str = "m:apply m:bvar m:cerror m:declare m:interval m:lambda m:list m:mlongdiv \
    m:mmultiscripts m:munderover m:semantics m:vector s:speak";
const TOLD_APART: &str = "m:annotation m:bvar m:ci m:csymbol m:degree m:lowlimit m:mi \
    m:mprescripts m:none m:uplimit s:meta s:w x:x";

/// What an element is written in, so that the elements declared only inside
/// another are met, and the attributes and content of which one at least
/// makes it valid there.
const SURROUNDINGS: [(&str, &str); 3] = [
    ("", ""),
    ("<m:mrow>", "</m:mrow>"),
    (r#"<s:speak version="1.1" xml:lang="en">"#, "</s:speak>"),
];
const FILLINGS: [(&str, &str); 16] = [
    ("", ""),
    ("", "<m:ci/>"),
    ("", "<m:ci/><m:ci/>"),
    ("", "<m:ci/><m:ci/><m:ci/>"),
    ("", "<m:csymbol/>"),
    ("", "<m:mtd/>"),
    (r#" actiontype="a""#, "<m:ci/>"),
    (r#" version="1.1" xml:lang="en""#, ""),
    (r#" alias="a""#, ""),
    (r#" interpret-as="a""#, ""),
    (r#" ph="a""#, ""),
    (r#" name="a""#, ""),
    (r#" xml:lang="en""#, ""),
    (r#" ref="a""#, ""),
    (r#" content="a""#, ""),
    (r#" uri="a" xml:id="a""#, ""),
];

#[test]
fn a_declaration_admits_what_its_schema_admits() {
    let names = Names::read();
    let elements: Vec<Probe> = names.elements.iter().map(|name| Probe::new(name)).collect();
    let told_apart: Vec<Probe> = TOLD_APART.split(' ').map(Probe::new).collect();
    let mut probes = Vec::new();
    for element in &elements {
        let bare = format!("<{}/>", element.name);
        probes.push(format!(r#"<s:sub alias="a"><x:x>{bare}</x:x></s:sub>"#));
        probes.push(bare);
        probes.push(element.holding(&format!("{} ", element.content)));
        probes.push(element.holding(&format!("{} x", element.content)));
        for child in &elements {
            probes.push(element.holding(&child.element(child.content)));
        }
        for child in &told_apart {
            let child = child.element(child.content);
            probes.push(element.holding(&format!("<m:ci/>{child}")));
            probes.push(element.holding(&format!("<s:w/>{child}")));
        }
    }
    for element in ORDERED.split(' ').map(Probe::new) {
        let children = || told_apart.iter().map(|child| child.element(child.content));
        for first in children() {
            for second in children() {
                for third in children() {
                    probes.push(element.holding(&format!("{first}{second}{third}")));
                }
            }
        }
    }
    for attribute in &names.attributes {
        let (declaring, others): (Vec<&Probe>, Vec<&Probe>) = elements
            .iter()
            .partition(|element| element.declares(attribute));
        // Where many elements declare the attribute, each is asked with some
        // of the values, and all of them with every value.
        let parts = if declaring.len() > 8 { 8 } else { 1 };
        let mut accepted = None;
        for (index, element) in declaring.into_iter().enumerate() {
            for (offset, value) in names.values.iter().enumerate() {
                if (index + offset) % parts != 0 || is_judged_otherwise(attribute, value) {
                    continue;
                }
                let probe = element.carrying(attribute, value);
                if accepted.is_none() && is_valid(&probe) {
                    accepted = Some(value);
                }
                probes.push(probe);
            }
        }
        // Elsewhere, the schema is asked with a value that the attribute
        // has, so that only its name is wrong.
        let value = accepted.map_or("1", String::as_str);
        probes.extend(
            others
                .iter()
                .map(|element| element.carrying(attribute, value)),
        );
    }
    // On every processor: these are by far the most that a test here reads.
    let processors = thread::available_parallelism().map_or(1, NonZero::get);
    thread::scope(|scope| {
        for probes in probes.chunks(probes.len().div_ceil(processors)) {
            scope.spawn(|| {
                for (probe, valid) in probes.iter().zip(valid_to_xmllint(probes)) {
                    assert_eq!(is_valid(probe), valid, "{probe}");
                }
            });
        }
    });
}

/// An element that is valid here, if one of [`SURROUNDINGS`] and one of
/// [`FILLINGS`] make it so.
struct Probe {
    name: String,
    surroundings: (&'static str, &'static str),
    attributes: &'static str,
    content: &'static str,
}

impl Probe {
    fn new(name: &str) -> Self {
        let filled = |surroundings, (attributes, content)| Self {
            name: name.to_owned(),
            surroundings,
            attributes,
            content,
        };
        SURROUNDINGS
            .into_iter()
            .flat_map(|surroundings| FILLINGS.map(|filling| filled(surroundings, filling)))
            .find(|probe| is_valid(&probe.holding(probe.content)))
            .unwrap_or_else(|| filled(SURROUNDINGS[0], FILLINGS[0]))
    }

    /// The element alone, with `content` in place of its own.
    fn element(&self, content: &str) -> String {
        let Self {
            name, attributes, ..
        } = self;
        format!("<{name}{attributes}>{content}</{name}>")
    }

    /// The element in its surroundings, with `content` in place of its own.
    fn holding(&self, content: &str) -> String {
        let (before, after) = self.surroundings;
        format!("{before}{}{after}", self.element(content))
    }

    /// The element in its surroundings, with `value` as its `attribute`.
    fn carrying(&self, attribute: &str, value: &str) -> String {
        let (before, after) = self.surroundings;
        let Self { name, content, .. } = self;
        let others: Vec<&str> = self
            .attributes
            .split(' ')
            .filter(|other| !other.starts_with(&format!("{attribute}=")))
            .collect();
        let others = others.join(" ");
        format!(r#"{before}<{name}{others} {attribute}="{value}">{content}</{name}>{after}"#)
    }

    /// Whether the declaration here of the element names `attribute`.
    fn declares(&self, attribute: &str) -> bool {
        let root = document(&format!("<{} {attribute}=\"\"/>", self.name));
        let element = root.elements().next().expect("a probe is an element");
        let declaration = match self.name.as_str() {
            "m:semantics" => &mathml::SEMANTICS,
            "s:lexicon" => &ssml::LEXICON,
            "s:meta" => &ssml::META,
            "s:metadata" => &ssml::METADATA,
            _ => match global_element(&element.name) {
                Some((_, declaration)) => declaration,
                None => return false,
            },
        };
        declaration
            .attributes()
            .any(|declared| declared.value(&element.attributes[0].name).is_some())
    }
}

/// The names and values the schemas write, with the prefixes of the probes.
struct Names {
    elements: BTreeSet<String>,
    attributes: BTreeSet<String>,
    values: BTreeSet<String>,
}

impl Names {
    fn read() -> Self {
        let owned = str::to_owned;
        let mut names = Self {
            elements: BTreeSet::from(["m:x", "s:x"].map(owned)),
            attributes: BTreeSet::from(["x:other", "m:x", "s:x"].map(owned)),
            values: VALUES.split('|').map(owned).collect(),
        };
        for schema in SCHEMAS {
            let path = conformance()
                .join("sources/purl.imsglobal.org/spec")
                .join(schema);
            let text = fs::read_to_string(&path).unwrap_or_else(|error| {
                panic!(
                    "{}: {error}: run conformance/fetch-sources.sh",
                    path.display()
                )
            });
            let root = xml::parse(&text).expect("the schema is well-formed XML");
            let prefix = if schema.starts_with("ssml") { "s" } else { "m" };
            names.add(&root, prefix, schema.starts_with("w3"));
        }
        names
    }

    /// Adds those of `schema`, whose elements have `prefix`, and whose
    /// attributes are those of the XML namespace if `of_xml`.
    fn add(&mut self, schema: &Element, prefix: &str, of_xml: bool) {
        for element in schema.elements() {
            let written = |local: &str| element.attribute(None, local).map(|found| &found.value);
            let name = written("name");
            let value = written("value").filter(|value| !value.is_empty());
            match (element.name.local.as_str(), name, value) {
                ("element", Some(name), _) => {
                    self.elements.insert(format!("{prefix}:{name}"));
                }
                ("attribute", Some(name), _) => {
                    let prefix = if of_xml { "xml:" } else { "" };
                    self.attributes.insert(format!("{prefix}{name}"));
                }
                ("enumeration", _, Some(value)) => {
                    self.values.insert(value.clone());
                }
                _ => {}
            }
            self.add(element, prefix, of_xml);
        }
    }
}

/// Whether the element `probe` is valid here.
fn is_valid(probe: &str) -> bool {
    let root = document(probe);
    let element = root.elements().next().expect("a probe is an element");
    global_element(&element.name).is_some_and(|(_, declaration)| {
        let mut reporter = Reporter::recording(&root);
        validation::element(&mut reporter, element, declaration);
        reporter.is_empty()
    })
}

fn document(probe: &str) -> Element {
    xml::parse(&written_document(probe)).expect("a probe is well-formed XML")
}

/// `probes` on the lines after the first, in an element that binds their
/// prefixes.
fn written_document(probes: &str) -> String {
    format!(
        "<probes xmlns:m=\"http://www.w3.org/1998/Math/MathML\" \
         xmlns:s=\"http://www.w3.org/2001/10/synthesis\" xmlns:x=\"urn:x\">\n{probes}\n</probes>"
    )
}

/// Whether each of `probes` is valid to `xmllint`, which names the line of
/// each violation.
fn valid_to_xmllint(probes: &[String]) -> Vec<bool> {
    let directory = tempfile::tempdir().expect("the directory is created");
    let [schema, file] = ["probes.xsd", "probes.xml"].map(|name| directory.path().join(name));
    fs::write(&schema, PROBES).expect("the schema is written");
    fs::write(&file, written_document(&probes.join("\n"))).expect("the probes are written");
    let output = Command::new("xmllint")
        .args(["--noout", "--nonet", "--stream", "--schema"])
        .args([&schema, &file])
        .env("XML_CATALOG_FILES", conformance().join("catalog.xml"))
        .output()
        .expect("xmllint runs; install libxml2's xmllint");
    let report = String::from_utf8_lossy(&output.stderr);
    let mut valid = vec![true; probes.len()];
    for violation in report
        .lines()
        .filter(|line| line.contains("Schemas validity error"))
    {
        let line = violation
            .split(':')
            .nth(1)
            .and_then(|line| line.parse::<usize>().ok());
        valid[line.expect("xmllint names the line") - 2] = false;
    }
    assert!(valid.contains(&false), "xmllint finds violations: {report}");
    valid
}

fn conformance() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../conformance")
}
