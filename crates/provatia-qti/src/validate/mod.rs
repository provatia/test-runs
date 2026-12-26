//! Referential and type validation, run once on the complete model after
//! reading: references resolve, identifiers that must be unique are, variables
//! have the types the content that uses them requires, a pattern mask is a
//! regular expression of XML Schema Part 2, Appendix F, as the pattern of
//! `qti-pattern-match` is unless it names a template variable, and the
//! assertions of the Schematron rules embedded in the QTI 3.0.1 XSD hold. A
//! diagnostic of a broken assertion names it, as `RULE GENERAL 1a: Assertion
//! 1`. Reading itself checks the rules about one element's attributes, those
//! of extension attribute names (`crate::element::extension_naming`) and of
//! WAI-ARIA roles; and the content models it reads exclude the nested rubric
//! blocks that `RULE RUBRICBLOCK 1` forbids.

mod binding;
mod body;
mod choice;
mod expressions;
mod interaction;
mod item;
mod test;
mod value_types;

pub(crate) use body::stimulus;
pub use item::DeclaredVariables;
pub(crate) use item::{item, outcome_declaration};
pub(crate) use test::{section, test};
use value_types::{Taken, differ, misfit, value_type};

use std::collections::HashMap;

use crate::diagnostics::{Location, Position, excerpt};
use crate::element::read::Reporter;
use crate::pattern;
use crate::simple_types::{Identifier, Shape};
use crate::test::AssessmentSectionRef;
use crate::variables::{
    AreaMapping, BaseType, Cardinality, ContextDeclaration, LookupTable, OutcomeDeclaration,
    ResponseDeclaration, TemplateDeclaration, ValueType,
};

/// The kind of a variable.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum VariableKind {
    Context,
    Response,
    Outcome,
    Template,
}

impl VariableKind {
    /// The element that declares a variable of this kind.
    const fn element(self) -> &'static str {
        match self {
            VariableKind::Context => "qti-context-declaration",
            VariableKind::Response => "qti-response-declaration",
            VariableKind::Outcome => "qti-outcome-declaration",
            VariableKind::Template => "qti-template-declaration",
        }
    }

    /// A variable of this kind, as a diagnostic names it.
    const fn description(self) -> &'static str {
        match self {
            VariableKind::Context => "a context variable",
            VariableKind::Response => "a response variable",
            VariableKind::Outcome => "an outcome variable",
            VariableKind::Template => "a template variable",
        }
    }
}

/// The tables a variable's declaration has, by which expressions transform
/// its value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Tables {
    /// What a lookup table takes, as an outcome variable's may have one.
    lookup: Option<Taken>,
    /// A `qti-mapping`, as a response variable's may have.
    mapping: bool,
    /// A `qti-area-mapping`, as a response variable's may have.
    area_mapping: AreaMappingTable,
}

/// Whether a response variable's declaration has a `qti-area-mapping`, and
/// whether one of its areas is in percentages.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AreaMappingTable {
    /// No area mapping.
    Absent,
    /// An area mapping whose areas are in pixels, or of the default shape.
    InPixels,
    /// An area mapping with an area whose coordinates hold a percentage.
    InPercentages,
}

impl Tables {
    /// No table.
    const NONE: Self = Self {
        lookup: None,
        mapping: false,
        area_mapping: AreaMappingTable::Absent,
    };
}

/// A variable, as the checks see it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Variable {
    kind: VariableKind,
    cardinality: Cardinality,
    base_type: Option<BaseType>,
    tables: Tables,
    /// Whether it is built in and declared implicitly, as `numAttempts` is.
    built_in: bool,
    location: Location,
}

impl Variable {
    /// A built-in variable of `kind`, `cardinality`, and `base_type`.
    const fn built_in(
        kind: VariableKind,
        cardinality: Cardinality,
        base_type: Option<BaseType>,
    ) -> Self {
        Self {
            kind,
            cardinality,
            base_type,
            tables: Tables::NONE,
            built_in: true,
            location: Location::NOWHERE,
        }
    }

    /// The variable of `kind`, `cardinality`, and `base_type` that a
    /// declaration read from `location` declares.
    const fn declared(
        kind: VariableKind,
        cardinality: Cardinality,
        base_type: Option<BaseType>,
        location: Location,
    ) -> Self {
        Self {
            kind,
            cardinality,
            base_type,
            tables: Tables::NONE,
            built_in: false,
            location,
        }
    }

    /// The type of its values.
    const fn value_type(&self) -> ValueType {
        ValueType {
            cardinality: Some(self.cardinality),
            base_type: self.base_type,
        }
    }

    const fn context(declaration: &ContextDeclaration) -> Self {
        let (cardinality, base_type) = (declaration.cardinality, declaration.base_type);
        Self::declared(
            VariableKind::Context,
            cardinality,
            base_type,
            declaration.location,
        )
    }

    fn response(declaration: &ResponseDeclaration) -> Self {
        let (cardinality, base_type) = (declaration.cardinality, declaration.base_type);
        Self {
            tables: Tables {
                mapping: declaration.mapping.is_some(),
                area_mapping: match &declaration.area_mapping {
                    Some(mapping) if in_percentages(mapping) => AreaMappingTable::InPercentages,
                    Some(_) => AreaMappingTable::InPixels,
                    None => AreaMappingTable::Absent,
                },
                ..Tables::NONE
            },
            ..Self::declared(
                VariableKind::Response,
                cardinality,
                base_type,
                declaration.location,
            )
        }
    }

    const fn outcome(declaration: &OutcomeDeclaration) -> Self {
        let (cardinality, base_type) = (declaration.cardinality, declaration.base_type);
        Self {
            tables: Tables {
                // QTI 3.0.1 information model, Table 5.87.2.
                lookup: match &declaration.lookup_table {
                    Some(LookupTable::MatchTable(_)) => Some(Taken::single(&[BaseType::Integer])),
                    Some(LookupTable::InterpolationTable(_)) => Some(Taken::single(&[
                        BaseType::Integer,
                        BaseType::Float,
                        BaseType::Duration,
                    ])),
                    None => None,
                },
                ..Tables::NONE
            },
            ..Self::declared(
                VariableKind::Outcome,
                cardinality,
                base_type,
                declaration.location,
            )
        }
    }

    const fn template(declaration: &TemplateDeclaration) -> Self {
        let (cardinality, base_type) = (declaration.cardinality, declaration.base_type);
        Self::declared(
            VariableKind::Template,
            cardinality,
            base_type,
            declaration.location,
        )
    }
}

/// Whether an area of `mapping` other than the default one is in
/// percentages, which only an image resolves.
fn in_percentages(mapping: &AreaMapping) -> bool {
    mapping
        .entries
        .iter()
        .any(|entry| entry.shape != Shape::Default && entry.coords.as_str().contains('%'))
}

/// Reports the problems of one document's model, each where the node it
/// concerns was read from.
struct Report<'r> {
    reporter: &'r mut Reporter,
    /// Where a node that does not know its place is reported: the document's
    /// root element, or a node around it that knows its own.
    root: Position,
    /// The section document the nodes reported were read from, when a test
    /// that includes it is checked.
    included: Option<IncludedDocument<'r>>,
}

impl<'r> Report<'r> {
    /// A report of the nodes of the document whose root element is at
    /// `root`.
    fn new(reporter: &'r mut Reporter, root: Position) -> Self {
        Self {
            reporter,
            root,
            included: None,
        }
    }

    /// Where `location` was read from, or else the nearest node around it
    /// that knows its place.
    fn position(&self, location: &Location) -> Position {
        location.position().unwrap_or(self.root)
    }

    /// Whether an attribute of the node read from `location` was reported in
    /// place of being read.
    fn is_partly_read(&self, location: &Location) -> bool {
        let position = location.position();
        position.is_some_and(|position| self.reporter.is_partly_read(position))
    }

    /// Reports a violation by the node read from `location`. A node of
    /// an included document is reported at the reference of the document
    /// checked that leads to it, with its position in its own.
    fn at(&mut self, location: &Location, message: impl Into<String>) {
        let position = self.position(location);
        match &self.included {
            None => self.reporter.report(position, message),
            Some(IncludedDocument { name, reference }) => self.reporter.report(
                self.position(&reference.location),
                format!(
                    "in the section document {name} that qti-assessment-section-ref {} \
                     includes, at {position}: {}",
                    reference.identifier,
                    message.into()
                ),
            ),
        }
    }

    /// Reports `pattern`, the attribute `attribute` of the `element` read
    /// from `location`, unless it is a regular expression of XML Schema
    /// Part 2, Appendix F.
    fn pattern(&mut self, element: &str, attribute: &str, pattern: &str, location: &Location) {
        if let Err(error) = pattern::check(pattern) {
            self.at(
                location,
                format!(
                    "{element} has the {attribute} \"{}\": {error}",
                    excerpt(pattern)
                ),
            );
        }
    }

    /// A report, on the same diagnostics, of the nodes that the one read from
    /// `location` holds.
    fn within(&mut self, location: &Location) -> Report<'_> {
        Report {
            root: self.position(location),
            reporter: &mut *self.reporter,
            included: self.included,
        }
    }

    /// A report, on the same diagnostics, of the nodes of `included`, or of
    /// the document checked for `None`.
    fn of_included<'s>(&'s mut self, included: Option<IncludedDocument<'s>>) -> Report<'s> {
        Report {
            reporter: &mut *self.reporter,
            root: self.root,
            included,
        }
    }
}

/// A section document that a test includes.
#[derive(Clone, Copy)]
struct IncludedDocument<'m> {
    /// The document, as a diagnostic names it.
    name: &'m str,
    /// The reference of the document checked that leads to it.
    reference: &'m AssessmentSectionRef,
}

/// The variables that one document declares, by their identifiers, and the
/// built-in ones: none for an identifier whose variable is not known, since
/// it is declared twice, or its declaration was read in part.
type Declared<'m> = HashMap<&'m str, Option<Variable>>;

/// The rules of the variables one document declares: the built-in
/// variables it must not declare, and the outcome variables whose type the
/// QTI 3.0.1 information model fixes, each with its base type, of single
/// cardinality.
struct DeclarationRules {
    /// The document, completing "declared implicitly in ...".
    document: &'static str,
    implicit: &'static [&'static str],
    fixed: &'static [(&'static str, BaseType)],
}

impl DeclarationRules {
    /// Adds `variable`, which `identifier` names, to `declared`, unless
    /// it is built in, and reports a built-in variable declared, an
    /// identifier declared twice, and an outcome variable whose type differs
    /// from the one fixed for it, which it is added with: a rule that gives
    /// it a value of that type is right.
    fn declare<'m>(
        &self,
        report: &mut Report<'_>,
        unique: &mut Unique<'m>,
        declared: &mut Declared<'m>,
        identifier: &'m Identifier,
        mut variable: Variable,
    ) {
        let element = variable.kind.element();
        if self.implicit.contains(&identifier.as_str()) {
            report.at(
                &variable.location,
                format!(
                    "{element} declares {identifier}, a built-in variable, which is declared \
                     implicitly in {} and must not be declared",
                    self.document
                ),
            );
            return;
        }
        let known = !report.is_partly_read(&variable.location);
        if known
            && variable.kind == VariableKind::Outcome
            && let Some((_, base_type)) = self
                .fixed
                .iter()
                .find(|(fixed, _)| *fixed == identifier.as_str())
            && (variable.cardinality != Cardinality::Single
                || variable.base_type != Some(*base_type))
        {
            report.at(
                &variable.location,
                format!(
                    "{element} declares {identifier}, which must be a single {} (QTI 3.0.1 \
                     information model, section 2.2.2.3)",
                    base_type.token()
                ),
            );
            variable.cardinality = Cardinality::Single;
            variable.base_type = Some(*base_type);
        }
        let known = unique.record(report, identifier, element, variable.location) && known;
        declared.insert(identifier.as_str(), known.then_some(variable));
    }
}

/// Identifiers that must be unique within a scope, each with the element
/// that has it first and where that element was read from.
struct Unique<'m> {
    /// Where the identifiers must be unique, completing "it must be unique
    /// ...".
    scope: &'static str,
    seen: HashMap<&'m str, (&'static str, Location)>,
}

impl<'m> Unique<'m> {
    fn new(scope: &'static str) -> Self {
        Self {
            scope,
            seen: HashMap::new(),
        }
    }

    /// Records `identifier`, which the element `kind` at `location` has,
    /// reporting it when an earlier element has it too. Returns whether it
    /// is the first.
    fn record(
        &mut self,
        report: &mut Report<'_>,
        identifier: &'m Identifier,
        kind: &'static str,
        location: Location,
    ) -> bool {
        let Some((earlier_kind, earlier)) = self.seen.get(identifier.as_str()) else {
            self.seen.insert(identifier.as_str(), (kind, location));
            return true;
        };
        let earlier = report.position(earlier);
        report.at(
            &location,
            format!(
                "{kind} has the identifier {identifier}, which the {earlier_kind} at {earlier} \
                 already has; it must be unique {}",
                self.scope
            ),
        );
        false
    }
}

#[cfg(test)]
mod tests {
    use crate::AssessmentItem;
    use crate::test_support::diagnostics;

    /// The declaration of `RESPONSE`, of single cardinality and base type
    /// identifier, indented as [`item_document`] places declarations.
    pub(super) const RESPONSE: &str = "  <qti-response-declaration identifier=\"RESPONSE\" cardinality=\"single\" base-type=\"identifier\"/>";

    /// An item whose `declarations` start on line 3, followed by its body,
    /// whose `body` starts on the line after the declarations end, and its
    /// response processing. An empty `body` stands for a paragraph on its
    /// line, since an item body holds at least one block.
    pub(super) fn item_document(declarations: &str, body: &str, processing: &str) -> String {
        let body = if body.is_empty() {
            "    <p>Mars</p>"
        } else {
            body
        };
        format!(
            "<qti-assessment-item xmlns=\"http://www.imsglobal.org/xsd/imsqtiasi_v3p0\"\n    identifier=\"i\" title=\"t\" time-dependent=\"false\">\n{declarations}\n  <qti-item-body>\n{body}\n  </qti-item-body>\n{processing}\n</qti-assessment-item>"
        )
    }

    /// The diagnostics of an item that declares [`RESPONSE`] and
    /// `declarations`, and whose body, which starts on line 5, holds `body`.
    pub(super) fn body_diagnostics(declarations: &str, body: &str) -> Vec<String> {
        let declarations = format!("{RESPONSE}\n{declarations}");
        diagnostics(
            AssessmentItem::read,
            &item_document(&declarations, body, ""),
        )
    }

    /// A test whose `outcomes` start on line 2, with one linear test part,
    /// `P`, that holds `sections`, followed by its outcome processing.
    pub(super) fn test_document(outcomes: &str, sections: &str, processing: &str) -> String {
        format!(
            "<qti-assessment-test xmlns=\"http://www.imsglobal.org/xsd/imsqtiasi_v3p0\" identifier=\"t\" title=\"t\">\n{outcomes}\n  <qti-test-part identifier=\"P\" navigation-mode=\"linear\" submission-mode=\"individual\">\n{sections}\n  </qti-test-part>\n{processing}\n</qti-assessment-test>"
        )
    }

    /// qti/content-model#Two violations in one document
    #[test]
    fn an_unknown_attribute_and_a_missing_required_element_are_both_located() {
        let declarations = [
            "  <qti-response-declaration identifier=\"RESPONSE\" cardinality=\"single\" base-type=\"identifier\"/>",
            "  <qti-outcome-declaration identifier=\"SCORE\" cardinality=\"single\" base-type=\"float\" color=\"red\"/>",
        ];
        let body = [
            "    <p>Which planet is red?</p>",
            "    <p>Choose one.</p>",
            "    <p>Mars is the fourth planet.</p>",
            "    <p>Venus is the second.</p>",
            "    <p>Jupiter is the fifth.</p>",
            "    <p>Saturn is the sixth.</p>",
            "    <qti-choice-interaction response-identifier=\"RESPONSE\">",
            "    </qti-choice-interaction>",
        ];
        let text = item_document(&declarations.join("\n"), &body.join("\n"), "");
        assert_eq!(
            diagnostics(AssessmentItem::read, &text),
            [
                "4:86: qti-outcome-declaration does not allow the attribute color",
                "12:5: qti-choice-interaction needs at least one qti-simple-choice",
            ]
        );
    }

    #[test]
    fn structural_and_referential_violations_are_reported_together_in_order() {
        let text = item_document(
            "  <qti-response-declaration identifier=\"RESPONSE\" cardinality=\"single\" base-type=\"identifier\" color=\"red\"/>",
            "    <qti-choice-interaction response-identifier=\"OTHER\">\n      <qti-simple-choice identifier=\"A\">a</qti-simple-choice>\n    </qti-choice-interaction>",
            "",
        );
        assert_eq!(
            diagnostics(AssessmentItem::read, &text),
            [
                "3:95: qti-response-declaration does not allow the attribute color",
                "5:5: qti-choice-interaction is bound to OTHER, which no qti-response-declaration declares",
            ]
        );
    }

    /// qti/content-model#Duplicate identifier
    #[test]
    fn two_response_declarations_of_one_identifier_name_both_locations() {
        let text = item_document(
            "  <qti-response-declaration identifier=\"RESPONSE\" cardinality=\"single\" base-type=\"identifier\"/>\n  <qti-response-declaration identifier=\"RESPONSE\" cardinality=\"multiple\" base-type=\"identifier\"/>",
            "",
            "",
        );
        assert_eq!(
            diagnostics(AssessmentItem::read, &text),
            [
                "4:3: qti-response-declaration has the identifier RESPONSE, which the qti-response-declaration at 3:3 already has; it must be unique among the item's variables"
            ]
        );
    }

    #[test]
    fn a_template_declaration_of_a_response_variables_identifier_names_both_locations() {
        let text = item_document(
            "  <qti-response-declaration identifier=\"RESPONSE\" cardinality=\"single\" base-type=\"identifier\"/>\n  <qti-template-declaration identifier=\"RESPONSE\" cardinality=\"single\" base-type=\"identifier\"/>",
            "",
            "",
        );
        assert_eq!(
            diagnostics(AssessmentItem::read, &text),
            [
                "4:3: qti-template-declaration has the identifier RESPONSE, which the qti-response-declaration at 3:3 already has; it must be unique among the item's variables"
            ]
        );
    }
}
