//! The parts of an XML Schema that the coverage check and the model check
//! read: the elements it declares, the attributes each may carry, and the
//! elements each may contain.
//!
//! An element name may be declared more than once with different types, so an
//! element is identified by its name together with its type. Attributes and
//! content are resolved through type derivation, attribute groups, model
//! groups, and element references. Wildcards (`xs:any`, `xs:anyAttribute`) name
//! nothing and are skipped. An element the schema declares is taken to be in
//! its target namespace, where the QTI XSD's `elementFormDefault="qualified"`
//! places local declarations as well as top-level ones.

use std::collections::{BTreeSet, HashMap};
use std::fmt;

use provatia_qti::Position;
use provatia_qti::xml::{Element, Name, XML};

use crate::Result;

/// The namespace of XML Schema, whose built-in types it names.
const XS: &str = "http://www.w3.org/2001/XMLSchema";

/// An element declaration: its name, its namespace, and, when its type is
/// complex, the position of the `xs:complexType` that defines it, which
/// identifies it in the schema document. Elements of another namespace are
/// referred to by their qualified name, whose prefix the schema declares,
/// and have no type here, since their schemas declare them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct DeclaredElement<'a> {
    pub(crate) name: &'a str,
    pub(crate) namespace: Option<&'a str>,
    complex_type: Option<Position>,
}

/// An element of a schema, or an attribute of one, by the names the schema
/// writes: `p`, `m3:math`, `p/@xml:lang`. An element the schema declares with
/// several types has the attributes of them all.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Entry {
    pub(crate) element: String,
    pub(crate) attribute: Option<String>,
}

impl Entry {
    pub(crate) fn new(element: &str, attribute: Option<&str>) -> Self {
        Self {
            element: element.to_owned(),
            attribute: attribute.map(str::to_owned),
        }
    }
}

impl fmt::Display for Entry {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.attribute {
            Some(attribute) => write!(f, "{}/@{attribute}", self.element),
            None => f.write_str(&self.element),
        }
    }
}

/// The named components of a schema document.
pub(crate) struct Schema<'a> {
    root: &'a Element,
    target_namespace: Option<&'a str>,
    /// The namespace each prefix the `xs:schema` element declares binds.
    prefixes: HashMap<&'a str, &'a str>,
    /// The namespace the `xs:schema` element declares as its default.
    default_namespace: Option<&'a str>,
    /// The top-level components, by the local name of the XML Schema element
    /// that declares each, and by its own name.
    components: HashMap<(&'a str, &'a str), &'a Element>,
    complex_types_by_position: HashMap<Position, &'a Element>,
}

impl<'a> Schema<'a> {
    /// Indexes the top-level components of an `xs:schema` element.
    pub(crate) fn new(root: &'a Element) -> Result<Self> {
        if root.name.local != "schema" {
            return Err(format!(
                "expected an xs:schema root element, found {}",
                root.qualified
            )
            .into());
        }
        let components = root
            .elements()
            .filter_map(|element| {
                let name = attribute(element, "name")?;
                Some(((element.name.local.as_str(), name), element))
            })
            .collect();
        let mut complex_types_by_position = HashMap::new();
        collect_complex_types(root, &mut complex_types_by_position);
        let prefixes = root
            .namespaces
            .iter()
            .filter_map(|declaration| {
                let prefix = declaration.prefix.as_deref()?;
                Some((prefix, declaration.namespace.as_str()))
            })
            .collect();
        let default_namespace = root
            .namespaces
            .iter()
            .find(|declaration| declaration.prefix.is_none() && !declaration.namespace.is_empty())
            .map(|declaration| declaration.namespace.as_str());
        Ok(Self {
            root,
            target_namespace: attribute(root, "targetNamespace"),
            prefixes,
            default_namespace,
            components,
            complex_types_by_position,
        })
    }

    /// The top-level component named `name` that an XML Schema element
    /// named `kind` declares.
    fn component(&self, kind: &str, name: &str) -> Result<&'a Element> {
        self.components
            .get(&(kind, name))
            .copied()
            .ok_or_else(|| format!("no top-level xs:{kind} named {name}").into())
    }

    /// The namespace of a name written with `prefix` in the document, or
    /// with no prefix, which the default namespace qualifies.
    fn namespace(&self, prefix: Option<&str>) -> Result<Option<&'a str>> {
        match prefix {
            None => Ok(self.default_namespace),
            Some("xml") => Ok(Some(XML)),
            Some(prefix) => self
                .prefixes
                .get(prefix)
                .copied()
                .map(Some)
                .ok_or_else(|| format!("the prefix {prefix} is not declared").into()),
        }
    }

    /// The top-level element declared with this name.
    pub(crate) fn global(&self, name: &str) -> Result<DeclaredElement<'a>> {
        self.declared(self.component("element", name)?)
    }

    /// Every top-level element.
    pub(crate) fn globals(&self) -> Result<Vec<DeclaredElement<'a>>> {
        children_named(self.root, "element")
            .map(|declaration| self.declared(declaration))
            .collect()
    }

    /// The name by which the schema writes the element `name` of a document,
    /// when it is of a namespace the schema names.
    pub(crate) fn written(&self, name: &Name) -> Option<String> {
        let namespace = name.namespace.as_deref();
        if namespace == self.target_namespace {
            return Some(name.local.clone());
        }
        let (prefix, _) = self
            .prefixes
            .iter()
            .find(|(_, bound)| Some(**bound) == namespace)?;
        Some(format!("{prefix}:{}", name.local))
    }

    /// The attributes an element may carry, by qualified name.
    pub(crate) fn attributes(&self, element: DeclaredElement<'a>) -> Result<BTreeSet<&'a str>> {
        let mut attributes = BTreeSet::new();
        if let Some(complex_type) = self.complex_type(element) {
            self.collect_attributes(complex_type, &mut attributes)?;
        }
        Ok(attributes)
    }

    /// The elements an element may contain.
    pub(crate) fn children(
        &self,
        element: DeclaredElement<'a>,
    ) -> Result<BTreeSet<DeclaredElement<'a>>> {
        let mut children = BTreeSet::new();
        if let Some(complex_type) = self.complex_type(element) {
            self.collect_particles(complex_type, &mut children)?;
        }
        Ok(children)
    }

    /// Every element reachable from `roots`, and every attribute of each.
    pub(crate) fn entries(
        &self,
        roots: impl IntoIterator<Item = DeclaredElement<'a>>,
    ) -> Result<BTreeSet<Entry>> {
        let mut entries = BTreeSet::new();
        for element in self.reachable(roots)? {
            entries.insert(Entry::new(element.name, None));
            for attribute in self.attributes(element)? {
                entries.insert(Entry::new(element.name, Some(attribute)));
            }
        }
        Ok(entries)
    }

    /// The elements reachable from `roots`, the roots included.
    pub(crate) fn reachable(
        &self,
        roots: impl IntoIterator<Item = DeclaredElement<'a>>,
    ) -> Result<BTreeSet<DeclaredElement<'a>>> {
        let mut seen = BTreeSet::new();
        let mut pending: Vec<_> = roots.into_iter().collect();
        while let Some(element) = pending.pop() {
            if seen.insert(element) {
                pending.extend(self.children(element)?);
            }
        }
        Ok(seen)
    }

    fn complex_type(&self, element: DeclaredElement<'a>) -> Option<&'a Element> {
        element
            .complex_type
            .and_then(|position| self.complex_types_by_position.get(&position).copied())
    }

    /// The namespace of the elements the schema declares, written on the
    /// root element of a document.
    pub(crate) fn target_namespace(&self) -> Option<&'a str> {
        self.target_namespace
    }

    /// The element an `xs:element` particle declares or refers to.
    fn declared(&self, declaration: &'a Element) -> Result<DeclaredElement<'a>> {
        if let Some(reference) = attribute(declaration, "ref") {
            let Some((prefix, _)) = reference.split_once(':') else {
                return self.global(reference);
            };
            return Ok(DeclaredElement {
                name: reference,
                namespace: self.namespace(Some(prefix))?,
                complex_type: None,
            });
        }
        let name = attribute(declaration, "name").ok_or("xs:element with neither name nor ref")?;
        let complex_type = match attribute(declaration, "type") {
            Some(type_name) => self.named_type(type_name)?.map(|element| element.position),
            None => children_named(declaration, "complexType")
                .next()
                .map(|element| element.position),
        };
        Ok(DeclaredElement {
            name,
            namespace: self.target_namespace,
            complex_type,
        })
    }

    /// The `xs:complexType` a type name refers to, its prefix resolved in
    /// the document, or `None` for a simple type: one of XML Schema's
    /// built-in types, or one the document declares.
    fn named_type(&self, type_name: &str) -> Result<Option<&'a Element>> {
        let (prefix, local) = match type_name.split_once(':') {
            Some((prefix, local)) => (Some(prefix), local),
            None => (None, type_name),
        };
        let namespace = self.namespace(prefix)?;
        if namespace == Some(XS) {
            return Ok(None);
        }
        if namespace != self.target_namespace {
            return Err(format!("type {type_name} is not in the target namespace").into());
        }
        if self.components.contains_key(&("simpleType", local)) {
            return Ok(None);
        }
        self.component("complexType", local).map(Some)
    }

    fn collect_attributes(
        &self,
        container: &'a Element,
        out: &mut BTreeSet<&'a str>,
    ) -> Result<()> {
        for child in container.elements() {
            match child.name.local.as_str() {
                "attribute" => {
                    let name = attribute(child, "name")
                        .or_else(|| attribute(child, "ref"))
                        .ok_or("xs:attribute with neither name nor ref")?;
                    out.insert(name);
                }
                "attributeGroup" => {
                    let reference =
                        attribute(child, "ref").ok_or("xs:attributeGroup reference without ref")?;
                    self.collect_attributes(self.component("attributeGroup", reference)?, out)?;
                }
                "simpleContent" | "complexContent" => {
                    for derivation in child.elements() {
                        if let Some(base) = attribute(derivation, "base")
                            && let Some(base_type) = self.named_type(base)?
                        {
                            self.collect_attributes(base_type, out)?;
                        }
                        self.collect_attributes(derivation, out)?;
                    }
                }
                _ => {}
            }
        }
        Ok(())
    }

    fn collect_particles(
        &self,
        container: &'a Element,
        out: &mut BTreeSet<DeclaredElement<'a>>,
    ) -> Result<()> {
        for child in container.elements() {
            match child.name.local.as_str() {
                "element" => {
                    out.insert(self.declared(child)?);
                }
                "sequence" | "choice" | "all" => self.collect_particles(child, out)?,
                "group" => {
                    let reference =
                        attribute(child, "ref").ok_or("xs:group reference without ref")?;
                    self.collect_particles(self.component("group", reference)?, out)?;
                }
                "complexContent" => {
                    for derivation in child.elements() {
                        if derivation.name.local == "extension" {
                            let base =
                                attribute(derivation, "base").ok_or("xs:extension without base")?;
                            if let Some(base_type) = self.named_type(base)? {
                                self.collect_particles(base_type, out)?;
                            }
                        }
                        self.collect_particles(derivation, out)?;
                    }
                }
                _ => {}
            }
        }
        Ok(())
    }
}

/// The value of the unqualified attribute `local` of `element`.
fn attribute<'a>(element: &'a Element, local: &str) -> Option<&'a str> {
    element
        .attribute(None, local)
        .map(|attribute| attribute.value.as_str())
}

/// The child elements of `element` named `local`, whatever their namespace.
fn children_named<'a>(element: &'a Element, local: &'a str) -> impl Iterator<Item = &'a Element> {
    element
        .elements()
        .filter(move |child| child.name.local == local)
}

fn collect_complex_types<'a>(element: &'a Element, out: &mut HashMap<Position, &'a Element>) {
    if element.name.local == "annotation" {
        return;
    }
    if element.name.local == "complexType" {
        out.insert(element.position, element);
    }
    for child in element.elements() {
        collect_complex_types(child, out);
    }
}

#[cfg(test)]
mod tests {
    use provatia_qti::xml::parse;

    use super::*;

    const SCHEMA: &str = r###"
        <xs:schema xmlns:xs="http://www.w3.org/2001/XMLSchema" xmlns="urn:target" xmlns:m="urn:math"
            targetNamespace="urn:target" elementFormDefault="qualified">
          <xs:attributeGroup name="common">
            <xs:attribute name="class"/>
            <xs:anyAttribute namespace="##other"/>
          </xs:attributeGroup>
          <xs:group name="inline">
            <xs:choice><xs:element ref="b"/><xs:element ref="m:math"/></xs:choice>
          </xs:group>
          <xs:complexType name="BaseType">
            <xs:sequence><xs:element name="label" type="xs:string"/></xs:sequence>
            <xs:attribute name="id"/>
            <xs:attributeGroup ref="common"/>
          </xs:complexType>
          <xs:complexType name="DerivedType">
            <xs:complexContent>
              <xs:extension base="BaseType">
                <xs:sequence><xs:group ref="inline"/></xs:sequence>
                <xs:attribute ref="xml:lang"/>
              </xs:extension>
            </xs:complexContent>
          </xs:complexType>
          <xs:complexType name="RestrictedType">
            <xs:complexContent>
              <xs:restriction base="BaseType">
                <xs:sequence/>
              </xs:restriction>
            </xs:complexContent>
          </xs:complexType>
          <xs:simpleType name="Code"><xs:restriction base="xs:string"/></xs:simpleType>
          <xs:element name="a" type="DerivedType"/>
          <xs:element name="b">
            <xs:complexType><xs:attribute name="href"/></xs:complexType>
          </xs:element>
          <xs:element name="r" type="RestrictedType"/>
          <xs:element name="c" type="Code"/>
        </xs:schema>"###;

    fn names<'a>(elements: &BTreeSet<DeclaredElement<'a>>) -> Vec<&'a str> {
        elements.iter().map(|element| element.name).collect()
    }

    #[test]
    fn a_type_name_is_resolved_through_its_prefix() {
        let root = parse(
            r#"<xs:schema xmlns:xs="http://www.w3.org/2001/XMLSchema" xmlns:xsd="http://www.w3.org/2001/XMLSchema" xmlns:t="urn:t" targetNamespace="urn:t">
  <xs:complexType name="Named"><xs:attribute name="code" type="xsd:string"/></xs:complexType>
  <xs:element name="a" type="t:Named"/>
  <xs:element name="b" type="xsd:string"/>
</xs:schema>"#,
        )
        .expect("the schema is well-formed XML");
        let schema = Schema::new(&root).expect("the schema reads");
        let a = schema.global("a").expect("the schema declares a");
        assert!(
            a.complex_type.is_some(),
            "t:Named is the complex type of the target namespace"
        );
        let b = schema.global("b").expect("the schema declares b");
        assert!(b.complex_type.is_none(), "xsd:string is a built-in type");
    }

    #[test]
    fn extension_inherits_attributes_and_content_of_its_base() {
        let root = parse(SCHEMA).expect("the schema is well-formed XML");
        let schema = Schema::new(&root).expect("the schema is read");
        let a = schema.global("a").expect("the schema declares the element");
        let attributes: Vec<_> = schema
            .attributes(a)
            .expect("the attributes are found")
            .into_iter()
            .collect();
        assert_eq!(attributes, ["class", "id", "xml:lang"]);
        assert_eq!(
            names(&schema.children(a).expect("the children are found")),
            ["b", "label", "m:math"]
        );
    }

    #[test]
    fn restriction_inherits_attributes_and_replaces_content() {
        let root = parse(SCHEMA).expect("the schema is well-formed XML");
        let schema = Schema::new(&root).expect("the schema is read");
        let r = schema.global("r").expect("the schema declares the element");
        assert_eq!(
            schema
                .attributes(r)
                .expect("the attributes are found")
                .into_iter()
                .collect::<Vec<_>>(),
            ["class", "id"]
        );
        assert!(
            schema
                .children(r)
                .expect("the children are found")
                .is_empty()
        );
    }

    #[test]
    fn anonymous_and_simple_types_resolve() {
        let root = parse(SCHEMA).expect("the schema is well-formed XML");
        let schema = Schema::new(&root).expect("the schema is read");
        let b = schema.global("b").expect("the schema declares the element");
        assert_eq!(
            schema
                .attributes(b)
                .expect("the attributes are found")
                .into_iter()
                .collect::<Vec<_>>(),
            ["href"]
        );
        let c = schema.global("c").expect("the schema declares the element");
        assert!(
            schema
                .attributes(c)
                .expect("the attributes are found")
                .is_empty()
        );
    }

    #[test]
    fn entries_are_the_elements_the_roots_reach_and_the_attributes_of_each() {
        let root = parse(SCHEMA).expect("the schema is well-formed XML");
        let schema = Schema::new(&root).expect("the schema is read");
        let r = schema.global("r").expect("the schema declares the element");
        let a = schema.global("a").expect("the schema declares the element");
        let written = |root| -> Vec<String> {
            schema
                .entries([root])
                .expect("the entries are found")
                .iter()
                .map(ToString::to_string)
                .collect()
        };
        assert_eq!(written(r), ["r", "r/@class", "r/@id"]);
        assert_eq!(
            written(a),
            [
                "a",
                "a/@class",
                "a/@id",
                "a/@xml:lang",
                "b",
                "b/@href",
                "label",
                "m:math"
            ]
        );
    }

    #[test]
    fn an_element_of_a_document_has_the_name_the_schema_writes() {
        let root = parse(SCHEMA).expect("the schema is well-formed XML");
        let schema = Schema::new(&root).expect("the schema is read");
        let document = parse(
            r#"<t:a xmlns:t="urn:target" xmlns="urn:math"><math/><other xmlns="urn:other"/></t:a>"#,
        )
        .expect("the document is well-formed XML");
        let written: Vec<_> = std::iter::once(&document)
            .chain(document.elements())
            .map(|element| schema.written(&element.name))
            .collect();
        assert_eq!(
            written,
            [Some("a".to_owned()), Some("m:math".to_owned()), None]
        );
    }

    #[test]
    fn unknown_type_is_an_error() {
        let root = parse(r#"<xs:schema xmlns:xs="http://www.w3.org/2001/XMLSchema"><xs:element name="a" type="Missing"/></xs:schema>"#).expect("the schema is well-formed XML");
        let schema = Schema::new(&root).expect("the schema is read");
        assert_eq!(
            schema
                .global("a")
                .expect_err("an unknown type is an error")
                .to_string(),
            "no top-level xs:complexType named Missing"
        );
    }

    #[test]
    fn declared_elements_are_in_the_target_namespace_and_references_in_their_prefix() {
        let root = parse(SCHEMA).expect("the schema is well-formed XML");
        let schema = Schema::new(&root).expect("the schema is read");
        let a = schema.global("a").expect("the schema declares the element");
        let namespaces: Vec<_> = schema
            .children(a)
            .expect("the children are found")
            .into_iter()
            .map(|child| (child.name, child.namespace))
            .collect();
        assert_eq!(
            namespaces,
            [
                ("b", Some("urn:target")),
                ("label", Some("urn:target")),
                ("m:math", Some("urn:math")),
            ]
        );
        assert_eq!(schema.target_namespace(), Some("urn:target"));
    }

    #[test]
    fn reference_with_an_undeclared_prefix_is_an_error() {
        let root = parse(r#"<xs:schema xmlns:xs="http://www.w3.org/2001/XMLSchema"><xs:element name="a"><xs:complexType><xs:sequence><xs:element ref="n:math"/></xs:sequence></xs:complexType></xs:element></xs:schema>"#).expect("the schema is well-formed XML");
        let schema = Schema::new(&root).expect("the schema is read");
        let a = schema.global("a").expect("the schema declares the element");
        assert_eq!(
            schema
                .children(a)
                .expect_err("an undeclared prefix is an error")
                .to_string(),
            "the prefix n is not declared"
        );
    }
}
