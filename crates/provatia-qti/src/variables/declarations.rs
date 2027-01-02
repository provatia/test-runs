//! Variable declarations: the types of variables and the values they start
//! with.

use std::fmt;

use super::{AreaMapping, LookupTable, Mapping, Value};
use crate::diagnostics::{DocumentError, Location};
use crate::element::read::{self, Attributes, Children, Read, Reported, Reporter};
use crate::element::write::{WriteXml, Writer, WrittenAttributes};
use crate::element::{Child, ElementType, element};
use crate::simple_types::{FromText, Identifier, Lexical, NonNegative, Views, qti_enumeration};
use crate::variable_value::{Single, VariableValue, repeated_field};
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

/// The cardinality and base type of a variable or of the values of an
/// expression, each `None` where the document does not tell it, or where it
/// is that of a record, which has no base type.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ValueType {
    /// The cardinality.
    pub cardinality: Option<Cardinality>,
    /// The base type.
    pub base_type: Option<BaseType>,
}

/// The tokens of the cardinality and the base type, each where it is known:
/// `single float`.
impl fmt::Display for ValueType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let cardinality = self.cardinality.map(Cardinality::token);
        let tokens = cardinality
            .into_iter()
            .chain(self.base_type.map(BaseType::token));
        for (index, token) in tokens.enumerate() {
            if index > 0 {
                f.write_str(" ")?;
            }
            f.write_str(token)?;
        }
        Ok(())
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

/// Binds a struct of an interpretation and values to the element of a
/// variable declaration that holds them. What the values may be, the
/// declaration says.
macro_rules! value_container {
    ($type:ident = $name:literal) => {
        impl Child for $type {
            const NAMES: &'static str = $name;

            fn read_child(
                reporter: &mut Reporter,
                child: &Element,
                parent: &Element,
            ) -> Option<Read<Self>> {
                child.name.is(Some(QTI), $name).then(|| {
                    let (interpretation, values) = read_container(reporter, child, parent)?;
                    Ok(Self {
                        interpretation,
                        values,
                    })
                })
            }
        }

        impl WriteXml for $type {
            fn write(&self, writer: &mut Writer) {
                let attributes = WrittenAttributes::new()
                    .with_optional("interpretation", self.interpretation.as_ref());
                writer.children($name, attributes, &[&self.values]);
            }
        }
    };
}

/// A `qti-default-value`: the value a variable starts with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DefaultValue {
    /// A description of the value.
    pub interpretation: Option<String>,
    /// The values, one for a single variable and at least one for a container.
    pub values: Vec<Value>,
}

value_container!(DefaultValue = "qti-default-value");

/// A `qti-correct-response`: the response that is correct.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CorrectResponse {
    /// A description of the response.
    pub interpretation: Option<String>,
    /// The values of the response.
    pub values: Vec<Value>,
}

value_container!(CorrectResponse = "qti-correct-response");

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

element!(ContextDeclaration at location = "qti-context-declaration" [
    identifier, cardinality, base_type with declared_base_type
] { default_value });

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

element!(ResponseDeclaration at location = "qti-response-declaration" [
    identifier, cardinality, base_type with declared_base_type
] { default_value, correct_response, mapping, area_mapping });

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

element!(OutcomeDeclaration at location = "qti-outcome-declaration" [
    identifier, cardinality, base_type with declared_base_type, view, interpretation,
    long_interpretation, normal_maximum as NonNegative, normal_minimum, mastery_value,
    external_scored, variable_identifier_ref
] { default_value, lookup_table });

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
    /// Rejects a tree with the violations [`DocumentError`] describes.
    pub fn read_tree(root: &Element) -> Result<Self, DocumentError> {
        read::tree(
            root,
            QTI,
            "qti-outcome-declaration",
            ElementType::read,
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

    /// The least and the greatest number that an external scorer gives the
    /// outcome, each where there is one: its `normal-minimum` and its
    /// `normal-maximum`. That of an outcome a human scores starts at the
    /// default minimum, 0, where it declares a maximum alone; one a machine
    /// scores may be an ability, which lies below 0 as well (interpretation
    /// INT-044).
    #[must_use]
    pub fn score_range(&self) -> (Option<f64>, Option<f64>) {
        let maximum = self.normal_maximum.as_ref().map(|bound| *bound.value());
        let declared = self.normal_minimum.as_ref().map(|bound| *bound.value());
        let default = (maximum.is_some() && self.external_scored == Some(ExternalScored::Human))
            .then_some(0.0);
        (declared.or(default), maximum)
    }

    /// Why an external scorer cannot give the outcome `value`: a float that
    /// is not finite (`NaN`, `INF`, `-INF`), or a number outside its
    /// [`score_range`](Self::score_range). `None` for a value within the
    /// range, or no number.
    ///
    /// ```
    /// use provatia_qti::{OutcomeDeclaration, Single, VariableValue, xml};
    ///
    /// let root = xml::parse(r#"<qti-outcome-declaration xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0"
    ///     identifier="SCORE" cardinality="single" base-type="float" external-scored="human" normal-maximum="8"/>"#)?;
    /// let score = OutcomeDeclaration::read_tree(&root)?;
    /// let refused = |number| score.out_of_range(&VariableValue::Single(Single::Float(number)));
    /// assert_eq!((refused(0.0), refused(8.0)), (None, None));
    /// assert_eq!(refused(10.0).as_deref(), Some("10 exceeds the declared maximum 8"));
    /// assert_eq!(refused(-1.0).as_deref(), Some("-1 is below the default minimum 0"));
    /// # Ok::<(), provatia_qti::DocumentError>(())
    /// ```
    #[must_use]
    pub fn out_of_range(&self, value: &VariableValue) -> Option<String> {
        if matches!(value, VariableValue::Record(_)) {
            return None;
        }
        let (minimum, maximum) = self.score_range();
        value.singles().find_map(|single| {
            let number = match single {
                Single::Integer(integer) => {
                    #[expect(
                        clippy::cast_precision_loss,
                        reason = "an integer score is compared with the bounds, which are floats"
                    )]
                    let number = *integer as f64;
                    number
                }
                Single::Float(float) if !float.is_finite() => {
                    return Some(format!("{float} is not a finite number"));
                }
                Single::Float(float) => *float,
                _ => return None,
            };
            if let Some(maximum) = maximum.filter(|maximum| number > *maximum) {
                return Some(format!("{number} exceeds the declared maximum {maximum}"));
            }
            let minimum = minimum.filter(|minimum| number < *minimum)?;
            let stated = match self.normal_minimum {
                Some(_) => "declared",
                None => "default",
            };
            Some(format!("{number} is below the {stated} minimum {minimum}"))
        })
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

element!(TemplateDeclaration at location = "qti-template-declaration" [
    identifier, cardinality, base_type with declared_base_type, param_variable, math_variable
] { default_value });

impl Attributes<'_> {
    /// The `base-type` of a variable declaration. That of a record is
    /// reported: "Variables with record cardinality have no base-type" (QTI
    /// 3.0.1 information model, Table 5.34.3).
    fn declared_base_type(&mut self, reporter: &mut Reporter) -> Read<Option<BaseType>> {
        let base_type = self.optional(reporter, "base-type")?;
        let element = self.element();
        if base_type.is_some() && declared(element, "cardinality") == Ok(Some(Cardinality::Record))
        {
            reporter.report(
                element.position,
                format!(
                    "{} has record cardinality, so it must have no base-type",
                    element.name.local
                ),
            );
        }
        Ok(base_type)
    }
}

/// The attribute `name` of `declaration`, unless it is absent. That it is
/// invalid, its own reading reports.
fn declared<T: FromText>(declaration: &Element, name: &str) -> Read<Option<T>> {
    let attribute = declaration.attribute(None, name);
    let value = attribute.map(|attribute| T::from_text(&attribute.value).ok_or(Reported));
    value.transpose()
}

/// The base type that `declaration` gives the values of `container`, one of
/// its children: none where each value states its own, as those of a record
/// do. That another variable lacks what a value needs is reported once.
fn base_type_of_values(
    reporter: &mut Reporter,
    container: &Element,
    declaration: &Element,
) -> Read<Option<BaseType>> {
    let base_type = declared(declaration, "base-type")?;
    if base_type.is_some() {
        return Ok(base_type);
    }
    if reporter.is_partly_read(declaration.position) {
        return Err(Reported);
    }
    let cardinality: Cardinality = declared(declaration, "cardinality")?.ok_or(Reported)?;
    let mut values = container
        .elements()
        .filter(|child| child.name.is(Some(QTI), "qti-value"));
    if cardinality == Cardinality::Record
        || values.all(|value| value.attribute(None, "base-type").is_some())
    {
        return Ok(None);
    }
    reporter.reject_attribute(
        declaration,
        format!(
            "{} has {cardinality} cardinality, so it needs a base-type",
            declaration.name.local
        ),
    )
}

/// Reads the interpretation and the `qti-value` children of `element`, a
/// value container of `declaration`, reporting one of several values where a
/// variable of single cardinality holds one.
fn read_container(
    reporter: &mut Reporter,
    element: &Element,
    declaration: &Element,
) -> Read<(Option<String>, Vec<Value>)> {
    let mut attributes = Attributes::new(element);
    let interpretation = attributes.optional(reporter, "interpretation");
    attributes.finish(reporter);
    let mut children = Children::new(reporter, element);
    let cardinality = declared(declaration, "cardinality");
    let declared = base_type_of_values(reporter, element, declaration);
    let values = children.at_least_one(reporter, "qti-value", |reporter, element| {
        let value = Value::read(reporter, element, declared)?;
        match (cardinality, value.base_type, declared) {
            (Ok(Some(Cardinality::Record)), ..) if value.field_identifier.is_none() => {
                reporter.report(
                    element.position,
                    "qti-value of a record needs a field-identifier",
                );
            }
            (Ok(Some(cardinality)), Some(own), Ok(Some(declared)))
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
    children.finish(reporter)?;
    let (interpretation, values) = (interpretation?, values?);
    if cardinality == Ok(Some(Cardinality::Single)) && values.len() > 1 {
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::AssessmentItem;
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

    /// qti/item-processing#Maximum alone
    #[test]
    fn a_maximum_alone_starts_the_range_at_0_where_a_human_scores() {
        let lie_outside = |scorer: &str| {
            let declared = format!(
                "<qti-outcome-declaration xmlns=\"http://www.imsglobal.org/xsd/imsqtiasi_v3p0\" \
                 identifier=\"SCORE\" cardinality=\"single\" base-type=\"float\" \
                 external-scored=\"{scorer}\" normal-maximum=\"5\"/>"
            );
            let root = crate::xml::parse(&declared).expect("well-formed XML");
            let declaration = OutcomeDeclaration::read_tree(&root).expect("a declaration");
            [-1.0, 6.0].map(|score| {
                let score = VariableValue::Single(Single::Float(score));
                declaration.out_of_range(&score).is_some()
            })
        };
        assert_eq!(lie_outside("human"), [true, true]);
        assert_eq!(lie_outside("externalMachine"), [false, true]);
    }

    /// qti/content-model#Misspelt base type
    #[test]
    fn a_base_type_that_is_not_read_makes_nothing_else_wrong() {
        let item = |base_type: &str| {
            format!(
                "<qti-assessment-item xmlns=\"http://www.imsglobal.org/xsd/imsqtiasi_v3p0\" identifier=\"i\" title=\"t\" time-dependent=\"false\">\n<qti-response-declaration identifier=\"R\" cardinality=\"single\" {base_type}>\n<qti-correct-response><qti-value>A</qti-value></qti-correct-response>\n</qti-response-declaration>\n<qti-item-body>\n<qti-choice-interaction response-identifier=\"R\"><qti-simple-choice identifier=\"A\">a</qti-simple-choice></qti-choice-interaction>\n</qti-item-body>\n</qti-assessment-item>"
            )
        };
        let told = |base_type: &str| diagnostics(AssessmentItem::read, &item(base_type));
        let misspelt = told("base-type=\"identifer\"");
        assert_eq!(misspelt.len(), 1, "{misspelt:?}");
        assert!(
            misspelt[0].starts_with("2:63: attribute base-type of qti-response-declaration is")
        );
        let unknown = told("basetype=\"identifier\"");
        assert_eq!(unknown.len(), 1, "{unknown:?}");
        assert!(
            unknown[0].starts_with(
                "2:63: qti-response-declaration does not allow the attribute basetype"
            )
        );
    }

    /// qti/content-model#Declaration without its base type
    #[test]
    fn a_declaration_without_its_base_type_is_told_so_once_in_place_of_its_values() {
        let item = |cardinality: &str, own: &str| {
            let value = |value: &str| format!("<qti-value{own}>{value}</qti-value>");
            format!(
                "<qti-assessment-item xmlns=\"http://www.imsglobal.org/xsd/imsqtiasi_v3p0\" identifier=\"i\" title=\"t\" time-dependent=\"false\">\n<qti-response-declaration identifier=\"R\" cardinality=\"{cardinality}\">\n<qti-default-value>{}</qti-default-value>\n<qti-correct-response>{}{}{}</qti-correct-response>\n</qti-response-declaration>\n</qti-assessment-item>",
                value("1"),
                value("1"),
                value("2"),
                value("3")
            )
        };
        assert_eq!(
            diagnostics(AssessmentItem::read, &item("multiple", "")),
            ["2:1: qti-response-declaration has multiple cardinality, so it needs a base-type"]
        );
        let misspelt = diagnostics(AssessmentItem::read, &item("multipel", ""));
        assert_eq!(misspelt.len(), 1, "{misspelt:?}");
        AssessmentItem::read(&item("multiple", " base-type=\"integer\""))
            .expect("each value states its base type");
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
