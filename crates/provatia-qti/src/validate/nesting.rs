//! The check that no interaction holds another, with the Schematron
//! assertion that states it for the two kinds.

use super::Report;
use crate::content::interaction::InteractionKind;
use crate::content::{BodyPart, Interaction};
use crate::diagnostics::Location;
use crate::extension::{ExtensionElement, ExtensionNode};
use crate::xml::QTI;

/// Reports each interaction inside the interaction `part`, `found`, as the
/// rule sets `RULE_SET_INTERACTION_01A` to `20A` state (interpretation
/// INT-014). Returns the number of interactions the walk of the item body
/// meets inside it.
pub(super) fn nested_interactions(
    report: &mut Report<'_>,
    part: BodyPart<'_>,
    found: Interaction<'_>,
) -> usize {
    let at = report.position(&found.location);
    let message = |inner: InteractionKind| {
        format!(
            "{inner} is inside the {} at {at}; an interaction must not contain an interaction \
             ({})",
            found.kind,
            nesting_rule(found.kind, inner)
        )
    };
    let mut nested = 0;
    part.visit_content(&mut |inner| {
        if let Some(inner) = inner.interaction() {
            nested += 1;
            report.at(&inner.location, message(inner.kind));
        }
    });
    let as_written: Vec<&ExtensionElement> = match part {
        BodyPart::CustomInteraction(interaction) => interaction.content.iter().collect(),
        BodyPart::PortableCustomInteraction(interaction) => interaction
            .interaction_markup
            .templates
            .iter()
            .flat_map(|template| &template.content)
            .collect(),
        _ => Vec::new(),
    };
    for (inner, location) in as_written.into_iter().flat_map(qti_interactions) {
        report.at(location, message(inner));
    }
    nested
}

/// The kinds and locations of the QTI interactions in `element`, content
/// kept as written, in document order.
fn qti_interactions(element: &ExtensionElement) -> Vec<(InteractionKind, &Location)> {
    let mut found = Vec::new();
    let mut elements = vec![element];
    while let Some(element) = elements.pop() {
        if element.namespace.as_deref() == Some(QTI)
            && let Some(kind) = InteractionKind::ALL
                .iter()
                .find(|kind| kind.token() == element.name)
        {
            found.push((*kind, &element.location));
        }
        let children = element.content.iter().rev().filter_map(|node| match node {
            ExtensionNode::Element(child) => Some(child),
            ExtensionNode::Text(_) => None,
        });
        elements.extend(children);
    }
    found
}

/// The Schematron assertion that `outer` must not contain `inner`, or the
/// rule set that states it of every interaction where none of its
/// assertions names `inner`.
fn nesting_rule(outer: InteractionKind, inner: InteractionKind) -> String {
    let (rule, rule_set) = match outer {
        InteractionKind::TextEntry => ("1Aa", "01A"),
        InteractionKind::Choice => ("2Aa", "02A"),
        InteractionKind::InlineChoice => ("2Ab", "02A"),
        InteractionKind::ExtendedText => ("3Aa", "03A"),
        InteractionKind::Hotspot => ("4Aa", "04A"),
        InteractionKind::GraphicOrder => ("5Aa", "05A"),
        InteractionKind::PositionObject => ("6Aa", "06A"),
        InteractionKind::SelectPoint => ("7Aa", "07A"),
        InteractionKind::Order => ("8Aa", "08A"),
        InteractionKind::Hottext => ("9Aa", "09A"),
        InteractionKind::GraphicAssociate => ("10Aa", "10A"),
        InteractionKind::Match => ("11Aa", "11A"),
        InteractionKind::Associate => ("12Aa", "12A"),
        InteractionKind::Media => ("13Aa", "13A"),
        InteractionKind::Slider => ("14Aa", "14A"),
        InteractionKind::Drawing => ("15Aa", "15A"),
        InteractionKind::Upload => ("16Aa", "16A"),
        InteractionKind::EndAttempt => ("17Aa", "17A"),
        InteractionKind::GapMatch => ("18Aa", "18A"),
        InteractionKind::GraphicGapMatch => ("19Aa", "19A"),
        InteractionKind::Custom => ("20Aa", "20A"),
        InteractionKind::PortableCustom => ("20Ab", "20A"),
    };
    match nesting_assertion(outer, inner) {
        Some(number) => format!("RULE INTERACTION {rule}: Assertion {number:02}"),
        None => format!("RULE_SET_INTERACTION_{rule_set}"),
    }
}

/// The number of the assertion that `outer` must not contain `inner`. Each
/// rule set states first that an interaction must not contain one of its
/// own kind, then the others in the order of [`InteractionKind::ALL`],
/// except where this function departs from that order.
fn nesting_assertion(outer: InteractionKind, inner: InteractionKind) -> Option<usize> {
    use InteractionKind::{
        Drawing, EndAttempt, GapMatch, GraphicGapMatch, Match, Media, Order, PositionObject,
        SelectPoint, TextEntry, Upload,
    };
    if outer == inner {
        return Some(1);
    }
    // These rule sets number an assertion for these interactions but state
    // another in its place, or leave the number out.
    if matches!(
        (outer, inner),
        (Match, Media)
            | (PositionObject, Drawing | EndAttempt)
            | (SelectPoint | Upload, GraphicGapMatch)
    ) {
        return None;
    }
    let mut others: Vec<InteractionKind> = InteractionKind::ALL
        .iter()
        .copied()
        .filter(|kind| *kind != outer)
        .collect();
    match outer {
        // `RULE INTERACTION 1Aa` states choice before associate.
        TextEntry => others.swap(0, 1),
        // `RULE INTERACTION 8Aa` states gap match after media.
        Order => {
            others.retain(|kind| *kind != GapMatch);
            let after_media = others
                .iter()
                .position(|kind| *kind == Media)
                .map_or(0, |at| at + 1);
            others.insert(after_media, GapMatch);
        }
        _ => {}
    }
    others
        .iter()
        .position(|kind| *kind == inner)
        .map(|index| index + 2)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::validate::tests::body_diagnostics;

    /// The test of interpretation INT-014 of the conformance suite.
    /// qti/content-model#Interaction nested in the prompt
    #[test]
    fn a_text_entry_interaction_nested_in_a_prompt_is_located() {
        let declarations = "  <qti-response-declaration identifier=\"WORD\" cardinality=\"single\" base-type=\"string\"/>";
        let body = "    <qti-choice-interaction response-identifier=\"RESPONSE\">\n      <qti-prompt><div><qti-text-entry-interaction response-identifier=\"WORD\"/></div></qti-prompt>\n      <qti-simple-choice identifier=\"A\">a</qti-simple-choice>\n    </qti-choice-interaction>";
        assert_eq!(
            body_diagnostics(declarations, body),
            [
                "7:24: qti-text-entry-interaction is inside the qti-choice-interaction at 6:5; an interaction must not contain an interaction (RULE INTERACTION 2Aa: Assertion 21)"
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
                "8:14: qti-choice-interaction is inside the qti-choice-interaction at 6:5; an interaction must not contain an interaction (RULE INTERACTION 2Aa: Assertion 01)"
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
                "8:46: qti-choice-interaction is inside the qti-choice-interaction at 7:5; an interaction must not contain an interaction (RULE INTERACTION 2Aa: Assertion 01)",
                "9:49: qti-choice-interaction is inside the qti-choice-interaction at 7:5; an interaction must not contain an interaction (RULE INTERACTION 2Aa: Assertion 01)",
            ]
        );
    }

    /// The test of interpretation INT-014 of the conformance suite.
    /// qti/content-model#Interaction in the content of a custom interaction
    #[test]
    fn an_interaction_in_content_a_custom_interaction_keeps_as_written_is_reported() {
        let declarations = "  <qti-response-declaration identifier=\"R\" cardinality=\"single\" base-type=\"string\"/>";
        let body = "    <qti-custom-interaction response-identifier=\"R\" xmlns:v=\"urn:example:vendor\"><v:panel><qti-slider-interaction response-identifier=\"S\" lower-bound=\"0\" upper-bound=\"1\"/></v:panel></qti-custom-interaction>";
        assert_eq!(
            body_diagnostics(declarations, body),
            [
                "6:91: qti-slider-interaction is inside the qti-custom-interaction at 6:5; an interaction must not contain an interaction (RULE INTERACTION 20Aa: Assertion 20)"
            ]
        );
        let template = "    <qti-portable-custom-interaction response-identifier=\"R\" module=\"dial\" custom-interaction-type-identifier=\"urn:example:dial\"><qti-interaction-markup>\n      <template><qti-slider-interaction response-identifier=\"S\" lower-bound=\"0\" upper-bound=\"1\"/></template>\n    </qti-interaction-markup></qti-portable-custom-interaction>";
        assert_eq!(
            body_diagnostics(declarations, template),
            [
                "7:17: qti-slider-interaction is inside the qti-portable-custom-interaction at 6:5; an interaction must not contain an interaction (RULE INTERACTION 20Ab: Assertion 20)"
            ]
        );
    }

    /// The numbers of the assertions of `RULE_SET_INTERACTION_01A`,
    /// `08A`, `11A`, `06A`, and `09A` of the QTI 3.0.1 XSD.
    ///
    /// The test of interpretation INT-014 of the conformance suite.
    #[test]
    fn nesting_is_reported_with_the_number_of_its_assertion() {
        use InteractionKind::{
            Associate, Choice, Drawing, EndAttempt, GapMatch, GraphicAssociate, Hottext,
            InlineChoice, Match, Media, Order, PortableCustom, PositionObject, TextEntry, Upload,
        };
        let cases = [
            (TextEntry, TextEntry, "RULE INTERACTION 1Aa: Assertion 01"),
            (TextEntry, Choice, "RULE INTERACTION 1Aa: Assertion 02"),
            (TextEntry, Associate, "RULE INTERACTION 1Aa: Assertion 03"),
            (TextEntry, Upload, "RULE INTERACTION 1Aa: Assertion 22"),
            (
                Order,
                GraphicAssociate,
                "RULE INTERACTION 8Aa: Assertion 08",
            ),
            (Order, Media, "RULE INTERACTION 8Aa: Assertion 15"),
            (Order, GapMatch, "RULE INTERACTION 8Aa: Assertion 16"),
            (Order, PortableCustom, "RULE INTERACTION 8Aa: Assertion 17"),
            (Match, Media, "RULE_SET_INTERACTION_11A"),
            (PositionObject, Drawing, "RULE_SET_INTERACTION_06A"),
            (PositionObject, EndAttempt, "RULE_SET_INTERACTION_06A"),
            (Hottext, InlineChoice, "RULE INTERACTION 9Aa: Assertion 13"),
            (InlineChoice, Choice, "RULE INTERACTION 2Ab: Assertion 03"),
        ];
        for (outer, inner, rule) in cases {
            assert_eq!(nesting_rule(outer, inner), rule, "{outer} holding {inner}");
        }
    }
}
