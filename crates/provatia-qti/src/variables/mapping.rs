//! Mappings and lookup tables: how a response variable's mapping and area
//! mapping turn its values into a float, and how an outcome variable's
//! lookup table turns a number into its value.

use super::BaseType;
use crate::element::{attribute_group, element, elements};
use crate::simple_types::{Coords, Lexical, Shape};

/// The attributes `qti-mapping` and `qti-area-mapping` share: the bounds
/// of the result of mapping a container, and the float of what no entry
/// maps.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MappingAttributes {
    /// The lower bound of the result of mapping a container; absent means
    /// none.
    pub lower_bound: Option<Lexical<f64>>,
    /// The upper bound of the result of mapping a container; absent means
    /// none.
    pub upper_bound: Option<Lexical<f64>>,
    /// The float of a value no entry maps, or of a point in no area; absent
    /// means 0.
    pub default_value: Option<Lexical<f64>>,
}

attribute_group!(MappingAttributes [lower_bound, upper_bound, default_value]);

/// A `qti-mapping`: a float for each value a response variable may hold,
/// which `qti-map-response` sums over the values of a container.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mapping {
    /// Its bounds and the float of a value no entry maps.
    pub attributes: MappingAttributes,
    /// The entries, at least one.
    pub entries: Vec<MapEntry>,
}

element!(Mapping = "qti-mapping" [..attributes] { #[non_empty] entries });

/// A `qti-map-entry`: the float one value maps to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MapEntry {
    /// The value mapped, written as a value of the response variable's base
    /// type.
    pub map_key: String,
    /// The float it maps to.
    pub mapped_value: Lexical<f64>,
    /// Whether a string matches the key only with the same case; absent
    /// means false.
    pub case_sensitive: Option<Lexical<bool>>,
}

element!(MapEntry = "qti-map-entry" [map_key, mapped_value, case_sensitive] {});

/// A `qti-area-mapping`: a float for each area a point of a response variable
/// may fall in, which `qti-map-response-point` sums over the points of a
/// container.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AreaMapping {
    /// Its bounds and the float of a point in no area.
    pub attributes: MappingAttributes,
    /// The entries, at least one; where areas overlap, the first applies.
    pub entries: Vec<AreaMapEntry>,
}

element!(AreaMapping = "qti-area-mapping" [..attributes] { #[non_empty] entries });

/// A `qti-area-map-entry`: the float a point in one area maps to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AreaMapEntry {
    /// The kind of area.
    pub shape: Shape,
    /// Where the area is.
    pub coords: Coords,
    /// The float a point in it maps to.
    pub mapped_value: Lexical<f64>,
}

element!(AreaMapEntry = "qti-area-map-entry" [shape, coords, mapped_value] {});

/// The lookup table of an outcome variable, through which
/// `qti-lookup-outcome-value` sets it from a number.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LookupTable {
    /// `qti-match-table`.
    MatchTable(MatchTable),
    /// `qti-interpolation-table`.
    InterpolationTable(InterpolationTable),
}

elements!(LookupTable, "qti-match-table or qti-interpolation-table" {
    MatchTable = "qti-match-table",
    InterpolationTable = "qti-interpolation-table"
});

/// A `qti-match-table`: the value of the first entry whose source is the
/// integer looked up.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MatchTable {
    /// The value when no entry matches; absent means NULL.
    pub default_value: Option<String>,
    /// The entries, at least one.
    pub entries: Vec<MatchTableEntry>,
}

element!(MatchTable = "qti-match-table" [default_value] { #[non_empty] entries });

/// A `qti-match-table-entry`: the value a match table gives one integer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MatchTableEntry {
    /// The integer the entry matches.
    pub source_value: Lexical<i32>,
    /// The value set when it matches, the name of a base type
    /// (interpretation INT-019 of the conformance suite).
    pub target_value: BaseType,
}

element!(MatchTableEntry = "qti-match-table-entry" [source_value, target_value] {});

/// A `qti-interpolation-table`: the value of the first entry whose source is
/// at most the number looked up.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InterpolationTable {
    /// The value when no entry applies; absent means NULL.
    pub default_value: Option<String>,
    /// The entries, at least one.
    pub entries: Vec<InterpolationTableEntry>,
}

element!(InterpolationTable = "qti-interpolation-table" [default_value] {
    #[non_empty] entries
});

/// A `qti-interpolation-table-entry`: the value an interpolation table gives
/// the numbers from its source value up.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InterpolationTableEntry {
    /// The lower bound of the numbers the entry applies to.
    pub source_value: Lexical<f64>,
    /// Whether it applies to `source_value` itself; absent means true.
    pub include_boundary: Option<Lexical<bool>>,
    /// The value set when it applies.
    pub target_value: String,
}

element!(InterpolationTableEntry = "qti-interpolation-table-entry" [
    source_value, include_boundary, target_value
] {});

#[cfg(test)]
mod tests {
    use crate::{AssessmentItem, test_support};

    /// The diagnostics of an item whose declarations, starting on line 2,
    /// are `declarations`.
    fn diagnostics(declarations: &str) -> Vec<String> {
        test_support::diagnostics(
            AssessmentItem::read,
            &format!(
                "<qti-assessment-item xmlns=\"http://www.imsglobal.org/xsd/imsqtiasi_v3p0\" identifier=\"i\" title=\"t\" time-dependent=\"false\">\n{declarations}\n</qti-assessment-item>"
            ),
        )
    }

    #[test]
    fn a_mapping_needs_an_entry() {
        assert_eq!(
            diagnostics(
                "<qti-response-declaration identifier=\"R\" cardinality=\"single\" base-type=\"identifier\"><qti-mapping/></qti-response-declaration>"
            ),
            ["2:86: qti-mapping needs at least one qti-map-entry"]
        );
    }

    #[test]
    fn an_outcome_declaration_has_one_lookup_table() {
        assert_eq!(
            diagnostics(
                "<qti-outcome-declaration identifier=\"O\" cardinality=\"single\" base-type=\"identifier\"><qti-match-table><qti-match-table-entry source-value=\"1\" target-value=\"integer\"/></qti-match-table><qti-interpolation-table><qti-interpolation-table-entry source-value=\"1\" target-value=\"A\"/></qti-interpolation-table></qti-outcome-declaration>"
            ),
            ["2:184: qti-interpolation-table is not allowed here in qti-outcome-declaration"]
        );
    }

    /// The test of interpretation INT-019 of the conformance suite.
    #[test]
    fn table_entries_are_read_in_the_types_of_the_binding() {
        assert_eq!(
            diagnostics(
                "<qti-outcome-declaration identifier=\"O\" cardinality=\"single\" base-type=\"integer\"><qti-match-table><qti-match-table-entry source-value=\"2147483648\" target-value=\"A\"/></qti-match-table></qti-outcome-declaration>"
            ),
            [
                "2:122: attribute source-value of qti-match-table-entry is \"2147483648\"; expected an integer from -2147483648 to 2147483647",
                "2:148: attribute target-value of qti-match-table-entry is \"A\"; expected one of boolean, directedPair, duration, file, float, identifier, integer, pair, point, string, or uri",
            ]
        );
    }
}
