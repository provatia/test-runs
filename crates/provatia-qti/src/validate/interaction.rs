//! The checks of an interaction: the variables it names, and the Schematron
//! rules that compare its attributes.

use std::collections::HashMap;

use super::binding::{
    binding, cardinality_of_maximum, portable_custom_variables, string_identifier,
};
use super::item::ItemVariables;
use super::{Report, Variable};
use crate::content::interaction::{InteractionKind, Pairs, unlimited};
use crate::content::{AssociableAttributes, BodyPart, ExtendedTextInteraction, Interaction};
use crate::diagnostics::{Location, excerpt};
use crate::simple_types::{Lexical, Shape};
use crate::variables::Cardinality;

/// Checks the interaction `part`, `found`: its binding, and the rules of its
/// attributes.
pub(super) fn interaction<'m>(
    report: &mut Report<'_>,
    variables: &ItemVariables<'_>,
    bound: &mut HashMap<&'m str, (InteractionKind, Location)>,
    part: BodyPart<'m>,
    found: Interaction<'m>,
) {
    let variable = binding(report, variables, bound, found);
    if let Some(bounds) = bounds(part) {
        bounds.check(report, &found.location);
        pairs_asked_for(report, part, found, &bounds);
    }
    default_hotspot(report, part);
    least_and_available(report, part, &found.location);
    match part {
        BodyPart::ExtendedTextInteraction(interaction) => {
            let string = interaction.string_identifier.as_ref();
            let rule = "RULE INTERACTION 3Ba: Assertion 1";
            string_identifier(report, variables, bound, found, string, rule);
            pattern_mask(report, found, interaction.pattern_mask.as_deref());
            strings(report, variable, found, interaction);
        }
        BodyPart::TextEntryInteraction(interaction) => {
            let string = interaction.string_identifier.as_ref();
            let rule = "RULE INTERACTION 1Ba: Assertion 1";
            string_identifier(report, variables, bound, found, string, rule);
            pattern_mask(report, found, interaction.pattern_mask.as_deref());
        }
        BodyPart::InlineChoiceInteraction(interaction) => {
            if let Some(min) = &interaction.min_choices
                && *min.value() > 1
            {
                let min = excerpt(min.text());
                report.at(
                    &found.location,
                    format!("min-choices is {min}, and a candidate selects one of its choices"),
                );
            }
        }
        BodyPart::SliderInteraction(interaction) => {
            let (upper, lower) = (&interaction.upper_bound, &interaction.lower_bound);
            if upper.value() < lower.value() {
                report.at(
                    &found.location,
                    format!(
                        "upper-bound is {}, less than lower-bound, {} (RULE INTERACTION 14Ba: \
                         Assertion 1)",
                        excerpt(upper.text()),
                        excerpt(lower.text())
                    ),
                );
            }
        }
        BodyPart::PortableCustomInteraction(interaction) => {
            portable_custom_variables(report, variables, interaction);
        }
        _ => {}
    }
    if let Some(variable) = variable {
        cardinality_of_maximum(report, variable, part, found);
    }
}

/// Reports each hotspot of the interaction `part` whose shape is the whole
/// image where none may be. "The default hotspot, if defined, must appear
/// last" among the choices of a hotspot or graphic order interaction (QTI
/// 3.0.1 information model, section 5.67), and "must not be defined" in a
/// graphic gap match interaction (Table 5.60.9).
fn default_hotspot(report: &mut Report<'_>, part: BodyPart<'_>) {
    let choices = match part {
        BodyPart::HotspotInteraction(interaction) => &interaction.choices,
        BodyPart::GraphicOrderInteraction(interaction) => &interaction.choices,
        BodyPart::GraphicGapMatchInteraction(interaction) => {
            for hotspot in &interaction.hotspots {
                if hotspot.shape == Shape::Default {
                    report.at(
                        &hotspot.location,
                        "qti-associable-hotspot of a qti-graphic-gap-match-interaction must not \
                         have the shape default",
                    );
                }
            }
            return;
        }
        _ => return,
    };
    for hotspot in choices.iter().rev().skip(1).rev() {
        if hotspot.shape == Shape::Default {
            report.at(
                &hotspot.location,
                "qti-hotspot-choice has the shape default, so it must be the last of its \
                 interaction",
            );
        }
    }
}

/// Checks the numbers of choices the interaction `part` at `location` asks
/// for. A `min-choices` of an order, graphic order, or position object
/// interaction "must be 1 or greater", and neither it nor the `max-choices`
/// beside it may "exceed the number of choices available" to order (QTI
/// 3.0.1 information model, Tables 5.61.1, 5.61.2, 5.97.2, and 5.107.2).
fn least_and_available(report: &mut Report<'_>, part: BodyPart<'_>, location: &Location) {
    let (min, max, available) = match part {
        BodyPart::OrderInteraction(interaction) => (
            &interaction.min_choices,
            &interaction.max_choices,
            interaction.choices.len(),
        ),
        BodyPart::GraphicOrderInteraction(interaction) => (
            &interaction.min_choices,
            &interaction.max_choices,
            interaction.choices.len(),
        ),
        BodyPart::PositionObjectInteraction(interaction) => {
            (&interaction.min_choices, &None, usize::MAX)
        }
        _ => return,
    };
    let Some(min) = min else {
        return;
    };
    if *min.value() == 0 {
        report.at(location, "min-choices is 0; it must be at least 1");
    }
    for (name, bound) in [("min-choices", Some(min)), ("max-choices", max.as_ref())] {
        if let Some(bound) = bound
            && usize::try_from(*bound.value()).map_or(true, |bound| bound > available)
        {
            report.at(
                location,
                format!(
                    "{name} is {}, more than the number of choices, {available}",
                    excerpt(bound.text())
                ),
            );
        }
    }
}

/// Reports the interaction `part`, `found`, that asks for more pairs than any
/// answer holds, and each choice of it that must be in more than a candidate
/// can put it in. The interaction asks for the minimum of its `bounds`, and
/// for as many as the `match-min` of its choices and its required gaps need;
/// it allows the maximum of its `bounds`, and as many as its choices can
/// make.
fn pairs_asked_for(
    report: &mut Report<'_>,
    part: BodyPart<'_>,
    found: Interaction<'_>,
    bounds: &Bounds<'_>,
) {
    let Some(pairs) = Pairs::of(part).filter(|_| bounds.hold()) else {
        return;
    };
    let mut within_reach = true;
    for (end, asked, most) in pairs.out_of_reach() {
        within_reach = false;
        report.at(
            &end.location,
            format!(
                "{} must be in {asked} or more pairs, and can be in {most} at most",
                end.name()
            ),
        );
    }
    let by_choices = match part {
        BodyPart::GapMatchInteraction(_) => "the match-min of its choices and its required gaps",
        _ => "the match-min of its choices",
    };
    let (asked, asking) = (bounds.least(), bounds.min.0).max((pairs.least(), by_choices));
    let choices_make = format!("its choices can make {} at most", pairs.most());
    let (most, limit) = (bounds.most(), bounds.maximum()).min((pairs.most(), choices_make));
    if within_reach && asked > most {
        report.at(
            &found.location,
            format!(
                "{} asks for {asked} or more pairs, by {asking}, and {limit}",
                found.kind
            ),
        );
    }
}

/// Checks the numbers of strings the extended text `interaction`, `found`,
/// accepts and requires, bound to `variable`, if that is known. "The
/// max-strings characteristic is required when the interaction is bound to a
/// response variable that is a container", `min-strings` is at most
/// `max-strings`, of which 0 accepts none, and bound to a single value, or to a
/// record, whose fields describe one string, it is at most 1 (QTI 3.0.1
/// information model, Tables 5.48.6 and 5.48.7).
fn strings(
    report: &mut Report<'_>,
    variable: Option<&Variable>,
    found: Interaction<'_>,
    interaction: &ExtendedTextInteraction,
) {
    let (max, min) = (&interaction.max_strings, &interaction.min_strings);
    let bounds = Bounds {
        max: ("max-strings", max.as_ref()),
        min: ("min-strings", min.as_ref()),
        absent: 0,
        assertion: "QTI 3.0.1 information model, Table 5.48.7",
    };
    if max
        .as_ref()
        .is_some_and(|max| *max.value() < bounds.least())
    {
        bounds.report(report, &found.location);
    }
    let Some(variable) = variable else {
        return;
    };
    match variable.cardinality {
        Cardinality::Multiple | Cardinality::Ordered if max.is_none() => report.at(
            &found.location,
            format!(
                "{} is bound to {}, of {} cardinality, so it needs max-strings",
                found.kind, found.response, variable.cardinality
            ),
        ),
        Cardinality::Single | Cardinality::Record
            if min.as_ref().is_some_and(|min| *min.value() > 1) =>
        {
            report.at(
                &found.location,
                format!(
                    "{} is bound to {}, of {} cardinality, so its min-strings must be 0 or 1",
                    found.kind, found.response, variable.cardinality
                ),
            );
        }
        _ => {}
    }
}

/// Checks `mask`, the pattern mask of the interaction `found`, if it has
/// one.
fn pattern_mask(report: &mut Report<'_>, found: Interaction<'_>, mask: Option<&str>) {
    if let Some(mask) = mask {
        report.pattern(found.kind.token(), "pattern-mask", mask, &found.location);
    }
}

/// Two attributes of an element that a Schematron assertion, or the
/// information model, compares: the first must not be less than the second.
pub(super) struct Bounds<'m> {
    max: (&'static str, Option<&'m Lexical<u64>>),
    min: (&'static str, Option<&'m Lexical<u64>>),
    /// The maximum where none is written.
    absent: u64,
    assertion: &'static str,
}

impl<'m> Bounds<'m> {
    /// The bounds `max-choices`, which the QTI 3.0.1 XSD sets to 1 where it
    /// is absent, and `min-choices`.
    const fn choices(
        max: Option<&'m Lexical<u64>>,
        min: Option<&'m Lexical<u64>>,
        assertion: &'static str,
    ) -> Self {
        Self {
            max: ("max-choices", max),
            min: ("min-choices", min),
            absent: 1,
            assertion,
        }
    }

    /// The bounds `max-associations`, which the XSD sets to 1 where it is
    /// absent, and `min-associations`.
    const fn associations(
        max: Option<&'m Lexical<u64>>,
        min: Option<&'m Lexical<u64>>,
        assertion: &'static str,
    ) -> Self {
        Self {
            max: ("max-associations", max),
            min: ("min-associations", min),
            absent: 1,
            assertion,
        }
    }

    /// The bounds `match-max` and `match-min` of an associable choice.
    pub(super) const fn matches(
        associable: &'m AssociableAttributes,
        assertion: &'static str,
    ) -> Self {
        Self {
            max: ("match-max", Some(&associable.match_max)),
            min: ("match-min", associable.match_min.as_ref()),
            absent: 0,
            assertion,
        }
    }

    /// The bounds, of which an absent maximum sets no limit.
    const fn unlimited_by_default(self) -> Self {
        Self { absent: 0, ..self }
    }

    /// The most that the maximum allows, of which 0 sets no limit.
    fn most(&self) -> u64 {
        unlimited(self.max.1.map_or(self.absent, |max| *max.value()))
    }

    fn least(&self) -> u64 {
        self.min.1.map_or(0, |min| *min.value())
    }

    fn hold(&self) -> bool {
        self.least() <= self.most()
    }

    /// Reports the element at `location` when its bounds break the
    /// assertion.
    pub(super) fn check(&self, report: &mut Report<'_>, location: &Location) {
        if !self.hold() {
            self.report(report, location);
        }
    }

    fn report(&self, report: &mut Report<'_>, location: &Location) {
        let (name, min) = self.min;
        let min = min.map_or_else(String::new, |min| excerpt(min.text()));
        report.at(
            location,
            format!(
                "{}, less than {name}, {min} ({})",
                self.maximum(),
                self.assertion
            ),
        );
    }

    /// What the maximum is, as a clause of a diagnostic.
    fn maximum(&self) -> String {
        match self.max {
            (name, Some(max)) => format!("{name} is {}", excerpt(max.text())),
            (name, None) => format!("{name} is {} by default", self.absent),
        }
    }
}

/// The bounds of the interaction `part` that a Schematron assertion or the
/// information model compares.
fn bounds(part: BodyPart<'_>) -> Option<Bounds<'_>> {
    Some(match part {
        BodyPart::AssociateInteraction(interaction) => Bounds::associations(
            interaction.max_associations.as_ref(),
            interaction.min_associations.as_ref(),
            "RULE INTERACTION 12Ba: Assertion 1",
        ),
        BodyPart::ChoiceInteraction(interaction) => Bounds::choices(
            interaction.max_choices.as_ref(),
            interaction.min_choices.as_ref(),
            "RULE INTERACTION 2Ba: Assertion 1",
        ),
        BodyPart::GapMatchInteraction(interaction) => Bounds::associations(
            interaction.max_associations.as_ref(),
            interaction.min_associations.as_ref(),
            "RULE INTERACTION 18Ba: Assertion 2",
        ),
        BodyPart::GraphicAssociateInteraction(interaction) => Bounds::associations(
            interaction.max_associations.as_ref(),
            interaction.min_associations.as_ref(),
            "RULE INTERACTION 10Ba: Assertion 1",
        ),
        BodyPart::GraphicGapMatchInteraction(interaction) => Bounds::associations(
            interaction.max_associations.as_ref(),
            interaction.min_associations.as_ref(),
            "QTI 3.0.1 information model, Table 5.60.1",
        ),
        BodyPart::GraphicOrderInteraction(interaction) => Bounds::choices(
            interaction.max_choices.as_ref(),
            interaction.min_choices.as_ref(),
            "RULE INTERACTION 5Ba: Assertion 1",
        )
        .unlimited_by_default(),
        BodyPart::HotspotInteraction(interaction) => Bounds::choices(
            interaction.max_choices.as_ref(),
            interaction.min_choices.as_ref(),
            "RULE INTERACTION 4Ba: Assertion 1",
        ),
        BodyPart::HottextInteraction(interaction) => Bounds::choices(
            interaction.max_choices.as_ref(),
            interaction.min_choices.as_ref(),
            "RULE INTERACTION 9Ba: Assertion 1",
        ),
        BodyPart::MatchInteraction(interaction) => Bounds::associations(
            interaction.max_associations.as_ref(),
            interaction.min_associations.as_ref(),
            "RULE INTERACTION 11Ba: Assertion 1",
        ),
        // A max-plays of 0 sets no limit (interpretation INT-017).
        BodyPart::MediaInteraction(interaction) => Bounds {
            max: ("max-plays", interaction.max_plays.as_ref()),
            min: ("min-plays", interaction.min_plays.as_ref()),
            absent: 0,
            assertion: "RULE INTERACTION 13Ba: Assertion 1",
        },
        BodyPart::OrderInteraction(interaction) => Bounds::choices(
            interaction.max_choices.as_ref(),
            interaction.min_choices.as_ref(),
            "RULE INTERACTION 8Ba: Assertion 1",
        )
        .unlimited_by_default(),
        BodyPart::PositionObjectInteraction(interaction) => Bounds::choices(
            interaction.max_choices.as_ref(),
            interaction.min_choices.as_ref(),
            "RULE INTERACTION 6Ba: Assertion 1",
        ),
        BodyPart::SelectPointInteraction(interaction) => Bounds::choices(
            interaction.max_choices.as_ref(),
            interaction.min_choices.as_ref(),
            "RULE INTERACTION 7Ba: Assertion 1",
        )
        .unlimited_by_default(),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use crate::diagnostics::Position;
    use crate::element::read::Reporter;
    use crate::test_support::diagnostics;
    use crate::validate::item;
    use crate::validate::tests::{RESPONSE, body_diagnostics, item_document};
    use crate::{AssessmentItem, xml};

    /// The test of interpretation INT-018 of the conformance suite.
    #[test]
    fn cardinality_and_choice_limits_are_checked() {
        let body = "    <qti-choice-interaction response-identifier=\"RESPONSE\" max-choices=\"2\" min-choices=\"3\">\n      <qti-simple-choice identifier=\"A\">a</qti-simple-choice>\n      <qti-simple-choice identifier=\"A\">b</qti-simple-choice>\n    </qti-choice-interaction>";
        assert_eq!(
            diagnostics(AssessmentItem::read, &item_document(RESPONSE, body, "")),
            [
                "5:5: max-choices is 2, less than min-choices, 3 (RULE INTERACTION 2Ba: Assertion 1)",
                "5:5: qti-choice-interaction allows 2 choices, so RESPONSE must have multiple cardinality, not single (RULE 2 SPECIFIC CLASS RESPONSEDEC: Assertion 1)",
                "7:7: qti-simple-choice has the identifier A, which the qti-simple-choice at 6:7 already has; it must be unique among the choices of an interaction",
            ]
        );
    }

    #[test]
    fn a_choice_without_limit_is_of_multiple_cardinality() {
        let body = "    <qti-choice-interaction response-identifier=\"RESPONSE\" max-choices=\"0\"><qti-simple-choice identifier=\"A\">a</qti-simple-choice></qti-choice-interaction>";
        assert_eq!(
            body_diagnostics("", body),
            [
                "6:5: qti-choice-interaction allows any number of choices, so RESPONSE must have multiple cardinality, not single (RULE 2 SPECIFIC CLASS RESPONSEDEC: Assertion 1)"
            ]
        );
    }

    /// Each element whose bounds a Schematron assertion of the QTI 3.0.1 XSD
    /// compares, with the cardinality and the base type of its response
    /// variable `R` and the name of the assertion. `BOUNDS` stands for the
    /// element's bounds, `AREA` for the place of a hotspot.
    const BOUNDED: [(&str, &str, &str); 14] = [
        (
            "multiple pair associations",
            "<qti-associate-interaction response-identifier=\"R\" BOUNDS><qti-simple-associable-choice identifier=\"A\" match-max=\"1\">a</qti-simple-associable-choice><qti-simple-associable-choice identifier=\"B\" match-max=\"1\">b</qti-simple-associable-choice></qti-associate-interaction>",
            "RULE INTERACTION 12Ba: Assertion 1",
        ),
        (
            "multiple directedPair associations",
            "<qti-gap-match-interaction response-identifier=\"R\" BOUNDS><qti-gap-text identifier=\"A\" match-max=\"1\">a</qti-gap-text><p><qti-gap identifier=\"G\"/></p></qti-gap-match-interaction>",
            "RULE INTERACTION 18Ba: Assertion 2",
        ),
        (
            "multiple pair associations",
            "<qti-graphic-associate-interaction response-identifier=\"R\" BOUNDS><img src=\"m.png\" alt=\"m\"/><qti-associable-hotspot identifier=\"H\" AREA match-max=\"1\"/><qti-associable-hotspot identifier=\"I\" AREA match-max=\"1\"/></qti-graphic-associate-interaction>",
            "RULE INTERACTION 10Ba: Assertion 1",
        ),
        (
            "ordered identifier choices",
            "<qti-graphic-order-interaction response-identifier=\"R\" BOUNDS><img src=\"m.png\" alt=\"m\"/><qti-hotspot-choice identifier=\"H\" AREA/><qti-hotspot-choice identifier=\"I\" AREA/></qti-graphic-order-interaction>",
            "RULE INTERACTION 5Ba: Assertion 1",
        ),
        (
            "multiple identifier choices",
            "<qti-hotspot-interaction response-identifier=\"R\" BOUNDS><img src=\"m.png\" alt=\"m\"/><qti-hotspot-choice identifier=\"H\" AREA/></qti-hotspot-interaction>",
            "RULE INTERACTION 4Ba: Assertion 1",
        ),
        (
            "multiple identifier choices",
            "<qti-hottext-interaction response-identifier=\"R\" BOUNDS><p><qti-hottext identifier=\"A\">a</qti-hottext></p></qti-hottext-interaction>",
            "RULE INTERACTION 9Ba: Assertion 1",
        ),
        (
            "multiple directedPair associations",
            "<qti-match-interaction response-identifier=\"R\" BOUNDS><qti-simple-match-set><qti-simple-associable-choice identifier=\"A\" match-max=\"1\">a</qti-simple-associable-choice></qti-simple-match-set><qti-simple-match-set><qti-simple-associable-choice identifier=\"X\" match-max=\"1\">x</qti-simple-associable-choice></qti-simple-match-set></qti-match-interaction>",
            "RULE INTERACTION 11Ba: Assertion 1",
        ),
        (
            "ordered identifier choices",
            "<qti-order-interaction response-identifier=\"R\" BOUNDS><qti-simple-choice identifier=\"A\">a</qti-simple-choice><qti-simple-choice identifier=\"B\">b</qti-simple-choice></qti-order-interaction>",
            "RULE INTERACTION 8Ba: Assertion 1",
        ),
        (
            "multiple point choices",
            "<qti-position-object-stage><img src=\"m.png\" alt=\"m\"/><qti-position-object-interaction response-identifier=\"R\" BOUNDS><img src=\"o.png\" alt=\"o\"/></qti-position-object-interaction></qti-position-object-stage>",
            "RULE INTERACTION 6Ba: Assertion 1",
        ),
        (
            "multiple point choices",
            "<qti-select-point-interaction response-identifier=\"R\" BOUNDS><img src=\"m.png\" alt=\"m\"/></qti-select-point-interaction>",
            "RULE INTERACTION 7Ba: Assertion 1",
        ),
        (
            "multiple directedPair match",
            "<qti-graphic-gap-match-interaction response-identifier=\"R\"><img src=\"m.png\" alt=\"m\"/><qti-gap-text identifier=\"A\" BOUNDS>a</qti-gap-text><qti-associable-hotspot identifier=\"H\" AREA match-max=\"1\"/></qti-graphic-gap-match-interaction>",
            "RULE INTERACTION-RELATED 1a: Assertion 1",
        ),
        (
            "multiple directedPair match",
            "<qti-graphic-gap-match-interaction response-identifier=\"R\"><img src=\"m.png\" alt=\"m\"/><qti-gap-img identifier=\"A\" BOUNDS><img src=\"o.png\" alt=\"o\"/></qti-gap-img><qti-associable-hotspot identifier=\"H\" AREA match-max=\"1\"/></qti-graphic-gap-match-interaction>",
            "RULE INTERACTION-RELATED 2a: Assertion 1",
        ),
        (
            "multiple directedPair match",
            "<qti-graphic-gap-match-interaction response-identifier=\"R\"><img src=\"m.png\" alt=\"m\"/><qti-gap-text identifier=\"A\" match-max=\"1\">a</qti-gap-text><qti-associable-hotspot identifier=\"H\" AREA BOUNDS/></qti-graphic-gap-match-interaction>",
            "RULE INTERACTION-RELATED 3a: Assertion 1",
        ),
        (
            "multiple directedPair associations",
            "<qti-graphic-gap-match-interaction response-identifier=\"R\" BOUNDS><img src=\"m.png\" alt=\"m\"/><qti-gap-text identifier=\"A\" match-max=\"1\">a</qti-gap-text><qti-associable-hotspot identifier=\"H\" AREA match-max=\"1\"/></qti-graphic-gap-match-interaction>",
            "QTI 3.0.1 information model, Table 5.60.1",
        ),
    ];

    /// A maximum that is absent is the one the XSD gives, 1 or no limit.
    ///
    /// qti/content-model#Several choices required without a maximum
    #[test]
    fn each_pair_of_bounds_names_its_assertion() {
        for (variable, body, assertion) in BOUNDED {
            let [cardinality, base_type, bound] = variable.split(' ').collect::<Vec<_>>()[..]
            else {
                panic!("{variable} is a cardinality, a base type, and a bound");
            };
            let declaration = format!(
                "  <qti-response-declaration identifier=\"R\" cardinality=\"{cardinality}\" base-type=\"{base_type}\"/>"
            );
            let (max, min) = if bound == "match" {
                ("match-max".to_owned(), "match-min".to_owned())
            } else {
                (format!("max-{bound}"), format!("min-{bound}"))
            };
            let bounded = |bounds: &str| {
                body.replace("BOUNDS", bounds)
                    .replace("AREA", "shape=\"circle\" coords=\"1,1,1\"")
            };
            let refuses = |bounds: &str, most: &str| {
                let rejections = body_diagnostics(&declaration, &bounded(bounds));
                let rejection = format!(": {max} is {most}, less than {min}, 2 ({assertion})");
                assert!(
                    matches!(&rejections[..], [only] if only.ends_with(&rejection)),
                    "{assertion}: {rejections:?}"
                );
            };
            let reads = |bounds: &str| {
                let declarations = format!("{RESPONSE}\n{declaration}");
                let document = item_document(&declarations, &bounded(bounds), "");
                AssessmentItem::read(&document)
                    .unwrap_or_else(|error| panic!("{assertion}: {error}"));
            };
            refuses(&format!("{max}=\"1\" {min}=\"2\""), "1");
            if bound == "match" {
                continue;
            }
            reads(&format!("{min}=\"1\""));
            if cardinality == "ordered" || body.contains("select-point") {
                reads(&format!("{min}=\"2\""));
            } else {
                refuses(&format!("{min}=\"2\""), "1 by default");
            }
        }
    }

    /// The test of interpretation INT-017 of the conformance suite.
    #[test]
    fn a_maximum_of_zero_sets_no_limit() {
        let declarations = "  <qti-response-declaration identifier=\"R\" cardinality=\"multiple\" base-type=\"identifier\"/>\n  <qti-response-declaration identifier=\"PLAYS\" cardinality=\"single\" base-type=\"integer\"/>\n  <qti-response-declaration identifier=\"LEVEL\" cardinality=\"single\" base-type=\"integer\"/>";
        let body = "    <qti-choice-interaction response-identifier=\"R\" max-choices=\"0\" min-choices=\"2\"><qti-simple-choice identifier=\"A\">a</qti-simple-choice></qti-choice-interaction>\n    <qti-media-interaction response-identifier=\"PLAYS\" autostart=\"false\" min-plays=\"2\" max-plays=\"0\"><audio src=\"a.mp3\"/></qti-media-interaction>\n    <qti-slider-interaction response-identifier=\"LEVEL\" lower-bound=\"5\" upper-bound=\"5\"/>";
        let text = item_document(&format!("{RESPONSE}\n{declarations}"), body, "");
        AssessmentItem::read(&text).expect("no maximum is exceeded");
    }

    /// Choices of the names `identifiers`, each with `attributes`.
    fn associable(identifiers: &str, attributes: &str) -> String {
        let choice = |identifier| {
            format!(
                "<qti-simple-associable-choice identifier=\"{identifier}\" {attributes}>x</qti-simple-associable-choice>"
            )
        };
        identifiers.split(' ').map(choice).collect()
    }

    fn match_sets(first: &str, second: &str) -> String {
        let set = |choices| format!("<qti-simple-match-set>{choices}</qti-simple-match-set>");
        set(first) + &set(second)
    }

    /// Asserts that the interaction `kind` with `bounds` and `content` is
    /// read, and is rejected with `rejection` once it holds `unmet` in the
    /// place of `met`.
    fn assert_out_of_reach(
        (kind, bounds): (&str, &str),
        content: &str,
        (met, unmet): (&str, &str),
        rejection: &str,
    ) {
        let base_type = if kind.contains("associate") {
            "pair"
        } else {
            "directedPair"
        };
        let declarations = format!(
            "  <qti-response-declaration identifier=\"PAIRS\" cardinality=\"multiple\" base-type=\"{base_type}\"/>\n  <qti-template-declaration identifier=\"SHOWN\" cardinality=\"single\" base-type=\"identifier\"/>"
        );
        let body = format!(
            "<qti-{kind}-interaction response-identifier=\"PAIRS\" {bounds}>{content}</qti-{kind}-interaction>"
        );
        assert!(body.contains(met), "{rejection}");
        AssessmentItem::read(&item_document(&declarations, &body, ""))
            .unwrap_or_else(|error| panic!("{rejection}: {error}"));
        let unmet = item_document(&declarations, &body.replace(met, unmet), "");
        assert_eq!(diagnostics(AssessmentItem::read, &unmet), [rejection]);
    }

    /// The test of interpretation INT-085 of the conformance suite.
    /// qti/content-model#More pairs required than the choices make
    #[test]
    fn a_minimum_of_associations_is_one_that_the_choices_can_make() {
        let once = "match-max=\"1\"";
        assert_out_of_reach(
            ("associate", "min-associations=\"2\" max-associations=\"0\""),
            &associable("A B C D", once),
            (" identifier=\"D\"", " identifier=\"D\" match-group=\"D\""),
            "6:1: qti-associate-interaction asks for 2 or more pairs, by min-associations, and its choices can make 1 at most",
        );
        assert_out_of_reach(
            ("match", "min-associations=\"3\" max-associations=\"0\""),
            &match_sets(&associable("A B C", once), &associable("X Y Z", once)),
            (
                " identifier=\"Z\"",
                " identifier=\"Z\" match-group=\"NONE\"",
            ),
            "6:1: qti-match-interaction asks for 3 or more pairs, by min-associations, and its choices can make 2 at most",
        );
        // A pair may be made again there, and the hotspot holds any number.
        assert_out_of_reach(
            (
                "graphic-gap-match",
                "min-associations=\"3\" max-associations=\"0\"",
            ),
            "<img src=\"m.png\" alt=\"m\"/><qti-gap-text identifier=\"A\" match-max=\"3\">a</qti-gap-text><qti-associable-hotspot identifier=\"H\" shape=\"circle\" coords=\"1,1,1\" match-max=\"0\"/>",
            ("match-max=\"3\"", "match-max=\"2\""),
            "6:1: qti-graphic-gap-match-interaction asks for 3 or more pairs, by min-associations, and its choices can make 2 at most",
        );
    }

    /// The test of interpretation INT-085 of the conformance suite.
    /// qti/content-model#Required gaps beyond the maximum
    #[test]
    fn choices_and_gaps_ask_for_no_more_pairs_than_an_answer_holds() {
        assert_out_of_reach(
            ("associate", "max-associations=\"2\""),
            &associable("A B C D", "match-max=\"3\" match-min=\"1\""),
            ("max-associations=\"2\"", ""),
            "6:1: qti-associate-interaction asks for 2 or more pairs, by the match-min of its choices, and max-associations is 1 by default",
        );
        assert_out_of_reach(
            ("match", "max-associations=\"0\""),
            &match_sets(
                &associable("A B", "match-max=\"0\" match-min=\"2\""),
                &associable("X Y", "match-max=\"2\""),
            ),
            (
                "\"X\" match-max=\"2\"",
                "\"X\" match-max=\"2\" match-group=\"A\"",
            ),
            "6:200: B must be in 2 or more pairs, and can be in 1 at most",
        );
        let gaps = "<qti-gap-text identifier=\"A\" match-max=\"1\">a</qti-gap-text><qti-gap-text identifier=\"B\" match-max=\"1\">b</qti-gap-text><p><qti-gap identifier=\"G\" required=\"true\" match-group=\"A\"/><qti-gap identifier=\"H\" required=\"true\" match-group=\"A B\"/></p>";
        let two = ("gap-match", "max-associations=\"2\"");
        assert_out_of_reach(
            two,
            gaps,
            (two.1, "max-associations=\"1\""),
            "6:1: qti-gap-match-interaction asks for 2 or more pairs, by the match-min of its choices and its required gaps, and max-associations is 1",
        );
        assert_out_of_reach(
            two,
            gaps,
            ("match-group=\"A\"", "match-group=\"C\""),
            "6:198: G must be in 1 or more pairs, and can be in 0 at most",
        );
        // A choice that template content may hide asks for nothing where it
        // is hidden.
        let hideable = "match-max=\"1\" match-min=\"1\" template-identifier=\"SHOWN\"";
        assert_out_of_reach(
            ("match", ""),
            &match_sets(
                &associable("A B", hideable),
                &associable("X Y", "match-max=\"1\""),
            ),
            (" template-identifier=\"SHOWN\"", ""),
            "6:1: qti-match-interaction asks for 2 or more pairs, by the match-min of its choices, and max-associations is 1 by default",
        );
    }

    /// Of choices that go with any other, of choices whose match groups name
    /// one, and of a few whose match groups name all: to compare each choice
    /// with each, or to look for each name through a whole group, takes dozens
    /// of times as long. The document is read before the clock starts, and a
    /// busy machine only lengthens a run, so the shortest of three counts.
    #[test]
    fn the_pairs_of_a_large_interaction_are_counted_in_time_that_grows_with_its_size() {
        const COUNT: u32 = 14_000;
        let name = |index| format!("C{index} ");
        let every_name: String = (0..COUNT).map(name).collect();
        let any = |_| String::new();
        let one = |index| format!("match-group=\"C{}\"", index ^ 1);
        let all = |index| match index {
            0..4 => format!("match-group=\"{every_name}\""),
            _ => String::new(),
        };
        let groups: [(&str, &dyn Fn(u32) -> String); 3] =
            [("any", &any), ("one", &one), ("all", &all)];
        for (named, group) in groups {
            let choice = |index| {
                let group = group(index);
                format!(
                    "<qti-simple-associable-choice identifier=\"C{index}\" match-max=\"1\" {group}/>"
                )
            };
            let choices: String = (0..COUNT).map(choice).collect();
            let body = format!(
                "<qti-associate-interaction response-identifier=\"PAIRS\">{choices}</qti-associate-interaction>"
            );
            let declaration = "  <qti-response-declaration identifier=\"PAIRS\" cardinality=\"multiple\" base-type=\"pair\"/>";
            let document = item_document(declaration, &body, "");
            let read = AssessmentItem::read(&document).expect("an answer of one pair meets it");
            let root = xml::parse(&document).expect("the document is well-formed");
            let runs = [(); 3].map(|()| {
                let mut reporter = Reporter::recording(&root);
                let began = Instant::now();
                item(&mut reporter, &read, Position::new(1, 1));
                began.elapsed()
            });
            let is_quick = runs.iter().any(|taken| *taken < Duration::from_secs(2));
            assert!(is_quick, "{named}: {runs:?}");
        }
    }

    /// qti/content-model#Two inline choices required
    #[test]
    fn an_inline_choice_interaction_asks_for_one_choice_at_most() {
        let body = |min: u8| {
            format!(
                "<p><qti-inline-choice-interaction response-identifier=\"RESPONSE\" min-choices=\"{min}\"><qti-inline-choice identifier=\"A\">a</qti-inline-choice><qti-inline-choice identifier=\"B\">b</qti-inline-choice></qti-inline-choice-interaction></p>"
            )
        };
        AssessmentItem::read(&item_document(RESPONSE, &body(1), "")).expect("one is required");
        assert_eq!(
            body_diagnostics("", &body(2)),
            ["6:4: min-choices is 2, and a candidate selects one of its choices"]
        );
    }

    #[test]
    fn the_bounds_of_interactions_and_choices_are_compared() {
        let declarations = "  <qti-response-declaration identifier=\"PAIRS\" cardinality=\"multiple\" base-type=\"pair\"/>\n  <qti-response-declaration identifier=\"PLAYS\" cardinality=\"single\" base-type=\"integer\"/>\n  <qti-response-declaration identifier=\"LEVEL\" cardinality=\"single\" base-type=\"float\"/>";
        let body = "    <qti-associate-interaction response-identifier=\"PAIRS\" max-associations=\"1\" min-associations=\"2\"><qti-simple-associable-choice identifier=\"A\" match-max=\"1\" match-min=\"2\">a</qti-simple-associable-choice></qti-associate-interaction>\n    <qti-media-interaction response-identifier=\"PLAYS\" autostart=\"false\" min-plays=\"3\" max-plays=\"2\"><audio src=\"a.mp3\"/></qti-media-interaction>\n    <qti-slider-interaction response-identifier=\"LEVEL\" lower-bound=\"5\" upper-bound=\"1.5\"/>";
        assert_eq!(
            body_diagnostics(declarations, body),
            [
                "8:5: max-associations is 1, less than min-associations, 2 (RULE INTERACTION 12Ba: Assertion 1)",
                "8:102: match-max is 1, less than match-min, 2 (RULE INTERACTION-RELATED 4a: Assertion 1)",
                "9:5: max-plays is 2, less than min-plays, 3 (RULE INTERACTION 13Ba: Assertion 1)",
                "10:5: upper-bound is 1.5, less than lower-bound, 5 (RULE INTERACTION 14Ba: Assertion 1)",
            ]
        );
    }

    /// The test of interpretation INT-089 of the conformance suite.
    #[test]
    fn a_slider_whose_step_is_0_is_rejected_where_it_is_written() {
        let declarations = "  <qti-response-declaration identifier=\"LEVEL\" cardinality=\"single\" base-type=\"float\"/>";
        let body = "    <qti-slider-interaction response-identifier=\"LEVEL\" lower-bound=\"0\" upper-bound=\"10\" step=\"0\"/>";
        assert_eq!(
            body_diagnostics(declarations, body),
            [
                "6:90: attribute step of qti-slider-interaction is \"0\"; expected a number greater than 0"
            ]
        );
    }

    /// The test of interpretation INT-088 of the conformance suite.
    #[test]
    fn coordinates_beyond_a_32_bit_integer_are_rejected_where_they_are_written() {
        let body = "    <qti-hotspot-interaction response-identifier=\"RESPONSE\"><img src=\"m.png\" alt=\"m\"/><qti-hotspot-choice identifier=\"H\" shape=\"circle\" coords=\"2147483647,1,2147483648%\"/></qti-hotspot-interaction>";
        assert_eq!(
            body_diagnostics("", body),
            [
                "6:137: attribute coords of qti-hotspot-choice is \"2147483647,1,2147483648%\"; expected 3, 4, or an even number of at least 6 comma-separated lengths, each digits of at most 2147483647 with an optional %"
            ]
        );
    }

    /// qti/content-model#Pattern mask beyond a bound
    #[test]
    fn a_pattern_mask_has_at_most_10000_characters() {
        let item = |characters: usize| {
            let mask = "a".repeat(characters);
            let body = format!(
                "    <p><qti-text-entry-interaction response-identifier=\"CODE\" pattern-mask=\"{mask}\"/></p>"
            );
            let declaration = "  <qti-response-declaration identifier=\"CODE\" cardinality=\"single\" base-type=\"string\"/>";
            (mask, item_document(declaration, &body, ""))
        };
        AssessmentItem::read(&item(10_000).1).expect("the mask is within the bound");
        let (mask, text) = item(10_001);
        assert_eq!(
            diagnostics(AssessmentItem::read, &text),
            [format!(
                "5:8: qti-text-entry-interaction has the pattern-mask \"{}…\": the pattern is longer than 10000 characters",
                &mask[..crate::MAX_QUOTED_BYTES]
            )]
        );
    }

    /// qti/content-model#Pattern mask outside Appendix F
    #[test]
    fn a_pattern_mask_is_a_regular_expression_of_xml_schema() {
        let declarations = "  <qti-response-declaration identifier=\"CODE\" cardinality=\"single\" base-type=\"string\"/>\n  <qti-response-declaration identifier=\"WORD\" cardinality=\"single\" base-type=\"string\"/>\n  <qti-response-declaration identifier=\"ESSAY\" cardinality=\"single\" base-type=\"string\"/>";
        let body = "    <p><qti-text-entry-interaction response-identifier=\"CODE\" pattern-mask=\"[0-9]{4}\"/></p>\n    <p><qti-text-entry-interaction response-identifier=\"WORD\" pattern-mask=\"[a-\"/></p>\n    <qti-extended-text-interaction response-identifier=\"ESSAY\" pattern-mask=\"\\w+(?i)\"/>";
        assert_eq!(
            body_diagnostics(declarations, body),
            [
                "9:8: qti-text-entry-interaction has the pattern-mask \"[a-\": the pattern breaks the syntax of XML Schema regular expressions at character offset 3",
                "10:5: qti-extended-text-interaction has the pattern-mask \"\\w+(?i)\": the pattern breaks the syntax of XML Schema regular expressions at character offset 4",
            ]
        );
    }

    /// qti/content-model#Default hotspot before another
    #[test]
    fn a_hotspot_of_the_whole_image_comes_last_and_is_no_gap() {
        let declarations = "  <qti-response-declaration identifier=\"ORDER\" cardinality=\"ordered\" base-type=\"identifier\"/>\n  <qti-response-declaration identifier=\"GAPS\" cardinality=\"multiple\" base-type=\"directedPair\"/>";
        let image = "<img src=\"m.png\" alt=\"m\"/>";
        let hotspots = "\n<qti-hotspot-choice identifier=\"A\" shape=\"default\" coords=\"0,0,1\"/><qti-hotspot-choice identifier=\"B\" shape=\"circle\" coords=\"1,1,1\"/><qti-hotspot-choice identifier=\"C\" shape=\"default\" coords=\"0,0,1\"/>";
        let body = format!(
            "    <qti-hotspot-interaction response-identifier=\"RESPONSE\">{image}{hotspots}</qti-hotspot-interaction>\n    <qti-graphic-order-interaction response-identifier=\"ORDER\">{image}{hotspots}</qti-graphic-order-interaction>\n    <qti-graphic-gap-match-interaction response-identifier=\"GAPS\">{image}<qti-gap-text identifier=\"T\" match-max=\"1\">t</qti-gap-text>\n<qti-associable-hotspot identifier=\"G\" shape=\"default\" coords=\"0,0,1\" match-max=\"1\"/></qti-graphic-gap-match-interaction>"
        );
        assert_eq!(
            body_diagnostics(declarations, &body),
            [
                "8:1: qti-hotspot-choice has the shape default, so it must be the last of its interaction",
                "10:1: qti-hotspot-choice has the shape default, so it must be the last of its interaction",
                "12:1: qti-associable-hotspot of a qti-graphic-gap-match-interaction must not have the shape default",
            ]
        );
    }

    /// qti/content-model#More choices to order than an interaction holds
    #[test]
    fn a_number_of_choices_to_order_or_place_is_one_the_candidate_can_reach() {
        let declarations = "  <qti-response-declaration identifier=\"R\" cardinality=\"ordered\" base-type=\"identifier\"/>\n  <qti-response-declaration identifier=\"G\" cardinality=\"ordered\" base-type=\"identifier\"/>\n  <qti-response-declaration identifier=\"P\" cardinality=\"multiple\" base-type=\"point\"/>\n  <qti-response-declaration identifier=\"IGNORED\" cardinality=\"ordered\" base-type=\"identifier\"/>";
        let image = "<img src=\"m.png\" alt=\"m\"/>";
        let choices = "<qti-simple-choice identifier=\"A\">a</qti-simple-choice><qti-simple-choice identifier=\"B\">b</qti-simple-choice>";
        let body = format!(
            "    <qti-order-interaction response-identifier=\"R\" min-choices=\"3\" max-choices=\"4\">{choices}</qti-order-interaction>\n    <qti-graphic-order-interaction response-identifier=\"G\" min-choices=\"0\" max-choices=\"2\">{image}<qti-hotspot-choice identifier=\"A\" shape=\"circle\" coords=\"1,1,1\"/></qti-graphic-order-interaction>\n    <qti-position-object-stage>{image}\n<qti-position-object-interaction response-identifier=\"P\" min-choices=\"0\" max-choices=\"9\">{image}</qti-position-object-interaction></qti-position-object-stage>\n    <qti-order-interaction response-identifier=\"IGNORED\" max-choices=\"4\">{choices}</qti-order-interaction>"
        );
        assert_eq!(
            body_diagnostics(declarations, &body),
            [
                "9:5: min-choices is 3, more than the number of choices, 2",
                "9:5: max-choices is 4, more than the number of choices, 2",
                "10:5: min-choices is 0; it must be at least 1",
                "10:5: max-choices is 2, more than the number of choices, 1",
                "12:1: min-choices is 0; it must be at least 1",
            ]
        );
    }

    /// qti/content-model#Several texts without a maximum
    #[test]
    fn the_strings_of_an_extended_text_interaction_suit_its_variable() {
        let declarations = "  <qti-response-declaration identifier=\"NONE\" cardinality=\"multiple\" base-type=\"string\"/>\n  <qti-response-declaration identifier=\"LESS\" cardinality=\"ordered\" base-type=\"string\"/>\n  <qti-response-declaration identifier=\"ONE\" cardinality=\"single\" base-type=\"string\"/>\n  <qti-response-declaration identifier=\"FITS\" cardinality=\"single\" base-type=\"string\"/>\n  <qti-response-declaration identifier=\"FIELDS\" cardinality=\"record\"/>\n  <qti-response-declaration identifier=\"NO\" cardinality=\"multiple\" base-type=\"string\"/>";
        let body = "    <qti-extended-text-interaction response-identifier=\"NONE\"/>\n    <qti-extended-text-interaction response-identifier=\"LESS\" min-strings=\"3\" max-strings=\"2\"/>\n    <qti-extended-text-interaction response-identifier=\"ONE\" min-strings=\"2\"/>\n    <qti-extended-text-interaction response-identifier=\"FITS\" min-strings=\"1\"/>\n    <qti-extended-text-interaction response-identifier=\"FIELDS\" min-strings=\"2\"/>\n    <qti-extended-text-interaction response-identifier=\"NO\" min-strings=\"1\" max-strings=\"0\"/>";
        assert_eq!(
            body_diagnostics(declarations, body),
            [
                "11:5: qti-extended-text-interaction is bound to NONE, of multiple cardinality, so it needs max-strings",
                "12:5: max-strings is 2, less than min-strings, 3 (QTI 3.0.1 information model, Table 5.48.7)",
                "13:5: qti-extended-text-interaction is bound to ONE, of single cardinality, so its min-strings must be 0 or 1",
                "15:5: qti-extended-text-interaction is bound to FIELDS, of record cardinality, so its min-strings must be 0 or 1",
                "16:5: max-strings is 0, less than min-strings, 1 (QTI 3.0.1 information model, Table 5.48.7)",
            ]
        );
    }

    /// Interactions that allow several choices or associations, or hold
    /// several gaps: the base type of their variable, their kind, their
    /// maximum, their content, how a rejection says it, and the table that
    /// states the rule.
    fn of_several() -> [(
        &'static str,
        &'static str,
        &'static str,
        String,
        &'static str,
        &'static str,
    ); 9] {
        let image = "<img src=\"m.png\" alt=\"m\"/>";
        let associable = "<qti-simple-associable-choice identifier=\"A\" match-max=\"1\">a</qti-simple-associable-choice>";
        let hotspot = "<qti-associable-hotspot identifier=\"H\" shape=\"circle\" coords=\"1,1,1\" match-max=\"1\"/>";
        let gap_text = "<qti-gap-text identifier=\"A\" match-max=\"1\">a</qti-gap-text>";
        let gap = |identifier: &str| format!("<p><qti-gap identifier=\"{identifier}\"/></p>");
        let choices = "max-choices=\"2\"";
        let associations = "max-associations=\"0\"";
        [
            (
                "identifier",
                "hottext",
                choices,
                "<p><qti-hottext identifier=\"A\">a</qti-hottext></p>".to_owned(),
                "allows 2 choices",
                "5.66.1",
            ),
            (
                "identifier",
                "hotspot",
                choices,
                format!(
                    "{image}<qti-hotspot-choice identifier=\"H\" shape=\"circle\" coords=\"1,1,1\"/>"
                ),
                "allows 2 choices",
                "5.68.2",
            ),
            (
                "point",
                "position-object",
                choices,
                image.to_owned(),
                "allows 2 choices",
                "5.107.3",
            ),
            (
                "point",
                "select-point",
                choices,
                image.to_owned(),
                "allows 2 choices",
                "5.128.2",
            ),
            (
                "pair",
                "associate",
                associations,
                associable.to_owned(),
                "allows any number of associations",
                "5.8.2",
            ),
            (
                "pair",
                "graphic-associate",
                associations,
                format!("{image}{hotspot}"),
                "allows any number of associations",
                "5.59.2",
            ),
            (
                "directedPair",
                "match",
                associations,
                "<qti-simple-match-set/><qti-simple-match-set/>".to_owned(),
                "allows any number of associations",
                "5.89.2",
            ),
            (
                "directedPair",
                "gap-match",
                associations,
                format!("{gap_text}{}", gap("G")),
                "allows any number of associations",
                "5.57.3",
            ),
            (
                "directedPair",
                "gap-match",
                "max-associations=\"1\"",
                format!("{gap_text}{}{}", gap("G"), gap("H")),
                "holds 2 gaps",
                "5.57.8",
            ),
        ]
    }

    /// qti/content-model#Several choices for a variable of one
    #[test]
    fn a_variable_of_one_value_is_bound_to_an_interaction_that_allows_one() {
        let image = "<img src=\"m.png\" alt=\"m\"/>";
        for (base_type, kind, maximum, content, several, table) in of_several() {
            let element = format!(
                "<qti-{kind}-interaction response-identifier=\"R\" {maximum}>{content}</qti-{kind}-interaction>"
            );
            let body = if kind == "position-object" {
                format!("<qti-position-object-stage>{image}{element}</qti-position-object-stage>")
            } else {
                element
            };
            let declaration = |cardinality: &str| {
                format!(
                    "  <qti-response-declaration identifier=\"R\" cardinality=\"{cardinality}\" base-type=\"{base_type}\"/>"
                )
            };
            let rejections = body_diagnostics(&declaration("single"), &body);
            let rejection = format!(
                ": qti-{kind}-interaction {several}, so R must have multiple cardinality, not single (QTI 3.0.1 information model, Table {table})"
            );
            assert!(
                matches!(&rejections[..], [only] if only.ends_with(&rejection)),
                "{kind}: {rejections:?}"
            );
            AssessmentItem::read(&item_document(
                &format!("{RESPONSE}\n{}", declaration("multiple")),
                &body,
                "",
            ))
            .unwrap_or_else(|error| panic!("{kind}: {error}"));
        }
    }
}
