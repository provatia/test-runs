//! The mappings of response variables, as `qti-map-response` and
//! `qti-map-response-point` apply them.

use std::collections::BTreeSet;

use provatia_qti::decimal;
use provatia_qti::{MappingAttributes, ResponseDeclaration, Single, VariableValue, case_folded};

use super::area::{Area, Space};
use super::float;
use crate::unsupported::ItemSupportError;

/// The `qti-mapping` of a response variable, its keys read as values of the
/// variable's base type.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Mapping {
    /// Each key, with its mapped value, in document order.
    entries: Vec<(Key, f64)>,
    bounds: Bounds,
}

impl Mapping {
    /// The mapping `declaration` declares.
    pub(crate) fn of(declaration: &ResponseDeclaration) -> Result<Self, ItemSupportError> {
        let variable = &declaration.identifier;
        let (Some(mapping), Some(base_type)) = (&declaration.mapping, declaration.base_type) else {
            return Err(ItemSupportError::NoMapping(variable.clone()));
        };
        let entries = mapping
            .entries
            .iter()
            .map(|entry| {
                let key = Single::parse(base_type, &entry.map_key).map_err(|_| {
                    ItemSupportError::MapKey {
                        variable: variable.clone(),
                        key: entry.map_key.clone(),
                    }
                })?;
                // A string key is matched ignoring case unless the entry says
                // otherwise (QTI 3.0.1 information model, section 7.21.3).
                let case_sensitive = entry
                    .case_sensitive
                    .as_ref()
                    .is_some_and(|value| *value.value());
                let key = match key {
                    Single::String(text) if !case_sensitive => Key::Folded(case_folded(&text)),
                    key => Key::Exact(key),
                };
                Ok((key, *entry.mapped_value.value()))
            })
            .collect::<Result<_, _>>()?;
        Ok(Self {
            entries,
            bounds: Bounds::of(&mapping.attributes),
        })
    }

    /// The number of its entries.
    pub(crate) fn entries(&self) -> usize {
        self.entries.len()
    }

    /// `value` mapped: a single value's mapped value, unbounded, or the sum
    /// of the mapped values of a container's distinct values within the
    /// bounds, which apply to a container only (sections 2.11.1.5 and
    /// 5.88.1), an entry counting once, since strings that differ in case
    /// are one value to an entry that ignores it (interpretation INT-127);
    /// NULL, an empty string included, maps as an empty container
    /// (interpretation INT-031), and a record does not map.
    pub(crate) fn map(&self, value: &VariableValue) -> VariableValue {
        let mut counted = BTreeSet::new();
        let mut mapped = distinct(value).filter_map(|single| match self.entry(single) {
            Some(index) => counted.insert(index).then(|| self.entries[index].1),
            None => Some(self.bounds.default),
        });
        match value {
            _ if value.is_null() => float(self.bounds.sum(std::iter::empty())),
            VariableValue::Single(_) => float(mapped.next().unwrap_or(self.bounds.default)),
            VariableValue::Record(_) => VariableValue::Null,
            _ => float(self.bounds.sum(mapped)),
        }
    }

    /// The index of the first entry whose key matches `single`.
    fn entry(&self, single: &Single) -> Option<usize> {
        let folded = match single {
            Single::String(text) => Some(case_folded(text)),
            _ => None,
        };
        self.entries.iter().position(|(key, _)| match key {
            Key::Exact(key) => key.matches(single),
            Key::Folded(key) => folded.as_ref() == Some(key),
        })
    }
}

/// The `qti-area-mapping` of a response variable of base type `point`.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct AreaMapping {
    /// Each area with its mapped value, in document order.
    entries: Vec<(Area, f64)>,
    bounds: Bounds,
}

impl AreaMapping {
    /// The area mapping `declaration` declares, its areas in the
    /// coordinate space `space`, where it is known.
    pub(crate) fn of(
        declaration: &ResponseDeclaration,
        space: Option<Space>,
    ) -> Result<Self, ItemSupportError> {
        let Some(mapping) = &declaration.area_mapping else {
            return Err(ItemSupportError::NoMapping(declaration.identifier.clone()));
        };
        let entries = mapping
            .entries
            .iter()
            .map(|entry| {
                Area::of(entry.shape, entry.coords.as_str(), space)
                    .map(|area| (area, *entry.mapped_value.value()))
                    .ok_or_else(|| ItemSupportError::Coordinates(entry.coords.to_string()))
            })
            .collect::<Result<_, _>>()?;
        Ok(Self {
            entries,
            bounds: Bounds::of(&mapping.attributes),
        })
    }

    /// The corners of its areas in all ([`Area::corners`]).
    pub(crate) fn corners(&self) -> usize {
        self.entries.iter().map(|(area, _)| area.corners()).sum()
    }

    /// The points of `value` mapped (section 2.11.1.6): each distinct point
    /// takes the value of the first area that holds it, an area counting
    /// once, and a point no area holds takes the default; a single point's
    /// value is that, unbounded, and a container's the sum within the
    /// bounds, which have the meaning of a mapping's and so apply to a
    /// container only (sections 5.5 and 5.88.1). NULL maps as an empty
    /// container (interpretation INT-031).
    pub(crate) fn map(&self, value: &VariableValue) -> VariableValue {
        let mut counted = BTreeSet::new();
        let mut mapped = distinct(value).filter_map(|single| {
            let Single::Point(point) = single else {
                return None;
            };
            match self
                .entries
                .iter()
                .position(|(area, _)| area.contains(*point))
            {
                Some(index) => counted.insert(index).then(|| self.entries[index].1),
                None => Some(self.bounds.default),
            }
        });
        match value {
            VariableValue::Single(_) => float(mapped.next().unwrap_or(self.bounds.default)),
            _ => float(self.bounds.sum(mapped)),
        }
    }
}

/// A key of a mapping: a value matched as `qti-match` matches, or a string
/// matched ignoring case, held [`case_folded`].
#[derive(Debug, Clone, PartialEq)]
enum Key {
    Exact(Single),
    Folded(String),
}

/// The bounds and default value a mapping declares.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Bounds {
    lower: Option<f64>,
    upper: Option<f64>,
    /// The value of a source value no entry maps, 0 unless declared.
    default: f64,
}

impl Bounds {
    fn of(attributes: &MappingAttributes) -> Self {
        Self {
            lower: attributes.lower_bound.as_ref().map(|value| *value.value()),
            upper: attributes.upper_bound.as_ref().map(|value| *value.value()),
            default: attributes
                .default_value
                .as_ref()
                .map_or(0.0, |value| *value.value()),
        }
    }

    /// The sum of `values`, raised to the lower bound and lowered to the
    /// upper bound.
    fn sum(self, values: impl Iterator<Item = f64>) -> f64 {
        let sum = decimal::sum(&values.collect::<Vec<_>>());
        let raised = self.lower.map_or(sum, |lower| sum.max(lower));
        self.upper.map_or(raised, |upper| raised.min(upper))
    }
}

/// The distinct values of `value`, in order: a value repeated in a
/// container counts once (section 2.11.1.5).
fn distinct(value: &VariableValue) -> impl Iterator<Item = &Single> {
    let mut seen = BTreeSet::new();
    value
        .singles()
        .filter(move |single| single.match_key().is_none_or(|key| seen.insert(key)))
}

#[cfg(test)]
mod tests {
    use provatia_qti::{AssessmentItem, Identifier, Point};

    use super::*;

    /// The declaration of `RESPONSE`, with the cardinality and base type
    /// given and the mapping `mapping`.
    fn declaration(cardinality: &str, base_type: &str, mapping: &str) -> ResponseDeclaration {
        let item = AssessmentItem::read(&format!(
            r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="i" title="t" time-dependent="false">
                 <qti-response-declaration identifier="RESPONSE" cardinality="{cardinality}" base-type="{base_type}">{mapping}</qti-response-declaration>
               </qti-assessment-item>"#
        ))
        .expect("the item reads");
        item.response_declarations[0].clone()
    }

    fn identifiers(values: &[&'static str]) -> VariableValue {
        VariableValue::Multiple(
            values
                .iter()
                .map(|value| Single::Identifier(Identifier::from_static(value)))
                .collect(),
        )
    }

    fn points(values: &[(i64, i64)]) -> VariableValue {
        VariableValue::Multiple(
            values
                .iter()
                .map(|&(x, y)| Single::Point(Point { x, y }))
                .collect(),
        )
    }

    /// qti/item-processing#map_response with partial credit
    #[test]
    fn a_container_maps_to_the_sum_of_its_distinct_values_within_the_bounds() {
        let mapping = Mapping::of(&declaration(
            "multiple",
            "identifier",
            r#"<qti-mapping lower-bound="0" upper-bound="1" default-value="-1">
                 <qti-map-entry map-key="A" mapped-value="1"/>
                 <qti-map-entry map-key="B" mapped-value="0.5"/>
               </qti-mapping>"#,
        ))
        .expect("the mapping is run");
        let cases = [
            (identifiers(&["B"]), 0.5),
            (identifiers(&["B", "B"]), 0.5),
            (identifiers(&["A", "B"]), 1.0),
            (identifiers(&["C"]), 0.0),
        ];
        for (response, score) in cases {
            assert_eq!(mapping.map(&response), float(score), "{response:?}");
        }
    }

    /// qti/item-processing#Credits that add up to one
    #[test]
    fn credits_of_one_in_all_map_to_one_in_any_order() {
        let mapping = Mapping::of(&declaration(
            "multiple",
            "identifier",
            r#"<qti-mapping>
                 <qti-map-entry map-key="A" mapped-value="0.1"/>
                 <qti-map-entry map-key="B" mapped-value="0.2"/>
                 <qti-map-entry map-key="C" mapped-value="0.7"/>
               </qti-mapping>"#,
        ))
        .expect("the mapping is run");
        for order in [
            ["A", "B", "C"],
            ["A", "C", "B"],
            ["B", "A", "C"],
            ["B", "C", "A"],
            ["C", "A", "B"],
            ["C", "B", "A"],
        ] {
            assert_eq!(mapping.map(&identifiers(&order)), float(1.0), "{order:?}");
        }
    }

    #[test]
    fn each_nan_of_a_container_maps_to_the_default() {
        let mapping = Mapping::of(&declaration(
            "multiple",
            "float",
            r#"<qti-mapping default-value="-1"><qti-map-entry map-key="1" mapped-value="5"/></qti-mapping>"#,
        ))
        .expect("the mapping is run");
        let nans = VariableValue::Multiple([1.0, f64::NAN, f64::NAN].map(Single::Float).to_vec());
        assert_eq!(mapping.map(&nans), float(3.0), "a NaN is no other value");
    }

    #[test]
    fn a_single_value_maps_to_its_entry_or_the_default_unbounded() {
        let mapping = Mapping::of(&declaration(
            "single",
            "string",
            r#"<qti-mapping upper-bound="1" default-value="-2">
                 <qti-map-entry map-key="Phobos" mapped-value="3"/>
                 <qti-map-entry map-key="Deimos" mapped-value="1" case-sensitive="true"/>
               </qti-mapping>"#,
        ))
        .expect("the mapping is run");
        let string = |text: &str| VariableValue::Single(Single::String(text.to_owned()));
        assert_eq!(mapping.map(&string("phobos")), float(3.0));
        assert_eq!(mapping.map(&string("deimos")), float(-2.0));
        assert_eq!(mapping.map(&string("Deimos")), float(1.0));
        assert_eq!(
            mapping.map(&string("")),
            float(0.0),
            "an empty string is NULL, which maps as an empty container"
        );
        let record = [(
            Identifier::from_static("stringValue"),
            Single::String("Deimos".to_owned()),
        )];
        assert_eq!(
            mapping.map(&VariableValue::Record(record.into())),
            VariableValue::Null
        );
    }

    /// The test of interpretation INT-127 of the conformance suite.
    ///
    /// qti/item-processing#Answer given twice in other letters
    #[test]
    fn strings_one_entry_ignoring_case_matches_count_once() {
        let mapping = Mapping::of(&declaration(
            "multiple",
            "string",
            r#"<qti-mapping default-value="-1">
                 <qti-map-entry map-key="Phobos" mapped-value="1"/>
                 <qti-map-entry map-key="Deimos" mapped-value="1" case-sensitive="true"/>
               </qti-mapping>"#,
        ))
        .expect("the mapping is run");
        for (strings, score) in [
            (["phobos", "Phobos", "PHOBOS"].as_slice(), 1.0),
            (&["phobos", "Deimos"], 2.0),
            (&["Deimos", "deimos"], 0.0),
            (&["Io", "io"], -2.0),
        ] {
            let response = VariableValue::Ordered(
                strings
                    .iter()
                    .map(|text| Single::String((*text).to_owned()))
                    .collect(),
            );
            assert_eq!(mapping.map(&response), float(score), "{strings:?}");
        }
    }

    /// The test of interpretation INT-031 of the conformance suite.
    #[test]
    fn null_maps_as_an_empty_container_within_the_bounds() {
        let declared = declaration(
            "single",
            "identifier",
            r#"<qti-mapping lower-bound="0.5" default-value="1">
                 <qti-map-entry map-key="A" mapped-value="2"/>
               </qti-mapping>"#,
        );
        let mapping = Mapping::of(&declared).expect("the mapping is run");
        assert_eq!(mapping.map(&VariableValue::Null), float(0.5));
        let area_mapping = AreaMapping::of(
            &declaration(
                "single",
                "point",
                r#"<qti-area-mapping default-value="1">
                 <qti-area-map-entry shape="default" coords="0,0,1" mapped-value="2"/>
               </qti-area-mapping>"#,
            ),
            None,
        )
        .expect("the mapping is run");
        let VariableValue::Single(Single::Float(nothing)) = area_mapping.map(&VariableValue::Null)
        else {
            panic!("the mapping gives a float")
        };
        assert_eq!(nothing.to_bits(), 0.0_f64.to_bits(), "0, and not -0");
    }

    /// The test of interpretation INT-032 of the conformance suite.
    #[test]
    fn each_area_counts_once_and_a_point_in_no_area_takes_the_default() {
        let mapping = AreaMapping::of(
            &declaration(
                "multiple",
                "point",
                r#"<qti-area-mapping default-value="-0.5" upper-bound="3">
                 <qti-area-map-entry shape="circle" coords="10,10,5" mapped-value="1"/>
                 <qti-area-map-entry shape="rect" coords="0,0,100,100" mapped-value="2"/>
               </qti-area-mapping>"#,
            ),
            None,
        )
        .expect("the mapping is run");
        let cases = [
            (points(&[(10, 12)]), 1.0),
            (points(&[(10, 12), (11, 11)]), 1.0),
            (points(&[(10, 12), (50, 50)]), 3.0),
            (points(&[(50, 50), (200, 200)]), 1.5),
        ];
        for (response, score) in cases {
            assert_eq!(mapping.map(&response), float(score), "{response:?}");
        }
    }

    /// A mapping's bounds, which section 5.88.1 defines, are of a sum: a
    /// single point's score is not cut to them.
    #[test]
    fn a_single_point_maps_to_its_area_or_the_default_unbounded() {
        let mapping = AreaMapping::of(
            &declaration(
                "single",
                "point",
                r#"<qti-area-mapping default-value="-2" lower-bound="0" upper-bound="1">
                 <qti-area-map-entry shape="circle" coords="10,10,5" mapped-value="3"/>
               </qti-area-mapping>"#,
            ),
            None,
        )
        .expect("the mapping is run");
        let mapped = |x, y| mapping.map(&VariableValue::Single(Single::Point(Point { x, y })));
        assert_eq!(mapped(10, 12), float(3.0));
        assert_eq!(mapped(200, 0), float(-2.0));
    }

    #[test]
    fn a_key_that_is_no_value_of_the_base_type_is_not_run() {
        // A caller can build a mapping whose key is no value of its base
        // type, which reading would reject.
        let mut declaration = declaration(
            "single",
            "integer",
            r#"<qti-mapping><qti-map-entry map-key="4" mapped-value="1"/></qti-mapping>"#,
        );
        if let Some(mapping) = &mut declaration.mapping {
            mapping.entries[0].map_key = "four".to_owned();
        }
        assert_eq!(
            Mapping::of(&declaration),
            Err(ItemSupportError::MapKey {
                variable: Identifier::from_static("RESPONSE"),
                key: "four".to_owned(),
            })
        );
    }
}
