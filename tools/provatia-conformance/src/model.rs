//! The model check: the elements and attributes of an XSD, the QTI 3.0.1
//! XSD or that of the QTI 3 profile of AccessForAll PNP 3.0, that the model
//! of `provatia-qti` does not read.
//!
//! The check learns what the model reads from the library itself. Starting
//! from the top-level elements it is given, it writes a probe document that
//! places an element where the XSD allows it, below elements the model has
//! been seen to read, with every attribute the XSD declares for it, and asks
//! `provatia_qti::modeled` whether the model read the element and which of
//! the attributes. An element the model reads opens its children to probing
//! in turn. The entries are those of the coverage matrix, so an element name
//! the XSD declares with several types is read when any of them is.

use std::collections::BTreeSet;
use std::fmt;
use std::path::Path;

use provatia_qti::{modeled, xml};

use crate::Result;
use crate::matrix::Key;
use crate::xsd::{DeclaredElement, Schema};

/// The entries of an XSD and those the model does not read.
pub(crate) struct Report {
    /// The XSD's name, as the report's title gives it.
    xsd: &'static str,
    elements: usize,
    attributes: usize,
    missing: Vec<Key>,
}

impl Report {
    /// Probes the model with the elements and attributes of `schema`, the
    /// XSD named `xsd`, that `roots`, top-level elements, reach.
    pub(crate) fn new<'a>(
        xsd: &'static str,
        schema: &Schema<'a>,
        roots: &[DeclaredElement<'a>],
    ) -> Result<Self> {
        let mut entries = BTreeSet::new();
        for element in schema.reachable(roots.iter().copied())? {
            entries.insert(Key::new(element.name, None));
            for attribute in schema.attributes(element)? {
                entries.insert(Key::new(element.name, Some(attribute)));
            }
        }
        let read = read_entries(schema, roots)?;
        Ok(Self {
            xsd,
            elements: entries.iter().filter(|key| key.attribute.is_none()).count(),
            attributes: entries.iter().filter(|key| key.attribute.is_some()).count(),
            missing: entries
                .into_iter()
                .filter(|key| !read.contains(key))
                .collect(),
        })
    }

    /// Whether the model reads every element and attribute.
    pub(crate) fn passes(&self) -> bool {
        self.missing.is_empty()
    }
}

impl fmt::Display for Report {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let missing_elements = self
            .missing
            .iter()
            .filter(|key| key.attribute.is_none())
            .count();
        let missing_attributes = self.missing.len() - missing_elements;
        writeln!(f, "Model of the {}", self.xsd)?;
        writeln!(
            f,
            "  elements not modelled:    {missing_elements} of {}",
            self.elements
        )?;
        writeln!(
            f,
            "  attributes not modelled:  {missing_attributes} of {}",
            self.attributes
        )?;
        if !self.missing.is_empty() {
            writeln!(f, "Not modelled:")?;
            for key in &self.missing {
                writeln!(f, "  {key}")?;
            }
        }
        Ok(())
    }
}

/// The reports of the QTI 3.0.1 XSD at `qti_xsd` and of the XSD of the PNP
/// profile at `pnp_xsd`. The model reads one candidate's PNP document, so
/// the PNP profile's XSD is probed from its root `access-for-all-pnp`
/// alone, as `conformance/README.md` explains.
pub(crate) fn reports(qti_xsd: &Path, pnp_xsd: &Path) -> Result<[Report; 2]> {
    let qti_root = xml::parse(&crate::read(qti_xsd)?)?;
    let qti = Schema::new(&qti_root)?;
    let pnp_root = xml::parse(&crate::read(pnp_xsd)?)?;
    let pnp = Schema::new(&pnp_root)?;
    Ok([
        Report::new("QTI 3.0.1 XSD", &qti, &qti.globals()?)?,
        Report::new(
            "XSD of the PNP profile",
            &pnp,
            &[pnp.global("access-for-all-pnp")?],
        )?,
    ])
}

/// The entries the model reads: each element read in a probe, and each
/// attribute read from it, probed from `roots`.
fn read_entries<'a>(schema: &Schema<'a>, roots: &[DeclaredElement<'a>]) -> Result<BTreeSet<Key>> {
    let mut read = BTreeSet::new();
    let mut reached = BTreeSet::new();
    let mut pending: Vec<Vec<DeclaredElement<'a>>> = roots.iter().map(|root| vec![*root]).collect();
    while let Some(path) = pending.pop() {
        let element = *path.last().ok_or("a probe places at least one element")?;
        if reached.contains(&element) {
            continue;
        }
        let Some(attributes) = probe(schema, &path)? else {
            continue;
        };
        read.insert(Key::new(element.name, None));
        read.extend(
            attributes
                .iter()
                .map(|attribute| Key::new(element.name, Some(attribute))),
        );
        reached.insert(element);
        for child in schema.children(element)? {
            if !reached.contains(&child) {
                let mut longer = path.clone();
                longer.push(child);
                pending.push(longer);
            }
        }
    }
    Ok(read)
}

/// Probes the last element of `path` with every attribute the XSD declares
/// for it, and returns the attributes the model read from it, or `None` when
/// the model did not read the element.
fn probe(schema: &Schema<'_>, path: &[DeclaredElement<'_>]) -> Result<Option<Vec<String>>> {
    let element = *path.last().ok_or("a probe places at least one element")?;
    let attributes: Vec<_> = schema.attributes(element)?.into_iter().collect();
    let text = probe_document(schema.target_namespace(), path, &attributes);
    let root = xml::parse(&text).map_err(|error| format!("{error} in the probe\n{text}"))?;
    let mut probed = &root;
    for _ in 1..path.len() {
        probed = probed
            .elements()
            .next()
            .ok_or("a probe nests one element in another")?;
    }
    Ok(modeled(&root)
        .into_iter()
        .find(|read| std::ptr::eq(read.element, probed))
        .map(|read| {
            read.attributes
                .iter()
                .map(|attribute| attribute.qualified.clone())
                .collect()
        }))
}

/// The text of a probe: the elements of `path`, each inside the one before
/// it and on a line of its own, the last carrying `attributes` with empty
/// values. Elements of the target namespace are written without a prefix,
/// and an element of another namespace declares its prefix.
fn probe_document(
    target_namespace: Option<&str>,
    path: &[DeclaredElement<'_>],
    attributes: &[&str],
) -> String {
    let mut text = String::new();
    for (depth, element) in path.iter().enumerate() {
        text.push('<');
        text.push_str(element.name);
        if depth == 0
            && let Some(namespace) = target_namespace
        {
            push_attribute(&mut text, "xmlns", namespace);
        }
        if let (Some((prefix, _)), Some(namespace)) =
            (element.name.split_once(':'), element.namespace)
        {
            push_attribute(&mut text, &format!("xmlns:{prefix}"), namespace);
        }
        if depth + 1 == path.len() {
            for attribute in attributes {
                push_attribute(&mut text, attribute, "");
            }
            text.push_str("/>\n");
        } else {
            text.push_str(">\n");
        }
    }
    for element in path.iter().rev().skip(1) {
        text.push_str("</");
        text.push_str(element.name);
        text.push_str(">\n");
    }
    text
}

/// Appends ` name="value"` to a start tag, escaping the value.
fn push_attribute(text: &mut String, name: &str, value: &str) {
    text.push(' ');
    text.push_str(name);
    text.push_str("=\"");
    for character in value.chars() {
        match character {
            '&' => text.push_str("&amp;"),
            '<' => text.push_str("&lt;"),
            '"' => text.push_str("&quot;"),
            other => text.push(other),
        }
    }
    text.push('"');
}

#[cfg(test)]
mod tests {
    use std::collections::{BTreeMap, VecDeque};

    use provatia_qti::xml::parse;

    use super::*;

    /// A schema of an item whose body may hold an element of the QTI
    /// namespace and one of another namespace, neither of which the model
    /// reads, and whose root carries one attribute the model does not read.
    const SCHEMA: &str = r#"
        <xs:schema xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0"
            targetNamespace="http://www.imsglobal.org/xsd/imsqtiasi_v3p0"
            xmlns:xs="http://www.w3.org/2001/XMLSchema" xmlns:sample="urn:sample:model-check"
            elementFormDefault="qualified">
          <xs:element name="qti-assessment-item">
            <xs:complexType>
              <xs:sequence>
                <xs:element name="qti-item-body">
                  <xs:complexType>
                    <xs:choice>
                      <xs:element name="qti-sample-unread"/>
                      <xs:element ref="sample:unread"/>
                    </xs:choice>
                  </xs:complexType>
                </xs:element>
              </xs:sequence>
              <xs:attribute name="identifier"/>
              <xs:attribute name="sample-unread"/>
              <xs:attribute name="time-dependent"/>
              <xs:attribute name="title"/>
              <xs:attribute ref="xml:lang"/>
            </xs:complexType>
          </xs:element>
        </xs:schema>"#;

    #[test]
    fn elements_and_attributes_the_model_does_not_read_are_reported_by_name() {
        let root = parse(SCHEMA).expect("the schema is well-formed XML");
        let schema = Schema::new(&root).expect("the schema is read");
        let roots = schema.globals().expect("the top-level elements are found");
        let report = Report::new("sample XSD", &schema, &roots).expect("the model is probed");
        assert!(!report.passes());
        let missing: Vec<_> = report.missing.iter().map(ToString::to_string).collect();
        assert_eq!(
            missing,
            [
                "qti-assessment-item/@sample-unread",
                "qti-sample-unread",
                "sample:unread",
            ]
        );
        let text = report.to_string();
        assert!(text.starts_with("Model of the sample XSD\n"), "{text}");
        assert!(
            text.contains("elements not modelled:    2 of 4\n"),
            "{text}"
        );
        assert!(
            text.contains("attributes not modelled:  1 of 5\n"),
            "{text}"
        );
        assert!(text.contains("  qti-sample-unread\n"), "{text}");
    }

    #[test]
    fn a_schema_the_model_reads_entirely_passes() {
        let root = parse(
            r#"<xs:schema xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0"
                   targetNamespace="http://www.imsglobal.org/xsd/imsqtiasi_v3p0"
                   xmlns:xs="http://www.w3.org/2001/XMLSchema" elementFormDefault="qualified">
                 <xs:element name="qti-assessment-item">
                   <xs:complexType><xs:attribute name="identifier"/></xs:complexType>
                 </xs:element>
               </xs:schema>"#,
        )
        .expect("the schema is well-formed XML");
        let schema = Schema::new(&root).expect("the schema is read");
        let roots = schema.globals().expect("the top-level elements are found");
        let report = Report::new("sample XSD", &schema, &roots).expect("the model is probed");
        assert!(report.passes(), "{report}");
    }

    #[test]
    fn a_pnp_document_is_probed_from_its_root_alone() {
        let root = parse(
            r#"<xs:schema xmlns="http://www.imsglobal.org/xsd/qti/qtiv3p0/imsafa3p0pnp_v1p0"
                   targetNamespace="http://www.imsglobal.org/xsd/qti/qtiv3p0/imsafa3p0pnp_v1p0"
                   xmlns:xs="http://www.w3.org/2001/XMLSchema" elementFormDefault="qualified">
                 <xs:element name="access-for-all-pnp">
                   <xs:complexType>
                     <xs:choice>
                       <xs:element name="sign-language">
                         <xs:complexType><xs:attribute ref="xml:lang"/></xs:complexType>
                       </xs:element>
                       <xs:element name="sample-unread"/>
                     </xs:choice>
                   </xs:complexType>
                 </xs:element>
                 <xs:element name="sample-records">
                   <xs:complexType>
                     <xs:sequence><xs:element ref="access-for-all-pnp"/></xs:sequence>
                   </xs:complexType>
                 </xs:element>
               </xs:schema>"#,
        )
        .expect("the schema is well-formed XML");
        let schema = Schema::new(&root).expect("the schema is read");
        let roots = [schema
            .global("access-for-all-pnp")
            .expect("the schema declares the element")];
        let report = Report::new("sample XSD", &schema, &roots).expect("the model is probed");
        let missing: Vec<_> = report.missing.iter().map(ToString::to_string).collect();
        assert_eq!(missing, ["sample-unread"]);
    }

    #[test]
    fn a_probe_nests_its_path_and_declares_each_namespace() {
        let root = parse(SCHEMA).expect("the schema is well-formed XML");
        let schema = Schema::new(&root).expect("the schema is read");
        let item = schema
            .global("qti-assessment-item")
            .expect("the schema declares the element");
        let body = schema
            .children(item)
            .expect("the children are found")
            .into_iter()
            .next()
            .expect("the item holds a body");
        let foreign = schema
            .children(body)
            .expect("the children are found")
            .into_iter()
            .find(|child| child.name == "sample:unread")
            .expect("the body may hold the element of another namespace");
        let text = probe_document(
            schema.target_namespace(),
            &[item, body, foreign],
            &["kind", "xml:lang"],
        );
        assert_eq!(
            text,
            "<qti-assessment-item xmlns=\"http://www.imsglobal.org/xsd/imsqtiasi_v3p0\">\n\
             <qti-item-body>\n\
             <sample:unread xmlns:sample=\"urn:sample:model-check\" kind=\"\" xml:lang=\"\"/>\n\
             </qti-item-body>\n\
             </qti-assessment-item>\n"
        );
    }

    /// The roots of the content whose elements the model reads by the
    /// content models of `provatia-qti`, inside the document roots.
    const CONTENT_ROOTS: [&str; 6] = [
        "qti-catalog-info",
        "qti-item-body",
        "qti-modal-feedback",
        "qti-rubric-block",
        "qti-stimulus-body",
        "qti-test-feedback",
    ];

    /// The elements that hold elements of any name.
    const HOLDERS_OF_ANY: [&str; 3] = ["qti-custom-interaction", "template", "xi:include"];

    /// The check of [`Report`] meets each element in one place the XSD
    /// admits it; this meets it in all of them, and in each place of the
    /// content where the XSD does not admit it.
    #[test]
    fn content_is_read_where_the_xsd_admits_it_and_nowhere_else() {
        let repository = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let text = crate::read(&repository.join(crate::QTI_XSD))
            .expect("the XSD is read; run conformance/fetch-sources.sh");
        let root = parse(&text).expect("the XSD is well-formed XML");
        let schema = Schema::new(&root).expect("the XSD is read");
        let mut holders: BTreeMap<DeclaredElement<'_>, Vec<DeclaredElement<'_>>> = BTreeMap::new();
        let mut paths: VecDeque<Vec<DeclaredElement<'_>>> = schema
            .globals()
            .expect("the top-level elements are found")
            .into_iter()
            .filter(|root| root.name.starts_with("qti-assessment-"))
            .map(|root| vec![root])
            .collect();
        while let Some(path) = paths.pop_front() {
            let holder = path[path.len() - 1];
            if holders.contains_key(&holder)
                || HOLDERS_OF_ANY.contains(&holder.name)
                || holder.namespace != schema.target_namespace()
            {
                continue;
            }
            for child in schema.children(holder).expect("the children are found") {
                paths.push_back([path.as_slice(), &[child]].concat());
            }
            holders.insert(holder, path);
        }
        // An element of another type has the same name in some places.
        let elements: BTreeMap<&str, DeclaredElement<'_>> = schema
            .reachable(holders.keys().copied())
            .expect("the elements are found")
            .into_iter()
            .map(|element| (element.name, element))
            .collect();
        let in_content =
            |path: &[DeclaredElement<'_>]| path.iter().any(|at| CONTENT_ROOTS.contains(&at.name));
        let mut wrong = Vec::new();
        for (holder, path) in holders.iter().filter(|(_, path)| in_content(path)) {
            let admitted: BTreeSet<&str> = schema
                .children(*holder)
                .expect("the children are found")
                .iter()
                .map(|child| child.name)
                .collect();
            for (name, element) in &elements {
                let placed = [path.as_slice(), &[*element]].concat();
                let read = probe(&schema, &placed)
                    .expect("the model is probed")
                    .is_some();
                if read != admitted.contains(name) {
                    wrong.push(format!("{name} in {}: read {read}", holder.name));
                }
            }
        }
        assert_eq!(wrong, Vec::<String>::new());
    }
}
