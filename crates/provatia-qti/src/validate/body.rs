//! The checks of an item's content: each part of its body, its modal
//! feedback, and its catalogs, by what it is and by what stands around it,
//! and the variables that feedback, template content, choices, and printed
//! variables name, as they do in a shared stimulus.

use std::collections::HashMap;
use std::{iter, mem};

use super::Report;
use super::choice::{Choice, Choices};
use super::expressions::{self, Resolution, Scope, Wanted};
use super::interaction::interaction;
use super::item::ItemVariables;
use crate::content::interaction::InteractionKind;
use crate::content::{BodyPart, PrintedVariable, Walk};
use crate::diagnostics::{Location, Position};
use crate::element::read::Reporter;
use crate::item::{AssessmentItem, AssessmentStimulus};
use crate::simple_types::{Identifier, NumberOrVariable};
use crate::xml::QTI;

/// Checks the body, the modal feedback, and the catalogs of `item`.
pub(super) fn check(report: &mut Report<'_>, item: &AssessmentItem, variables: &ItemVariables<'_>) {
    for feedback in &item.modal_feedbacks {
        let (identifier, location) = (&feedback.outcome_identifier, &feedback.location);
        let element = "qti-modal-feedback";
        expressions::variable(
            variables,
            report,
            element,
            identifier,
            Wanted::OutcomeThatShows,
            location,
        );
    }
    let mut content = Content {
        report,
        variables,
        is_adaptive: item.is_adaptive(),
        bound: HashMap::new(),
        choices: Choices::default(),
    };
    if let Some(body) = &item.item_body {
        content.check(&body.content, None);
    }
    content.check(&item.modal_feedbacks, None);
    content.check(&item.catalog_info, None);
}

/// The content of an item while it is checked.
struct Content<'r, 'd, 'm> {
    report: &'r mut Report<'d>,
    variables: &'r ItemVariables<'r>,
    is_adaptive: bool,
    /// The interaction met first that is bound to each response variable.
    bound: HashMap<&'m str, (InteractionKind, Location)>,
    /// The choices met of the interaction around the part being checked.
    choices: Choices<'m>,
}

/// A part of the content, inside the part `outer`.
struct Placed<'o, 'm> {
    part: BodyPart<'m>,
    outer: Option<&'o Placed<'o, 'm>>,
}

impl<'m> Placed<'_, 'm> {
    /// The parts around this one, from the innermost.
    fn around(&self) -> impl Iterator<Item = BodyPart<'m>> {
        iter::successors(self.outer, |placed| placed.outer).map(|placed| placed.part)
    }
}

impl<'m> Content<'_, '_, 'm> {
    /// Checks `node`, inside the part `outer`, and all it holds.
    fn check(&mut self, node: &'m dyn Walk, outer: Option<&Placed<'_, 'm>>) {
        let Some(part) = node.part() else {
            node.children(&mut |child| self.check(child, outer));
            return;
        };
        let placed = Placed { part, outer };
        self.place(&placed);
        if let Some(choice) = Choice::of(part) {
            choice.check(self.report, self.variables, &mut self.choices);
        }
        references(self.report, self.variables, part);
        let Some(found) = part.interaction() else {
            node.children(&mut |child| self.check(child, Some(&placed)));
            return;
        };
        interaction(self.report, self.variables, &mut self.bound, part, found);
        let choices_around = mem::take(&mut self.choices);
        node.children(&mut |child| self.check(child, Some(&placed)));
        self.choices = choices_around;
    }

    /// Reports the part `placed` where it may not stand: a gap, which "must
    /// only appear within a 'gapMatchInteraction'" (QTI 3.0.1 information
    /// model, section 5.55), and a hottext, which "is used within the content
    /// of an hotTextInteraction" (section 5.65), outside; and an interaction
    /// inside another (interpretation INT-014), or in feedback: "A feedback
    /// element that forms part of a Non-adaptive Item must not contain an
    /// interaction object, either directly or indirectly" (section 5.49).
    fn place(&mut self, placed: &Placed<'_, 'm>) {
        let held = match placed.part {
            BodyPart::Gap(gap) => Some(("qti-gap", gap.location, InteractionKind::GapMatch)),
            BodyPart::Hottext(hottext) => {
                Some(("qti-hottext", hottext.location, InteractionKind::Hottext))
            }
            _ => None,
        };
        if let Some((element, location, holder)) = held
            && placed
                .around()
                .all(|part| part.interaction_kind() != Some(holder))
        {
            self.report
                .at(&location, format!("{element} must be inside a {holder}"));
        }
        let Some((kind, location)) = interaction_of(placed.part) else {
            return;
        };
        let feedback = placed.around().filter_map(|part| match part {
            BodyPart::FeedbackBlock(feedback) => Some(feedback),
            _ => None,
        });
        if !self.is_adaptive
            && let Some(outermost) = feedback.last()
        {
            let block = self.report.position(&outermost.location);
            self.report.at(
                &location,
                format!(
                    "{kind} is inside the qti-feedback-block at {block}; feedback of an item that \
                     is not adaptive must not contain an interaction"
                ),
            );
        }
        if let Some(outermost) = placed.around().filter_map(BodyPart::interaction).last() {
            let at = self.report.position(&outermost.location);
            self.report.at(
                &location,
                format!(
                    "{kind} is inside the {} at {at}; an interaction must not contain an \
                     interaction (RULE_SET_INTERACTION_01A to RULE_SET_INTERACTION_20A)",
                    outermost.kind
                ),
            );
        }
    }
}

/// The kind of the interaction that `part` is, as the model or a custom
/// interaction's content kept as written holds it, and where it was read
/// from.
fn interaction_of(part: BodyPart<'_>) -> Option<(InteractionKind, Location)> {
    if let BodyPart::ExtensionElement(element) = part {
        return InteractionKind::from_token(&element.name)
            .filter(|_| element.namespace.as_deref() == Some(QTI))
            .map(|kind| (kind, element.location));
    }
    part.interaction().map(|found| (found.kind, found.location))
}

/// Checks a shared stimulus whose model could be built, whatever reading
/// reported: its content names no variable (interpretation INT-131).
pub(crate) fn stimulus(reporter: &mut Reporter, stimulus: &AssessmentStimulus, root: Position) {
    let mut report = Report::new(reporter, root);
    stimulus.walk(&mut |part| references(&mut report, &NoVariables, part));
}

/// What the content of a shared stimulus may name: nothing, since a
/// stimulus declares no variable.
struct NoVariables;

impl Scope for NoVariables {
    const DOCUMENT: &'static str = "stimulus";

    fn resolve(&self, _: &Identifier) -> Resolution<'_> {
        Resolution::Undeclared
    }

    fn anchored(&self, _: &Identifier) -> bool {
        false
    }

    fn section(&self, _: &mut Report<'_>, _: &str, _: &Identifier, _: &Location) {}
}

/// Checks the printed variable `printed`: it names an outcome or a template
/// variable, as do the attributes that give its base and index.
fn printed_variable(report: &mut Report<'_>, scope: &impl Scope, printed: &PrintedVariable) {
    let (element, location) = ("qti-printed-variable", &printed.location);
    let wanted = Wanted::TemplateOrOutcome;
    expressions::variable(
        scope,
        report,
        element,
        &printed.identifier,
        wanted,
        location,
    );
    for number in [&printed.base, &printed.index].into_iter().flatten() {
        if let NumberOrVariable::Variable(identifier) = number {
            expressions::variable(scope, report, element, identifier, wanted, location);
        }
    }
}

/// Checks the variables `part` names: feedback an outcome variable,
/// template content and a choice that template content shows or hides a
/// template variable, and a printed variable an outcome or a template
/// variable.
pub(super) fn references(report: &mut Report<'_>, variables: &impl Scope, part: BodyPart<'_>) {
    let (element, identifier, location, wanted) = match part {
        BodyPart::FeedbackBlock(feedback) => (
            "qti-feedback-block",
            &feedback.outcome_identifier,
            feedback.location,
            Wanted::OutcomeThatShows,
        ),
        BodyPart::FeedbackInline(feedback) => (
            "qti-feedback-inline",
            &feedback.outcome_identifier,
            feedback.location,
            Wanted::OutcomeThatShows,
        ),
        BodyPart::PrintedVariable(printed) => {
            printed_variable(report, variables, printed);
            return;
        }
        BodyPart::TemplateBlock(block) => (
            "qti-template-block",
            &block.template_identifier,
            block.location,
            Wanted::TemplateThatShows,
        ),
        BodyPart::TemplateInline(inline) => (
            "qti-template-inline",
            &inline.template_identifier,
            inline.location,
            Wanted::TemplateThatShows,
        ),
        _ => {
            let Some(choice) = Choice::of(part) else {
                return;
            };
            let Some(identifier) = &choice.attributes.template_identifier else {
                return;
            };
            let wanted = Wanted::TemplateThatShows;
            (choice.element, identifier, choice.location, wanted)
        }
    };
    expressions::variable(variables, report, element, identifier, wanted, &location);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::diagnostics;
    use crate::validate::tests::{RESPONSE, body_diagnostics, item_document};

    #[test]
    fn the_index_of_a_printed_variable_and_the_variables_of_a_card_are_declared() {
        let declaration = "  <qti-outcome-declaration identifier=\"LIST\" cardinality=\"ordered\" base-type=\"float\"/>";
        let body = "    <p><qti-printed-variable identifier=\"LIST\" index=\"NONE\"/></p>";
        let catalog = "<qti-catalog-info><qti-catalog id=\"c\"><qti-card support=\"spoken\"><qti-html-content>\n<p><qti-printed-variable identifier=\"MISSING\"/></p></qti-html-content></qti-card></qti-catalog></qti-catalog-info>";
        assert_eq!(
            diagnostics(
                AssessmentItem::read,
                &item_document(declaration, body, catalog)
            ),
            [
                "5:8: qti-printed-variable names NONE, which the item does not declare",
                "8:4: qti-printed-variable names MISSING, which the item does not declare",
            ]
        );
    }

    #[test]
    fn content_names_declared_variables_of_the_kinds_it_reads() {
        let declarations = "  <qti-outcome-declaration identifier=\"FEEDBACK\" cardinality=\"single\" base-type=\"identifier\"/>";
        let body = "    <qti-feedback-block outcome-identifier=\"RESPONSE\" identifier=\"A\"><qti-content-body>a</qti-content-body></qti-feedback-block>\n    <p><qti-template-inline template-identifier=\"FEEDBACK\" identifier=\"A\">b</qti-template-inline><qti-printed-variable identifier=\"MISSING\" base=\"FEEDBACK\"/></p>\n    <qti-choice-interaction response-identifier=\"RESPONSE\"><qti-simple-choice identifier=\"C\" template-identifier=\"SHOWN\">c</qti-simple-choice></qti-choice-interaction>";
        let modal = "  <qti-modal-feedback outcome-identifier=\"FEEDBACK\" show-hide=\"show\" identifier=\"A\"><qti-content-body><qti-printed-variable identifier=\"RESPONSE\"/></qti-content-body></qti-modal-feedback>";
        let text = item_document(&format!("{RESPONSE}\n{declarations}"), body, modal);
        assert_eq!(
            diagnostics(AssessmentItem::read, &text),
            [
                "6:5: qti-feedback-block names RESPONSE, a response variable; it must name an outcome variable of base type identifier and single or multiple cardinality",
                "7:8: qti-template-inline names FEEDBACK, an outcome variable; it must name a template variable of base type identifier and single or multiple cardinality",
                "7:98: qti-printed-variable names MISSING, which the item does not declare",
                "8:60: qti-simple-choice names SHOWN, which the item does not declare",
                "10:103: qti-printed-variable names RESPONSE, a response variable; it must name a template or an outcome variable",
            ]
        );
    }

    /// The test of interpretation INT-131 of the conformance suite.
    /// qti/content-model#Feedback in a shared stimulus
    #[test]
    fn a_shared_stimulus_names_no_variable() {
        let names = "<p><qti-feedback-inline outcome-identifier=\"FEEDBACK\" identifier=\"A\">a</qti-feedback-inline></p>\n<p><qti-template-inline template-identifier=\"UNIT\" identifier=\"A\">b</qti-template-inline></p>\n<p><qti-printed-variable identifier=\"SCORE\" index=\"NEXT\"/></p>";
        let stimulus = format!(
            "<qti-assessment-stimulus xmlns=\"http://www.imsglobal.org/xsd/imsqtiasi_v3p0\" identifier=\"s\" title=\"t\"><qti-stimulus-body>\n{names}</qti-stimulus-body><qti-catalog-info><qti-catalog id=\"c\"><qti-card support=\"spoken\"><qti-html-content>\n{names}</qti-html-content></qti-card></qti-catalog></qti-catalog-info></qti-assessment-stimulus>"
        );
        let expected: Vec<String> = [2, 5]
            .into_iter()
            .flat_map(|line| {
                [
                    (line, "qti-feedback-inline names FEEDBACK"),
                    (line + 1, "qti-template-inline names UNIT"),
                    (line + 2, "qti-printed-variable names SCORE"),
                    (line + 2, "qti-printed-variable names NEXT"),
                ]
            })
            .map(|(line, names)| format!("{line}:4: {names}, which the stimulus does not declare"))
            .collect();
        assert_eq!(diagnostics(AssessmentStimulus::read, &stimulus), expected);
    }

    /// qti/content-model#Feedback shown by a number
    #[test]
    fn a_variable_that_shows_content_holds_identifiers() {
        let outcome = |name: &str, cardinality: &str, base_type: &str| {
            format!(
                "<qti-outcome-declaration identifier=\"{name}\" cardinality=\"{cardinality}\" base-type=\"{base_type}\"/>"
            )
        };
        let declarations = [
            outcome("ONE", "single", "identifier"),
            outcome("SEVERAL", "multiple", "identifier"),
            outcome("LIST", "ordered", "identifier"),
            outcome("POINTS", "single", "float"),
            "<qti-template-declaration identifier=\"TEXT\" cardinality=\"single\" base-type=\"string\"/>".to_owned(),
        ]
        .concat();
        let feedback = |outcome: &str| {
            format!(
                "<qti-feedback-block outcome-identifier=\"{outcome}\" identifier=\"A\"><qti-content-body>a</qti-content-body></qti-feedback-block>\n"
            )
        };
        let body = [
            feedback("ONE"),
            feedback("SEVERAL"),
            feedback("LIST"),
            feedback("POINTS"),
            "<p><qti-template-inline template-identifier=\"TEXT\" identifier=\"A\">b</qti-template-inline></p>".to_owned(),
        ]
        .concat();
        assert_eq!(
            diagnostics(
                AssessmentItem::read,
                &item_document(&declarations, &body, "")
            ),
            [
                "7:1: qti-feedback-block names LIST, an outcome variable of another type; it must name an outcome variable of base type identifier and single or multiple cardinality",
                "8:1: qti-feedback-block names POINTS, an outcome variable of another type; it must name an outcome variable of base type identifier and single or multiple cardinality",
                "9:4: qti-template-inline names TEXT, a template variable of another type; it must name a template variable of base type identifier and single or multiple cardinality",
            ]
        );
    }

    /// qti/content-model#Interaction in the feedback of an item that is not adaptive
    #[test]
    fn feedback_holds_an_interaction_in_an_adaptive_item_only() {
        let declarations = "<qti-response-declaration identifier=\"A\" cardinality=\"single\" base-type=\"string\"/>\n<qti-response-declaration identifier=\"B\" cardinality=\"single\" base-type=\"string\"/>\n<qti-outcome-declaration identifier=\"SHOWN\" cardinality=\"single\" base-type=\"identifier\"/>";
        let open =
            "<qti-feedback-block outcome-identifier=\"SHOWN\" identifier=\"A\"><qti-content-body>";
        let close = "</qti-content-body></qti-feedback-block>";
        let entry = |response: &str| {
            format!("\n<p><qti-text-entry-interaction response-identifier=\"{response}\"/></p>")
        };
        let body = format!(
            "{open}{open}{}{close}{close}{open}{}{close}",
            entry("A"),
            entry("B")
        );
        let document = item_document(declarations, &body, "");
        assert_eq!(
            diagnostics(AssessmentItem::read, &document),
            [
                "8:4: qti-text-entry-interaction is inside the qti-feedback-block at 7:1; feedback of an item that is not adaptive must not contain an interaction",
                "9:4: qti-text-entry-interaction is inside the qti-feedback-block at 8:141; feedback of an item that is not adaptive must not contain an interaction",
            ]
        );
        let adaptive = document.replace("time-dependent", "adaptive=\"true\" time-dependent");
        AssessmentItem::read(&adaptive).expect("an adaptive item asks in its feedback");
    }

    /// qti/content-model#Gap outside a gap match interaction
    #[test]
    fn a_gap_and_a_hottext_are_inside_their_interactions() {
        let declarations = "<qti-response-declaration identifier=\"GAPS\" cardinality=\"multiple\" base-type=\"directedPair\"/>\n<qti-response-declaration identifier=\"WORDS\" cardinality=\"single\" base-type=\"identifier\"/>";
        let body = "<qti-gap-match-interaction response-identifier=\"GAPS\"><qti-gap-text identifier=\"A\" match-max=\"1\">a</qti-gap-text><p><qti-gap identifier=\"G\"/></p></qti-gap-match-interaction>\n<p><qti-gap identifier=\"H\"/></p>\n<qti-hottext-interaction response-identifier=\"WORDS\"><p><qti-hottext identifier=\"B\">b</qti-hottext></p></qti-hottext-interaction>\n<p><qti-hottext identifier=\"D\">d</qti-hottext></p>";
        assert_eq!(
            diagnostics(AssessmentItem::read, &item_document(declarations, body, "")),
            [
                "7:4: qti-gap must be inside a qti-gap-match-interaction",
                "9:4: qti-hottext must be inside a qti-hottext-interaction",
            ]
        );
    }

    /// The test of interpretation INT-014 of the conformance suite.
    /// qti/content-model#Interaction nested in the prompt
    #[test]
    fn a_text_entry_interaction_nested_in_a_prompt_is_located() {
        let declarations = "  <qti-response-declaration identifier=\"WORD\" cardinality=\"single\" base-type=\"string\"/>";
        let body = "    <qti-choice-interaction response-identifier=\"RESPONSE\">\n      <qti-prompt><div><qti-text-entry-interaction response-identifier=\"WORD\"/></div></qti-prompt>\n      <qti-simple-choice identifier=\"A\">a</qti-simple-choice>\n    </qti-choice-interaction>";
        assert_eq!(
            body_diagnostics(declarations, body),
            [
                "7:24: qti-text-entry-interaction is inside the qti-choice-interaction at 6:5; an interaction must not contain an interaction (RULE_SET_INTERACTION_01A to RULE_SET_INTERACTION_20A)"
            ]
        );
    }

    /// qti/content-model#Interaction nested in a choice
    #[test]
    fn an_interaction_nested_in_a_choice_is_located() {
        let declarations = "  <qti-response-declaration identifier=\"INNER\" cardinality=\"single\" base-type=\"identifier\"/>";
        let body = "    <qti-choice-interaction response-identifier=\"RESPONSE\">\n      <qti-simple-choice identifier=\"A\">\n        <div><qti-choice-interaction response-identifier=\"INNER\"><qti-simple-choice identifier=\"B\">b</qti-simple-choice></qti-choice-interaction></div>\n      </qti-simple-choice>\n    </qti-choice-interaction>";
        assert_eq!(
            body_diagnostics(declarations, body),
            [
                "8:14: qti-choice-interaction is inside the qti-choice-interaction at 6:5; an interaction must not contain an interaction (RULE_SET_INTERACTION_01A to RULE_SET_INTERACTION_20A)"
            ]
        );
    }

    #[test]
    fn an_interaction_nested_twice_is_reported_once() {
        let declarations = "  <qti-response-declaration identifier=\"B\" cardinality=\"single\" base-type=\"identifier\"/>\n  <qti-response-declaration identifier=\"C\" cardinality=\"single\" base-type=\"identifier\"/>";
        let body = "    <qti-choice-interaction response-identifier=\"RESPONSE\">\n      <qti-simple-choice identifier=\"A\"><div><qti-choice-interaction response-identifier=\"B\">\n        <qti-simple-choice identifier=\"B1\"><div><qti-choice-interaction response-identifier=\"C\">\n          <qti-simple-choice identifier=\"C1\">c</qti-simple-choice>\n        </qti-choice-interaction></div></qti-simple-choice>\n      </qti-choice-interaction></div></qti-simple-choice>\n    </qti-choice-interaction>";
        assert_eq!(
            body_diagnostics(declarations, body),
            [
                "8:46: qti-choice-interaction is inside the qti-choice-interaction at 7:5; an interaction must not contain an interaction (RULE_SET_INTERACTION_01A to RULE_SET_INTERACTION_20A)",
                "9:49: qti-choice-interaction is inside the qti-choice-interaction at 7:5; an interaction must not contain an interaction (RULE_SET_INTERACTION_01A to RULE_SET_INTERACTION_20A)",
            ]
        );
    }

    /// A vendor's own element is no interaction, whatever its name.
    ///
    /// The test of interpretation INT-014 of the conformance suite.
    /// qti/content-model#Interaction in the content of a custom interaction
    #[test]
    fn an_interaction_in_content_a_custom_interaction_keeps_as_written_is_reported() {
        let declarations = "  <qti-response-declaration identifier=\"R\" cardinality=\"single\" base-type=\"string\"/>";
        let body = "    <qti-custom-interaction response-identifier=\"R\" xmlns:v=\"urn:example:vendor\"><v:panel><qti-slider-interaction response-identifier=\"S\" lower-bound=\"0\" upper-bound=\"1\"/><v:qti-slider-interaction/></v:panel></qti-custom-interaction>";
        assert_eq!(
            body_diagnostics(declarations, body),
            [
                "6:91: qti-slider-interaction is inside the qti-custom-interaction at 6:5; an interaction must not contain an interaction (RULE_SET_INTERACTION_01A to RULE_SET_INTERACTION_20A)"
            ]
        );
        let template = "    <qti-portable-custom-interaction response-identifier=\"R\" module=\"dial\" custom-interaction-type-identifier=\"urn:example:dial\"><qti-interaction-markup>\n      <template><qti-slider-interaction response-identifier=\"S\" lower-bound=\"0\" upper-bound=\"1\"/></template>\n    </qti-interaction-markup></qti-portable-custom-interaction>";
        assert_eq!(
            body_diagnostics(declarations, template),
            [
                "7:17: qti-slider-interaction is inside the qti-portable-custom-interaction at 6:5; an interaction must not contain an interaction (RULE_SET_INTERACTION_01A to RULE_SET_INTERACTION_20A)"
            ]
        );
    }
}
