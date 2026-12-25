//! Variable declarations: the types of variables and the values they start
//! with.

use super::{AreaMapping, InterpolationTable, LookupTable, Mapping, MatchTable, Value};
use crate::content_inspection::Views;
use crate::diagnostics::{DocumentError, Location};
use crate::read::{self, Attributes, Children, Read, Reporter};
use crate::simple_types::{Identifier, Lexical, NonNegative, qti_enumeration};
use crate::variable_value::repeated_field;
use crate::write::{self, WriteXml, Writer, WrittenAttributes};
use crate::xml::{Element, QTI};

qti_enumeration! {
    /// How many values a variable holds and how they are arranged.
    Cardinality {
        /// An unordered collection of values.
        Multiple = "multiple",
        /// An ordered collection of values.
        Ordered = "ordered",
        /// A collection of named fields.
        Record = "record",
        /// One value.
        Single = "single",
    }
}

qti_enumeration! {
    /// The type of the values a variable holds.
    BaseType {
        /// `true` or `false`.
        Boolean = "boolean",
        /// A pair of identifiers from a source to a destination.
        DirectedPair = "directedPair",
        /// A length of time in seconds.
        Duration = "duration",
        /// A file with its media type.
        File = "file",
        /// A double-precision number.
        Float = "float",
        /// An identifier.
        Identifier = "identifier",
        /// A whole number.
        Integer = "integer",
        /// An unordered pair of identifiers.
        Pair = "pair",
        /// A point of a graphic, as two integers.
        Point = "point",
        /// Text.
        String = "string",
        /// A URI.
        Uri = "uri",
    }
}

qti_enumeration! {
    /// Who, other than response processing, gives an outcome its value.
    ExternalScored {
        /// A person scores it.
        Human = "human",
        /// A program other than the one delivering the item scores it.
        ExternalMachine = "externalMachine",
    }
}

/// A `qti-default-value`: the value a variable starts with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DefaultValue {
    /// A description of the value.
    pub interpretation: Option<String>,
    /// The values, one for a single variable and any number for a container.
    pub values: Vec<Value>,
}

impl DefaultValue {
    /// Reads the default value that may come next among `children`, those
    /// of the declaration that `header` opens.
    fn optional(
        reporter: &mut Reporter,
        children: &mut Children<'_>,
        header: &Header,
    ) -> Read<Option<Self>> {
        children
            .optional("qti-default-value")
            .map(|child| Self::read(reporter, child, header))
            .transpose()
    }

    fn read(reporter: &mut Reporter, element: &Element, header: &Header) -> Read<Self> {
        let (interpretation, values) = read_container(reporter, element, header)?;
        Ok(Self {
            interpretation,
            values,
        })
    }
}

impl WriteXml for DefaultValue {
    fn write(&self, writer: &mut Writer) {
        write_container(
            writer,
            "qti-default-value",
            self.interpretation.as_ref(),
            &self.values,
        );
    }
}

/// A `qti-correct-response`: the response that is correct.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CorrectResponse {
    /// A description of the response.
    pub interpretation: Option<String>,
    /// The values of the response.
    pub values: Vec<Value>,
}

impl CorrectResponse {
    fn read(reporter: &mut Reporter, element: &Element, header: &Header) -> Read<Self> {
        let (interpretation, values) = read_container(reporter, element, header)?;
        Ok(Self {
            interpretation,
            values,
        })
    }
}

impl WriteXml for CorrectResponse {
    fn write(&self, writer: &mut Writer) {
        write_container(
            writer,
            "qti-correct-response",
            self.interpretation.as_ref(),
            &self.values,
        );
    }
}

/// A `qti-context-declaration`: a variable whose value the delivery
/// context, not processing, gives, and which every item of a test shares.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContextDeclaration {
    /// The variable's identifier.
    pub identifier: Identifier,
    /// How many values the variable holds.
    pub cardinality: Cardinality,
    /// The type of its values; absent for a record.
    pub base_type: Option<BaseType>,
    /// The value the variable takes when the context gives none.
    pub default_value: Option<DefaultValue>,
    /// Where the declaration was read from.
    pub location: Location,
}

impl ContextDeclaration {
    pub(crate) fn read(reporter: &mut Reporter, element: &Element) -> Read<Self> {
        let mut attributes = Attributes::new(element);
        let header = Header::read(reporter, element, &mut attributes);
        attributes.finish(reporter);
        let mut children = Children::new(reporter, element);
        let default_value = DefaultValue::optional(reporter, &mut children, &header);
        children.finish(reporter);
        Ok(Self {
            identifier: header.identifier?,
            cardinality: header.cardinality?,
            base_type: header.base_type?,
            default_value: default_value?,
            location: Location::of(element),
        })
    }
}

impl WriteXml for ContextDeclaration {
    fn write(&self, writer: &mut Writer) {
        let attributes = written_header(&self.identifier, &self.cardinality, self.base_type);
        writer.elements("qti-context-declaration", attributes, |writer| {
            write::each(writer, self.default_value.as_slice());
        });
    }
}

/// A `qti-response-declaration`: a variable that holds a candidate's response.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResponseDeclaration {
    /// The variable's identifier.
    pub identifier: Identifier,
    /// How many values the variable holds.
    pub cardinality: Cardinality,
    /// The type of its values; absent for a record.
    pub base_type: Option<BaseType>,
    /// The value the variable takes at the start of the first attempt.
    pub default_value: Option<DefaultValue>,
    /// The correct response.
    pub correct_response: Option<CorrectResponse>,
    /// How `qti-map-response` turns the variable's values into a float.
    pub mapping: Option<Mapping>,
    /// How `qti-map-response-point` turns the variable's points into a
    /// float.
    pub area_mapping: Option<AreaMapping>,
    /// Where the declaration was read from.
    pub location: Location,
}

impl ResponseDeclaration {
    pub(crate) fn read(reporter: &mut Reporter, element: &Element) -> Read<Self> {
        let mut attributes = Attributes::new(element);
        let header = Header::read(reporter, element, &mut attributes);
        attributes.finish(reporter);
        let mut children = Children::new(reporter, element);
        let default_value = DefaultValue::optional(reporter, &mut children, &header);
        let correct_response = children
            .optional("qti-correct-response")
            .map(|child| CorrectResponse::read(reporter, child, &header));
        let mapping = children.read_optional(reporter, "qti-mapping", Mapping::read);
        let area_mapping = children.read_optional(reporter, "qti-area-mapping", AreaMapping::read);
        children.finish(reporter);
        Ok(Self {
            identifier: header.identifier?,
            cardinality: header.cardinality?,
            base_type: header.base_type?,
            default_value: default_value?,
            correct_response: correct_response.transpose()?,
            mapping: mapping?,
            area_mapping: area_mapping?,
            location: Location::of(element),
        })
    }
}

impl WriteXml for ResponseDeclaration {
    fn write(&self, writer: &mut Writer) {
        let attributes = written_header(&self.identifier, &self.cardinality, self.base_type);
        writer.elements("qti-response-declaration", attributes, |writer| {
            write::each(writer, self.default_value.as_slice());
            write::each(writer, self.correct_response.as_slice());
            write::each(writer, self.mapping.as_slice());
            write::each(writer, self.area_mapping.as_slice());
        });
    }
}

/// A `qti-outcome-declaration`: a variable set by processing, such as a score.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutcomeDeclaration {
    /// The variable's identifier.
    pub identifier: Identifier,
    /// How many values the variable holds.
    pub cardinality: Cardinality,
    /// The type of its values; absent for a record.
    pub base_type: Option<BaseType>,
    /// The views the variable is intended for.
    pub view: Option<Views>,
    /// A description of the variable.
    pub interpretation: Option<String>,
    /// A URI of a longer description.
    pub long_interpretation: Option<String>,
    /// The upper bound of the values the variable normally takes.
    pub normal_maximum: Option<Lexical<f64>>,
    /// The lower bound of the values the variable normally takes.
    pub normal_minimum: Option<Lexical<f64>>,
    /// The value at and above which mastery is shown.
    pub mastery_value: Option<Lexical<f64>>,
    /// Who scores the outcome, when response processing does not.
    pub external_scored: Option<ExternalScored>,
    /// The identifier of the item variable this test variable maps.
    pub variable_identifier_ref: Option<Identifier>,
    /// The value the variable starts with.
    pub default_value: Option<DefaultValue>,
    /// The table through which `qti-lookup-outcome-value` sets the variable.
    pub lookup_table: Option<LookupTable>,
    /// Where the declaration was read from.
    pub location: Location,
}

impl OutcomeDeclaration {
    /// Reads an outcome declaration document, whose root is a
    /// `qti-outcome-declaration`, from its tree, which may have changed
    /// since it was parsed. Each diagnostic is at the position the tree
    /// gives the node it concerns.
    ///
    /// ```
    /// use provatia_qti::{OutcomeDeclaration, xml};
    ///
    /// let root = xml::parse(r#"<qti-outcome-declaration xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0"
    ///     identifier="SCORE" cardinality="single" base-type="float"/>"#)?;
    /// assert_eq!(OutcomeDeclaration::read_tree(&root)?.identifier.as_str(), "SCORE");
    /// # Ok::<(), provatia_qti::DocumentError>(())
    /// ```
    ///
    /// # Errors
    ///
    /// Returns the diagnostics of a tree that violates the QTI 3.0.1
    /// binding.
    pub fn read_tree(root: &Element) -> Result<Self, DocumentError> {
        read::tree(
            root,
            QTI,
            "qti-outcome-declaration",
            Self::read,
            crate::validate::outcome_declaration,
        )
    }

    /// Writes the declaration as a document whose root is the
    /// `qti-outcome-declaration`, as a content package holds an outcome
    /// declaration resource, which [`OutcomeDeclaration::read_tree`] reads
    /// back to an equal model.
    ///
    /// ```
    /// use provatia_qti::{OutcomeDeclaration, xml};
    ///
    /// let root = xml::parse(r#"<qti-outcome-declaration xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0"
    ///     identifier="SCORE" cardinality="single" base-type="float" normal-maximum="3"/>"#)?;
    /// let declaration = OutcomeDeclaration::read_tree(&root)?;
    /// let written = xml::parse(&declaration.to_xml())?;
    /// assert_eq!(OutcomeDeclaration::read_tree(&written)?, declaration);
    /// # Ok::<(), provatia_qti::DocumentError>(())
    /// ```
    #[must_use]
    pub fn to_xml(&self) -> String {
        Writer::document(self)
    }

    pub(crate) fn read(reporter: &mut Reporter, element: &Element) -> Read<Self> {
        let mut attributes = Attributes::new(element);
        let header = Header::read(reporter, element, &mut attributes);
        let view = attributes.optional(reporter, "view");
        let interpretation = attributes.optional(reporter, "interpretation");
        let long_interpretation = attributes.optional(reporter, "long-interpretation");
        let normal_maximum = attributes
            .optional(reporter, "normal-maximum")
            .map(|maximum| maximum.map(|NonNegative(maximum)| maximum));
        let normal_minimum = attributes.optional(reporter, "normal-minimum");
        let mastery_value = attributes.optional(reporter, "mastery-value");
        let external_scored = attributes.optional(reporter, "external-scored");
        let variable_identifier_ref = attributes.optional(reporter, "variable-identifier-ref");
        attributes.finish(reporter);
        let mut children = Children::new(reporter, element);
        let default_value = DefaultValue::optional(reporter, &mut children, &header);
        let lookup_table = if let Some(child) = children.optional("qti-match-table") {
            Some(MatchTable::read(reporter, child).map(LookupTable::MatchTable))
        } else {
            children.optional("qti-interpolation-table").map(|child| {
                InterpolationTable::read(reporter, child).map(LookupTable::InterpolationTable)
            })
        };
        children.finish(reporter);
        Ok(Self {
            identifier: header.identifier?,
            cardinality: header.cardinality?,
            base_type: header.base_type?,
            view: view?,
            interpretation: interpretation?,
            long_interpretation: long_interpretation?,
            normal_maximum: normal_maximum?,
            normal_minimum: normal_minimum?,
            mastery_value: mastery_value?,
            external_scored: external_scored?,
            variable_identifier_ref: variable_identifier_ref?,
            default_value: default_value?,
            lookup_table: lookup_table.transpose()?,
            location: Location::of(element),
        })
    }
}

impl WriteXml for OutcomeDeclaration {
    fn write(&self, writer: &mut Writer) {
        let attributes = written_header(&self.identifier, &self.cardinality, self.base_type)
            .with_optional("view", self.view.as_ref())
            .with_optional("interpretation", self.interpretation.as_ref())
            .with_optional("long-interpretation", self.long_interpretation.as_ref())
            .with_optional("normal-maximum", self.normal_maximum.as_ref())
            .with_optional("normal-minimum", self.normal_minimum.as_ref())
            .with_optional("mastery-value", self.mastery_value.as_ref())
            .with_optional("external-scored", self.external_scored)
            .with_optional(
                "variable-identifier-ref",
                self.variable_identifier_ref.as_ref(),
            );
        writer.elements("qti-outcome-declaration", attributes, |writer| {
            write::each(writer, self.default_value.as_slice());
            write::each(writer, self.lookup_table.as_slice());
        });
    }
}

/// A `qti-template-declaration`: a variable that template processing gives
/// a value before the candidate sees the item, so that the item stands for
/// the clones its values make.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TemplateDeclaration {
    /// The variable's identifier.
    pub identifier: Identifier,
    /// How many values the variable holds.
    pub cardinality: Cardinality,
    /// The type of its values; absent for a record.
    pub base_type: Option<BaseType>,
    /// Whether the variable's value is substituted for object parameter
    /// values that match its name; absent means false.
    pub param_variable: Option<Lexical<bool>>,
    /// Whether the variable's value is substituted for the identifiers that
    /// match its name in MathML expressions; absent means false.
    pub math_variable: Option<Lexical<bool>>,
    /// The value the variable starts with.
    pub default_value: Option<DefaultValue>,
    /// Where the declaration was read from.
    pub location: Location,
}

impl TemplateDeclaration {
    pub(crate) fn read(reporter: &mut Reporter, element: &Element) -> Read<Self> {
        let mut attributes = Attributes::new(element);
        let header = Header::read(reporter, element, &mut attributes);
        let param_variable = attributes.optional(reporter, "param-variable");
        let math_variable = attributes.optional(reporter, "math-variable");
        attributes.finish(reporter);
        let mut children = Children::new(reporter, element);
        let default_value = DefaultValue::optional(reporter, &mut children, &header);
        children.finish(reporter);
        Ok(Self {
            identifier: header.identifier?,
            cardinality: header.cardinality?,
            base_type: header.base_type?,
            param_variable: param_variable?,
            math_variable: math_variable?,
            default_value: default_value?,
            location: Location::of(element),
        })
    }
}

impl WriteXml for TemplateDeclaration {
    fn write(&self, writer: &mut Writer) {
        let attributes = written_header(&self.identifier, &self.cardinality, self.base_type)
            .with_optional("param-variable", self.param_variable.as_ref())
            .with_optional("math-variable", self.math_variable.as_ref());
        writer.elements("qti-template-declaration", attributes, |writer| {
            write::each(writer, self.default_value.as_slice());
        });
    }
}

/// The attributes that open every variable declaration, as read.
struct Header {
    identifier: Read<Identifier>,
    cardinality: Read<Cardinality>,
    base_type: Read<Option<BaseType>>,
}

impl Header {
    /// Reads the attributes of `element`, reporting the base type of a
    /// record: "Variables with record cardinality have no base-type" (QTI
    /// 3.0.1 information model, Table 5.34.3).
    fn read(reporter: &mut Reporter, element: &Element, attributes: &mut Attributes<'_>) -> Self {
        let header = Self {
            identifier: attributes.required(reporter, "identifier"),
            cardinality: attributes.required(reporter, "cardinality"),
            base_type: attributes.optional(reporter, "base-type"),
        };
        if matches!(header.cardinality, Ok(Cardinality::Record)) && header.values().is_some() {
            reporter.report(
                element.position,
                format!(
                    "{} has record cardinality, so it must have no base-type",
                    element.name.local
                ),
            );
        }
        header
    }

    /// The base type the declaration's values are read as. An invalid base
    /// type is reported already; the values are then read without one, so
    /// that their own violations are reported too.
    fn values(&self) -> Option<BaseType> {
        self.base_type.as_ref().ok().copied().flatten()
    }
}

/// The attributes that open every variable declaration, as written.
fn written_header<'a>(
    identifier: &'a Identifier,
    cardinality: &'a Cardinality,
    base_type: Option<BaseType>,
) -> WrittenAttributes<'a> {
    WrittenAttributes::new()
        .with("identifier", identifier)
        .with("cardinality", cardinality)
        .with_optional("base-type", base_type)
}

/// Reads the interpretation and the `qti-value` children of a value
/// container, `qti-default-value` or `qti-correct-response`, of the
/// declaration that `header` opens, reporting one of several values where a
/// variable of single cardinality holds one.
fn read_container(
    reporter: &mut Reporter,
    element: &Element,
    header: &Header,
) -> Read<(Option<String>, Vec<Value>)> {
    let mut attributes = Attributes::new(element);
    let interpretation = attributes.optional(reporter, "interpretation");
    attributes.finish(reporter);
    let mut children = Children::new(reporter, element);
    let (cardinality, declared) = (header.cardinality.as_ref().ok().copied(), header.values());
    let values = children.at_least_one(reporter, "qti-value", |reporter, element| {
        let value = Value::read(reporter, element, declared)?;
        match (cardinality, value.base_type, declared) {
            (Some(Cardinality::Record), ..) if value.field_identifier.is_none() => {
                reporter.report(
                    element.position,
                    "qti-value of a record needs a field-identifier",
                );
            }
            (Some(cardinality), Some(own), Some(declared))
                if cardinality != Cardinality::Record && own != declared =>
            {
                reporter.report(
                    element.position,
                    format!(
                        "qti-value has the base-type {own}, but its variable has the base type \
                         {declared}"
                    ),
                );
            }
            _ => {}
        }
        Ok(value)
    });
    children.finish(reporter);
    let (interpretation, values) = (interpretation?, values?);
    if matches!(cardinality, Some(Cardinality::Single)) && values.len() > 1 {
        reporter.report(
            element.position,
            format!(
                "{} of a variable of single cardinality holds {} values; expected 1",
                element.qualified,
                values.len()
            ),
        );
    }
    let fields: Vec<_> = values
        .iter()
        .filter_map(|value| Some((value.field_identifier.clone()?, ())))
        .collect();
    if let Some(field) = repeated_field(&fields) {
        reporter.report(
            element.position,
            format!(
                "{} names the field {field} in more than one qti-value",
                element.qualified
            ),
        );
    }
    Ok((interpretation, values))
}

/// Writes a value container named `name`.
fn write_container(
    writer: &mut Writer,
    name: &str,
    interpretation: Option<&String>,
    values: &[Value],
) {
    let attributes = WrittenAttributes::new().with_optional("interpretation", interpretation);
    writer.elements(name, attributes, |writer| write::each(writer, values));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::AssessmentItem;
    use crate::read::FromText;
    use crate::test_support::diagnostics;

    #[test]
    fn enumerations_read_their_tokens() {
        assert_eq!(
            BaseType::from_text("directedPair"),
            Some(BaseType::DirectedPair)
        );
        assert_eq!(
            BaseType::from_text("pair "),
            None,
            "xs:string keeps whitespace"
        );
        assert_eq!(Cardinality::from_text("Single"), None);
        assert_eq!(BaseType::ALL.len(), 11);
        assert_eq!(
            Cardinality::EXPECTED,
            "one of multiple, ordered, record, or single"
        );
        assert_eq!(ExternalScored::EXPECTED, "one of human or externalMachine");
    }

    #[test]
    fn a_negative_normal_maximum_is_located_and_reading_goes_on() {
        assert_eq!(
            diagnostics(
                AssessmentItem::read,
                "<qti-assessment-item xmlns=\"http://www.imsglobal.org/xsd/imsqtiasi_v3p0\"\n    identifier=\"i\" title=\"t\" time-dependent=\"false\">\n  <qti-outcome-declaration identifier=\"SCORE\" cardinality=\"single\" base-type=\"float\" normal-maximum=\"-1\">\n    <qti-default-value><qti-value>x</qti-value></qti-default-value>\n  </qti-outcome-declaration>\n</qti-assessment-item>",
            ),
            [
                "3:86: attribute normal-maximum of qti-outcome-declaration is \"-1\"; expected a number of at least 0",
                "4:24: qti-value of base type float is \"x\"; expected a number",
            ]
        );
    }

    /// qti/content-model#Several values for a variable of one
    #[test]
    fn a_declared_value_of_a_single_variable_is_one_value() {
        let values = |name: &str| {
            format!("<{name}><qti-value>A</qti-value><qti-value>B</qti-value></{name}>")
        };
        let declaration = |kind: &str, cardinality: &str, held: &str| {
            format!(
                "<qti-{kind}-declaration identifier=\"{kind}-{cardinality}\" cardinality=\"{cardinality}\" base-type=\"identifier\">\n{held}\n</qti-{kind}-declaration>"
            )
        };
        let (default, correct) = (values("qti-default-value"), values("qti-correct-response"));
        let kinds = |cardinality| {
            [
                declaration("context", cardinality, &default),
                declaration("response", cardinality, &format!("{default}\n{correct}")),
                declaration("outcome", cardinality, &default),
                declaration("template", cardinality, &default),
            ]
            .join("\n")
        };
        let item = |declarations: String| {
            format!(
                "<qti-assessment-item xmlns=\"http://www.imsglobal.org/xsd/imsqtiasi_v3p0\" identifier=\"i\" title=\"t\" time-dependent=\"false\">{declarations}</qti-assessment-item>"
            )
        };
        AssessmentItem::read(&item(kinds("multiple"))).expect("a container takes several values");
        let problem = |line: u32, name: &str| {
            format!(
                "{line}:1: {name} of a variable of single cardinality holds 2 values; expected 1"
            )
        };
        assert_eq!(
            diagnostics(AssessmentItem::read, &item(kinds("single"))),
            [
                problem(2, "qti-default-value"),
                problem(5, "qti-default-value"),
                problem(6, "qti-correct-response"),
                problem(9, "qti-default-value"),
                problem(12, "qti-default-value"),
            ]
        );
    }

    /// qti/content-model#Value its variable cannot hold
    #[test]
    fn a_declared_value_is_of_its_variables_base_type_and_a_records_names_one_field() {
        let item = |declarations: &str| {
            format!(
                "<qti-assessment-item xmlns=\"http://www.imsglobal.org/xsd/imsqtiasi_v3p0\" identifier=\"i\" title=\"t\" time-dependent=\"false\">\n{declarations}\n</qti-assessment-item>"
            )
        };
        let declarations = [
            "<qti-outcome-declaration identifier=\"SAME\" cardinality=\"single\" base-type=\"integer\"><qti-default-value><qti-value base-type=\"integer\">5</qti-value></qti-default-value></qti-outcome-declaration>",
            "<qti-outcome-declaration identifier=\"FIELDS\" cardinality=\"record\"><qti-default-value><qti-value field-identifier=\"a\" base-type=\"integer\">5</qti-value><qti-value field-identifier=\"b\" base-type=\"string\">x</qti-value></qti-default-value></qti-outcome-declaration>",
        ];
        AssessmentItem::read(&item(&declarations.join("\n")))
            .expect("each value is one its variable holds");
        let declarations = [
            "<qti-response-declaration identifier=\"OTHER\" cardinality=\"multiple\" base-type=\"identifier\"><qti-correct-response><qti-value>A</qti-value><qti-value base-type=\"integer\">5</qti-value></qti-correct-response></qti-response-declaration>",
            "<qti-outcome-declaration identifier=\"UNNAMED\" cardinality=\"record\"><qti-default-value><qti-value base-type=\"integer\">5</qti-value></qti-default-value></qti-outcome-declaration>",
            "<qti-outcome-declaration identifier=\"TWICE\" cardinality=\"record\"><qti-default-value><qti-value field-identifier=\"a\" base-type=\"integer\">5</qti-value><qti-value field-identifier=\"a\" base-type=\"integer\">6</qti-value></qti-default-value></qti-outcome-declaration>",
        ];
        assert_eq!(
            diagnostics(AssessmentItem::read, &item(&declarations.join("\n"))),
            [
                "2:138: qti-value has the base-type integer, but its variable has the base type identifier",
                "3:87: qti-value of a record needs a field-identifier",
                "4:66: qti-default-value names the field a in more than one qti-value",
            ]
        );
    }
}
