//! The derivation of the coverage matrix's entries from the QTI 3.0.1 XSD.

use std::collections::BTreeSet;

use super::{Entry, Key, Matrix};
use crate::Result;
use crate::xsd::Schema;

/// Builds the entries of a schema, with no fixtures or reasons: one for each
/// element reachable from its top-level elements, those included, and one
/// for each attribute of each. Fails when the schema declares an element
/// that none of them reaches.
pub(crate) fn derive(schema: &Schema<'_>) -> Result<Matrix> {
    let elements = schema.reachable(schema.globals()?)?;
    let reachable_names: BTreeSet<&str> = elements.iter().map(|element| element.name).collect();
    let unreachable: Vec<_> = schema
        .declared_names()
        .into_iter()
        .filter(|name| !reachable_names.contains(name))
        .collect();
    if !unreachable.is_empty() {
        return Err(format!(
            "elements declared but not reachable from a top-level element: {}",
            unreachable.join(", ")
        )
        .into());
    }
    let mut matrix = Matrix::new();
    for element in elements {
        let attributes = schema.attributes(element)?;
        for attribute in std::iter::once(None).chain(attributes.into_iter().map(Some)) {
            matrix.insert(Key::new(element.name, attribute), Entry::default());
        }
    }
    Ok(matrix)
}

#[cfg(test)]
mod tests {
    use provatia_qti::xml::parse;

    use super::*;

    const SCHEMA: &str = r#"
        <xs:schema xmlns:xs="http://www.w3.org/2001/XMLSchema">
          <xs:element name="qti-item-body">
            <xs:complexType>
              <xs:sequence><xs:element name="p" type="Paragraph"/></xs:sequence>
              <xs:attribute name="class"/>
            </xs:complexType>
          </xs:element>
          <xs:complexType name="Paragraph"><xs:attribute name="id"/></xs:complexType>
        </xs:schema>"#;

    #[test]
    fn each_element_and_each_of_its_attributes_has_an_entry() {
        let root = parse(SCHEMA).expect("the schema is well-formed XML");
        let matrix = derive(&Schema::new(&root).expect("the schema is read"))
            .expect("the matrix is derived");
        let keys: Vec<String> = matrix.keys().map(ToString::to_string).collect();
        assert_eq!(
            keys,
            ["p", "p/@id", "qti-item-body", "qti-item-body/@class"]
        );
    }

    #[test]
    fn an_unreachable_declaration_is_an_error() {
        let schema_text = SCHEMA.replace(
            "</xs:schema>",
            "<xs:complexType name=\"Unused\"><xs:sequence><xs:element name=\"orphan\"/></xs:sequence></xs:complexType></xs:schema>",
        );
        let root = parse(&schema_text).expect("the schema is well-formed XML");
        let error = derive(&Schema::new(&root).expect("the schema is read"))
            .expect_err("an unreachable element is an error");
        assert_eq!(
            error.to_string(),
            "elements declared but not reachable from a top-level element: orphan"
        );
    }
}
