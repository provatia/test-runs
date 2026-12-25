//! Interactions whose responses are typed text, the text entry and
//! extended text interactions, and the record of fields they produce: the
//! string a candidate types and the numbers read from it (QTI 3.0.1
//! information model, section 2.4.2.2), as interpretation INT-039 of the
//! conformance suite reads them.

use provatia_qti::content::{BodyPart, ExtendedTextInteraction, TextEntryInteraction};
use provatia_qti::{
    AssessmentItem, BaseType, Cardinality, Identifier, Single, VariableValue, parse_double,
};

use super::{Bound, Interaction, InvalidResponse};

/// A string or a number, the record of the fields [`record`] derives from a
/// string, or, bound to a container, at most `max_strings` of them when the
/// interaction sets that limit.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Text {
    max_strings: Option<u64>,
}

impl Text {
    /// The response to record of `value`, a response: a record holds a
    /// `stringValue`, and each other field it holds has the value the
    /// interaction derives from it, and is recorded with every field
    /// derived, or as NULL when the string is empty; a container is recorded
    /// without its empty strings, which are no response (interpretation
    /// INT-128), and then holds at most the maximum of strings when there is
    /// one; and each number is finite.
    pub(super) fn validate(
        &self,
        mut value: VariableValue,
    ) -> Result<VariableValue, InvalidResponse> {
        if let VariableValue::Multiple(strings) | VariableValue::Ordered(strings) = &mut value {
            strings.retain(|single| !matches!(single, Single::String(typed) if typed.is_empty()));
        }
        let value = value.normalized();
        match &value {
            VariableValue::Record(fields) => {
                let typed = fields
                    .iter()
                    .find_map(|(field, single)| match single {
                        Single::String(typed) if field.as_str() == "stringValue" => Some(typed),
                        _ => None,
                    })
                    .ok_or(InvalidResponse::NoStringValue)?;
                let derived = record(typed);
                if let Some((field, _)) = fields.iter().find(|field| !derived.contains(field)) {
                    return Err(InvalidResponse::RecordField(field.clone()));
                }
                return Ok(if typed.is_empty() {
                    VariableValue::Null
                } else {
                    VariableValue::Record(derived)
                });
            }
            VariableValue::Multiple(strings) | VariableValue::Ordered(strings) => {
                if let Some(allowed) = self.max_strings
                    && u64::try_from(strings.len()).is_ok_and(|count| count > allowed)
                {
                    return Err(InvalidResponse::TooManyStrings(allowed));
                }
            }
            VariableValue::Null | VariableValue::Single(_) => {}
        }
        // `INF` and `NaN` are no numbers a candidate types (INT-039).
        if value
            .singles()
            .any(|single| matches!(single, Single::Float(number) if !number.is_finite()))
        {
            return Err(InvalidResponse::UntypedNumber);
        }
        Ok(value)
    }
}

impl Bound for TextEntryInteraction {
    fn bound(&self) -> (&Identifier, Interaction) {
        let text = Text { max_strings: None };
        (&self.response_identifier, Interaction::Text(text))
    }
}

impl Bound for ExtendedTextInteraction {
    fn bound(&self) -> (&Identifier, Interaction) {
        let text = Text {
            max_strings: self.max_strings.as_ref().map(|limit| *limit.value()),
        };
        (&self.response_identifier, Interaction::Text(text))
    }
}

/// The second response variable `part` binds when it is a text entry or
/// extended text interaction declaring `string-identifier`, which captures
/// the string typed for a numeric response (QTI 3.0.1 information model,
/// sections 5.162.3 and 5.48.2), with the strings it takes: any, at most
/// `max-strings` of them for an extended text interaction.
pub(crate) fn string_binding(part: BodyPart<'_>) -> Option<(&Identifier, Interaction)> {
    match part {
        BodyPart::TextEntryInteraction(interaction) => interaction
            .string_identifier
            .as_ref()
            .map(|typed| (typed, interaction.bound().1)),
        BodyPart::ExtendedTextInteraction(interaction) => interaction
            .string_identifier
            .as_ref()
            .map(|typed| (typed, interaction.bound().1)),
        _ => None,
    }
}

/// Each text entry and extended text interaction of `item` bound to an
/// integer or a float variable that declares `string-identifier`: the
/// variable it is bound to, with the one that captures the string typed.
pub(crate) fn typed_strings(item: &AssessmentItem) -> Vec<(Identifier, Identifier)> {
    let mut found = Vec::new();
    let Some(body) = &item.item_body else {
        return found;
    };
    body.visit(|part| {
        let (response, Some((typed, _))) = (part.response_identifier(), string_binding(part))
        else {
            return;
        };
        let numeric = response
            .and_then(|response| item.response_declaration(response))
            .filter(|declaration| {
                matches!(
                    declaration.base_type,
                    Some(BaseType::Integer | BaseType::Float)
                )
            });
        if let Some(declaration) = numeric {
            found.push((declaration.identifier.clone(), typed.clone()));
        }
    });
    found
}

/// The value of `cardinality` and `base_type`, an integer or a float, that
/// `typed`, the strings a text interaction captured, read as: the
/// `integerValue` or `floatValue` [`record`] derives from each, a string
/// that derives none left out, and NULL when none is left (interpretation
/// INT-039).
pub(crate) fn read_typed(
    typed: &VariableValue,
    cardinality: Cardinality,
    base_type: Option<BaseType>,
) -> VariableValue {
    let field = match base_type {
        Some(BaseType::Integer) => "integerValue",
        Some(BaseType::Float) => "floatValue",
        _ => return VariableValue::Null,
    };
    let numbers: Vec<Single> = typed
        .singles()
        .filter_map(|single| {
            let Single::String(text) = single else {
                return None;
            };
            record(text)
                .into_iter()
                .find_map(|(name, value)| (name.as_str() == field).then_some(value))
        })
        .collect();
    match cardinality {
        Cardinality::Single => numbers
            .into_iter()
            .next()
            .map_or(VariableValue::Null, VariableValue::Single),
        Cardinality::Multiple => VariableValue::Multiple(numbers).normalized(),
        Cardinality::Ordered => VariableValue::Ordered(numbers).normalized(),
        Cardinality::Record => VariableValue::Null,
    }
}

/// The record of `typed`, the string a candidate typed: `stringValue`, and,
/// when `typed` is a number in the lexical space of `xs:double` other than
/// `INF`, `-INF`, and `NaN`, `floatValue`, `leftDigits`, `rightDigits`,
/// `ndp`, and `nsf`, with `integerValue` when it has no fractional digit
/// and no exponent, and `exponent` when it has one. A field whose value is
/// outside the range of an integer is left out, as NULL.
fn record(typed: &str) -> Vec<(Identifier, Single)> {
    let mut fields = vec![(
        Identifier::from_static("stringValue"),
        Single::String(typed.to_owned()),
    )];
    let Some(number) = WrittenNumber::read(typed) else {
        return fields;
    };
    let integer = |name: &'static str, value: Option<i64>| {
        value.map(|value| (Identifier::from_static(name), Single::Integer(value)))
    };
    let float = parse_double(typed)
        .map(|value| (Identifier::from_static("floatValue"), Single::Float(value)));
    // Rust reads no integer with a point or an exponent, and "12." writes no
    // fractional digit.
    let whole = typed.trim_end_matches('.').parse().ok();
    let left = i64::try_from(number.left.len()).ok();
    let right = i64::try_from(number.right.len()).ok();
    let ndp = right.and_then(|right| right.checked_sub(number.exponent.unwrap_or(0)));
    let significant = format!("{}{}", number.left, number.right);
    let nsf = i64::try_from(significant.trim_start_matches('0').len()).ok();
    fields.extend(
        [
            float,
            integer("integerValue", whole),
            integer("leftDigits", left),
            integer("rightDigits", right),
            integer("ndp", ndp),
            integer("nsf", nsf),
            integer("exponent", number.exponent),
        ]
        .into_iter()
        .flatten(),
    );
    fields
}

/// A number as a candidate wrote it, in the lexical space of `xs:double`
/// less `INF`, `-INF`, and `NaN`: the digits left and right of the point,
/// and the exponent.
struct WrittenNumber<'t> {
    left: &'t str,
    right: &'t str,
    exponent: Option<i64>,
}

impl<'t> WrittenNumber<'t> {
    /// The number `typed` writes, or `None` when it writes none, or an
    /// exponent outside the range of an integer.
    fn read(typed: &'t str) -> Option<Self> {
        let (mantissa, exponent) = match typed.split_once(['e', 'E']) {
            Some((mantissa, exponent)) => (mantissa, Some(exponent)),
            None => (typed, None),
        };
        let unsigned = mantissa.strip_prefix(['+', '-']).unwrap_or(mantissa);
        let (left, right) = unsigned.split_once('.').unwrap_or((unsigned, ""));
        if !digits(left) || !digits(right) || (left.is_empty() && right.is_empty()) {
            return None;
        }
        let exponent = match exponent {
            Some(exponent) => Some(exponent.parse().ok()?),
            None => None,
        };
        Some(Self {
            left,
            right,
            exponent,
        })
    }
}

/// Whether `text` holds only decimal digits.
fn digits(text: &str) -> bool {
    text.bytes().all(|byte| byte.is_ascii_digit())
}

#[cfg(test)]
mod tests {
    use provatia_qti::content::BodyPartMut;

    use super::*;
    use crate::item_session::interaction::{checked, interactions, interactions_of};
    use crate::unsupported::ItemSupportError;

    /// The record of `typed`, each field by its name.
    fn fields(typed: &str) -> Vec<(String, Single)> {
        record(typed)
            .into_iter()
            .map(|(name, value)| (name.as_str().to_owned(), value))
            .collect()
    }

    fn integers(names: &[(&str, i64)]) -> Vec<(String, Single)> {
        names
            .iter()
            .map(|(name, value)| ((*name).to_owned(), Single::Integer(*value)))
            .collect()
    }

    /// The test of interpretation INT-039 of the conformance suite.
    #[test]
    fn a_typed_number_gives_its_value_digits_and_exponent() {
        let string = |text: &str| ("stringValue".to_owned(), Single::String(text.to_owned()));
        let float = |value: f64| ("floatValue".to_owned(), Single::Float(value));
        let cases = [
            (
                "2.50",
                [
                    vec![string("2.50"), float(2.5)],
                    integers(&[
                        ("leftDigits", 1),
                        ("rightDigits", 2),
                        ("ndp", 2),
                        ("nsf", 3),
                    ]),
                ]
                .concat(),
            ),
            (
                "-0042",
                [
                    vec![string("-0042"), float(-42.0)],
                    integers(&[
                        ("integerValue", -42),
                        ("leftDigits", 4),
                        ("rightDigits", 0),
                        ("ndp", 0),
                        ("nsf", 2),
                    ]),
                ]
                .concat(),
            ),
            (
                "1.23e1",
                [
                    vec![string("1.23e1"), float(12.3)],
                    integers(&[
                        ("leftDigits", 1),
                        ("rightDigits", 2),
                        ("ndp", 1),
                        ("nsf", 3),
                        ("exponent", 1),
                    ]),
                ]
                .concat(),
            ),
            (
                "12.",
                [
                    vec![string("12."), float(12.0)],
                    integers(&[
                        ("integerValue", 12),
                        ("leftDigits", 2),
                        ("rightDigits", 0),
                        ("ndp", 0),
                        ("nsf", 2),
                    ]),
                ]
                .concat(),
            ),
            (
                ".5",
                [
                    vec![string(".5"), float(0.5)],
                    integers(&[
                        ("leftDigits", 0),
                        ("rightDigits", 1),
                        ("ndp", 1),
                        ("nsf", 1),
                    ]),
                ]
                .concat(),
            ),
        ];
        for (typed, expected) in cases {
            assert_eq!(fields(typed), expected, "{typed}");
        }
    }

    /// The test of interpretation INT-039 of the conformance suite.
    #[test]
    fn a_typed_string_that_is_no_number_gives_only_its_string() {
        for typed in [
            "Mars",
            "",
            ".",
            "1e",
            "1e+",
            "1e1.5",
            "1e+-5",
            "1.2.3",
            "INF",
            "NaN",
            " 2",
            "1e99999999999999999999",
        ] {
            assert_eq!(
                fields(typed),
                [("stringValue".to_owned(), Single::String(typed.to_owned()))],
                "{typed}"
            );
        }
    }

    fn strings(values: &[&str]) -> VariableValue {
        VariableValue::Ordered(
            values
                .iter()
                .map(|value| Single::String((*value).to_owned()))
                .collect(),
        )
    }

    #[test]
    fn a_variable_two_interactions_bind_is_not_run() {
        let mut item = AssessmentItem::read(
            r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="i" title="t" time-dependent="false">
                 <qti-response-declaration identifier="MOONS" cardinality="single" base-type="integer"/>
                 <qti-response-declaration identifier="TYPED" cardinality="single" base-type="string"/>
                 <qti-response-declaration identifier="NAME" cardinality="single" base-type="string"/>
                 <qti-item-body><p>
                   <qti-text-entry-interaction response-identifier="MOONS" string-identifier="TYPED"/>
                   <qti-text-entry-interaction response-identifier="NAME"/>
                 </p></qti-item-body>
               </qti-assessment-item>"#,
        )
        .expect("the item reads");
        // Reading rejects the shared binding, so the model is changed in code.
        item.item_body
            .as_mut()
            .expect("the item has a body")
            .visit_mut(|part| {
                if let BodyPartMut::TextEntryInteraction(interaction) = part
                    && interaction.response_identifier.as_str() == "NAME"
                {
                    interaction.response_identifier = Identifier::from_static("TYPED");
                }
            });
        assert_eq!(
            interactions(&item, &crate::ItemImages::new()),
            Err(ItemSupportError::SharedBinding(Identifier::from_static(
                "TYPED"
            )))
        );
    }

    #[test]
    fn an_extended_text_interaction_bound_to_a_container_takes_at_most_max_strings() {
        let response = Identifier::from_static("RESPONSE");
        let interactions = interactions_of(
            r#"<qti-response-declaration identifier="RESPONSE" cardinality="ordered" base-type="string"/>"#,
            r#"<qti-extended-text-interaction response-identifier="RESPONSE" max-strings="2"/>"#,
        );
        let text = &interactions[&response];
        assert_eq!(checked(text, &strings(&["Io", "Europa"])), Ok(()));
        assert_eq!(
            checked(text, &strings(&["Io", "Europa", "Ganymede"])),
            Err(InvalidResponse::TooManyStrings(2))
        );
    }

    /// The test of interpretation INT-039 of the conformance suite.
    #[test]
    fn a_text_interaction_bound_to_a_record_derives_its_fields_from_the_string() {
        let response = Identifier::from_static("RESPONSE");
        let interactions = interactions_of(
            r#"<qti-response-declaration identifier="RESPONSE" cardinality="record"/>"#,
            r#"<p><qti-text-entry-interaction response-identifier="RESPONSE"/></p>"#,
        );
        let text = &interactions[&response];
        let record = |fields: Vec<(&'static str, Single)>| {
            VariableValue::Record(
                fields
                    .into_iter()
                    .map(|(name, value)| (Identifier::from_static(name), value))
                    .collect(),
            )
        };
        let typed = |fields: Vec<(&'static str, Single)>| {
            record(
                [
                    vec![("stringValue", Single::String("2.50".to_owned()))],
                    fields,
                ]
                .concat(),
            )
        };
        assert_eq!(
            text.validate(typed(vec![
                ("floatValue", Single::Float(2.5)),
                ("rightDigits", Single::Integer(2)),
            ])),
            Ok(typed(vec![
                ("floatValue", Single::Float(2.5)),
                ("leftDigits", Single::Integer(1)),
                ("rightDigits", Single::Integer(2)),
                ("ndp", Single::Integer(2)),
                ("nsf", Single::Integer(3)),
            ])),
            "the fields the record leaves out are derived"
        );
        for (field, value) in [
            ("unit", Single::String("km".to_owned())),
            ("floatValue", Single::String("2.5".to_owned())),
            ("floatValue", Single::Float(99.0)),
            ("integerValue", Single::Integer(2)),
        ] {
            assert_eq!(
                checked(text, &typed(vec![(field, value)])),
                Err(InvalidResponse::RecordField(Identifier::from_static(field)))
            );
        }
        assert_eq!(
            text.validate(record(vec![("stringValue", Single::String(String::new()))])),
            Ok(VariableValue::Null),
            "an empty string is NULL"
        );
        for field in [
            ("floatValue", Single::Float(2.5)),
            ("unit", Single::String("km".to_owned())),
        ] {
            assert_eq!(
                checked(text, &record(vec![field])),
                Err(InvalidResponse::NoStringValue)
            );
        }
    }
}
