//! The checks of the values one declaration of a variable holds.

use crate::diagnostics::{Position, excerpt};
use crate::element::read::Reporter;
use crate::validate::Report;
use crate::variable_value::Single;
use crate::variables::{BaseType, LookupTable, OutcomeDeclaration, ResponseDeclaration};

/// Checks an outcome declaration document whose model could be built,
/// whatever reading reported.
pub(crate) fn outcome_declaration(
    reporter: &mut Reporter,
    declaration: &OutcomeDeclaration,
    root: Position,
) {
    let mut report = Report::new(reporter, root);
    mastery_value(&mut report, declaration);
    lookup_values(&mut report, declaration);
}

/// Checks the rule `RULE SPECIFIC CLASS OUTCOMEDEC 1` of `declaration`: its
/// `mastery-value` lies between its `normal-minimum` and `normal-maximum`.
pub(in crate::validate) fn mastery_value(
    report: &mut Report<'_>,
    declaration: &OutcomeDeclaration,
) {
    let Some(mastery) = &declaration.mastery_value else {
        return;
    };
    let identifier = &declaration.identifier;
    if let Some(minimum) = &declaration.normal_minimum
        && mastery.value() < minimum.value()
    {
        report.at(
            &declaration.location,
            format!(
                "qti-outcome-declaration {identifier} has the mastery-value {}, less than its \
                 normal-minimum {} (RULE SPECIFIC CLASS OUTCOMEDEC 1: Assertion 1)",
                excerpt(mastery.text()),
                excerpt(minimum.text())
            ),
        );
    }
    if let Some(maximum) = &declaration.normal_maximum
        && mastery.value() > maximum.value()
    {
        report.at(
            &declaration.location,
            format!(
                "qti-outcome-declaration {identifier} has the mastery-value {}, greater than its \
                 normal-maximum {} (RULE SPECIFIC CLASS OUTCOMEDEC 1: Assertion 2)",
                excerpt(mastery.text()),
                excerpt(maximum.text())
            ),
        );
    }
}

/// Checks that `declaration` has the mappings its base type admits: a
/// `qti-area-mapping` goes "from a source set of point values" and a
/// `qti-mapping` "from a source set of any base-type (except file and
/// duration)" (QTI 3.0.1 information model, sections 5.5 and 5.88).
pub(super) fn mapped_base_type(report: &mut Report<'_>, declaration: &ResponseDeclaration) {
    let base_type = declaration.base_type;
    if declaration.area_mapping.is_some() && base_type != Some(BaseType::Point) {
        report.at(
            &declaration.location,
            format!(
                "{} has a qti-area-mapping, so its base type must be point",
                declaration.identifier
            ),
        );
    }
    if let Some(unmapped @ (BaseType::File | BaseType::Duration)) = base_type
        && declaration.mapping.is_some()
    {
        report.at(
            &declaration.location,
            format!(
                "{} has a qti-mapping, which a variable of base type {unmapped} must not have",
                declaration.identifier
            ),
        );
    }
}

/// Checks that each key of the mapping of `declaration` is a value of its
/// base type: a mapping goes "from a source set of any base-type" (QTI 3.0.1
/// information model, section 5.88), and its key is "The source value for
/// the qti-map-entry" (Table 7.21.1).
pub(super) fn map_keys(report: &mut Report<'_>, declaration: &ResponseDeclaration) {
    let (Some(mapping), Some(base_type)) = (&declaration.mapping, declaration.base_type) else {
        return;
    };
    for entry in &mapping.entries {
        if let Err(expected) = Single::parse(base_type, &entry.map_key) {
            report.at(
                &declaration.location,
                format!(
                    "the qti-mapping of {} has the map-key \"{}\", which is no value of its \
                     base type; expected {expected}",
                    declaration.identifier,
                    excerpt(&entry.map_key)
                ),
            );
        }
    }
}

/// Checks that each value the lookup table of `declaration` sets is a value
/// of its base type, since a lookup table goes "from a numeric source value
/// to a single outcome value in the declared value set" (QTI 3.0.1
/// information model, section 4.5.13). A table's values are `xs:string`,
/// read as written.
pub(in crate::validate) fn lookup_values(
    report: &mut Report<'_>,
    declaration: &OutcomeDeclaration,
) {
    let (Some(table), Some(base_type)) = (&declaration.lookup_table, declaration.base_type) else {
        return;
    };
    let (default, targets): (Option<&String>, Vec<&str>) = match table {
        LookupTable::MatchTable(table) => (
            table.default_value.as_ref(),
            table
                .entries
                .iter()
                .map(|entry| entry.target_value.token())
                .collect(),
        ),
        LookupTable::InterpolationTable(table) => (
            table.default_value.as_ref(),
            table
                .entries
                .iter()
                .map(|entry| entry.target_value.as_str())
                .collect(),
        ),
    };
    for value in targets.into_iter().chain(default.map(String::as_str)) {
        if let Err(expected) = Single::parse_as_written(base_type, value) {
            report.at(
                &declaration.location,
                format!(
                    "the lookup table of {} has the value \"{}\", which is no value of its \
                     base type; expected {expected}",
                    declaration.identifier,
                    excerpt(value)
                ),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::AssessmentItem;
    use crate::test_support::diagnostics;
    use crate::validate::tests::item_document;

    #[test]
    fn an_outcome_declaration_document_is_checked_as_a_declaration_of_an_item() {
        let root = crate::xml::parse("<qti-outcome-declaration xmlns=\"http://www.imsglobal.org/xsd/imsqtiasi_v3p0\" identifier=\"L\" cardinality=\"single\" base-type=\"integer\" normal-maximum=\"1\" mastery-value=\"2\"><qti-interpolation-table default-value=\"x\"><qti-interpolation-table-entry source-value=\"1\" target-value=\"2\"/></qti-interpolation-table></qti-outcome-declaration>")
            .expect("the document parses");
        assert_eq!(
            crate::test_support::messages(
                OutcomeDeclaration::read_tree(&root).expect_err("the declaration is rejected")
            ),
            [
                "1:1: qti-outcome-declaration L has the mastery-value 2, greater than its normal-maximum 1 (RULE SPECIFIC CLASS OUTCOMEDEC 1: Assertion 2)",
                "1:1: the lookup table of L has the value \"x\", which is no value of its base type; expected an integer",
            ]
        );
    }

    #[test]
    fn a_map_key_and_a_lookup_value_are_values_of_their_variables_base_type() {
        let declarations = "  <qti-response-declaration identifier=\"M\" cardinality=\"single\" base-type=\"integer\"><qti-mapping><qti-map-entry map-key=\"x\" mapped-value=\"1\"/></qti-mapping></qti-response-declaration>\n  <qti-outcome-declaration identifier=\"L\" cardinality=\"single\" base-type=\"integer\"><qti-interpolation-table default-value=\"2\"><qti-interpolation-table-entry source-value=\"1\" target-value=\"y\"/></qti-interpolation-table></qti-outcome-declaration>\n  <qti-outcome-declaration identifier=\"N\" cardinality=\"single\" base-type=\"integer\"><qti-match-table default-value=\"none\"><qti-match-table-entry source-value=\"1\" target-value=\"string\"/></qti-match-table></qti-outcome-declaration>";
        assert_eq!(
            diagnostics(AssessmentItem::read, &item_document(declarations, "", "")),
            [
                "3:3: the qti-mapping of M has the map-key \"x\", which is no value of its base type; expected an integer",
                "4:3: the lookup table of L has the value \"y\", which is no value of its base type; expected an integer",
                "5:3: the lookup table of N has the value \"string\", which is no value of its base type; expected an integer",
                "5:3: the lookup table of N has the value \"none\", which is no value of its base type; expected an integer",
            ]
        );
    }

    #[test]
    fn a_mastery_value_lies_between_the_normal_bounds() {
        let declarations = "  <qti-outcome-declaration identifier=\"LOW\" cardinality=\"single\" base-type=\"float\" normal-minimum=\"1\" mastery-value=\"0.5\"/>\n  <qti-outcome-declaration identifier=\"HIGH\" cardinality=\"single\" base-type=\"float\" normal-maximum=\"1E1\" mastery-value=\"11\"/>\n  <qti-outcome-declaration identifier=\"EDGE\" cardinality=\"single\" base-type=\"float\" normal-minimum=\"1\" normal-maximum=\"1\" mastery-value=\"1\"/>";
        assert_eq!(
            diagnostics(AssessmentItem::read, &item_document(declarations, "", "")),
            [
                "3:3: qti-outcome-declaration LOW has the mastery-value 0.5, less than its normal-minimum 1 (RULE SPECIFIC CLASS OUTCOMEDEC 1: Assertion 1)",
                "4:3: qti-outcome-declaration HIGH has the mastery-value 11, greater than its normal-maximum 1E1 (RULE SPECIFIC CLASS OUTCOMEDEC 1: Assertion 2)",
            ]
        );
    }

    /// qti/content-model#Area mapping of identifiers
    #[test]
    fn a_declaration_has_the_base_type_its_cardinality_and_mapping_admit() {
        let mapping =
            "<qti-mapping><qti-map-entry map-key=\"1\" mapped-value=\"1\"/></qti-mapping>";
        let areas = "<qti-area-mapping><qti-area-map-entry shape=\"circle\" coords=\"1,1,1\" mapped-value=\"1\"/></qti-area-mapping>";
        let declaration = |name: &str, cardinality: &str, base_type: &str, table: &str| {
            format!(
                "<qti-response-declaration identifier=\"{name}\" cardinality=\"{cardinality}\" base-type=\"{base_type}\">{table}</qti-response-declaration>\n"
            )
        };
        let declarations = [
            declaration("POINTS", "multiple", "point", areas),
            declaration("NAMES", "single", "identifier", areas),
            declaration("TIME", "single", "duration", mapping),
            declaration("FIELDS", "record", "string", ""),
        ]
        .concat();
        assert_eq!(
            diagnostics(AssessmentItem::read, &item_document(&declarations, "", "")),
            [
                "4:1: NAMES has a qti-area-mapping, so its base type must be point",
                "5:1: TIME has a qti-mapping, which a variable of base type duration must not have",
                "6:1: qti-response-declaration has record cardinality, so it must have no base-type",
            ]
        );
    }
}
