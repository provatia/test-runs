//! The variables that the expressions of a test name: those it declares, the
//! durations of its parts and sections, and those of its items.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;

use super::structure::{Named, NodeKind, Structure};
use crate::diagnostics::Location;
use crate::expression;
use crate::simple_types::Identifier;
use crate::test::{AssessmentItemRef, AssessmentTest, ItemVariableName};
use crate::validate::expressions::{self, Resolution, Scope};
use crate::validate::item::DeclaredVariables;
use crate::validate::{DeclarationRules, Declared, Report, Unique, Variable, VariableKind};
use crate::variables::{BaseType, Cardinality};

/// The time spent on a test, a test part, or a section, which the QTI
/// 3.0.1 information model, section 2.8.5, treats as a built-in response
/// variable: `duration` of the test, and `<identifier>.duration` of the
/// part or the section.
const DURATION: Variable = Variable::built_in(
    VariableKind::Response,
    Cardinality::Single,
    Some(BaseType::Duration),
);

/// The built-in variables of a test: `QTI_CONTEXT` (QTI 3.0.1 information
/// model, section 2.2.2.1) and the test's `duration`.
const BUILT_IN: [(&str, Variable); 2] = [
    (
        "QTI_CONTEXT",
        Variable::built_in(VariableKind::Context, Cardinality::Record, None),
    ),
    ("duration", DURATION),
];

/// The rules of a test's declarations: it must not declare its built-in
/// `duration` (QTI 3.0.1 information model, section 2.8.5), and `PASSED`
/// is a boolean (section 2.2.2.3).
const DECLARATION_RULES: DeclarationRules = DeclarationRules {
    document: "a test",
    implicit: &["duration"],
    fixed: &[("PASSED", BaseType::Boolean)],
};

/// The variables of the item an item reference names, given the name of the
/// section document that holds the reference, or `None` for the test, and the
/// reference's `href` as written.
pub(crate) type ItemDocuments<'m> = &'m dyn Fn(Option<&str>, &str) -> Option<&'m DeclaredVariables>;

/// The diagnostic of a duration read outside outcome processing, completing
/// "names ..., ".
const DURATION_OUTSIDE_OUTCOME_PROCESSING: &str = "a duration, which only outcome processing \
     reads (QTI 3.0.1 information model, section 2.8.5; interpretation INT-090)";

/// How many variables of items are looked up at most to tell the types of what
/// the `qti-test-variables` of one test collect, each of which asks every item:
/// ten names in a test of 10,000 items. Nothing is told of a name past it.
const MAX_LOOKUPS: usize = 100_000;

/// The variables of a test, those it declares and the built-in ones, with
/// the structure through whose items and sections its expressions name
/// variables, and the variables of each item it is given, by the
/// identifier of its reference, unless another node has it too.
pub(super) struct TestVariables<'m, 's> {
    declared: Declared<'m>,
    structure: &'s Structure<'m>,
    items: HashMap<&'m str, ReferencedItem<'m>>,
    /// What the items declare by each name that a `qti-test-variables` has
    /// asked for, or `None` where it cannot be told.
    numbers: RefCell<HashMap<Identifier, Option<Numbers>>>,
    /// How many variables of items were looked up for them.
    lookups: Cell<usize>,
}

/// The items that declare a variable of one name as a single integer or
/// float, in the order of the test: the number of each in the walk, and how
/// many up to it declare an integer.
struct Numbers(Vec<(usize, usize)>);

impl Numbers {
    /// The base type that every item from the number `first` to `last`
    /// declares, if there is one.
    fn shared(&self, (first, last): (usize, usize)) -> Option<BaseType> {
        let (before, from) = self
            .0
            .split_at(self.0.partition_point(|(item, _)| *item < first));
        let within = &from[..from.partition_point(|(item, _)| *item <= last)];
        let up_to = |items: &[(usize, usize)]| items.last().map_or(0, |(_, integers)| *integers);
        let (_, integers) = within.last()?;
        match integers - up_to(before) {
            0 => Some(BaseType::Float),
            integers if integers == within.len() => Some(BaseType::Integer),
            _ => None,
        }
    }
}

/// An item a test refers to, as the test's expressions read its variables.
struct ReferencedItem<'m> {
    /// The item's variables.
    variables: &'m DeclaredVariables,
    /// The item's variable each variable mapping of the reference names, by
    /// the name the mapping gives it.
    mapped: HashMap<&'m str, &'m str>,
}

impl<'m> ReferencedItem<'m> {
    /// The name in the item of the variable that outcome processing names
    /// `variable`.
    fn mapped<'n>(&self, variable: &'n str) -> &'n str
    where
        'm: 'n,
    {
        self.mapped.get(variable).copied().unwrap_or(variable)
    }
}

impl<'m, 's> TestVariables<'m, 's> {
    /// The variables `test` declares, reporting an identifier declared
    /// twice, with the variables of each item of `structure` that `items`
    /// gives.
    pub(super) fn declared_by(
        report: &mut Report<'_>,
        test: &'m AssessmentTest,
        structure: &'s Structure<'m>,
        items: ItemDocuments<'m>,
    ) -> Self {
        let mut unique = Unique::new("among the test's variables");
        let built_in = BUILT_IN.map(|(name, variable)| (name, Some(variable)));
        let mut declared = Declared::from(built_in);
        let declarations = test
            .context_declarations
            .iter()
            .map(|declaration| (&declaration.identifier, Variable::context(declaration)));
        let declarations = declarations.chain(
            test.outcome_declarations
                .iter()
                .map(|declaration| (&declaration.identifier, Variable::outcome(declaration))),
        );
        for (identifier, variable) in declarations {
            DECLARATION_RULES.declare(report, &mut unique, &mut declared, identifier, variable);
        }
        let items = structure
            .item_refs
            .iter()
            .filter(|(_, reference)| {
                matches!(
                    structure.named(reference.identifier.as_str()),
                    Named::Node(_)
                )
            })
            .filter_map(|(inclusion, reference)| {
                let referrer = inclusion
                    .and_then(|index| structure.inclusions.get(index))
                    .map(|including| including.name);
                let variables = items(referrer, &reference.href)?;
                // Of two mappings to one name, the first names it.
                let mappings = reference.variable_mappings.iter().rev().map(|mapping| {
                    let source = mapping.source_identifier.as_str();
                    (mapping.target_identifier.as_str(), source)
                });
                let referenced = ReferencedItem {
                    variables,
                    mapped: mappings.collect(),
                };
                Some((reference.identifier.as_str(), referenced))
            })
            .collect();
        Self {
            declared,
            structure,
            items,
            numbers: RefCell::default(),
            lookups: Cell::default(),
        }
    }

    /// What the items declare as `name`, where the test is read with each.
    fn numbers(&self, name: &str) -> Option<Numbers> {
        let references = &self.structure.item_refs;
        let lookups = self.lookups.get() + references.len();
        if !self.structure.complete || lookups > MAX_LOOKUPS {
            return None;
        }
        self.lookups.set(lookups);
        let mut numbers = Vec::new();
        let mut integers = 0;
        for (_, reference) in references {
            let identifier = reference.identifier.as_str();
            let (Named::Node(node), Some(item)) =
                (self.structure.named(identifier), self.items.get(identifier))
            else {
                return None;
            };
            let declared = item.variables.get(item.mapped(name));
            match declared.map(|variable| (variable.cardinality, variable.base_type)) {
                Some((Cardinality::Single, Some(BaseType::Integer))) => integers += 1,
                Some((Cardinality::Single, Some(BaseType::Float))) => {}
                _ => continue,
            }
            numbers.push((node.start, integers));
        }
        Some(Numbers(numbers))
    }

    /// Reports each template default of `reference` that names no template
    /// variable of its item, when the item is given: "A template default is
    /// used to alter the default value of a template variable declared by
    /// the item" (QTI 3.0.1 information model, Table 5.6.14); and each that
    /// gives it only values it cannot hold (interpretation INT-082).
    pub(super) fn template_defaults(&self, report: &mut Report<'_>, reference: &AssessmentItemRef) {
        let Some(item) = self.items.get(reference.identifier.as_str()) else {
            return;
        };
        let elsewhere = InContext {
            variables: self,
            outcome_processing: false,
        };
        for default in &reference.template_defaults {
            let template = &default.template_identifier;
            let declared = item.variables.get(template.as_str());
            if let Some(variable) =
                declared.filter(|declared| declared.kind == VariableKind::Template)
            {
                let given = expressions::type_of(&elsewhere, &default.expression);
                expressions::value_given(
                    report,
                    "qti-template-default",
                    (template, variable.value_type()),
                    given,
                    &reference.location,
                );
            } else {
                report.at(
                    &reference.location,
                    format!(
                        "qti-template-default names {template}, which item {} does not \
                         declare as a template variable; a template default sets a template \
                         variable its item declares (QTI 3.0.1 information model, Table \
                         5.6.14)",
                        reference.identifier
                    ),
                );
            }
        }
    }

    /// What `identifier` names in the expressions of outcome processing, or
    /// elsewhere where `outcome_processing` is unset: the durations of the
    /// test, its parts, and its sections are read only in outcome
    /// processing, and there an item's outcome variable is also named by the
    /// name a variable mapping of its reference gives it (section 7.48).
    fn resolve_in(&self, identifier: &Identifier, outcome_processing: bool) -> Resolution<'_> {
        if let Some(variable) = self.declared.get(identifier.as_str()) {
            if identifier.as_str() == "duration" && !outcome_processing {
                return Resolution::Forbidden(DURATION_OUTSIDE_OUTCOME_PROCESSING);
            }
            return variable
                .as_ref()
                .map_or(Resolution::Unseen, Resolution::Declared);
        }
        let is_group = |identifier| match self.structure.named(identifier) {
            Named::Node(node) => node.kind != NodeKind::ItemRef,
            Named::Several | Named::Nothing => false,
        };
        let is_item = |identifier: &str| match self.structure.named(identifier) {
            Named::Node(node) => node.kind == NodeKind::ItemRef,
            Named::Several => true,
            Named::Nothing => false,
        };
        let group = identifier.as_str().strip_suffix(".duration");
        if group.is_some_and(is_group) {
            return if outcome_processing {
                Resolution::Declared(&DURATION)
            } else {
                Resolution::Forbidden(DURATION_OUTSIDE_OUTCOME_PROCESSING)
            };
        }
        match ItemVariableName::of(identifier, is_item) {
            Some(named) => self.item_variable(named, outcome_processing),
            None if !self.structure.complete => Resolution::Unseen,
            None => Resolution::Undeclared,
        }
    }

    /// What `named` names among the variables of its item; unseen when the
    /// item is not given.
    fn item_variable(
        &self,
        named: ItemVariableName<'_>,
        outcome_processing: bool,
    ) -> Resolution<'_> {
        let Some((reference, item)) = self.items.get_key_value(named.reference) else {
            return Resolution::Unseen;
        };
        let mapped = if outcome_processing {
            item.mapped(named.variable)
        } else {
            named.variable
        };
        match item.variables.resolve(mapped) {
            Resolution::Undeclared => Resolution::UndeclaredByItem(reference),
            resolution => resolution,
        }
    }
}

/// The variables of a test as the expressions of outcome processing, or of
/// the rest of the test, read them.
pub(super) struct InContext<'v, 'm, 's> {
    pub(super) variables: &'v TestVariables<'m, 's>,
    pub(super) outcome_processing: bool,
}

impl Scope for InContext<'_, '_, '_> {
    const DOCUMENT: &'static str = "test";

    fn resolve(&self, identifier: &Identifier) -> Resolution<'_> {
        self.variables
            .resolve_in(identifier, self.outcome_processing)
    }

    /// No image anchors the percentages of an area a test's expression
    /// writes, or of an item's area mapping it maps.
    fn anchored(&self, _: &Identifier) -> bool {
        false
    }

    fn section(
        &self,
        report: &mut Report<'_>,
        element: &str,
        section: &Identifier,
        location: &Location,
    ) {
        let structure = self.variables.structure;
        let known = match structure.named(section.as_str()) {
            Named::Node(node) => matches!(node.kind, NodeKind::Section | NodeKind::SectionRef),
            Named::Several => true,
            Named::Nothing => false,
        };
        if !known && structure.complete {
            report.at(
                location,
                format!("{element} names the section {section}, which the test does not contain"),
            );
        }
    }

    /// The categories that `read` includes and excludes are not asked: what
    /// all items of a section declare, those of a category do.
    fn collected(&self, read: &expression::TestVariables) -> Option<BaseType> {
        let variables = self.variables;
        let within = match &read.items.section_identifier {
            None => (0, usize::MAX),
            Some(section) => match variables.structure.named(section.as_str()) {
                Named::Node(node) => (node.start, node.end),
                Named::Several | Named::Nothing => return None,
            },
        };
        let mut told = variables.numbers.borrow_mut();
        let name = &read.variable_identifier;
        let numbers = told
            .entry(name.clone())
            .or_insert_with(|| variables.numbers(name.as_str()));
        numbers.as_ref()?.shared(within)
    }
}

#[cfg(test)]
mod tests {
    use crate::test_support::{diagnostics, messages};
    use crate::validate::tests::test_document;
    use crate::{AssessmentItem, AssessmentTest, DeclaredVariables};

    const SCORE: &str = "  <qti-outcome-declaration identifier=\"SCORE\" cardinality=\"single\" base-type=\"float\"/>";

    /// qti/content-model#Test outcome named duration
    /// qti/content-model#Outcome whose name fixes its type
    #[test]
    fn a_test_declares_neither_duration_nor_passed_of_another_type() {
        let outcomes = "  <qti-outcome-declaration identifier=\"duration\" cardinality=\"single\" base-type=\"float\"/>\n  <qti-outcome-declaration identifier=\"PASSED\" cardinality=\"single\" base-type=\"integer\"/>\n  <qti-outcome-declaration identifier=\"MAXSCORE\" cardinality=\"single\" base-type=\"integer\"/>";
        let sections =
            "    <qti-assessment-section identifier=\"S\" title=\"s\" visible=\"true\"/>";
        let text = test_document(outcomes, sections, "");
        assert_eq!(
            diagnostics(AssessmentTest::read, &text),
            [
                "2:3: qti-outcome-declaration declares duration, a built-in variable, which is declared implicitly in a test and must not be declared",
                "3:3: qti-outcome-declaration declares PASSED, which must be a single boolean (QTI 3.0.1 information model, section 2.2.2.3)",
            ]
        );
    }

    #[test]
    fn a_section_or_variable_the_test_does_not_hold_may_be_in_a_section_document_it_refers_to() {
        let text = test_document(
            SCORE,
            "    <qti-assessment-section-ref identifier=\"R\" href=\"moons.xml\"/>",
            "  <qti-outcome-processing>\n    <qti-set-outcome-value identifier=\"SCORE\">\n      <qti-sum><qti-test-variables variable-identifier=\"SCORE\" section-identifier=\"moons\"/><qti-variable identifier=\"phobos.SCORE\"/></qti-sum>\n    </qti-set-outcome-value>\n  </qti-outcome-processing>",
        );
        assert!(AssessmentTest::read(&text).is_ok());
    }

    #[test]
    fn outcome_processing_names_what_the_test_holds() {
        let rules = [
            "  <qti-outcome-processing>",
            "    <qti-outcome-condition>",
            "      <qti-outcome-if><qti-and><qti-gt><qti-number-correct section-identifier=\"X\"/><qti-base-value base-type=\"integer\">0</qti-base-value></qti-gt><qti-is-null><qti-variable identifier=\"S.duration\"/></qti-is-null></qti-and>",
            "        <qti-lookup-outcome-value identifier=\"GRADE\"><qti-variable identifier=\"I.SCORE\"/></qti-lookup-outcome-value>",
            "      </qti-outcome-if>",
            "    </qti-outcome-condition>",
            "    <qti-outcome-processing-fragment>",
            "      <qti-set-outcome-value identifier=\"TOTAL\"><qti-variable identifier=\"J.SCORE\"/></qti-set-outcome-value>",
            "    </qti-outcome-processing-fragment>",
            "  </qti-outcome-processing>",
        ];
        let text = test_document(
            SCORE,
            "    <qti-assessment-section identifier=\"S\" title=\"s\" visible=\"true\">\n      <qti-assessment-item-ref identifier=\"I\" href=\"a.xml\"/>\n    </qti-assessment-section>",
            &rules.join("\n"),
        );
        assert_eq!(
            diagnostics(AssessmentTest::read, &text),
            [
                "10:40: qti-number-correct names the section X, which the test does not contain",
                "11:9: qti-lookup-outcome-value names GRADE, which the test does not declare",
                "15:7: qti-set-outcome-value names TOTAL, which the test does not declare",
                "15:49: qti-variable names J.SCORE, which the test does not declare",
            ]
        );
    }

    #[test]
    fn every_expression_of_an_item_subset_names_a_section_of_the_test() {
        let subset = "section-identifier=\"R\"/><X section-identifier=\"NONE\"";
        let cases = [
            ("qti-number-correct", ""),
            ("qti-number-incorrect", ""),
            ("qti-number-presented", ""),
            ("qti-number-responded", ""),
            ("qti-number-selected", ""),
            ("qti-outcome-maximum", " outcome-identifier=\"SCORE\""),
            ("qti-outcome-minimum", " outcome-identifier=\"SCORE\""),
            ("qti-test-variables", " variable-identifier=\"SCORE\""),
        ];
        // The section reference R stands for a section, whose document is
        // given, so that every section of the test is known.
        let documents = [(
            "r.xml".to_owned(),
            crate::validate::test::tests::section_document("R", ""),
        )];
        for (element, attributes) in cases {
            let processing = format!(
                "  <qti-outcome-processing><qti-set-outcome-value identifier=\"SCORE\"><qti-sum><qti-base-value base-type=\"float\">0</qti-base-value><{element}{attributes} {}{attributes}/></qti-sum></qti-set-outcome-value></qti-outcome-processing>",
                subset.replace('X', element)
            );
            let sections = "    <qti-assessment-section-ref identifier=\"R\" href=\"r.xml\"/>";
            let rejections = crate::validate::test::tests::with_sections(
                &test_document(SCORE, sections, &processing),
                &documents,
            );
            assert!(
                matches!(&rejections[..], [only] if only.ends_with(&format!(": {element} names the section NONE, which the test does not contain"))),
                "{rejections:?}"
            );
        }
    }

    #[test]
    fn the_outcomes_the_rubric_blocks_and_the_feedback_of_a_test_are_checked() {
        let outcomes = format!(
            "{SCORE}\n  <qti-outcome-declaration identifier=\"L\" cardinality=\"single\" base-type=\"integer\" normal-minimum=\"2\" mastery-value=\"1\"><qti-interpolation-table><qti-interpolation-table-entry source-value=\"1\" target-value=\"y\"/></qti-interpolation-table></qti-outcome-declaration>\n  <qti-rubric-block view=\"candidate\"><qti-content-body><p>a</p></qti-content-body><qti-printed-variable identifier=\"RANK\"/></qti-rubric-block>"
        );
        let sections = "    <qti-assessment-section identifier=\"S\" title=\"s\" visible=\"true\"/>\n    <qti-test-feedback access=\"atEnd\" outcome-identifier=\"GRADE\" show-hide=\"show\" identifier=\"A\"/>";
        assert_eq!(
            diagnostics(
                AssessmentTest::read,
                &test_document(&outcomes, sections, "")
            ),
            [
                "3:3: qti-outcome-declaration L has the mastery-value 1, less than its normal-minimum 2 (RULE SPECIFIC CLASS OUTCOMEDEC 1: Assertion 1)",
                "3:3: the lookup table of L has the value \"y\", which is no value of its base type; expected an integer",
                "4:83: qti-printed-variable names RANK, which the test does not declare",
                "7:5: qti-test-feedback names GRADE, which the test does not declare",
            ]
        );
    }

    #[test]
    fn conditions_and_feedback_name_what_the_test_declares() {
        let sections = "    <qti-pre-condition><qti-variable identifier=\"PASSED\"/></qti-pre-condition>\n    <qti-assessment-section identifier=\"S\" title=\"s\" visible=\"true\">\n      <qti-assessment-item-ref identifier=\"I\" href=\"a.xml\"/>\n    </qti-assessment-section>";
        let feedback = "  <qti-test-feedback access=\"atEnd\" outcome-identifier=\"GRADE\" show-hide=\"show\" identifier=\"A\"><qti-content-body><p><qti-printed-variable identifier=\"SCORE\"/><qti-printed-variable identifier=\"RANK\"/></p></qti-content-body></qti-test-feedback>";
        let text = test_document(SCORE, sections, feedback);
        assert_eq!(
            diagnostics(AssessmentTest::read, &text),
            [
                "4:24: qti-variable names PASSED, which the test does not declare",
                "9:3: qti-test-feedback names GRADE, which the test does not declare",
                "9:159: qti-printed-variable names RANK, which the test does not declare",
            ]
        );
    }

    /// In the rubric blocks of a test and of its sections, in its feedback,
    /// and in the cards of their catalogs.
    #[test]
    fn the_content_of_a_test_names_the_variables_of_the_test() {
        let names = "<p><qti-printed-variable identifier=\"RANK\"/><qti-printed-variable identifier=\"SCORE\"/></p>\n<p><qti-feedback-inline outcome-identifier=\"SCORE\" identifier=\"A\">a</qti-feedback-inline></p>\n<p><qti-template-inline template-identifier=\"UNIT\" identifier=\"A\">b</qti-template-inline></p>";
        // On its second line and on its fifth, `names`.
        let content = |catalog: &str| {
            format!(
                "<qti-content-body>\n{names}</qti-content-body><qti-catalog-info><qti-catalog id=\"{catalog}\"><qti-card support=\"spoken\"><qti-html-content>\n{names}</qti-html-content></qti-card></qti-catalog></qti-catalog-info>"
            )
        };
        let outcomes = format!(
            "{SCORE}<qti-outcome-declaration identifier=\"GRADE\" cardinality=\"single\" base-type=\"identifier\"/><qti-rubric-block view=\"candidate\">{}</qti-rubric-block>",
            content("A")
        );
        let sections = format!(
            "<qti-assessment-section identifier=\"S\" title=\"s\" visible=\"true\"><qti-rubric-block view=\"candidate\">{}</qti-rubric-block></qti-assessment-section>",
            content("B")
        );
        let feedback = format!(
            "<qti-test-feedback access=\"atEnd\" outcome-identifier=\"GRADE\" show-hide=\"show\" identifier=\"A\">{}</qti-test-feedback>",
            content("C")
        );
        let expected: Vec<String> = [3, 6, 11, 14, 19, 22]
            .into_iter()
            .flat_map(|line| {
                [
                    format!("{line}:4: qti-printed-variable names RANK, which the test does not declare"),
                    format!("{}:4: qti-feedback-inline names SCORE, an outcome variable of another type; it must name an outcome variable of base type identifier and single or multiple cardinality", line + 1),
                    format!("{}:4: qti-template-inline names UNIT, which the test does not declare", line + 2),
                ]
            })
            .collect();
        assert_eq!(
            diagnostics(
                AssessmentTest::read,
                &test_document(&outcomes, &sections, &feedback)
            ),
            expected
        );
    }

    /// The diagnostics of the test `text`, read with the variables `items`
    /// of items, each named by the `href` that refers to it.
    fn with_items(text: &str, items: &[(&str, DeclaredVariables)]) -> Vec<String> {
        let tree = crate::xml::parse(text).expect("the test parses");
        messages(
            AssessmentTest::read_tree_with_documents(
                &tree,
                |_, _| None,
                |_, href| {
                    items
                        .iter()
                        .find(|(written, _)| *written == href)
                        .map(|(_, item)| item)
                },
            )
            .expect_err("the test is rejected"),
        )
    }

    /// The variables of an item, time-dependent where `time_dependent` is
    /// set, that declares `declarations`.
    fn item_declaring(declarations: &str, time_dependent: bool) -> DeclaredVariables {
        let item = AssessmentItem::read(&format!(
            "<qti-assessment-item xmlns=\"http://www.imsglobal.org/xsd/imsqtiasi_v3p0\" identifier=\"i\" title=\"t\" time-dependent=\"{time_dependent}\">{declarations}<qti-item-body><p>Mars</p></qti-item-body></qti-assessment-item>"
        ))
        .expect("the item reads");
        DeclaredVariables::of(&item)
    }

    /// qti/content-model#Item subset outside outcome processing
    #[test]
    fn an_item_subset_is_read_only_in_outcome_processing() {
        let sections = "    <qti-pre-condition><qti-gt><qti-number-correct/><qti-base-value base-type=\"integer\">0</qti-base-value></qti-gt></qti-pre-condition>\n    <qti-assessment-section identifier=\"S\" title=\"s\" visible=\"true\">\n      <qti-assessment-item-ref identifier=\"I\" href=\"a.xml\"><qti-branch-rule target=\"EXIT_TEST\"><qti-is-null><qti-test-variables variable-identifier=\"SCORE\"/></qti-is-null></qti-branch-rule><qti-template-default template-identifier=\"T\"><qti-number-selected/></qti-template-default></qti-assessment-item-ref>\n    </qti-assessment-section>";
        assert_eq!(
            diagnostics(AssessmentTest::read, &test_document("", sections, "")),
            [
                "4:32: qti-number-correct must not be used in a pre-condition, only in a test's \
                 outcome processing (QTI 3.0.1 information model, section 2.11.2.1)",
                "6:109: qti-test-variables must not be used in a branch rule, only in a test's \
                 outcome processing (QTI 3.0.1 information model, section 2.11.2.8)",
                "6:236: qti-number-selected must not be used in a template default, only in a \
                 test's outcome processing (QTI 3.0.1 information model, section 2.11.2.5)",
            ]
        );
    }

    /// qti/content-model#Duration outside outcome processing
    /// The test of interpretation INT-090 of the conformance suite.
    #[test]
    fn durations_of_the_test_its_parts_and_sections_are_read_only_in_outcome_processing() {
        let sections = "    <qti-pre-condition><qti-is-null><qti-variable identifier=\"duration\"/></qti-is-null></qti-pre-condition>\n    <qti-assessment-section identifier=\"S\" title=\"s\" visible=\"true\">\n      <qti-assessment-item-ref identifier=\"I\" href=\"a.xml\"><qti-branch-rule target=\"EXIT_TEST\"><qti-is-null><qti-variable identifier=\"S.duration\"/></qti-is-null></qti-branch-rule></qti-assessment-item-ref>\n    </qti-assessment-section>";
        let processing = "  <qti-outcome-processing><qti-outcome-condition><qti-outcome-if><qti-duration-lt><qti-variable identifier=\"duration\"/><qti-variable identifier=\"P.duration\"/></qti-duration-lt><qti-exit-test/></qti-outcome-if></qti-outcome-condition></qti-outcome-processing>";
        assert_eq!(
            diagnostics(
                AssessmentTest::read,
                &test_document(SCORE, sections, processing)
            ),
            [
                "4:37: qti-variable names duration, a duration, which only outcome processing \
                 reads (QTI 3.0.1 information model, section 2.8.5; interpretation INT-090)",
                "6:109: qti-variable names S.duration, a duration, which only outcome processing \
                 reads (QTI 3.0.1 information model, section 2.8.5; interpretation INT-090)",
            ]
        );
    }

    /// qti/content-model#Percentages in a test
    /// The test of interpretation INT-091 of the conformance suite.
    #[test]
    fn a_test_writes_no_area_in_percentages() {
        let sections = "    <qti-assessment-section identifier=\"S\" title=\"s\" visible=\"true\">\n      <qti-assessment-item-ref identifier=\"I\" href=\"a.xml\"/>\n    </qti-assessment-section>";
        let processing = "  <qti-outcome-processing><qti-outcome-condition><qti-outcome-if><qti-inside shape=\"circle\" coords=\"50%,50%,10\"><qti-variable identifier=\"I.RESPONSE\"/></qti-inside><qti-set-outcome-value identifier=\"SCORE\"><qti-map-response-point identifier=\"I.RESPONSE\"/></qti-set-outcome-value></qti-outcome-if></qti-outcome-condition><qti-outcome-condition><qti-outcome-if><qti-inside shape=\"default\" coords=\"0%,0%,100%,100%\"><qti-variable identifier=\"I.RESPONSE\"/></qti-inside><qti-set-outcome-value identifier=\"SCORE\"><qti-map-response-point identifier=\"I.PIXELS\"/></qti-set-outcome-value></qti-outcome-if></qti-outcome-condition></qti-outcome-processing>";
        let item = item_declaring(
            "<qti-response-declaration identifier=\"RESPONSE\" cardinality=\"single\" base-type=\"point\"><qti-area-mapping default-value=\"0\"><qti-area-map-entry shape=\"rect\" coords=\"0,0,50%,50%\" mapped-value=\"1\"/></qti-area-mapping></qti-response-declaration><qti-response-declaration identifier=\"PIXELS\" cardinality=\"single\" base-type=\"point\"><qti-area-mapping default-value=\"0\"><qti-area-map-entry shape=\"rect\" coords=\"0,0,50,50\" mapped-value=\"1\"/><qti-area-map-entry shape=\"default\" coords=\"0%,0%,100%,100%\" mapped-value=\"0\"/></qti-area-mapping></qti-response-declaration>",
            false,
        );
        assert_eq!(
            with_items(
                &test_document(SCORE, sections, processing),
                &[("a.xml", item)]
            ),
            [
                "8:66: qti-inside has the coordinates 50%,50%,10 in percentages, which no image \
                 anchors: a percentage is of the image on which a candidate gives the points of \
                 the area's variable (interpretation INT-091)",
                "8:207: qti-map-response-point maps I.RESPONSE, whose area mapping holds an area \
                 in percentages, which no image anchors: a percentage is of the image on which a \
                 candidate gives the points of the area's variable (interpretation INT-091)",
            ]
        );
    }

    /// qti/content-model#Item variable a test reads
    #[test]
    fn a_test_reads_what_its_items_declare_as_its_expressions_need() {
        let item = item_declaring(
            "<qti-response-declaration identifier=\"RESPONSE\" cardinality=\"single\" base-type=\"identifier\"/><qti-outcome-declaration identifier=\"SCORE\" cardinality=\"single\" base-type=\"float\"/><qti-template-declaration identifier=\"T\" cardinality=\"single\" base-type=\"float\"/>",
            false,
        );
        let sections = "    <qti-assessment-section identifier=\"S\" title=\"s\" visible=\"true\">\n      <qti-assessment-item-ref identifier=\"I\" href=\"a.xml\"><qti-pre-condition><qti-is-null><qti-variable identifier=\"I.NOPE\"/></qti-is-null></qti-pre-condition><qti-variable-mapping source-identifier=\"SCORE\" target-identifier=\"POINTS\"/><qti-variable-mapping source-identifier=\"NOPE\" target-identifier=\"POINTS\"/><qti-template-default template-identifier=\"T\"><qti-variable identifier=\"I.SCORE\"/></qti-template-default><qti-template-default template-identifier=\"SCORE\"><qti-base-value base-type=\"integer\">1</qti-base-value></qti-template-default></qti-assessment-item-ref>\n      <qti-assessment-item-ref identifier=\"J\" href=\"a.xml\"><qti-branch-rule target=\"EXIT_TEST\"><qti-is-null><qti-variable identifier=\"I.POINTS\"/></qti-is-null></qti-branch-rule></qti-assessment-item-ref>\n    </qti-assessment-section>";
        let processing = "  <qti-outcome-processing><qti-set-outcome-value identifier=\"SCORE\"><qti-sum><qti-variable identifier=\"I.POINTS\"/><qti-variable identifier=\"I.2.SCORE\"/><qti-variable identifier=\"I.duration\"/><qti-map-response identifier=\"J.RESPONSE\"/></qti-sum></qti-set-outcome-value></qti-outcome-processing>";
        assert_eq!(
            with_items(
                &test_document(SCORE, sections, processing),
                &[("a.xml", item)]
            ),
            [
                "5:7: qti-template-default names SCORE, which item I does not declare as a \
                 template variable; a template default sets a template variable its item \
                 declares (QTI 3.0.1 information model, Table 5.6.14)",
                "5:92: qti-variable names I.NOPE, which item I does not declare",
                "6:109: qti-variable names I.POINTS, which item I does not declare",
                "9:153: qti-variable names I.duration, which an item that is not time-dependent \
                 must not use (QTI 3.0.1 information model, section 2.2.2.2)",
                "9:192: qti-map-response names J.RESPONSE, a response variable without a mapping; \
                 it must name a response variable with a mapping",
            ]
        );
    }

    /// An item reference copied without a new identifier.
    #[test]
    fn an_identifier_of_two_item_references_names_neither_item() {
        let item = |variable: &str| {
            item_declaring(
                &format!(
                    "<qti-template-declaration identifier=\"{variable}\" cardinality=\"single\" base-type=\"float\"/>"
                ),
                false,
            )
        };
        let sections = "    <qti-assessment-section identifier=\"S\" title=\"s\" visible=\"true\">\n      <qti-assessment-item-ref identifier=\"I\" href=\"a.xml\"><qti-template-default template-identifier=\"A\"><qti-null/></qti-template-default></qti-assessment-item-ref>\n      <qti-assessment-item-ref identifier=\"I\" href=\"b.xml\"/>\n    </qti-assessment-section>";
        let processing = "  <qti-outcome-processing><qti-set-outcome-value identifier=\"SCORE\"><qti-sum><qti-variable identifier=\"I.A\"/><qti-variable identifier=\"I.B\"/></qti-sum></qti-set-outcome-value></qti-outcome-processing>";
        assert_eq!(
            with_items(
                &test_document(SCORE, sections, processing),
                &[("a.xml", item("A")), ("b.xml", item("B"))]
            ),
            [
                "6:7: qti-assessment-item-ref has the identifier I, which the \
                 qti-assessment-item-ref at 5:7 already has; it must be unique in the document"
            ]
        );
    }

    /// qti/content-model#Template default of another type
    #[test]
    fn a_template_default_gives_a_value_that_the_items_variable_holds() {
        let item = || {
            item_declaring(
                "<qti-outcome-declaration identifier=\"SCORE\" cardinality=\"single\" base-type=\"float\"/><qti-template-declaration identifier=\"T\" cardinality=\"single\" base-type=\"integer\"/>",
                false,
            )
        };
        let test = |value: &str| {
            let sections = format!(
                "    <qti-assessment-section identifier=\"S\" title=\"s\" visible=\"true\">\n      <qti-assessment-item-ref identifier=\"I\" href=\"a.xml\"/>\n      <qti-assessment-item-ref identifier=\"J\" href=\"a.xml\"><qti-template-default template-identifier=\"T\">{value}</qti-template-default></qti-assessment-item-ref>\n    </qti-assessment-section>"
            );
            test_document("", &sections, "")
        };
        let score = "<qti-variable identifier=\"I.SCORE\"/>";
        assert_eq!(
            with_items(&test(score), &[("a.xml", item())]),
            [
                "6:7: qti-template-default gives T a value of type single float, and T is of type \
                 single integer; write it with base-type=\"integer\", or put qti-round or \
                 qti-truncate around it"
            ]
        );
        for value in [&format!("<qti-round>{score}</qti-round>"), "<qti-null/>"] {
            let tree = crate::xml::parse(&test(value)).expect("the test parses");
            let item = item();
            let read =
                AssessmentTest::read_tree_with_documents(&tree, |_, _| None, |_, _| Some(&item));
            assert!(read.is_ok(), "{value}: {:?}", read.err());
        }
    }

    /// The test of interpretation INT-093 of the conformance suite.
    #[test]
    fn a_name_that_holds_periods_names_the_longest_reference_or_the_whole_group() {
        let item = item_declaring(
            "<qti-outcome-declaration identifier=\"SCORE\" cardinality=\"single\" base-type=\"float\"/>",
            false,
        );
        let sections = "    <qti-assessment-section identifier=\"S\" title=\"s\" visible=\"true\">\n      <qti-assessment-item-ref identifier=\"S.Q\" href=\"a.xml\"/>\n      <qti-assessment-item-ref identifier=\"S.Q.B\" href=\"a.xml\"/>\n    </qti-assessment-section>\n    <qti-assessment-section identifier=\"P.1\" title=\"s\" visible=\"true\"/>";
        let names = [
            "S.Q.SCORE",
            "S.Q.B.SCORE",
            "S.Q.2.SCORE",
            "P.1.duration",
            "S.Q.B.NOPE",
            "S.Q..SCORE",
            "S.Q.0.SCORE",
            "S.Q.4294967296.SCORE",
            "P.2.duration",
        ]
        .map(|name| format!("<qti-variable identifier=\"{name}\"/>"))
        .join("\n");
        let processing = format!(
            "  <qti-outcome-processing><qti-set-outcome-value identifier=\"SCORE\"><qti-custom-operator class=\"org.example.Any\">\n{names}</qti-custom-operator></qti-set-outcome-value></qti-outcome-processing>"
        );
        assert_eq!(
            with_items(
                &test_document(SCORE, sections, &processing),
                &[("a.xml", item)]
            ),
            [
                "15:1: qti-variable names S.Q.B.NOPE, which item S.Q.B does not declare",
                "16:1: qti-variable names S.Q..SCORE, which item S.Q does not declare",
                "17:1: qti-variable names S.Q.0.SCORE, which item S.Q does not declare",
                "18:1: qti-variable names S.Q.4294967296.SCORE, which item S.Q does not declare",
                "19:1: qti-variable names P.2.duration, which the test does not declare",
            ]
        );
    }
}
