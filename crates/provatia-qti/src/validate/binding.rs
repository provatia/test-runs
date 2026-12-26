//! The checks of the variables an interaction names: the response variable
//! it is bound to, of a base type and a cardinality it can set and bound to
//! no other interaction, its string identifier, and the variables a
//! portable custom interaction passes to its modules.

use std::collections::HashMap;

use super::expressions::{self, Resolution, Scope, Wanted};
use super::item::ItemVariables;
use super::{Report, Variable, VariableKind};
use crate::content::interaction::InteractionKind;
use crate::content::{BodyPart, Interaction, PortableCustomInteraction};
use crate::diagnostics::Location;
use crate::simple_types::Identifier;
use crate::variables::{BaseType, Cardinality};

/// Checks that the interaction `found` is bound to a declared response
/// variable that no other interaction is bound to, of a base type and a
/// cardinality the interaction can set. "Each response variable declared may
/// be bound to one and only one interaction" (QTI 3.0.1 information model,
/// section 2.2.2.2). Returns the variable, unless it is not known or is
/// that of another interaction, whose type says nothing of this one.
pub(super) fn binding<'m, 'v>(
    report: &mut Report<'_>,
    variables: &'v ItemVariables<'_>,
    bound: &mut HashMap<&'m str, (InteractionKind, Location)>,
    found: Interaction<'m>,
) -> Option<&'v Variable> {
    let Interaction {
        kind,
        response,
        location,
    } = found;
    let variable = match variables.resolve(response) {
        Resolution::Declared(variable) if !variable.built_in => Some(variable),
        Resolution::Unseen => None,
        _ => {
            report.at(
                &location,
                format!(
                    "{kind} is bound to {response}, which no qti-response-declaration declares"
                ),
            );
            return None;
        }
    };
    if let Some(variable) = variable
        && variable.kind != VariableKind::Response
    {
        report.at(
            &location,
            format!(
                "{kind} is bound to {response}, {}; it must be a response variable",
                variable.kind.description()
            ),
        );
        return None;
    }
    if let Some((earlier_kind, earlier)) = bound.insert(response.as_str(), (kind, location)) {
        let earlier = report.position(&earlier);
        report.at(
            &location,
            format!(
                "{kind} is bound to {response}, which the {earlier_kind} at {earlier} is bound to \
                 already; a response variable is bound to one interaction"
            ),
        );
        return None;
    }
    let variable = variable?;
    let Some(binding) = Binding::of(kind) else {
        return Some(variable);
    };
    let fits = binding
        .base_types
        .iter()
        .any(|base_type| variable.base_type == Some(*base_type));
    if variable.cardinality != Cardinality::Record && !fits {
        let declared = variable
            .base_type
            .map_or_else(|| "none".to_owned(), |base_type| base_type.to_string());
        report.at(
            &location,
            format!(
                "{kind} must be bound to a response variable of base type {}; {response} has base \
                 type {declared}{}",
                alternatives(binding.base_types),
                assertion(binding.base_type_assertion)
            ),
        );
    }
    if !binding.cardinalities.contains(&variable.cardinality) {
        report.at(
            &location,
            format!(
                "{kind} must be bound to a response variable of {} cardinality; {response} has \
                 {}{}",
                alternatives(binding.cardinalities),
                variable.cardinality,
                assertion(binding.cardinality_assertion)
            ),
        );
    }
    Some(variable)
}

/// Checks the cardinality of `variable`, the response variable that the
/// interaction `part`, `found`, is bound to: unless the interaction allows one choice or
/// association, "the interaction must be bound to a response with multiple
/// cardinality", and so must a gap match interaction with "more than one
/// gap" (QTI 3.0.1 information model, Tables 5.30.2, 5.57.8, and those of the
/// other interactions). A cardinality the interaction can never set is
/// reported by [`binding`].
pub(super) fn cardinality_of_maximum(
    report: &mut Report<'_>,
    variable: &Variable,
    part: BodyPart<'_>,
    found: Interaction<'_>,
) {
    let table = |number| format!("QTI 3.0.1 information model, Table {number}");
    let (allowed, unit, rule) = match part {
        BodyPart::ChoiceInteraction(interaction) => (
            interaction.max_choices(),
            "choices",
            "RULE 2 SPECIFIC CLASS RESPONSEDEC: Assertion 1".to_owned(),
        ),
        BodyPart::HottextInteraction(interaction) => {
            (interaction.max_choices(), "choices", table("5.66.1"))
        }
        BodyPart::HotspotInteraction(interaction) => {
            (interaction.max_choices(), "choices", table("5.68.2"))
        }
        BodyPart::PositionObjectInteraction(interaction) => {
            (interaction.max_choices(), "choices", table("5.107.3"))
        }
        BodyPart::SelectPointInteraction(interaction) => {
            (interaction.max_choices(), "choices", table("5.128.2"))
        }
        BodyPart::AssociateInteraction(interaction) => (
            interaction.max_associations(),
            "associations",
            table("5.8.2"),
        ),
        BodyPart::GraphicAssociateInteraction(interaction) => (
            interaction.max_associations(),
            "associations",
            table("5.59.2"),
        ),
        BodyPart::MatchInteraction(interaction) => (
            interaction.max_associations(),
            "associations",
            table("5.89.2"),
        ),
        BodyPart::GapMatchInteraction(interaction) => (
            interaction.max_associations(),
            "associations",
            table("5.57.3"),
        ),
        _ => return,
    };
    if variable.cardinality != Cardinality::Single {
        return;
    }
    let (several, rule) = match (part, allowed) {
        (_, 0) => (format!("allows any number of {unit}"), rule),
        (BodyPart::GapMatchInteraction(interaction), 1) => match interaction.gaps().len() {
            0 | 1 => return,
            gaps => (format!("holds {gaps} gaps"), table("5.57.8")),
        },
        (_, 1) => return,
        _ => (format!("allows {allowed} {unit}"), rule),
    };
    report.at(
        &found.location,
        format!(
            "{} {several}, so {} must have multiple cardinality, not single ({rule})",
            found.kind, found.response
        ),
    );
}

/// Checks the `string-identifier` of the text entry or extended text
/// interaction `found`: a response variable other than the one it is bound
/// to (`assertion`), of base type string, "a second response variable (of
/// base-type string)" (QTI 3.0.1 information model, section 5.162.3), and of
/// a cardinality the interaction can set, that no other interaction is
/// bound to.
pub(super) fn string_identifier<'m>(
    report: &mut Report<'_>,
    variables: &ItemVariables<'_>,
    bound: &mut HashMap<&'m str, (InteractionKind, Location)>,
    found: Interaction<'_>,
    string_identifier: Option<&'m Identifier>,
    assertion: &str,
) {
    let Some(string_identifier) = string_identifier else {
        return;
    };
    let (kind, location) = (found.kind, &found.location);
    if string_identifier == found.response {
        report.at(
            location,
            format!(
                "{kind} has the string-identifier {string_identifier}, the same as its \
                 response-identifier ({assertion})"
            ),
        );
        return;
    }
    let (element, wanted) = (kind.token(), Wanted::Response);
    expressions::variable(
        variables,
        report,
        element,
        string_identifier,
        wanted,
        location,
    );
    let Resolution::Declared(variable) = variables.resolve(string_identifier) else {
        return;
    };
    if variable.kind != VariableKind::Response {
        return;
    }
    if let Some((earlier_kind, earlier)) =
        bound.insert(string_identifier.as_str(), (kind, *location))
    {
        let earlier = report.position(&earlier);
        report.at(
            location,
            format!(
                "{kind} has the string-identifier {string_identifier}, which the {earlier_kind} \
                 at {earlier} is bound to already; a response variable is bound to one \
                 interaction"
            ),
        );
        return;
    }
    if variable.base_type != Some(BaseType::String) {
        let declared = variable
            .base_type
            .map_or_else(|| "none".to_owned(), |base_type| base_type.to_string());
        report.at(
            location,
            format!(
                "{kind} has the string-identifier {string_identifier}, of base type {declared}; \
                 it must be of base type string"
            ),
        );
    }
    let cardinalities = Binding::of(kind).map_or(&[][..], |binding| binding.cardinalities);
    if !cardinalities.contains(&variable.cardinality) {
        report.at(
            location,
            format!(
                "{kind} has the string-identifier {string_identifier}, of {} cardinality; it \
                 must be of {} cardinality",
                variable.cardinality,
                alternatives(cardinalities)
            ),
        );
    }
}

/// Checks the rules of `RULE_SET_INTERACTION_20B`: the variables a portable
/// custom interaction passes to its modules are declared by the item. The
/// test of `RULE INTERACTION 20Bb: Assertion 1` reads an attribute
/// `templateIdentifier`, which the XSD does not declare; its stated text is
/// applied to `template-identifier` (interpretation INT-015).
pub(super) fn portable_custom_variables(
    report: &mut Report<'_>,
    variables: &ItemVariables<'_>,
    interaction: &PortableCustomInteraction,
) {
    let declares = |identifier, kind| {
        matches!(
            variables.resolve(identifier),
            Resolution::Declared(variable) if variable.kind == kind
        )
    };
    for template in &interaction.template_variables {
        let identifier = &template.template_identifier;
        if !declares(identifier, VariableKind::Template) {
            report.at(
                &template.location,
                format!(
                    "qti-template-variable names {identifier}, which no qti-template-declaration \
                     of the item declares (RULE INTERACTION 20Bb: Assertion 1)"
                ),
            );
        }
    }
    for context in &interaction.context_variables {
        let identifier = &context.identifier;
        if !declares(identifier, VariableKind::Context) {
            report.at(
                &context.location,
                format!(
                    "qti-context-variable names {identifier}, which is neither QTI_CONTEXT nor \
                     declared by a qti-context-declaration of the item (RULE INTERACTION 20Ba: \
                     Assertion 1)"
                ),
            );
        }
    }
}

/// What an interaction's response variable must be: one of the base types,
/// unless the variable is a record, and one of the cardinalities. A
/// Schematron assertion that states the base type or the cardinality is
/// named with it.
struct Binding {
    base_types: &'static [BaseType],
    base_type_assertion: Option<&'static str>,
    cardinalities: &'static [Cardinality],
    cardinality_assertion: Option<&'static str>,
}

impl Binding {
    const fn new(base_types: &'static [BaseType], cardinalities: &'static [Cardinality]) -> Self {
        Self {
            base_types,
            base_type_assertion: None,
            cardinalities,
            cardinality_assertion: None,
        }
    }

    const fn base_type_by(self, assertion: &'static str) -> Self {
        Self {
            base_type_assertion: Some(assertion),
            ..self
        }
    }

    const fn cardinality_by(self, assertion: &'static str) -> Self {
        Self {
            cardinality_assertion: Some(assertion),
            ..self
        }
    }

    /// The binding the QTI 3.0.1 information model, section 2.4, states
    /// for an interaction of `kind`, or `None` for an interaction whose
    /// response a vendor defines. An assertion is applied to the variable
    /// the interaction is bound to (interpretation INT-018).
    fn of(kind: InteractionKind) -> Option<Self> {
        use BaseType::{
            Boolean, DirectedPair, File, Float, Identifier, Integer, Pair, Point, String,
        };
        use Cardinality::{Multiple, Ordered, Record, Single};
        Some(match kind {
            InteractionKind::Custom | InteractionKind::PortableCustom => return None,
            InteractionKind::Associate | InteractionKind::GraphicAssociate => {
                Self::new(&[Pair], &[Single, Multiple])
            }
            InteractionKind::Choice | InteractionKind::Hotspot | InteractionKind::Hottext => {
                Self::new(&[Identifier], &[Single, Multiple])
            }
            InteractionKind::Drawing => {
                Self::new(&[File], &[Single]).base_type_by("RULE INTERACTION 15Ba: Assertion 1")
            }
            InteractionKind::EndAttempt => {
                Self::new(&[Boolean], &[Single]).base_type_by("RULE INTERACTION 17Ba: Assertion 1")
            }
            InteractionKind::ExtendedText => Self::new(
                &[String, Integer, Float],
                &[Single, Multiple, Ordered, Record],
            ),
            InteractionKind::GapMatch => Self::new(&[DirectedPair], &[Single, Multiple])
                .base_type_by("RULE INTERACTION 18Ba: Assertion 1"),
            InteractionKind::GraphicGapMatch => Self::new(&[DirectedPair], &[Multiple])
                .base_type_by("RULE INTERACTION 19Ba: Assertion 1"),
            InteractionKind::GraphicOrder | InteractionKind::Order => {
                Self::new(&[Identifier], &[Ordered])
            }
            InteractionKind::InlineChoice => Self::new(&[Identifier], &[Single])
                .cardinality_by("RULE 1 SPECIFIC CLASS RESPONSEDEC: Assertion 1"),
            InteractionKind::Match => Self::new(&[DirectedPair], &[Single, Multiple]),
            InteractionKind::Media => Self::new(&[Integer], &[Single]),
            InteractionKind::PositionObject | InteractionKind::SelectPoint => {
                Self::new(&[Point], &[Single, Multiple])
            }
            InteractionKind::Slider => Self::new(&[Integer, Float], &[Single]),
            InteractionKind::TextEntry => Self::new(&[String, Integer, Float], &[Single, Record])
                .base_type_by("RULE INTERACTION 1Bb: Assertion 1"),
            InteractionKind::Upload => {
                Self::new(&[File], &[Single]).base_type_by("RULE INTERACTION 16Ba: Assertion 1")
            }
        })
    }
}

/// `values` joined as alternatives: `a`, `a or b`, `a, b, or c`.
fn alternatives<T: std::fmt::Display>(values: &[T]) -> String {
    match values {
        [] => String::new(),
        [only] => only.to_string(),
        [first, second] => format!("{first} or {second}"),
        [rest @ .., last] => {
            let rest: Vec<String> = rest.iter().map(ToString::to_string).collect();
            format!("{}, or {last}", rest.join(", "))
        }
    }
}

/// The name of `assertion` as a diagnostic ends with it, or nothing.
fn assertion(assertion: Option<&str>) -> String {
    assertion.map_or_else(String::new, |assertion| format!(" ({assertion})"))
}

#[cfg(test)]
mod tests {
    use crate::AssessmentItem;
    use crate::test_support::diagnostics;
    use crate::validate::tests::{RESPONSE, body_diagnostics, item_document};

    const CHOICE: &str = "    <qti-choice-interaction response-identifier=\"RESPONSE\">\n      <qti-simple-choice identifier=\"A\">a</qti-simple-choice>\n    </qti-choice-interaction>";

    /// An interaction of each kind with a binding the QTI 3.0.1 information
    /// model states, bound to `R`, with the cardinalities of a response
    /// variable it can set, a base type it can set, and all of them.
    const BINDINGS: [(&str, &str, &str, &str); 20] = [
        (
            "<qti-associate-interaction response-identifier=\"R\"><qti-simple-associable-choice identifier=\"A\" match-max=\"1\">a</qti-simple-associable-choice></qti-associate-interaction>",
            "single multiple",
            "pair",
            "pair; R has base type uri",
        ),
        (
            "<qti-choice-interaction response-identifier=\"R\"><qti-simple-choice identifier=\"A\">a</qti-simple-choice></qti-choice-interaction>",
            "single multiple",
            "identifier",
            "identifier; R has base type uri",
        ),
        (
            "<qti-drawing-interaction response-identifier=\"R\"><img src=\"c.png\" alt=\"c\"/></qti-drawing-interaction>",
            "single",
            "file",
            "file; R has base type uri (RULE INTERACTION 15Ba: Assertion 1)",
        ),
        (
            "<p><qti-end-attempt-interaction response-identifier=\"R\" title=\"Hint\"/></p>",
            "single",
            "boolean",
            "boolean; R has base type uri (RULE INTERACTION 17Ba: Assertion 1)",
        ),
        (
            "<qti-extended-text-interaction response-identifier=\"R\" max-strings=\"2\"/>",
            "single multiple ordered record",
            "string",
            "string, integer, or float; R has base type uri",
        ),
        (
            "<qti-gap-match-interaction response-identifier=\"R\"><qti-gap-text identifier=\"A\" match-max=\"1\">a</qti-gap-text><p><qti-gap identifier=\"G\"/></p></qti-gap-match-interaction>",
            "single multiple",
            "directedPair",
            "directedPair; R has base type uri (RULE INTERACTION 18Ba: Assertion 1)",
        ),
        (
            "<qti-graphic-associate-interaction response-identifier=\"R\"><img src=\"m.png\" alt=\"m\"/><qti-associable-hotspot identifier=\"A\" shape=\"circle\" coords=\"1,1,1\" match-max=\"1\"/></qti-graphic-associate-interaction>",
            "single multiple",
            "pair",
            "pair; R has base type uri",
        ),
        (
            "<qti-graphic-gap-match-interaction response-identifier=\"R\"><img src=\"m.png\" alt=\"m\"/><qti-gap-text identifier=\"A\" match-max=\"1\">a</qti-gap-text><qti-associable-hotspot identifier=\"H\" shape=\"circle\" coords=\"1,1,1\" match-max=\"1\"/></qti-graphic-gap-match-interaction>",
            "multiple",
            "directedPair",
            "directedPair; R has base type uri (RULE INTERACTION 19Ba: Assertion 1)",
        ),
        (
            "<qti-graphic-order-interaction response-identifier=\"R\"><img src=\"m.png\" alt=\"m\"/><qti-hotspot-choice identifier=\"A\" shape=\"circle\" coords=\"1,1,1\"/></qti-graphic-order-interaction>",
            "ordered",
            "identifier",
            "identifier; R has base type uri",
        ),
        (
            "<qti-hotspot-interaction response-identifier=\"R\"><img src=\"m.png\" alt=\"m\"/><qti-hotspot-choice identifier=\"A\" shape=\"circle\" coords=\"1,1,1\"/></qti-hotspot-interaction>",
            "single multiple",
            "identifier",
            "identifier; R has base type uri",
        ),
        (
            "<qti-hottext-interaction response-identifier=\"R\"><p><qti-hottext identifier=\"A\">a</qti-hottext></p></qti-hottext-interaction>",
            "single multiple",
            "identifier",
            "identifier; R has base type uri",
        ),
        (
            "<p><qti-inline-choice-interaction response-identifier=\"R\"><qti-inline-choice identifier=\"A\">a</qti-inline-choice></qti-inline-choice-interaction></p>",
            "single",
            "identifier",
            "identifier; R has base type uri",
        ),
        (
            "<qti-match-interaction response-identifier=\"R\"><qti-simple-match-set><qti-simple-associable-choice identifier=\"A\" match-max=\"1\">a</qti-simple-associable-choice></qti-simple-match-set><qti-simple-match-set><qti-simple-associable-choice identifier=\"B\" match-max=\"1\">b</qti-simple-associable-choice></qti-simple-match-set></qti-match-interaction>",
            "single multiple",
            "directedPair",
            "directedPair; R has base type uri",
        ),
        (
            "<qti-media-interaction response-identifier=\"R\" autostart=\"false\"><audio src=\"a.mp3\"/></qti-media-interaction>",
            "single",
            "integer",
            "integer; R has base type uri",
        ),
        (
            "<qti-order-interaction response-identifier=\"R\"><qti-simple-choice identifier=\"A\">a</qti-simple-choice></qti-order-interaction>",
            "ordered",
            "identifier",
            "identifier; R has base type uri",
        ),
        (
            "<qti-position-object-stage><img src=\"s.png\" alt=\"s\"/><qti-position-object-interaction response-identifier=\"R\"><img src=\"o.png\" alt=\"o\"/></qti-position-object-interaction></qti-position-object-stage>",
            "single multiple",
            "point",
            "point; R has base type uri",
        ),
        (
            "<qti-select-point-interaction response-identifier=\"R\" max-choices=\"1\"><img src=\"m.png\" alt=\"m\"/></qti-select-point-interaction>",
            "single multiple",
            "point",
            "point; R has base type uri",
        ),
        (
            "<qti-slider-interaction response-identifier=\"R\" lower-bound=\"0\" upper-bound=\"10\"/>",
            "single",
            "float",
            "integer or float; R has base type uri",
        ),
        (
            "<p><qti-text-entry-interaction response-identifier=\"R\"/></p>",
            "single record",
            "integer",
            "string, integer, or float; R has base type uri (RULE INTERACTION 1Bb: Assertion 1)",
        ),
        (
            "<qti-upload-interaction response-identifier=\"R\"/>",
            "single",
            "file",
            "file; R has base type uri (RULE INTERACTION 16Ba: Assertion 1)",
        ),
    ];

    /// qti/content-model#Interaction bound to an undeclared variable
    #[test]
    fn interaction_bound_to_an_undeclared_variable_is_located() {
        let text = item_document(
            "  <qti-outcome-declaration identifier=\"SCORE\" cardinality=\"single\" base-type=\"float\"/>",
            CHOICE,
            "",
        );
        assert_eq!(
            diagnostics(AssessmentItem::read, &text),
            [
                "5:5: qti-choice-interaction is bound to RESPONSE, which no qti-response-declaration declares"
            ]
        );
    }

    /// qti/content-model#Incompatible base type
    #[test]
    fn incompatible_base_type_is_located() {
        let text = item_document(
            "  <qti-response-declaration identifier=\"RESPONSE\" cardinality=\"single\" base-type=\"float\"/>",
            CHOICE,
            "",
        );
        assert_eq!(
            diagnostics(AssessmentItem::read, &text),
            [
                "5:5: qti-choice-interaction must be bound to a response variable of base type identifier; RESPONSE has base type float"
            ]
        );
    }

    /// The test of interpretation INT-018 of the conformance suite.
    #[test]
    fn each_interaction_is_bound_to_a_variable_of_a_type_it_sets() {
        for (body, cardinalities, base_type, rejection) in BINDINGS {
            let cardinality = cardinalities.split(' ').next().expect("it sets one");
            let declaration = |base_type: &str| {
                format!(
                    "  <qti-response-declaration identifier=\"R\" cardinality=\"{cardinality}\" base-type=\"{base_type}\"/>"
                )
            };
            let text = item_document(&declaration(base_type), body, "");
            AssessmentItem::read(&text).unwrap_or_else(|error| panic!("{body} reads:\n{error}"));
            let messages: Vec<String> = diagnostics(
                AssessmentItem::read,
                &item_document(&declaration("uri"), body, ""),
            )
            .into_iter()
            .map(|diagnostic| {
                diagnostic
                    .split_once(" must be bound to a response variable of base type ")
                    .map_or(diagnostic.clone(), |(_, end)| end.to_owned())
            })
            .collect();
            assert_eq!(messages, [rejection], "{body}");
        }
    }

    /// The test of interpretation INT-018 of the conformance suite.
    #[test]
    fn an_interaction_is_bound_to_a_variable_of_a_cardinality_it_sets() {
        for (body, cardinalities, base_type, _) in BINDINGS {
            let assertion = if body.contains("qti-inline-choice-interaction") {
                " (RULE 1 SPECIFIC CLASS RESPONSEDEC: Assertion 1)"
            } else {
                ""
            };
            for cardinality in ["single", "multiple", "ordered", "record"] {
                let base_type = if cardinality == "record" {
                    String::new()
                } else {
                    format!(" base-type=\"{base_type}\"")
                };
                let declaration = format!(
                    "  <qti-response-declaration identifier=\"R\" cardinality=\"{cardinality}\"{base_type}/>"
                );
                let read = AssessmentItem::read(&item_document(&declaration, body, ""));
                let sets = cardinalities.split(' ').any(|set| set == cardinality);
                assert_eq!(read.is_ok(), sets, "{cardinality}: {body}");
                if let Err(error) = read {
                    let rejection = error.to_string();
                    assert!(
                        rejection.contains(&format!("cardinality; R has {cardinality}{assertion}")),
                        "{rejection}"
                    );
                }
            }
        }
    }

    /// qti/content-model#Response variable of two interactions
    #[test]
    fn an_interaction_is_bound_to_a_response_variable_no_other_interaction_is_bound_to() {
        let declarations = "  <qti-outcome-declaration identifier=\"TOTAL\" cardinality=\"single\" base-type=\"identifier\"/>";
        let body = "    <qti-choice-interaction response-identifier=\"TOTAL\"><qti-simple-choice identifier=\"A\">a</qti-simple-choice></qti-choice-interaction>\n    <qti-choice-interaction response-identifier=\"RESPONSE\"><qti-simple-choice identifier=\"B\">b</qti-simple-choice></qti-choice-interaction>\n    <qti-choice-interaction response-identifier=\"RESPONSE\"><qti-simple-choice identifier=\"C\">c</qti-simple-choice></qti-choice-interaction>\n    <p><qti-end-attempt-interaction response-identifier=\"numAttempts\" title=\"Hint\"/></p>";
        assert_eq!(
            body_diagnostics(declarations, body),
            [
                "6:5: qti-choice-interaction is bound to TOTAL, an outcome variable; it must be a response variable",
                "8:5: qti-choice-interaction is bound to RESPONSE, which the qti-choice-interaction at 7:5 is bound to already; a response variable is bound to one interaction",
                "9:8: qti-end-attempt-interaction is bound to numAttempts, which no qti-response-declaration declares",
            ]
        );
    }

    /// qti/content-model#Interaction bound to the variable of another
    #[test]
    fn the_variable_of_another_interaction_says_nothing_of_the_type_of_this_one() {
        let choice = "    <qti-choice-interaction response-identifier=\"RESPONSE\"><qti-simple-choice identifier=\"A\">a</qti-simple-choice></qti-choice-interaction>";
        let text = "    <p><qti-text-entry-interaction response-identifier=\"RESPONSE\"/></p>";
        let several = "    <qti-choice-interaction response-identifier=\"RESPONSE\" max-choices=\"0\"><qti-simple-choice identifier=\"B\">b</qti-simple-choice></qti-choice-interaction>";
        assert_eq!(
            body_diagnostics("", &[choice, text, several].join("\n")),
            [
                "7:8: qti-text-entry-interaction is bound to RESPONSE, which the qti-choice-interaction at 6:5 is bound to already; a response variable is bound to one interaction",
                "8:5: qti-choice-interaction is bound to RESPONSE, which the qti-text-entry-interaction at 7:8 is bound to already; a response variable is bound to one interaction",
            ]
        );
    }

    #[test]
    fn a_string_identifier_names_a_string_response_variable_no_other_interaction_binds() {
        let declarations = "  <qti-response-declaration identifier=\"N\" cardinality=\"single\" base-type=\"integer\"/>\n  <qti-response-declaration identifier=\"M\" cardinality=\"single\" base-type=\"integer\"/>\n  <qti-response-declaration identifier=\"TYPED\" cardinality=\"single\" base-type=\"string\"/>\n  <qti-response-declaration identifier=\"COUNT\" cardinality=\"multiple\" base-type=\"integer\"/>";
        let body = "    <p><qti-text-entry-interaction response-identifier=\"N\" string-identifier=\"TYPED\"/></p>\n    <p><qti-text-entry-interaction response-identifier=\"TYPED\"/></p>\n    <p><qti-text-entry-interaction response-identifier=\"M\" string-identifier=\"COUNT\"/></p>";
        assert_eq!(
            body_diagnostics(declarations, body),
            [
                "10:8: qti-text-entry-interaction is bound to TYPED, which the qti-text-entry-interaction at 9:8 is bound to already; a response variable is bound to one interaction",
                "11:8: qti-text-entry-interaction has the string-identifier COUNT, of base type integer; it must be of base type string",
                "11:8: qti-text-entry-interaction has the string-identifier COUNT, of multiple cardinality; it must be of single or record cardinality",
            ]
        );
    }

    #[test]
    fn a_string_identifier_names_no_variable_an_earlier_interaction_is_bound_to() {
        let declarations = "  <qti-response-declaration identifier=\"N\" cardinality=\"single\" base-type=\"integer\"/>\n  <qti-response-declaration identifier=\"TYPED\" cardinality=\"single\" base-type=\"string\"/>";
        let body = "    <p><qti-text-entry-interaction response-identifier=\"TYPED\"/></p>\n    <p><qti-text-entry-interaction response-identifier=\"N\" string-identifier=\"TYPED\"/></p>";
        assert_eq!(
            body_diagnostics(declarations, body),
            [
                "8:8: qti-text-entry-interaction has the string-identifier TYPED, which the qti-text-entry-interaction at 7:8 is bound to already; a response variable is bound to one interaction"
            ]
        );
    }

    #[test]
    fn a_string_identifier_names_another_response_variable() {
        let declarations = "  <qti-response-declaration identifier=\"N\" cardinality=\"single\" base-type=\"integer\"/>\n  <qti-response-declaration identifier=\"ESSAY\" cardinality=\"single\" base-type=\"string\"/>";
        let body = "    <p><qti-text-entry-interaction response-identifier=\"N\" string-identifier=\"N\"/></p>\n    <qti-extended-text-interaction response-identifier=\"ESSAY\" string-identifier=\"TEXT\"/>";
        assert_eq!(
            body_diagnostics(declarations, body),
            [
                "7:8: qti-text-entry-interaction has the string-identifier N, the same as its response-identifier (RULE INTERACTION 1Ba: Assertion 1)",
                "8:5: qti-extended-text-interaction names TEXT, which the item does not declare",
            ]
        );
    }

    /// The test of interpretation INT-040 of the conformance suite.
    #[test]
    fn the_built_in_duration_is_of_base_type_duration() {
        let body = "    <p><qti-text-entry-interaction response-identifier=\"RESPONSE\" string-identifier=\"duration\"/></p>";
        let text = item_document(
            &RESPONSE.replace("base-type=\"identifier\"", "base-type=\"integer\""),
            body,
            "",
        )
        .replace("time-dependent=\"false\"", "time-dependent=\"true\"");
        assert_eq!(
            diagnostics(AssessmentItem::read, &text),
            [
                "5:8: qti-text-entry-interaction has the string-identifier duration, of base type duration; it must be of base type string"
            ]
        );
    }

    /// The test of interpretation INT-015 of the conformance suite.
    /// qti/content-model#Assertion whose test differs from its text
    #[test]
    fn a_portable_custom_interaction_passes_declared_variables() {
        let declarations = "  <qti-response-declaration identifier=\"R\" cardinality=\"single\" base-type=\"string\"/>\n  <qti-template-declaration identifier=\"A\" cardinality=\"single\" base-type=\"integer\"/>";
        let interaction = |variables: &str| {
            format!(
                "    <qti-portable-custom-interaction response-identifier=\"R\" custom-interaction-type-identifier=\"urn:example:gauge\">\n      <qti-interaction-markup><div>a</div></qti-interaction-markup>\n{variables}\n    </qti-portable-custom-interaction>"
            )
        };
        let declared = interaction(
            "      <qti-template-variable template-identifier=\"A\"/>\n      <qti-context-variable identifier=\"QTI_CONTEXT\"/>",
        );
        let text = item_document(declarations, &declared, "");
        AssessmentItem::read(&text).expect("the variables passed are declared");
        let undeclared = interaction(
            "      <qti-template-variable template-identifier=\"B\"/>\n      <qti-context-variable identifier=\"CONTEXT\"/>",
        );
        assert_eq!(
            diagnostics(
                AssessmentItem::read,
                &item_document(declarations, &undeclared, "")
            ),
            [
                "8:7: qti-template-variable names B, which no qti-template-declaration of the item declares (RULE INTERACTION 20Bb: Assertion 1)",
                "9:7: qti-context-variable names CONTEXT, which is neither QTI_CONTEXT nor declared by a qti-context-declaration of the item (RULE INTERACTION 20Ba: Assertion 1)",
            ]
        );
    }
}
