//! The checks of an item's content: the walk of its body, its modal
//! feedback, and its catalogs, which checks each interaction it meets, and
//! the variables that feedback, template content, choices, and printed
//! variables name.

use std::collections::HashMap;

use super::Report;
use super::expressions::{self, Scope, Wanted};
use super::interaction::interaction;
use super::item::ItemVariables;
use super::nesting::nested_interactions;
use crate::content::{BodyPart, FeedbackBlock, PrintedVariable, Walk};
use crate::diagnostics::Location;
use crate::item::AssessmentItem;
use crate::simple_types::{Identifier, NumberOrVariable};

/// Checks the body, the modal feedback, and the catalogs of `item`.
pub(super) fn check<'m>(
    report: &mut Report<'_>,
    item: &'m AssessmentItem,
    variables: &ItemVariables<'_>,
) {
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
    let mut bound = HashMap::new();
    // The interactions nested in one met but not yet visited: `visit` meets
    // a part before the parts inside it, so each nested one is reported
    // once, by the outermost.
    let mut interactions_ahead = 0_usize;
    // The feedback blocks inside one met but not yet visited, whose
    // interactions the outermost reported.
    let mut feedback_ahead = 0_usize;
    let mut parts_ahead = PartsAhead::default();
    let mut visit = |part: BodyPart<'m>| {
        parts_ahead.meet(report, part);
        if let BodyPart::FeedbackBlock(feedback) = part
            && !item.is_adaptive()
        {
            interactions_in_feedback(report, feedback, &mut feedback_ahead);
        }
        if let Some(found) = part.interaction() {
            interaction(report, variables, &mut bound, part, found);
            if interactions_ahead > 0 {
                interactions_ahead -= 1;
            } else {
                interactions_ahead = nested_interactions(report, part, found);
            }
        }
        references(report, variables, part);
    };
    if let Some(body) = &item.item_body {
        body.visit(&mut visit);
    }
    item.modal_feedbacks.walk(&mut visit);
    item.catalog_info.walk(&mut visit);
}

/// The gaps and hottexts inside an interaction of their kind that the walk
/// has met but not yet visited. The walk meets an interaction before its
/// content, so a gap or a hottext met while none is ahead stands outside.
#[derive(Default)]
struct PartsAhead {
    gaps: usize,
    hottexts: usize,
}

impl PartsAhead {
    /// Reports `part`, the next of the walk, when it is a gap or a hottext
    /// outside its interaction. A gap "must only appear within a
    /// 'gapMatchInteraction'" (QTI 3.0.1 information model, section 5.55); a
    /// hottext "is used within the content of an hotTextInteraction"
    /// (section 5.65).
    fn meet(&mut self, report: &mut Report<'_>, part: BodyPart<'_>) {
        match part {
            BodyPart::GapMatchInteraction(_) => {
                self.gaps = count(part, |inner| matches!(inner, BodyPart::Gap(_)));
            }
            BodyPart::HottextInteraction(_) => {
                self.hottexts = count(part, |inner| matches!(inner, BodyPart::Hottext(_)));
            }
            BodyPart::Gap(gap) if self.gaps == 0 => report.at(
                &gap.location,
                "qti-gap must be inside a qti-gap-match-interaction",
            ),
            BodyPart::Gap(_) => self.gaps -= 1,
            BodyPart::Hottext(hottext) => {
                if self.hottexts == 0 {
                    report.at(
                        &hottext.location,
                        "qti-hottext must be inside a qti-hottext-interaction",
                    );
                } else {
                    self.hottexts -= 1;
                }
            }
            _ => {}
        }
    }
}

/// The number of parts inside `part` that `counts` is true of.
fn count(part: BodyPart<'_>, counts: impl Fn(BodyPart<'_>) -> bool) -> usize {
    let mut found = 0;
    part.visit_content(&mut |inner| found += usize::from(counts(inner)));
    found
}

/// Reports each interaction inside `feedback`, of an item that is not
/// adaptive, unless a feedback block around it did: "A feedback element
/// that forms part of a Non-adaptive Item must not contain an interaction
/// object, either directly or indirectly" (QTI 3.0.1 information model,
/// section 5.49). `ahead` counts the feedback blocks inside one met but not
/// yet visited. Feedback of the other kinds holds no interaction by the XSD.
fn interactions_in_feedback(report: &mut Report<'_>, feedback: &FeedbackBlock, ahead: &mut usize) {
    if *ahead > 0 {
        *ahead -= 1;
        return;
    }
    let block = report.position(&feedback.location);
    BodyPart::FeedbackBlock(feedback).visit_content(&mut |inner| {
        if matches!(inner, BodyPart::FeedbackBlock(_)) {
            *ahead += 1;
        }
        if let Some(found) = inner.interaction() {
            report.at(
                &found.location,
                format!(
                    "{} is inside the qti-feedback-block at {block}; feedback of an item that is \
                     not adaptive must not contain an interaction",
                    found.kind
                ),
            );
        }
    });
}

/// Checks the printed variable `printed`: it names an outcome or a template
/// variable, as do the attributes that give its base and index.
pub(super) fn printed_variable(
    report: &mut Report<'_>,
    scope: &impl Scope,
    printed: &PrintedVariable,
) {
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
fn references(report: &mut Report<'_>, variables: &ItemVariables<'_>, part: BodyPart<'_>) {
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
        _ => match shown_by_template(part) {
            Some((element, identifier, location)) => {
                (element, identifier, location, Wanted::TemplateThatShows)
            }
            None => return,
        },
    };
    expressions::variable(variables, report, element, identifier, wanted, &location);
}

/// The element of the choice `part`, the template variable that shows or
/// hides it, and where it was read from, if a template variable does.
fn shown_by_template(part: BodyPart<'_>) -> Option<(&'static str, &Identifier, Location)> {
    let (element, choice, location) = match part {
        BodyPart::AssociableHotspot(part) => {
            ("qti-associable-hotspot", &part.choice, part.location)
        }
        BodyPart::Gap(part) => ("qti-gap", &part.choice, part.location),
        BodyPart::GapImg(part) => ("qti-gap-img", &part.choice, part.location),
        BodyPart::GapText(part) => ("qti-gap-text", &part.choice, part.location),
        BodyPart::HotspotChoice(part) => ("qti-hotspot-choice", &part.choice, part.location),
        BodyPart::Hottext(part) => ("qti-hottext", &part.choice, part.location),
        BodyPart::InlineChoice(part) => ("qti-inline-choice", &part.choice, part.location),
        BodyPart::SimpleAssociableChoice(part) => {
            ("qti-simple-associable-choice", &part.choice, part.location)
        }
        BodyPart::SimpleChoice(part) => ("qti-simple-choice", &part.choice, part.location),
        _ => return None,
    };
    Some((element, choice.template_identifier.as_ref()?, location))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::diagnostics;
    use crate::validate::tests::{RESPONSE, item_document};

    #[test]
    fn each_kind_of_choice_names_the_template_variable_that_shows_it() {
        let gap_match = |choice: &str, gap: &str| {
            format!(
                "<qti-gap-match-interaction response-identifier=\"PAIRS\">{choice}<p><qti-gap identifier=\"G\"{gap}/></p></qti-gap-match-interaction>"
            )
        };
        let shown = " template-identifier=\"NONE\"";
        let image = "<img src=\"m.png\" alt=\"m\"/>";
        let area = "shape=\"circle\" coords=\"1,1,1\"";
        let text = "<qti-gap-text identifier=\"A\" match-max=\"1\">a</qti-gap-text>";
        let cases = [
            (
                "qti-gap-img",
                gap_match(
                    &format!(
                        "<qti-gap-img identifier=\"A\" match-max=\"1\"{shown}>{image}</qti-gap-img>"
                    ),
                    "",
                ),
            ),
            (
                "qti-gap-text",
                gap_match(
                    &format!(
                        "<qti-gap-text identifier=\"A\" match-max=\"1\"{shown}>a</qti-gap-text>"
                    ),
                    "",
                ),
            ),
            ("qti-gap", gap_match(text, shown)),
            (
                "qti-associable-hotspot",
                format!(
                    "<qti-graphic-gap-match-interaction response-identifier=\"PAIRS\">{image}{text}<qti-associable-hotspot identifier=\"H\" {area} match-max=\"1\"{shown}/></qti-graphic-gap-match-interaction>"
                ),
            ),
            (
                "qti-hotspot-choice",
                format!(
                    "<qti-hotspot-interaction response-identifier=\"RESPONSE\">{image}<qti-hotspot-choice identifier=\"H\" {area}{shown}/></qti-hotspot-interaction>"
                ),
            ),
            (
                "qti-hottext",
                format!(
                    "<qti-hottext-interaction response-identifier=\"RESPONSE\"><p><qti-hottext identifier=\"A\"{shown}>a</qti-hottext></p></qti-hottext-interaction>"
                ),
            ),
            (
                "qti-inline-choice",
                format!(
                    "<p><qti-inline-choice-interaction response-identifier=\"RESPONSE\"><qti-inline-choice identifier=\"A\"{shown}>a</qti-inline-choice></qti-inline-choice-interaction></p>"
                ),
            ),
            (
                "qti-simple-associable-choice",
                format!(
                    "<qti-match-interaction response-identifier=\"PAIRS\"><qti-simple-match-set><qti-simple-associable-choice identifier=\"A\" match-max=\"1\"{shown}>a</qti-simple-associable-choice></qti-simple-match-set><qti-simple-match-set/></qti-match-interaction>"
                ),
            ),
        ];
        let declaration = "  <qti-response-declaration identifier=\"PAIRS\" cardinality=\"multiple\" base-type=\"directedPair\"/>";
        for (element, body) in cases {
            let rejections = diagnostics(
                AssessmentItem::read,
                &item_document(&format!("{RESPONSE}\n{declaration}"), &body, ""),
            );
            assert!(
                matches!(&rejections[..], [only] if only.ends_with(&format!(": {element} names NONE, which the item does not declare"))),
                "{element}: {rejections:?}"
            );
        }
    }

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
}
