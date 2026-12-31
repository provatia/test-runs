//! The variables of an item: those it declares and the built-in ones, against
//! which its expressions and those of a test that refers to it are checked.

use std::collections::HashSet;

use crate::content::BodyPart;
use crate::diagnostics::Location;
use crate::item::AssessmentItem;
use crate::simple_types::Identifier;
use crate::validate::expressions::{Resolution, Scope};
use crate::validate::{DeclarationRules, Declared, Report, Unique, Variable, VariableKind};
use crate::variables::{BaseType, Cardinality};

/// The built-in variables of an item: `QTI_CONTEXT` (QTI 3.0.1 information
/// model, section 2.2.2.1), `numAttempts` and `duration` (section 2.2.2.2),
/// and `completionStatus` (section 2.2.2.3).
static BUILT_IN: [(&str, Variable); 4] = [
    (
        "QTI_CONTEXT",
        Variable::built_in(VariableKind::Context, Cardinality::Record, None),
    ),
    (
        "numAttempts",
        Variable::built_in(
            VariableKind::Response,
            Cardinality::Single,
            Some(BaseType::Integer),
        ),
    ),
    (
        "duration",
        Variable::built_in(
            VariableKind::Response,
            Cardinality::Single,
            Some(BaseType::Duration),
        ),
    ),
    (
        "completionStatus",
        Variable::built_in(
            VariableKind::Outcome,
            Cardinality::Single,
            Some(BaseType::Identifier),
        ),
    ),
];

/// The rules of an item's declarations: it must not declare the built-in
/// session variables (QTI 3.0.1 information model, section 2.2.2), and the
/// outcomes `SCORE` and `MAXSCORE` are floats and `PASSED` a boolean
/// (section 2.2.2.3).
const DECLARATION_RULES: DeclarationRules = DeclarationRules {
    document: "an item",
    implicit: &["numAttempts", "duration", "completionStatus"],
    fixed: &[
        ("SCORE", BaseType::Float),
        ("MAXSCORE", BaseType::Float),
        ("PASSED", BaseType::Boolean),
    ],
};

/// The variables of an item: those it declares, and the built-in ones.
pub(in crate::validate) struct ItemVariables<'m> {
    declared: Declared<'m>,
    /// Whether the item is time-dependent, and so may read `duration`.
    time_dependent: bool,
    /// The response variables bound to an interaction whose image anchors
    /// the percentages of their areas: a select point interaction, or a
    /// position object interaction of a stage.
    anchored: HashSet<&'m str>,
}

impl<'m> ItemVariables<'m> {
    /// The variables `item` declares, reporting an identifier declared
    /// twice, since all of an item's variables share one namespace (QTI
    /// 3.0.1 information model, section 4.5.1, of the outcome declaration's
    /// identifier), and a built-in session variable declared.
    pub(super) fn declared_by(report: &mut Report<'_>, item: &'m AssessmentItem) -> Self {
        let mut unique = Unique::new("among the item's variables");
        let built_in = BUILT_IN.map(|(name, variable)| (name, Some(variable)));
        let mut declared = Declared::from(built_in);
        for (identifier, variable) in declarations(item) {
            DECLARATION_RULES.declare(report, &mut unique, &mut declared, identifier, variable);
        }
        Self {
            declared,
            time_dependent: *item.time_dependent.value(),
            anchored: anchored_responses(item),
        }
    }
}

impl Scope for ItemVariables<'_> {
    const DOCUMENT: &'static str = "item";

    fn resolve(&self, identifier: &Identifier) -> Resolution<'_> {
        let name = identifier.as_str();
        match self.declared.get(name) {
            Some(None) => Resolution::Unseen,
            Some(variable) => resolution(name, variable.as_ref(), self.time_dependent),
            None => Resolution::Undeclared,
        }
    }

    fn anchored(&self, identifier: &Identifier) -> bool {
        self.anchored.contains(identifier.as_str())
    }

    /// An item holds no section; the expressions that name one are those
    /// of outcome processing, which an item does not have.
    fn section(&self, _: &mut Report<'_>, _: &str, _: &Identifier, _: &Location) {}
}

/// The variables of an item, as a test that refers to it reads them: what
/// [`AssessmentTest::read_tree_with_documents`] needs of the item, so that
/// a caller reading a test of many items need not hold each whole.
///
/// [`AssessmentTest::read_tree_with_documents`]: crate::AssessmentTest::read_tree_with_documents
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeclaredVariables {
    /// The variables the item declares, in the order of their identifiers.
    declared: Box<[(Identifier, Variable)]>,
    /// Whether the item is time-dependent, and so `duration` may be read.
    time_dependent: bool,
}

impl DeclaredVariables {
    /// The variables of `item`.
    #[must_use]
    pub fn of(item: &AssessmentItem) -> Self {
        let mut declared: Vec<(Identifier, Variable)> = declarations(item)
            .map(|(identifier, variable)| (identifier.clone(), variable))
            .collect();
        declared.sort_by(|(left, _), (right, _)| left.cmp(right));
        Self {
            declared: declared.into(),
            time_dependent: *item.time_dependent.value(),
        }
    }

    /// The number of variables the item declares.
    #[must_use]
    pub fn len(&self) -> usize {
        self.declared.len()
    }

    /// Whether the item declares no variable.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.declared.is_empty()
    }

    /// The variable the item declares as `name`, or a built-in one.
    pub(in crate::validate) fn get(&self, name: &str) -> Option<&Variable> {
        let built_in = BUILT_IN.iter().find(|(built_in, _)| *built_in == name);
        built_in.map(|(_, variable)| variable).or_else(|| {
            let found = self
                .declared
                .binary_search_by(|(identifier, _)| identifier.as_str().cmp(name));
            self.declared.get(found.ok()?).map(|(_, variable)| variable)
        })
    }

    /// What `name` names among the item's variables.
    pub(in crate::validate) fn resolve(&self, name: &str) -> Resolution<'_> {
        resolution(name, self.get(name), self.time_dependent)
    }
}

/// What `name` names in an item, where `variable` is its variable of that
/// name. The built-in `duration` of an item that is not time-dependent is
/// forbidden: "The value of duration for items that are not time dependent
/// must not be used in any item or test-level expression" (QTI 3.0.1
/// information model, section 2.2.2.2).
fn resolution<'v>(
    name: &str,
    variable: Option<&'v Variable>,
    time_dependent: bool,
) -> Resolution<'v> {
    if name == "duration" && !time_dependent {
        return Resolution::Forbidden(
            "which an item that is not time-dependent must not use (QTI 3.0.1 information \
             model, section 2.2.2.2)",
        );
    }
    variable.map_or(Resolution::Undeclared, Resolution::Declared)
}

/// Each variable `item` declares, by its identifier.
fn declarations(item: &AssessmentItem) -> impl Iterator<Item = (&Identifier, Variable)> {
    let context = item.context_declarations.iter();
    let response = item.response_declarations.iter();
    let outcome = item.outcome_declarations.iter();
    let template = item.template_declarations.iter();
    context
        .map(|declared| (&declared.identifier, Variable::context(declared)))
        .chain(response.map(|declared| (&declared.identifier, Variable::response(declared))))
        .chain(outcome.map(|declared| (&declared.identifier, Variable::outcome(declared))))
        .chain(template.map(|declared| (&declared.identifier, Variable::template(declared))))
}

/// The response variables of `item` whose points a candidate gives on an
/// image, which anchors the percentages of their areas: that of a select point
/// interaction, or of the stage of a position object interaction.
fn anchored_responses(item: &AssessmentItem) -> HashSet<&str> {
    let mut anchored = HashSet::new();
    if let Some(body) = &item.item_body {
        body.visit(|part| match part {
            BodyPart::SelectPointInteraction(interaction) => {
                anchored.insert(interaction.response_identifier.as_str());
            }
            BodyPart::PositionObjectStage(stage) => {
                let interactions = stage.interactions.iter();
                anchored.extend(
                    interactions.map(|interaction| interaction.response_identifier.as_str()),
                );
            }
            _ => {}
        });
    }
    anchored
}

#[cfg(test)]
mod tests {
    use crate::AssessmentItem;
    use crate::test_support::diagnostics;
    use crate::validate::tests::item_document;

    /// qti/content-model#Item outcome named completionStatus
    #[test]
    fn a_built_in_session_variable_is_not_declared() {
        let declarations = "  <qti-outcome-declaration identifier=\"completionStatus\" cardinality=\"single\" base-type=\"identifier\"/>";
        assert_eq!(
            diagnostics(AssessmentItem::read, &item_document(declarations, "", "")),
            [
                "3:3: qti-outcome-declaration declares completionStatus, a built-in variable, which is declared implicitly in an item and must not be declared"
            ]
        );
    }

    /// qti/content-model#Outcome whose name fixes its type
    #[test]
    fn score_maxscore_and_passed_have_the_types_the_information_model_fixes() {
        let declarations = [
            "  <qti-outcome-declaration identifier=\"SCORE\" cardinality=\"single\" base-type=\"integer\"/>",
            "  <qti-outcome-declaration identifier=\"MAXSCORE\" cardinality=\"multiple\" base-type=\"float\"/>",
            "  <qti-outcome-declaration identifier=\"PASSED\" cardinality=\"single\" base-type=\"string\"/>",
            "  <qti-outcome-declaration identifier=\"PASSED_ALL\" cardinality=\"single\" base-type=\"string\"/>",
        ];
        let text = item_document(&declarations.join("\n"), "", "");
        assert_eq!(
            diagnostics(AssessmentItem::read, &text),
            [
                "3:3: qti-outcome-declaration declares SCORE, which must be a single float (QTI 3.0.1 information model, section 2.2.2.3)",
                "4:3: qti-outcome-declaration declares MAXSCORE, which must be a single float (QTI 3.0.1 information model, section 2.2.2.3)",
                "5:3: qti-outcome-declaration declares PASSED, which must be a single boolean (QTI 3.0.1 information model, section 2.2.2.3)",
            ]
        );
    }

    /// qti/content-model#Rule that sets a score declared an integer
    #[test]
    fn a_rule_that_gives_score_a_float_is_right_whatever_score_is_declared() {
        let score = "  <qti-outcome-declaration identifier=\"SCORE\" cardinality=\"single\" base-type=\"integer\"/>";
        let rules = "  <qti-response-processing><qti-set-outcome-value identifier=\"SCORE\"><qti-base-value base-type=\"float\">1</qti-base-value></qti-set-outcome-value></qti-response-processing>";
        assert_eq!(
            diagnostics(AssessmentItem::read, &item_document(score, "", rules)),
            [
                "3:3: qti-outcome-declaration declares SCORE, which must be a single float (QTI 3.0.1 information model, section 2.2.2.3)"
            ]
        );
    }

    /// qti/content-model#Misspelt base type
    #[test]
    fn a_score_whose_base_type_is_misspelt_is_reported_once() {
        let score = "  <qti-outcome-declaration identifier=\"SCORE\" cardinality=\"single\" basetype=\"float\"/>";
        let told = diagnostics(AssessmentItem::read, &item_document(score, "", ""));
        assert_eq!(told.len(), 1, "{told:?}");
    }

    /// Two variables of one identifier, of which a rule or a template means
    /// the second.
    #[test]
    fn a_variable_declared_twice_makes_no_use_of_it_wrong() {
        let declarations = "  <qti-response-declaration identifier=\"SCORE\" cardinality=\"single\" base-type=\"identifier\"/>\n  <qti-outcome-declaration identifier=\"SCORE\" cardinality=\"single\" base-type=\"float\"/>";
        let set = "<qti-set-outcome-value identifier=\"SCORE\"><qti-base-value base-type=\"float\">1</qti-base-value></qti-set-outcome-value>";
        let correct = "<qti-response-declaration identifier=\"RESPONSE\" cardinality=\"single\" base-type=\"identifier\"><qti-correct-response><qti-value>A</qti-value></qti-correct-response></qti-response-declaration>";
        for processing in [
            format!("  <qti-response-processing>{set}</qti-response-processing>"),
            "  <qti-response-processing template=\"https://purl.imsglobal.org/spec/qti/v3p0/rptemplates/match_correct\"/>".to_owned(),
        ] {
            let item = item_document(&format!("  {correct}\n{declarations}"), "", &processing);
            assert_eq!(
                diagnostics(AssessmentItem::read, &item),
                [
                    "5:3: qti-outcome-declaration has the identifier SCORE, which the qti-response-declaration at 4:3 already has; it must be unique among the item's variables"
                ]
            );
        }
    }

    #[test]
    fn a_variable_other_than_an_outcome_may_be_named_score_maxscore_or_passed() {
        let declarations = [
            "  <qti-context-declaration identifier=\"PASSED\" cardinality=\"single\" base-type=\"string\"/>",
            "  <qti-response-declaration identifier=\"SCORE\" cardinality=\"single\" base-type=\"integer\"/>",
            "  <qti-template-declaration identifier=\"MAXSCORE\" cardinality=\"multiple\" base-type=\"float\"/>",
        ];
        AssessmentItem::read(&item_document(&declarations.join("\n"), "", ""))
            .expect("the names fix the types of outcome variables alone");
    }
}
