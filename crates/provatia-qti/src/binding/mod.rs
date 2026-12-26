//! The JSON binding of variable values of the QTI 3 Best Practices and
//! Implementation Guide, Appendix C: `{"base": {"identifier": "A"}}`,
//! `{"list": {"identifier": ["A", "C"]}}`, `{"record": [...]}`, and
//! `{"base": null}` for NULL. A duration is an ISO 8601 duration without
//! years or months, and a float or duration that is not finite the string
//! of its `xs:double` form (interpretations INT-002 and INT-005 of the
//! conformance suite). A file is held by reference to octets its caller
//! stores, so it is bound as its media type and name, without its `data`,
//! and is read from a binding only by the caller that stores its octets.

mod duration;
mod error;
pub mod float;
mod read;

pub use error::BindingError;
pub use read::{from_json, from_json_with_files};

use serde_json::{Map, Value as Json, json};

use crate::variable_value::{Single, VariableValue};
use crate::{Cardinality, enumeration};

enumeration! {
    /// The member of the binding that holds a value of a cardinality.
    pub BindingMember {
        /// `base`: a single value.
        Base = "base",
        /// `list`: a multiple or ordered container.
        List = "list",
        /// `record`: a record.
        Record = "record",
    }
}

impl BindingMember {
    /// The member that holds a value of `cardinality`.
    const fn of(cardinality: Cardinality) -> Self {
        match cardinality {
            Cardinality::Single => BindingMember::Base,
            Cardinality::Multiple | Cardinality::Ordered => BindingMember::List,
            Cardinality::Record => BindingMember::Record,
        }
    }
}

/// The binding of `value`, a value of a variable with `cardinality`.
#[must_use]
pub fn to_json(value: &VariableValue, cardinality: Cardinality) -> Json {
    match value {
        VariableValue::Single(single) if !value.is_null() => json!({ "base": base(single) }),
        VariableValue::Multiple(values) | VariableValue::Ordered(values) => match values.first() {
            Some(first) => {
                let key = first.base_type().token();
                json!({ "list": { key: values.iter().map(bare).collect::<Vec<_>>() } })
            }
            None => json!({ "list": null }),
        },
        VariableValue::Record(fields) if !fields.is_empty() => {
            let fields: Vec<Json> = fields
                .iter()
                .map(|(name, single)| json!({ "name": name.as_str(), "base": base(single) }))
                .collect();
            json!({ "record": fields })
        }
        _ => json!({ BindingMember::of(cardinality).token(): null }),
    }
}

/// Binds `single` as an object keyed by its base type, such as
/// `{"identifier": "A"}`.
fn base(single: &Single) -> Json {
    let mut object = Map::new();
    object.insert(single.base_type().token().to_owned(), bare(single));
    Json::Object(object)
}

/// Binds `single` without its base type key, as a container lists it.
fn bare(single: &Single) -> Json {
    match single {
        Single::Boolean(value) => json!(value),
        Single::DirectedPair(pair) | Single::Pair(pair) => {
            json!([pair.first.as_str(), pair.second.as_str()])
        }
        Single::Duration(seconds) => duration::to_json(*seconds),
        Single::File(file) => {
            let mut object = Map::new();
            object.insert("mime".to_owned(), json!(file.media_type.as_str()));
            if let Some(name) = &file.name {
                object.insert("name".to_owned(), json!(name));
            }
            Json::Object(object)
        }
        Single::Float(value) => float::to_json(*value),
        Single::Identifier(value) => json!(value.as_str()),
        Single::Integer(value) => json!(value),
        Single::Point(point) => json!([point.x, point.y]),
        Single::String(value) | Single::Uri(value) => json!(value),
    }
}

#[cfg(test)]
mod tests {
    use crate::{BaseType, Identifier, MAX_QUOTED_BYTES, Pair};

    use super::*;
    use crate::variable_value::File;

    /// A row of a table of Appendix C of the QTI 3 Best Practices and
    /// Implementation Guide: the JSON it shows, the cardinality and base type
    /// of its value, and the value it is read as, or the failure that rejects
    /// it.
    type Row = (
        Json,
        Cardinality,
        BaseType,
        Result<VariableValue, BindingError>,
    );

    /// Checks each row: its JSON is read as it states, and a value read
    /// is bound back as the table shows it. The tables' rows for
    /// intOrIdentifier are left out: it is no base type of the QTI 3.0.1
    /// information model.
    fn check_table(rows: Vec<Row>) {
        for (json, cardinality, base_type, expected) in rows {
            let read = from_json(&json, cardinality, Some(base_type));
            assert_eq!(read, expected, "{json}");
            if let Ok(value) = read {
                assert_eq!(to_json(&value, cardinality), json);
            }
        }
    }

    fn single_identifier(text: &'static str) -> Single {
        Single::Identifier(Identifier::from_static(text))
    }

    fn pair(first: &'static str, second: &'static str) -> Pair {
        Pair {
            first: Identifier::from_static(first),
            second: Identifier::from_static(second),
        }
    }

    /// The failure that rejects the guide's duration in years and months,
    /// which have no length in seconds (interpretation INT-005 of the
    /// conformance suite).
    fn years(value: &str) -> Result<VariableValue, BindingError> {
        Err(BindingError::WrongValue {
            value: value.to_owned(),
            base_type: BaseType::Duration,
        })
    }

    /// qti/item-processing#Multiple identifiers
    #[test]
    fn multiple_identifiers_are_bound_as_a_list_and_read_back() {
        let value = VariableValue::Multiple(vec![single_identifier("A"), single_identifier("C")]);
        let json = to_json(&value, Cardinality::Multiple);
        assert_eq!(json, json!({ "list": { "identifier": ["A", "C"] } }));
        assert_eq!(
            from_json(&json, Cardinality::Multiple, Some(BaseType::Identifier)),
            Ok(value)
        );
    }

    /// The table of C.1, "QTI Base Types to JSON Representation", for the
    /// requirement "JSON binding of variable values" of
    /// `qti/item-processing`.
    ///
    /// The test of interpretation INT-005 of the conformance suite.
    #[test]
    fn the_values_of_the_guides_base_type_table_read_and_are_bound_back() {
        use BaseType::{Boolean, DirectedPair, Duration, File, Float, Integer, Point, Uri};
        use Cardinality::Single as One;

        let one = |single: Single| Ok(VariableValue::Single(single));
        check_table(vec![
            (
                json!({ "base": null }),
                One,
                BaseType::Identifier,
                Ok(VariableValue::Null),
            ),
            (
                json!({ "base": { "boolean": true } }),
                One,
                Boolean,
                one(Single::Boolean(true)),
            ),
            (
                json!({ "base": { "integer": 123 } }),
                One,
                Integer,
                one(Single::Integer(123)),
            ),
            (
                json!({ "base": { "float": 23.23 } }),
                One,
                Float,
                one(Single::Float(23.23)),
            ),
            (
                json!({ "base": { "string": "string" } }),
                One,
                BaseType::String,
                one(Single::String("string".to_owned())),
            ),
            (
                json!({ "base": { "point": [10, 20] } }),
                One,
                Point,
                one(Single::Point(crate::Point { x: 10, y: 20 })),
            ),
            (
                json!({ "base": { "pair": ["A", "B"] } }),
                One,
                BaseType::Pair,
                one(Single::Pair(pair("A", "B"))),
            ),
            (
                json!({ "base": { "directedPair": ["a", "b"] } }),
                One,
                DirectedPair,
                one(Single::DirectedPair(pair("a", "b"))),
            ),
            (
                json!({ "base": { "duration": "P10Y3M20DT4H30M25S" } }),
                One,
                Duration,
                years(r#""P10Y3M20DT4H30M25S""#),
            ),
            (
                json!({ "base": { "file": { "data": "cGxlYXN1cmUu", "mime": "text/plain", "name": "helloworld.txt" } } }),
                One,
                File,
                Err(BindingError::File),
            ),
            (
                json!({ "base": { "uri": "file:///somewhere.txt" } }),
                One,
                Uri,
                one(Single::Uri("file:///somewhere.txt".to_owned())),
            ),
            (
                json!({ "base": { "identifier": "_identifier" } }),
                One,
                BaseType::Identifier,
                one(single_identifier("_identifier")),
            ),
        ]);
    }

    /// The table of C.2, "QTI Multiple and Ordered Cardinality to JSON
    /// Representation", for the requirement "JSON binding of variable
    /// values" of `qti/item-processing`.
    #[test]
    #[expect(
        clippy::approx_constant,
        reason = "the table's list of floats begins with 3.1415926"
    )]
    fn the_values_of_the_guides_container_table_read_and_are_bound_back() {
        use BaseType::{Boolean, DirectedPair, Duration, File, Float, Integer, Point, Uri};
        use Cardinality::{Multiple, Ordered};

        let many = |singles: Vec<Single>| Ok(VariableValue::Multiple(singles));
        let text = |text: &str| Single::String(text.to_owned());
        let uri = |uri: &str| Single::Uri(uri.to_owned());
        check_table(vec![
            (
                json!({ "list": null }),
                Multiple,
                BaseType::Identifier,
                Ok(VariableValue::Null),
            ),
            (
                json!({ "list": { "boolean": [true, false, true, true] } }),
                Multiple,
                Boolean,
                many([true, false, true, true].map(Single::Boolean).into()),
            ),
            (
                json!({ "list": { "integer": [2, 3, 5, 7, 11, 13] } }),
                Multiple,
                Integer,
                many([2, 3, 5, 7, 11, 13].map(Single::Integer).into()),
            ),
            (
                json!({ "list": { "integer": [2, 3, 5, 7, 11, 13] } }),
                Ordered,
                Integer,
                Ok(VariableValue::Ordered(
                    [2, 3, 5, 7, 11, 13].map(Single::Integer).into(),
                )),
            ),
            (
                json!({ "list": { "float": [3.141_592_6, 12.34, 98.76] } }),
                Multiple,
                Float,
                many([3.141_592_6, 12.34, 98.76].map(Single::Float).into()),
            ),
            (
                json!({ "list": { "string": ["Another", "And Another"] } }),
                Multiple,
                BaseType::String,
                many(vec![text("Another"), text("And Another")]),
            ),
            (
                json!({ "list": { "point": [[123, 456], [640, 480]] } }),
                Multiple,
                Point,
                many(vec![
                    Single::Point(crate::Point { x: 123, y: 456 }),
                    Single::Point(crate::Point { x: 640, y: 480 }),
                ]),
            ),
            (
                json!({ "list": { "pair": [["A", "B"], ["D", "C"]] } }),
                Multiple,
                BaseType::Pair,
                many(vec![
                    Single::Pair(pair("A", "B")),
                    Single::Pair(pair("D", "C")),
                ]),
            ),
            (
                json!({ "list": { "directedPair": [["A", "B"], ["C", "D"]] } }),
                Multiple,
                DirectedPair,
                many(vec![
                    Single::DirectedPair(pair("A", "B")),
                    Single::DirectedPair(pair("C", "D")),
                ]),
            ),
            (
                json!({ "list": { "duration": ["P10Y3M20DT4H30M25S"] } }),
                Multiple,
                Duration,
                years(r#""P10Y3M20DT4H30M25S""#),
            ),
            (
                json!({ "list": { "file": [{ "data": "cGxlYXN1cmUu", "mime": "text/plain" }] } }),
                Multiple,
                File,
                Err(BindingError::File),
            ),
            (
                json!({ "list": { "uri": ["file:///aFile.txt", "file:///abc.txt"] } }),
                Multiple,
                Uri,
                many(["file:///aFile.txt", "file:///abc.txt"].map(uri).into()),
            ),
            (
                json!({ "list": { "identifier": ["_id1", "id2", "ID3"] } }),
                Multiple,
                BaseType::Identifier,
                many(["_id1", "id2", "ID3"].map(single_identifier).into()),
            ),
        ]);
    }

    /// The table of C.3, "QTI Record Cardinality to JSON Representation",
    /// whose record has the NULL field `foo`, for the requirement "JSON
    /// binding of variable values" of `qti/item-processing`.
    #[test]
    fn the_guides_records_read_without_their_null_fields() {
        assert_eq!(
            from_json(&json!({ "record": null }), Cardinality::Record, None),
            Ok(VariableValue::Null)
        );
        let record = json!({ "record": [
            { "name": "rock", "base": { "boolean": true } },
            { "name": "paper", "base": { "string": "Four score and seven years ago..." } },
            { "name": "scissors", "base": { "integer": 4 } },
            { "name": "foo", "base": null },
        ] });
        let value = from_json(&record, Cardinality::Record, None).expect("the record reads");
        assert_eq!(
            value,
            VariableValue::Record(vec![
                (Identifier::from_static("rock"), Single::Boolean(true)),
                (
                    Identifier::from_static("paper"),
                    Single::String("Four score and seven years ago...".to_owned())
                ),
                (Identifier::from_static("scissors"), Single::Integer(4)),
            ])
        );
        let mut bound = record;
        bound["record"]
            .as_array_mut()
            .expect("the record holds an array")
            .pop();
        assert_eq!(to_json(&value, Cardinality::Record), bound);
    }

    #[test]
    fn a_record_repeating_a_field_name_is_rejected_naming_it() {
        let repeated = json!({ "record": [
            { "name": "x", "base": { "integer": 1 } },
            { "name": "x", "base": null },
        ] });
        assert_eq!(
            from_json(&repeated, Cardinality::Record, None),
            Err(BindingError::RepeatedField(Identifier::from_static("x")))
        );
    }

    #[test]
    fn a_file_value_is_read_by_the_reader_its_caller_gives() {
        let mut read = 0;
        let mut reader = |file: &Map<String, Json>| {
            read += 1;
            Some(File {
                reference: format!("upload-{read}"),
                media_type: file.get("mime")?.as_str()?.parse().ok()?,
                name: None,
            })
        };
        let files = json!({ "list": { "file": [
            { "data": "TWFycw==", "mime": "text/plain" },
            { "data": "VmVudXM=", "mime": "text/plain" },
        ] } });
        let value = from_json_with_files(
            &files,
            Cardinality::Ordered,
            Some(BaseType::File),
            &mut reader,
        )
        .expect("the reader reads both files");
        let references: Vec<String> = value
            .singles()
            .filter_map(|single| match single {
                Single::File(file) => Some(file.reference.clone()),
                _ => None,
            })
            .collect();
        assert_eq!(references, ["upload-1", "upload-2"]);
        let unread = json!({ "base": { "file": { "data": "TWFycw==" } } });
        assert_eq!(
            from_json_with_files(
                &unread,
                Cardinality::Single,
                Some(BaseType::File),
                &mut reader
            ),
            Err(BindingError::WrongValue {
                value: r#"{"data":"TWFycw=="}"#.to_owned(),
                base_type: BaseType::File,
            })
        );
    }

    #[test]
    fn a_file_held_by_reference_is_bound_by_its_media_type_and_name() {
        let file = |name: Option<&str>| {
            VariableValue::Single(Single::File(File {
                reference: "uploads/essay".to_owned(),
                media_type: "application/pdf".parse().expect("the media type is one"),
                name: name.map(str::to_owned),
            }))
        };
        assert_eq!(
            to_json(&file(Some("essay.pdf")), Cardinality::Single),
            json!({ "base": { "file": { "mime": "application/pdf", "name": "essay.pdf" } } })
        );
        assert_eq!(
            to_json(&file(None), Cardinality::Single),
            json!({ "base": { "file": { "mime": "application/pdf" } } })
        );
    }

    /// qti/item-processing#Float that is not finite
    /// The test of interpretation INT-002 of the conformance suite.
    #[test]
    fn floats_that_are_not_finite_are_bound_as_strings() {
        for (value, text) in [
            (f64::INFINITY, "INF"),
            (f64::NEG_INFINITY, "-INF"),
            (f64::NAN, "NaN"),
        ] {
            let json = to_json(
                &VariableValue::Single(Single::Float(value)),
                Cardinality::Single,
            );
            assert_eq!(json, json!({ "base": { "float": text } }));
            let Ok(VariableValue::Single(Single::Float(read))) =
                from_json(&json, Cardinality::Single, Some(BaseType::Float))
            else {
                panic!("{json} reads as a float");
            };
            assert_eq!(read.to_bits(), value.to_bits());
        }
    }

    /// qti/item-processing#Duration that is not finite
    /// The test of interpretation INT-002 of the conformance suite.
    #[test]
    fn durations_that_are_not_finite_are_bound_as_strings() {
        for (value, text) in [
            (f64::INFINITY, "INF"),
            (f64::NEG_INFINITY, "-INF"),
            (f64::NAN, "NaN"),
        ] {
            let json = to_json(
                &VariableValue::Single(Single::Duration(value)),
                Cardinality::Single,
            );
            assert_eq!(json, json!({ "base": { "duration": text } }));
            let Ok(VariableValue::Single(Single::Duration(read))) =
                from_json(&json, Cardinality::Single, Some(BaseType::Duration))
            else {
                panic!("{json} reads as a duration");
            };
            assert_eq!(read.to_bits(), value.to_bits());
        }
    }

    /// qti/item-processing#Duration in years
    #[test]
    fn a_duration_in_years_is_rejected() {
        let json = json!({ "base": { "duration": "P1Y" } });
        assert_eq!(
            from_json(&json, Cardinality::Single, Some(BaseType::Duration)),
            years(r#""P1Y""#)
        );
    }

    #[test]
    fn empty_strings_and_containers_are_bound_as_null() {
        assert_eq!(
            to_json(
                &VariableValue::Single(Single::String(String::new())),
                Cardinality::Single
            ),
            json!({ "base": null })
        );
        assert_eq!(
            to_json(&VariableValue::Ordered(Vec::new()), Cardinality::Ordered),
            json!({ "list": null })
        );
        assert_eq!(
            to_json(&VariableValue::Record(Vec::new()), Cardinality::Record),
            json!({ "record": null })
        );
    }

    #[test]
    fn bindings_of_the_wrong_shape_are_rejected() {
        assert_eq!(
            from_json(
                &json!({ "list": { "identifier": ["A"] } }),
                Cardinality::Single,
                Some(BaseType::Identifier)
            ),
            Err(BindingError::WrongMember {
                cardinality: Cardinality::Single,
                expected: BindingMember::Base,
                found: "list".to_owned(),
            })
        );
        assert_eq!(
            from_json(
                &json!({ "base": { "float": 1.0 } }),
                Cardinality::Single,
                Some(BaseType::Identifier)
            ),
            Err(BindingError::NotABase {
                base_type: BaseType::Identifier,
                found: r#"{"float":1.0}"#.to_owned(),
            })
        );
        assert_eq!(
            from_json(
                &json!({ "base": null, "list": null }),
                Cardinality::Single,
                Some(BaseType::Identifier)
            ),
            Err(BindingError::NotOneMember(
                r#"{"base":null,"list":null}"#.to_owned()
            ))
        );
        assert_eq!(
            from_json(&json!("A"), Cardinality::Single, Some(BaseType::Identifier)),
            Err(BindingError::NotAnObject(r#""A""#.to_owned()))
        );
    }

    #[test]
    fn durations_are_read_in_seconds() {
        let duration = |text: &str| {
            from_json(
                &json!({ "base": { "duration": text } }),
                Cardinality::Single,
                Some(BaseType::Duration),
            )
        };
        assert_eq!(
            duration("-P1DT1M5S"),
            Ok(VariableValue::Single(Single::Duration(-86_465.0)))
        );
        assert_eq!(
            duration("PT5S1M"),
            Err(BindingError::WrongValue {
                value: r#""PT5S1M""#.to_owned(),
                base_type: BaseType::Duration,
            })
        );
    }

    #[test]
    fn a_base_or_list_with_more_than_one_key_is_rejected() {
        let field = json!({ "record": [
            { "name": "a", "base": { "integer": 1, "float": 1.0 } }
        ] });
        assert_eq!(
            from_json(&field, Cardinality::Record, None),
            Err(BindingError::FieldBaseNotOneKey(Identifier::from_static(
                "a"
            )))
        );
        let list = json!({ "list": { "integer": [1], "float": [1.0] } });
        assert_eq!(
            from_json(&list, Cardinality::Multiple, Some(BaseType::Integer)),
            Err(BindingError::NotAList {
                base_type: BaseType::Integer,
                found: r#"{"float":[1.0],"integer":[1]}"#.to_owned(),
            })
        );
    }

    #[test]
    fn a_failure_keeps_an_excerpt_of_a_large_input() {
        let long = "A".repeat(MAX_QUOTED_BYTES);
        let Err(BindingError::NotAnObject(found)) =
            from_json(&json!(long), Cardinality::Single, Some(BaseType::String))
        else {
            panic!("a string is not a binding object");
        };
        assert_eq!(found, format!("\"{}…", "A".repeat(MAX_QUOTED_BYTES - 1)));
    }
}
