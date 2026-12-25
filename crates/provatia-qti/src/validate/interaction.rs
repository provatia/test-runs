//! The checks of an interaction: the variables it names, the Schematron
//! rules that compare its attributes and those of its choices, and the
//! identifiers of its choices, unique among them.

use std::collections::HashMap;

use super::binding::{
    binding, cardinality_of_maximum, portable_custom_variables, string_identifier,
};
use super::expressions::{Resolution, Scope};
use super::item::ItemVariables;
use super::{Report, Unique};
use crate::content::{
    AssociableAttributes, AssociableHotspot, BodyPart, ExtendedTextInteraction, GapChoice,
    HotspotChoice, InlineChoice, Interaction, SimpleAssociableChoice, SimpleChoice,
};
use crate::content_inspection::InteractionKind;
use crate::diagnostics::{Location, excerpt};
use crate::shape::Shape;
use crate::simple_types::{Identifier, Lexical};
use crate::variables::Cardinality;

/// The choices among which an identifier must be unique (interpretation
/// INT-016), completing "it must be unique ...".
const CHOICES: &str = "among the choices of an interaction";
const HOTSPOTS: &str = "among the hotspots of an interaction";
const GAP_CHOICES: &str = "among the gap choices of an interaction";
const GAPS: &str = "among the gaps of an interaction";
const HOTTEXTS: &str = "among the hottexts of an interaction";

/// Checks the interaction `part`, `found`: its binding, the Schematron
/// rules of its attributes, and its choices.
pub(super) fn interaction<'m>(
    report: &mut Report<'_>,
    variables: &ItemVariables<'_>,
    bound: &mut HashMap<&'m str, (InteractionKind, Location)>,
    part: BodyPart<'m>,
    found: Interaction<'m>,
) {
    binding(report, variables, bound, found);
    if let Some(bounds) = bounds(part) {
        bounds.check(report, &found.location);
    }
    let mut unique: HashMap<&'static str, Unique<'m>> = HashMap::new();
    choices(part, &mut |choice| {
        if let Some(bounds) = &choice.bounds {
            bounds.check(report, &choice.location);
        }
        let (identifier, location) = (choice.identifier, choice.location);
        let class = unique
            .entry(choice.class)
            .or_insert_with(|| Unique::new(choice.class));
        class.record(report, identifier, choice.element, location);
        if let Resolution::Declared(variable) = variables.resolve(identifier)
            && !variable.built_in
        {
            let declared = report.position(&variable.location);
            report.at(
                &location,
                format!(
                    "{} has the identifier {identifier}, which the {} at {declared} declares; a \
                     choice's identifier must not be an item variable's",
                    choice.element,
                    variable.kind.element()
                ),
            );
        }
    });
    default_hotspot(report, part);
    least_and_available(report, part, &found.location);
    match part {
        BodyPart::ExtendedTextInteraction(interaction) => {
            let string = interaction.string_identifier.as_ref();
            let rule = "RULE INTERACTION 3Ba: Assertion 1";
            string_identifier(report, variables, bound, found, string, rule);
            pattern_mask(report, found, interaction.pattern_mask.as_deref());
            strings(report, variables, found, interaction);
        }
        BodyPart::TextEntryInteraction(interaction) => {
            let string = interaction.string_identifier.as_ref();
            let rule = "RULE INTERACTION 1Ba: Assertion 1";
            string_identifier(report, variables, bound, found, string, rule);
            pattern_mask(report, found, interaction.pattern_mask.as_deref());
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
    cardinality_of_maximum(report, variables, part, found);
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

/// Checks the numbers of strings the extended text `interaction`, `found`,
/// accepts and requires. "The max-strings characteristic is required when
/// the interaction is bound to a response variable that is a container",
/// `min-strings` is at most `max-strings`, and bound to a single value it is
/// at most 1 (QTI 3.0.1 information model, Tables 5.48.6 and 5.48.7).
fn strings(
    report: &mut Report<'_>,
    variables: &ItemVariables<'_>,
    found: Interaction<'_>,
    interaction: &ExtendedTextInteraction,
) {
    let (max, min) = (&interaction.max_strings, &interaction.min_strings);
    Bounds {
        max: ("max-strings", max.as_ref()),
        min: ("min-strings", min.as_ref()),
        assertion: "QTI 3.0.1 information model, Table 5.48.7",
    }
    .check(report, &found.location);
    let Resolution::Declared(variable) = variables.resolve(found.response) else {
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
        Cardinality::Single if min.as_ref().is_some_and(|min| *min.value() > 1) => report.at(
            &found.location,
            format!(
                "{} is bound to {}, of single cardinality, so its min-strings must be 0 or 1",
                found.kind, found.response
            ),
        ),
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
/// information model, compares: the first, unless it is 0, must not be less
/// than the second, where both are written.
struct Bounds<'m> {
    max: (&'static str, Option<&'m Lexical<u64>>),
    min: (&'static str, Option<&'m Lexical<u64>>),
    assertion: &'static str,
}

impl<'m> Bounds<'m> {
    /// The bounds `max-choices` and `min-choices`.
    const fn choices(
        max: Option<&'m Lexical<u64>>,
        min: Option<&'m Lexical<u64>>,
        assertion: &'static str,
    ) -> Self {
        Self {
            max: ("max-choices", max),
            min: ("min-choices", min),
            assertion,
        }
    }

    /// The bounds `max-associations` and `min-associations`.
    const fn associations(
        max: Option<&'m Lexical<u64>>,
        min: Option<&'m Lexical<u64>>,
        assertion: &'static str,
    ) -> Self {
        Self {
            max: ("max-associations", max),
            min: ("min-associations", min),
            assertion,
        }
    }

    /// The bounds `match-max` and `match-min` of an associable choice.
    const fn matches(associable: &'m AssociableAttributes, assertion: &'static str) -> Self {
        Self {
            max: ("match-max", Some(&associable.match_max)),
            min: ("match-min", associable.match_min.as_ref()),
            assertion,
        }
    }

    /// Reports the element at `location` when its bounds break the
    /// assertion.
    fn check(&self, report: &mut Report<'_>, location: &Location) {
        let ((max_name, Some(max)), (min_name, Some(min))) = (self.max, self.min) else {
            return;
        };
        if *max.value() != 0 && max.value() < min.value() {
            report.at(
                location,
                format!(
                    "{max_name} is {}, less than {min_name}, {} ({})",
                    excerpt(max.text()),
                    excerpt(min.text()),
                    self.assertion
                ),
            );
        }
    }
}

/// The bounds of the interaction `part` that a Schematron assertion
/// compares.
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
        BodyPart::GraphicOrderInteraction(interaction) => Bounds::choices(
            interaction.max_choices.as_ref(),
            interaction.min_choices.as_ref(),
            "RULE INTERACTION 5Ba: Assertion 1",
        ),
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
            assertion: "RULE INTERACTION 13Ba: Assertion 1",
        },
        BodyPart::OrderInteraction(interaction) => Bounds::choices(
            interaction.max_choices.as_ref(),
            interaction.min_choices.as_ref(),
            "RULE INTERACTION 8Ba: Assertion 1",
        ),
        BodyPart::PositionObjectInteraction(interaction) => Bounds::choices(
            interaction.max_choices.as_ref(),
            interaction.min_choices.as_ref(),
            "RULE INTERACTION 6Ba: Assertion 1",
        ),
        BodyPart::SelectPointInteraction(interaction) => Bounds::choices(
            interaction.max_choices.as_ref(),
            interaction.min_choices.as_ref(),
            "RULE INTERACTION 7Ba: Assertion 1",
        ),
        _ => return None,
    })
}

/// A choice of an interaction, met to check that its identifier is its own
/// and its match bounds.
struct Choice<'m> {
    element: &'static str,
    /// The choices among which the identifier must be unique, completing
    /// "it must be unique ...".
    class: &'static str,
    identifier: &'m Identifier,
    location: Location,
    bounds: Option<Bounds<'m>>,
}

/// Calls `visit` with each choice of the interaction `part`.
fn choices<'m>(part: BodyPart<'m>, visit: &mut impl FnMut(Choice<'m>)) {
    match part {
        BodyPart::AssociateInteraction(interaction) => {
            interaction.choices.iter().map(associable).for_each(visit);
        }
        BodyPart::ChoiceInteraction(interaction) => {
            interaction.choices.iter().map(simple).for_each(visit);
        }
        BodyPart::GapMatchInteraction(interaction) => {
            interaction
                .choices
                .iter()
                .map(gap_choice)
                .for_each(&mut *visit);
            for gap in interaction.gaps() {
                visit(Choice {
                    element: "qti-gap",
                    class: GAPS,
                    identifier: &gap.choice.identifier,
                    location: gap.location,
                    bounds: None,
                });
            }
        }
        BodyPart::GraphicAssociateInteraction(interaction) => {
            interaction
                .choices
                .iter()
                .map(associable_hotspot)
                .for_each(visit);
        }
        BodyPart::GraphicGapMatchInteraction(interaction) => {
            interaction
                .choices
                .iter()
                .map(gap_choice)
                .for_each(&mut *visit);
            interaction
                .hotspots
                .iter()
                .map(associable_hotspot)
                .for_each(visit);
        }
        BodyPart::GraphicOrderInteraction(interaction) => {
            interaction.choices.iter().map(hotspot).for_each(visit);
        }
        BodyPart::HotspotInteraction(interaction) => {
            interaction.choices.iter().map(hotspot).for_each(visit);
        }
        BodyPart::HottextInteraction(interaction) => {
            for hottext in interaction.hottexts() {
                visit(Choice {
                    element: "qti-hottext",
                    class: HOTTEXTS,
                    identifier: &hottext.choice.identifier,
                    location: hottext.location,
                    bounds: None,
                });
            }
        }
        BodyPart::InlineChoiceInteraction(interaction) => {
            interaction.choices.iter().map(inline).for_each(visit);
        }
        BodyPart::MatchInteraction(interaction) => {
            let choices = interaction.match_sets.iter().flat_map(|set| &set.choices);
            choices.map(associable).for_each(visit);
        }
        BodyPart::OrderInteraction(interaction) => {
            interaction.choices.iter().map(simple).for_each(visit);
        }
        _ => {}
    }
}

fn simple(simple: &SimpleChoice) -> Choice<'_> {
    Choice {
        element: "qti-simple-choice",
        class: CHOICES,
        identifier: &simple.choice.identifier,
        location: simple.location,
        bounds: None,
    }
}

fn associable(associable: &SimpleAssociableChoice) -> Choice<'_> {
    Choice {
        element: "qti-simple-associable-choice",
        class: CHOICES,
        identifier: &associable.choice.identifier,
        location: associable.location,
        bounds: Some(Bounds::matches(
            &associable.associable,
            "RULE INTERACTION-RELATED 4a: Assertion 1",
        )),
    }
}

fn inline(inline: &InlineChoice) -> Choice<'_> {
    Choice {
        element: "qti-inline-choice",
        class: CHOICES,
        identifier: &inline.choice.identifier,
        location: inline.location,
        bounds: None,
    }
}

fn hotspot(hotspot: &HotspotChoice) -> Choice<'_> {
    Choice {
        element: "qti-hotspot-choice",
        class: HOTSPOTS,
        identifier: &hotspot.choice.identifier,
        location: hotspot.location,
        bounds: None,
    }
}

fn associable_hotspot(hotspot: &AssociableHotspot) -> Choice<'_> {
    Choice {
        element: "qti-associable-hotspot",
        class: HOTSPOTS,
        identifier: &hotspot.choice.identifier,
        location: hotspot.location,
        bounds: Some(Bounds::matches(
            &hotspot.associable,
            "RULE INTERACTION-RELATED 3a: Assertion 1",
        )),
    }
}

fn gap_choice(choice: &GapChoice) -> Choice<'_> {
    match choice {
        GapChoice::Text(text) => Choice {
            element: "qti-gap-text",
            class: GAP_CHOICES,
            identifier: &text.choice.identifier,
            location: text.location,
            bounds: Some(Bounds::matches(
                &text.associable,
                "RULE INTERACTION-RELATED 1a: Assertion 1",
            )),
        },
        GapChoice::Img(img) => Choice {
            element: "qti-gap-img",
            class: GAP_CHOICES,
            identifier: &img.choice.identifier,
            location: img.location,
            bounds: Some(Bounds::matches(
                &img.associable,
                "RULE INTERACTION-RELATED 2a: Assertion 1",
            )),
        },
    }
}

#[cfg(test)]
mod tests {
    use crate::AssessmentItem;
    use crate::test_support::diagnostics;
    use crate::validate::tests::{RESPONSE, body_diagnostics, item_document};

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
    const BOUNDED: [(&str, &str, &str); 13] = [
        (
            "multiple pair associations",
            "<qti-associate-interaction response-identifier=\"R\" BOUNDS><qti-simple-associable-choice identifier=\"A\" match-max=\"1\">a</qti-simple-associable-choice></qti-associate-interaction>",
            "INTERACTION 12Ba: Assertion 1",
        ),
        (
            "multiple directedPair associations",
            "<qti-gap-match-interaction response-identifier=\"R\" BOUNDS><qti-gap-text identifier=\"A\" match-max=\"1\">a</qti-gap-text><p><qti-gap identifier=\"G\"/></p></qti-gap-match-interaction>",
            "INTERACTION 18Ba: Assertion 2",
        ),
        (
            "multiple pair associations",
            "<qti-graphic-associate-interaction response-identifier=\"R\" BOUNDS><img src=\"m.png\" alt=\"m\"/><qti-associable-hotspot identifier=\"H\" AREA match-max=\"1\"/></qti-graphic-associate-interaction>",
            "INTERACTION 10Ba: Assertion 1",
        ),
        (
            "ordered identifier choices",
            "<qti-graphic-order-interaction response-identifier=\"R\" BOUNDS><img src=\"m.png\" alt=\"m\"/><qti-hotspot-choice identifier=\"H\" AREA/><qti-hotspot-choice identifier=\"I\" AREA/></qti-graphic-order-interaction>",
            "INTERACTION 5Ba: Assertion 1",
        ),
        (
            "multiple identifier choices",
            "<qti-hotspot-interaction response-identifier=\"R\" BOUNDS><img src=\"m.png\" alt=\"m\"/><qti-hotspot-choice identifier=\"H\" AREA/></qti-hotspot-interaction>",
            "INTERACTION 4Ba: Assertion 1",
        ),
        (
            "multiple identifier choices",
            "<qti-hottext-interaction response-identifier=\"R\" BOUNDS><p><qti-hottext identifier=\"A\">a</qti-hottext></p></qti-hottext-interaction>",
            "INTERACTION 9Ba: Assertion 1",
        ),
        (
            "multiple directedPair associations",
            "<qti-match-interaction response-identifier=\"R\" BOUNDS><qti-simple-match-set/><qti-simple-match-set/></qti-match-interaction>",
            "INTERACTION 11Ba: Assertion 1",
        ),
        (
            "ordered identifier choices",
            "<qti-order-interaction response-identifier=\"R\" BOUNDS><qti-simple-choice identifier=\"A\">a</qti-simple-choice><qti-simple-choice identifier=\"B\">b</qti-simple-choice></qti-order-interaction>",
            "INTERACTION 8Ba: Assertion 1",
        ),
        (
            "multiple point choices",
            "<qti-position-object-stage><img src=\"m.png\" alt=\"m\"/><qti-position-object-interaction response-identifier=\"R\" BOUNDS><img src=\"o.png\" alt=\"o\"/></qti-position-object-interaction></qti-position-object-stage>",
            "INTERACTION 6Ba: Assertion 1",
        ),
        (
            "multiple point choices",
            "<qti-select-point-interaction response-identifier=\"R\" BOUNDS><img src=\"m.png\" alt=\"m\"/></qti-select-point-interaction>",
            "INTERACTION 7Ba: Assertion 1",
        ),
        (
            "multiple directedPair match",
            "<qti-graphic-gap-match-interaction response-identifier=\"R\"><img src=\"m.png\" alt=\"m\"/><qti-gap-text identifier=\"A\" BOUNDS>a</qti-gap-text><qti-associable-hotspot identifier=\"H\" AREA match-max=\"1\"/></qti-graphic-gap-match-interaction>",
            "INTERACTION-RELATED 1a: Assertion 1",
        ),
        (
            "multiple directedPair match",
            "<qti-graphic-gap-match-interaction response-identifier=\"R\"><img src=\"m.png\" alt=\"m\"/><qti-gap-img identifier=\"A\" BOUNDS><img src=\"o.png\" alt=\"o\"/></qti-gap-img><qti-associable-hotspot identifier=\"H\" AREA match-max=\"1\"/></qti-graphic-gap-match-interaction>",
            "INTERACTION-RELATED 2a: Assertion 1",
        ),
        (
            "multiple directedPair match",
            "<qti-graphic-gap-match-interaction response-identifier=\"R\"><img src=\"m.png\" alt=\"m\"/><qti-gap-text identifier=\"A\" match-max=\"1\">a</qti-gap-text><qti-associable-hotspot identifier=\"H\" AREA BOUNDS/></qti-graphic-gap-match-interaction>",
            "INTERACTION-RELATED 3a: Assertion 1",
        ),
    ];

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
            let body = body
                .replace("BOUNDS", &format!("{max}=\"1\" {min}=\"2\""))
                .replace("AREA", "shape=\"circle\" coords=\"1,1,1\"");
            let rejections = body_diagnostics(&declaration, &body);
            let rejection = format!(": {max} is 1, less than {min}, 2 (RULE {assertion})");
            assert!(
                matches!(&rejections[..], [only] if only.ends_with(&rejection)),
                "{assertion}: {rejections:?}"
            );
        }
    }

    /// The test of interpretation INT-017 of the conformance suite.
    #[test]
    fn a_maximum_of_zero_sets_no_limit_and_an_absent_bound_is_not_compared() {
        let declarations = "  <qti-response-declaration identifier=\"R\" cardinality=\"multiple\" base-type=\"identifier\"/>\n  <qti-response-declaration identifier=\"PLAYS\" cardinality=\"single\" base-type=\"integer\"/>\n  <qti-response-declaration identifier=\"LEVEL\" cardinality=\"single\" base-type=\"integer\"/>";
        let body = "    <qti-choice-interaction response-identifier=\"R\" max-choices=\"0\" min-choices=\"2\"><qti-simple-choice identifier=\"A\">a</qti-simple-choice></qti-choice-interaction>\n    <qti-media-interaction response-identifier=\"PLAYS\" autostart=\"false\" min-plays=\"2\" max-plays=\"0\"><audio src=\"a.mp3\"/></qti-media-interaction>\n    <qti-hotspot-interaction response-identifier=\"RESPONSE\" min-choices=\"3\"><img src=\"m.png\" alt=\"m\"/><qti-hotspot-choice identifier=\"H\" shape=\"circle\" coords=\"1,1,1\"/></qti-hotspot-interaction>\n    <qti-slider-interaction response-identifier=\"LEVEL\" lower-bound=\"5\" upper-bound=\"5\"/>";
        let text = item_document(&format!("{RESPONSE}\n{declarations}"), body, "");
        AssessmentItem::read(&text).expect("no bound is compared");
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
    fn the_choices_of_every_kind_are_compared() {
        let declarations = "  <qti-response-declaration identifier=\"WORD\" cardinality=\"single\" base-type=\"identifier\"/>\n  <qti-response-declaration identifier=\"PAIRS\" cardinality=\"multiple\" base-type=\"directedPair\"/>";
        let associable = "<qti-simple-associable-choice identifier=\"B\" match-max=\"1\">b</qti-simple-associable-choice>";
        let body = format!(
            "    <p><qti-inline-choice-interaction response-identifier=\"WORD\"><qti-inline-choice identifier=\"A\">a</qti-inline-choice><qti-inline-choice identifier=\"A\">a</qti-inline-choice></qti-inline-choice-interaction></p>\n    <qti-match-interaction response-identifier=\"PAIRS\"><qti-simple-match-set>{associable}</qti-simple-match-set><qti-simple-match-set>\n{associable}</qti-simple-match-set></qti-match-interaction>\n    <qti-choice-interaction response-identifier=\"RESPONSE\"><qti-simple-choice identifier=\"numAttempts\">a</qti-simple-choice></qti-choice-interaction>"
        );
        // A choice may have the name of a built-in variable, which the item
        // does not declare.
        assert_eq!(
            body_diagnostics(declarations, &body),
            [
                "7:121: qti-inline-choice has the identifier A, which the qti-inline-choice at 7:66 already has; it must be unique among the choices of an interaction",
                "9:1: qti-simple-associable-choice has the identifier B, which the qti-simple-associable-choice at 8:78 already has; it must be unique among the choices of an interaction",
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
        let declarations = "  <qti-response-declaration identifier=\"NONE\" cardinality=\"multiple\" base-type=\"string\"/>\n  <qti-response-declaration identifier=\"LESS\" cardinality=\"ordered\" base-type=\"string\"/>\n  <qti-response-declaration identifier=\"ONE\" cardinality=\"single\" base-type=\"string\"/>\n  <qti-response-declaration identifier=\"FITS\" cardinality=\"single\" base-type=\"string\"/>";
        let body = "    <qti-extended-text-interaction response-identifier=\"NONE\"/>\n    <qti-extended-text-interaction response-identifier=\"LESS\" min-strings=\"3\" max-strings=\"2\"/>\n    <qti-extended-text-interaction response-identifier=\"ONE\" min-strings=\"2\"/>\n    <qti-extended-text-interaction response-identifier=\"FITS\" min-strings=\"1\"/>";
        assert_eq!(
            body_diagnostics(declarations, body),
            [
                "9:5: qti-extended-text-interaction is bound to NONE, of multiple cardinality, so it needs max-strings",
                "10:5: max-strings is 2, less than min-strings, 3 (QTI 3.0.1 information model, Table 5.48.7)",
                "11:5: qti-extended-text-interaction is bound to ONE, of single cardinality, so its min-strings must be 0 or 1",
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
