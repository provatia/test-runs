//! The checks of a choice of an interaction: its identifier, unique among
//! the choices of its class, and the bounds of its matches.

use std::collections::HashMap;

use super::expressions::{Resolution, Scope};
use super::interaction::Bounds;
use super::item::ItemVariables;
use super::{Report, Unique};
use crate::content::BodyPart;
use crate::content::interaction::ChoiceAttributes;
use crate::diagnostics::Location;

/// The choices among which an identifier must be unique (interpretation
/// INT-016), completing "it must be unique ...".
const CHOICES: &str = "among the choices of an interaction";
const HOTSPOTS: &str = "among the hotspots of an interaction";
const GAP_CHOICES: &str = "among the gap choices of an interaction";
const GAPS: &str = "among the gaps of an interaction";
const HOTTEXTS: &str = "among the hottexts of an interaction";

/// The identifiers of the choices of an interaction met so far, by class.
pub(super) type Choices<'m> = HashMap<&'static str, Unique<'m>>;

/// A choice of an interaction.
pub(super) struct Choice<'m> {
    pub(super) element: &'static str,
    /// The choices among which its identifier must be unique.
    class: &'static str,
    pub(super) attributes: &'m ChoiceAttributes,
    pub(super) location: Location,
    bounds: Option<Bounds<'m>>,
}

impl<'m> Choice<'m> {
    /// The choice that `part` is, if it is one.
    pub(super) fn of(part: BodyPart<'m>) -> Option<Self> {
        let matches = |associable, assertion| Some(Bounds::matches(associable, assertion));
        let (element, class, attributes, location, bounds) = match part {
            BodyPart::AssociableHotspot(hotspot) => (
                "qti-associable-hotspot",
                HOTSPOTS,
                &hotspot.choice,
                hotspot.location,
                matches(
                    &hotspot.associable,
                    "RULE INTERACTION-RELATED 3a: Assertion 1",
                ),
            ),
            BodyPart::Gap(gap) => ("qti-gap", GAPS, &gap.choice, gap.location, None),
            BodyPart::GapImg(img) => (
                "qti-gap-img",
                GAP_CHOICES,
                &img.choice,
                img.location,
                matches(&img.associable, "RULE INTERACTION-RELATED 2a: Assertion 1"),
            ),
            BodyPart::GapText(text) => (
                "qti-gap-text",
                GAP_CHOICES,
                &text.choice,
                text.location,
                matches(&text.associable, "RULE INTERACTION-RELATED 1a: Assertion 1"),
            ),
            BodyPart::HotspotChoice(hotspot) => (
                "qti-hotspot-choice",
                HOTSPOTS,
                &hotspot.choice,
                hotspot.location,
                None,
            ),
            BodyPart::Hottext(hottext) => (
                "qti-hottext",
                HOTTEXTS,
                &hottext.choice,
                hottext.location,
                None,
            ),
            BodyPart::InlineChoice(inline) => (
                "qti-inline-choice",
                CHOICES,
                &inline.choice,
                inline.location,
                None,
            ),
            BodyPart::SimpleAssociableChoice(associable) => (
                "qti-simple-associable-choice",
                CHOICES,
                &associable.choice,
                associable.location,
                matches(
                    &associable.associable,
                    "RULE INTERACTION-RELATED 4a: Assertion 1",
                ),
            ),
            BodyPart::SimpleChoice(simple) => (
                "qti-simple-choice",
                CHOICES,
                &simple.choice,
                simple.location,
                None,
            ),
            _ => return None,
        };
        Some(Self {
            element,
            class,
            attributes,
            location,
            bounds,
        })
    }

    /// Checks the choice, `met` being those of its interaction before it.
    pub(super) fn check(
        &self,
        report: &mut Report<'_>,
        variables: &ItemVariables<'_>,
        met: &mut Choices<'m>,
    ) {
        if let Some(bounds) = &self.bounds {
            bounds.check(report, &self.location);
        }
        let identifier = &self.attributes.identifier;
        met.entry(self.class)
            .or_insert_with(|| Unique::new(self.class))
            .record(report, identifier, self.element, self.location);
        if let Resolution::Declared(variable) = variables.resolve(identifier)
            && !variable.built_in
        {
            let declared = report.position(&variable.location);
            report.at(
                &self.location,
                format!(
                    "{} has the identifier {identifier}, which the {} at {declared} declares; a \
                     choice's identifier must not be an item variable's",
                    self.element,
                    variable.kind.element()
                ),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::validate::tests::body_diagnostics;

    /// The test of interpretation INT-016 of the conformance suite.
    #[test]
    fn choices_have_identifiers_of_their_own() {
        let declarations = "  <qti-response-declaration identifier=\"GAPS\" cardinality=\"multiple\" base-type=\"directedPair\"/>\n  <qti-template-declaration identifier=\"T\" cardinality=\"single\" base-type=\"identifier\"/>";
        let body = "    <qti-gap-match-interaction response-identifier=\"GAPS\"><qti-gap-text identifier=\"T\" match-max=\"1\">a</qti-gap-text><p><qti-gap identifier=\"G\"/><qti-gap identifier=\"G\"/></p></qti-gap-match-interaction>\n    <qti-choice-interaction response-identifier=\"RESPONSE\"><qti-simple-choice identifier=\"G\">a</qti-simple-choice></qti-choice-interaction>";
        assert_eq!(
            body_diagnostics(declarations, body),
            [
                "7:59: qti-gap-text has the identifier T, which the qti-template-declaration at 5:3 declares; a choice's identifier must not be an item variable's",
                "7:146: qti-gap has the identifier G, which the qti-gap at 7:121 already has; it must be unique among the gaps of an interaction",
            ]
        );
    }

    /// The test of interpretation INT-016 of the conformance suite.
    #[test]
    fn the_choices_of_both_sets_of_a_match_are_compared() {
        let declarations = "  <qti-response-declaration identifier=\"PAIRS\" cardinality=\"multiple\" base-type=\"directedPair\"/>";
        let associable = "<qti-simple-associable-choice identifier=\"B\" match-max=\"1\">b</qti-simple-associable-choice>";
        let body = format!(
            "    <qti-match-interaction response-identifier=\"PAIRS\"><qti-simple-match-set>{associable}</qti-simple-match-set><qti-simple-match-set>\n{associable}</qti-simple-match-set></qti-match-interaction>\n    <qti-choice-interaction response-identifier=\"RESPONSE\"><qti-simple-choice identifier=\"numAttempts\">a</qti-simple-choice></qti-choice-interaction>"
        );
        // A choice may have the name of a built-in variable, which the item
        // does not declare.
        assert_eq!(
            body_diagnostics(declarations, &body),
            [
                "7:1: qti-simple-associable-choice has the identifier B, which the qti-simple-associable-choice at 6:78 already has; it must be unique among the choices of an interaction",
            ]
        );
    }

    /// A choice of each kind, between brackets in an interaction that holds
    /// it, and what its identifier must be unique among.
    const CHOICES: [(&str, &str); 9] = [
        (
            "hotspots",
            r#"<qti-graphic-gap-match-interaction response-identifier="PAIRS"><img src="m.png" alt="m"/><qti-gap-text identifier="T" match-max="1">t</qti-gap-text>[<qti-associable-hotspot identifier="A" shape="circle" coords="1,1,1" match-max="1"/>]</qti-graphic-gap-match-interaction>"#,
        ),
        (
            "gaps",
            r#"<qti-gap-match-interaction response-identifier="PAIRS"><qti-gap-text identifier="T" match-max="1">t</qti-gap-text><p>[<qti-gap identifier="A"/>]</p></qti-gap-match-interaction>"#,
        ),
        (
            "gap choices",
            r#"<qti-gap-match-interaction response-identifier="PAIRS">[<qti-gap-img identifier="A" match-max="1"><img src="m.png" alt="m"/></qti-gap-img>]<p>a</p></qti-gap-match-interaction>"#,
        ),
        (
            "gap choices",
            r#"<qti-gap-match-interaction response-identifier="PAIRS">[<qti-gap-text identifier="A" match-max="1">a</qti-gap-text>]<p>a</p></qti-gap-match-interaction>"#,
        ),
        (
            "hotspots",
            r#"<qti-hotspot-interaction response-identifier="RESPONSE"><img src="m.png" alt="m"/>[<qti-hotspot-choice identifier="A" shape="circle" coords="1,1,1"/>]</qti-hotspot-interaction>"#,
        ),
        (
            "hottexts",
            r#"<qti-hottext-interaction response-identifier="RESPONSE"><p>[<qti-hottext identifier="A">a</qti-hottext>]</p></qti-hottext-interaction>"#,
        ),
        (
            "choices",
            r#"<p><qti-inline-choice-interaction response-identifier="RESPONSE">[<qti-inline-choice identifier="A">a</qti-inline-choice>]</qti-inline-choice-interaction></p>"#,
        ),
        (
            "choices",
            r#"<qti-match-interaction response-identifier="PAIRS"><qti-simple-match-set>[<qti-simple-associable-choice identifier="A" match-max="1">a</qti-simple-associable-choice>]</qti-simple-match-set><qti-simple-match-set/></qti-match-interaction>"#,
        ),
        (
            "choices",
            r#"<qti-choice-interaction response-identifier="RESPONSE">[<qti-simple-choice identifier="A">a</qti-simple-choice>]</qti-choice-interaction>"#,
        ),
    ];

    /// The test of interpretation INT-016 of the conformance suite.
    #[test]
    fn a_choice_of_each_kind_has_its_own_identifier_and_names_a_template_variable() {
        let pairs = "<qti-response-declaration identifier=\"PAIRS\" cardinality=\"multiple\" base-type=\"directedPair\"/>";
        for (class, interaction) in CHOICES {
            let (before, rest) = interaction.split_once('[').expect("the choice starts");
            let (choice, after) = rest.split_once(']').expect("the choice ends");
            let element = &choice[1..choice.find(' ').expect("the choice has attributes")];
            let shown = choice.replacen(' ', " template-identifier=\"NONE\" ", 1);
            assert_eq!(
                body_diagnostics(pairs, &format!("{before}\n{choice}\n{shown}{after}")),
                [
                    format!(
                        "8:1: {element} has the identifier A, which the {element} at 7:1 already has; it must be unique among the {class} of an interaction"
                    ),
                    format!("8:1: {element} names NONE, which the item does not declare"),
                ]
            );
        }
    }
}
