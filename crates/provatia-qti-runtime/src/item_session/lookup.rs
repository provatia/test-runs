//! The lookup tables of outcome variables, as `qti-lookup-outcome-value`
//! applies them.

use std::cmp::Ordering;

use provatia_qti::{LookupTable as Model, OutcomeDeclaration, Single, VariableValue};

use crate::expression::Number;
use crate::unsupported::ItemSupportError;

/// The lookup table of an outcome variable, its values read as values of
/// the variable's base type.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum LookupTable {
    /// `qti-match-table`: each source integer with its value, in document
    /// order.
    Match {
        entries: Vec<(i64, Single)>,
        default: Option<Single>,
    },
    /// `qti-interpolation-table`: each lower bound, whether a source equal
    /// to it matches, and the value, in document order.
    Interpolation {
        entries: Vec<(f64, bool, Single)>,
        default: Option<Single>,
    },
}

impl LookupTable {
    /// The lookup table `declaration` declares.
    pub(crate) fn of(declaration: &OutcomeDeclaration) -> Result<Self, ItemSupportError> {
        let (Some(table), Some(base_type)) = (&declaration.lookup_table, declaration.base_type)
        else {
            let variable = declaration.identifier.clone();
            return Err(ItemSupportError::NoLookupTable(variable));
        };
        // A table's target and default values are `xs:string`, read as
        // written; reading rejects one that is no value of the base type.
        let value = |text: &str| Single::parse_as_written(base_type, text).ok();
        let default = |text: &Option<String>| text.as_deref().and_then(value);
        Ok(match table {
            // A match table entry's target value is the name of a base type
            // (interpretation INT-019).
            Model::MatchTable(table) => LookupTable::Match {
                entries: table
                    .entries
                    .iter()
                    .filter_map(|entry| {
                        let source = i64::from(*entry.source_value.value());
                        Some((source, value(entry.target_value.token())?))
                    })
                    .collect(),
                default: default(&table.default_value),
            },
            Model::InterpolationTable(table) => LookupTable::Interpolation {
                entries: table
                    .entries
                    .iter()
                    .filter_map(|entry| {
                        let include = entry.include_boundary.as_ref();
                        Some((
                            *entry.source_value.value(),
                            include.is_none_or(|include| *include.value()),
                            value(&entry.target_value)?,
                        ))
                    })
                    .collect(),
                default: default(&table.default_value),
            },
        })
    }

    /// The value `source` looks up (QTI 3.0.1 information model, sections
    /// 5.90 and 5.78): that of the first entry whose source integer equals
    /// it, for a match table, or whose lower bound it reaches, for an
    /// interpolation table; or else the default, NULL when none is
    /// declared. The source is "an expression which must have single
    /// cardinality and an effective base-type of either integer, float or
    /// duration. Integer type is required when the associated table is a
    /// matchTable" (section 5.87.2), so an interpolation table compares a
    /// duration's seconds with its bounds. A source that is NULL or not a
    /// single value of a base type the table takes matches no entry; a value
    /// that is an empty string is NULL.
    pub(crate) fn look_up(&self, source: &VariableValue) -> VariableValue {
        let found = match self {
            LookupTable::Match { entries, default } => {
                let source = match source {
                    VariableValue::Single(Single::Integer(source)) => Some(*source),
                    _ => None,
                };
                source
                    .and_then(|source| entries.iter().find(|(key, _)| *key == source))
                    .map(|(_, value)| value)
                    .or(default.as_ref())
            }
            LookupTable::Interpolation { entries, default } => {
                let source = match source {
                    VariableValue::Single(Single::Duration(seconds)) => {
                        Some(Number::Float(*seconds))
                    }
                    _ => Number::of(source),
                };
                source
                    .and_then(|source| {
                        entries.iter().find(|(bound, include, _)| {
                            match source.compare(Number::Float(*bound)) {
                                Some(Ordering::Greater) => true,
                                Some(Ordering::Equal) => *include,
                                Some(Ordering::Less) | None => false,
                            }
                        })
                    })
                    .map(|(_, _, value)| value)
                    .or(default.as_ref())
            }
        };
        found.map_or(VariableValue::Null, |value| {
            VariableValue::Single(value.clone()).normalized()
        })
    }
}

#[cfg(test)]
mod tests {
    use provatia_qti::{AssessmentItem, Identifier};

    use super::*;

    /// The declaration of `GRADE`, an outcome of base type `base_type` with
    /// the lookup table `table`.
    fn declaration(base_type: &str, table: &str) -> OutcomeDeclaration {
        let item = AssessmentItem::read(&format!(
            r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="i" title="t" time-dependent="false">
                 <qti-outcome-declaration identifier="GRADE" cardinality="single" base-type="{base_type}">{table}</qti-outcome-declaration>
               </qti-assessment-item>"#
        ))
        .expect("the item reads");
        item.outcome_declarations[0].clone()
    }

    fn grade(text: &'static str) -> VariableValue {
        VariableValue::Single(Single::Identifier(Identifier::from_static(text)))
    }

    #[test]
    fn an_interpolation_table_finds_the_first_bound_a_score_or_duration_reaches() {
        let table = LookupTable::of(&declaration(
            "identifier",
            r#"<qti-interpolation-table default-value="F">
                 <qti-interpolation-table-entry source-value="9" include-boundary="false" target-value="A"/>
                 <qti-interpolation-table-entry source-value="5" target-value="C"/>
               </qti-interpolation-table>"#,
        ))
        .expect("the table is run");
        let cases = [
            (VariableValue::Single(Single::Float(9.5)), grade("A")),
            (VariableValue::Single(Single::Float(9.0)), grade("C")),
            (VariableValue::Single(Single::Integer(5)), grade("C")),
            (VariableValue::Single(Single::Integer(4)), grade("F")),
            (VariableValue::Single(Single::Duration(9.5)), grade("A")),
            (
                VariableValue::Single(Single::String("9.5".to_owned())),
                grade("F"),
            ),
            (VariableValue::Null, grade("F")),
        ];
        for (source, value) in cases {
            assert_eq!(table.look_up(&source), value, "{source:?}");
        }
    }

    /// The test of interpretation INT-019 of the conformance suite.
    #[test]
    fn a_match_table_finds_the_entry_of_an_integer_and_else_null() {
        let table = LookupTable::of(&declaration(
            "identifier",
            r#"<qti-match-table>
                 <qti-match-table-entry source-value="1" target-value="integer"/>
                 <qti-match-table-entry source-value="2" target-value="float"/>
               </qti-match-table>"#,
        ))
        .expect("the table is run");
        assert_eq!(
            table.look_up(&VariableValue::Single(Single::Integer(2))),
            grade("float")
        );
        assert_eq!(
            table.look_up(&VariableValue::Single(Single::Integer(3))),
            VariableValue::Null
        );
        assert_eq!(
            table.look_up(&VariableValue::Single(Single::Float(1.0))),
            VariableValue::Null
        );
    }
}
