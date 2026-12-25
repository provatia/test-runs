//! Mappings and lookup tables: how a response variable's mapping and area
//! mapping turn its values into a float, and how an outcome variable's
//! lookup table turns a number into its value.

use super::BaseType;
use crate::read::{Attributes, Children, Read, Reporter};
use crate::shape::{Coords, Shape};
use crate::simple_types::Lexical;
use crate::write::{self, WriteXml, Writer, WrittenAttributes};
use crate::xml::Element;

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

impl MappingAttributes {
    fn written(&self) -> WrittenAttributes<'_> {
        WrittenAttributes::new()
            .with_optional("lower-bound", self.lower_bound.as_ref())
            .with_optional("upper-bound", self.upper_bound.as_ref())
            .with_optional("default-value", self.default_value.as_ref())
    }
}

/// A `qti-mapping`: a float for each value a response variable may hold,
/// which `qti-map-response` sums over the values of a container.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mapping {
    /// Its bounds and the float of a value no entry maps.
    pub attributes: MappingAttributes,
    /// The entries, at least one.
    pub entries: Vec<MapEntry>,
}

impl Mapping {
    pub(crate) fn read(reporter: &mut Reporter, element: &Element) -> Read<Self> {
        let (attributes, entries) =
            read_mapping(reporter, element, "qti-map-entry", MapEntry::read)?;
        Ok(Self {
            attributes,
            entries,
        })
    }
}

impl WriteXml for Mapping {
    fn write(&self, writer: &mut Writer) {
        writer.elements("qti-mapping", self.attributes.written(), |writer| {
            write::each(writer, &self.entries);
        });
    }
}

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

impl MapEntry {
    fn read(reporter: &mut Reporter, element: &Element) -> Read<Self> {
        let mut attributes = Attributes::new(element);
        let map_key = attributes.required(reporter, "map-key");
        let mapped_value = attributes.required(reporter, "mapped-value");
        let case_sensitive = attributes.optional(reporter, "case-sensitive");
        attributes.finish(reporter);
        Children::new(reporter, element).finish(reporter);
        Ok(Self {
            map_key: map_key?,
            mapped_value: mapped_value?,
            case_sensitive: case_sensitive?,
        })
    }
}

impl WriteXml for MapEntry {
    fn write(&self, writer: &mut Writer) {
        let attributes = WrittenAttributes::new()
            .with("map-key", &self.map_key)
            .with("mapped-value", &self.mapped_value)
            .with_optional("case-sensitive", self.case_sensitive.as_ref());
        writer.empty("qti-map-entry", attributes);
    }
}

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

impl AreaMapping {
    pub(crate) fn read(reporter: &mut Reporter, element: &Element) -> Read<Self> {
        let (attributes, entries) =
            read_mapping(reporter, element, "qti-area-map-entry", AreaMapEntry::read)?;
        Ok(Self {
            attributes,
            entries,
        })
    }
}

impl WriteXml for AreaMapping {
    fn write(&self, writer: &mut Writer) {
        writer.elements("qti-area-mapping", self.attributes.written(), |writer| {
            write::each(writer, &self.entries);
        });
    }
}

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

impl AreaMapEntry {
    fn read(reporter: &mut Reporter, element: &Element) -> Read<Self> {
        let mut attributes = Attributes::new(element);
        let shape = attributes.required(reporter, "shape");
        let coords = attributes.required(reporter, "coords");
        let mapped_value = attributes.required(reporter, "mapped-value");
        attributes.finish(reporter);
        Children::new(reporter, element).finish(reporter);
        Ok(Self {
            shape: shape?,
            coords: coords?,
            mapped_value: mapped_value?,
        })
    }
}

impl WriteXml for AreaMapEntry {
    fn write(&self, writer: &mut Writer) {
        let attributes = WrittenAttributes::new()
            .with("shape", &self.shape)
            .with("coords", &self.coords)
            .with("mapped-value", &self.mapped_value);
        writer.empty("qti-area-map-entry", attributes);
    }
}

/// The lookup table of an outcome variable, through which
/// `qti-lookup-outcome-value` sets it from a number.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LookupTable {
    /// `qti-match-table`.
    MatchTable(MatchTable),
    /// `qti-interpolation-table`.
    InterpolationTable(InterpolationTable),
}

impl WriteXml for LookupTable {
    fn write(&self, writer: &mut Writer) {
        match self {
            LookupTable::MatchTable(table) => table.write(writer),
            LookupTable::InterpolationTable(table) => table.write(writer),
        }
    }
}

/// A `qti-match-table`: the value of the first entry whose source is the
/// integer looked up.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MatchTable {
    /// The value when no entry matches; absent means NULL.
    pub default_value: Option<String>,
    /// The entries, at least one.
    pub entries: Vec<MatchTableEntry>,
}

impl MatchTable {
    pub(crate) fn read(reporter: &mut Reporter, element: &Element) -> Read<Self> {
        let (default_value, entries) = read_table(
            reporter,
            element,
            "qti-match-table-entry",
            MatchTableEntry::read,
        )?;
        Ok(Self {
            default_value,
            entries,
        })
    }
}

impl WriteXml for MatchTable {
    fn write(&self, writer: &mut Writer) {
        let attributes =
            WrittenAttributes::new().with_optional("default-value", self.default_value.as_ref());
        writer.elements("qti-match-table", attributes, |writer| {
            write::each(writer, &self.entries);
        });
    }
}

/// A `qti-match-table-entry`: the value a match table gives one integer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MatchTableEntry {
    /// The integer the entry matches.
    pub source_value: Lexical<i32>,
    /// The value set when it matches, the name of a base type
    /// (interpretation INT-019 of the conformance suite).
    pub target_value: BaseType,
}

impl MatchTableEntry {
    fn read(reporter: &mut Reporter, element: &Element) -> Read<Self> {
        let mut attributes = Attributes::new(element);
        let source_value = attributes.required(reporter, "source-value");
        let target_value = attributes.required(reporter, "target-value");
        attributes.finish(reporter);
        Children::new(reporter, element).finish(reporter);
        Ok(Self {
            source_value: source_value?,
            target_value: target_value?,
        })
    }
}

impl WriteXml for MatchTableEntry {
    fn write(&self, writer: &mut Writer) {
        let attributes = WrittenAttributes::new()
            .with("source-value", &self.source_value)
            .with("target-value", &self.target_value);
        writer.empty("qti-match-table-entry", attributes);
    }
}

/// A `qti-interpolation-table`: the value of the first entry whose source is
/// at most the number looked up.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InterpolationTable {
    /// The value when no entry applies; absent means NULL.
    pub default_value: Option<String>,
    /// The entries, at least one.
    pub entries: Vec<InterpolationTableEntry>,
}

impl InterpolationTable {
    pub(crate) fn read(reporter: &mut Reporter, element: &Element) -> Read<Self> {
        let (default_value, entries) = read_table(
            reporter,
            element,
            "qti-interpolation-table-entry",
            InterpolationTableEntry::read,
        )?;
        Ok(Self {
            default_value,
            entries,
        })
    }
}

impl WriteXml for InterpolationTable {
    fn write(&self, writer: &mut Writer) {
        let attributes =
            WrittenAttributes::new().with_optional("default-value", self.default_value.as_ref());
        writer.elements("qti-interpolation-table", attributes, |writer| {
            write::each(writer, &self.entries);
        });
    }
}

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

impl InterpolationTableEntry {
    fn read(reporter: &mut Reporter, element: &Element) -> Read<Self> {
        let mut attributes = Attributes::new(element);
        let source_value = attributes.required(reporter, "source-value");
        let include_boundary = attributes.optional(reporter, "include-boundary");
        let target_value = attributes.required(reporter, "target-value");
        attributes.finish(reporter);
        Children::new(reporter, element).finish(reporter);
        Ok(Self {
            source_value: source_value?,
            include_boundary: include_boundary?,
            target_value: target_value?,
        })
    }
}

impl WriteXml for InterpolationTableEntry {
    fn write(&self, writer: &mut Writer) {
        let attributes = WrittenAttributes::new()
            .with("source-value", &self.source_value)
            .with_optional("include-boundary", self.include_boundary.as_ref())
            .with("target-value", &self.target_value);
        writer.empty("qti-interpolation-table-entry", attributes);
    }
}

/// Reads a mapping: its attributes, and its entries, the elements named
/// `entry`, of which it needs at least one.
fn read_mapping<E>(
    reporter: &mut Reporter,
    element: &Element,
    entry: &str,
    read_entry: fn(&mut Reporter, &Element) -> Read<E>,
) -> Read<(MappingAttributes, Vec<E>)> {
    let mut attributes = Attributes::new(element);
    let lower_bound = attributes.optional(reporter, "lower-bound");
    let upper_bound = attributes.optional(reporter, "upper-bound");
    let default_value = attributes.optional(reporter, "default-value");
    attributes.finish(reporter);
    let mut children = Children::new(reporter, element);
    let entries = children.at_least_one(reporter, entry, read_entry);
    children.finish(reporter);
    let attributes = MappingAttributes {
        lower_bound: lower_bound?,
        upper_bound: upper_bound?,
        default_value: default_value?,
    };
    Ok((attributes, entries?))
}

/// Reads a lookup table: its default and its entries, the elements named
/// `entry`, of which it needs at least one.
fn read_table<E>(
    reporter: &mut Reporter,
    element: &Element,
    entry: &str,
    read_entry: fn(&mut Reporter, &Element) -> Read<E>,
) -> Read<(Option<String>, Vec<E>)> {
    let mut attributes = Attributes::new(element);
    let default_value = attributes.optional(reporter, "default-value");
    attributes.finish(reporter);
    let mut children = Children::new(reporter, element);
    let entries = children.at_least_one(reporter, entry, read_entry);
    children.finish(reporter);
    Ok((default_value?, entries?))
}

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
