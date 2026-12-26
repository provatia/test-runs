//! The keys that no candidate can give: the correct response, or the mapping,
//! of a response variable that holds a value which its interaction does not
//! offer, or a correct response of more values than an answer holds. QTI does
//! not forbid them, and an author learns of them here.

use std::collections::{BTreeSet, HashMap, HashSet};

use crate::content::BodyPart;
use crate::content::interaction::{Pairs, unlimited};
use crate::diagnostics::Location;
use crate::item::AssessmentItem;
use crate::processing::StandardTemplate;
use crate::simple_types::{Identifier, Lexical};
use crate::variables::ResponseDeclaration;

/// A response variable whose key no candidate can give.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnmatchedKey {
    /// The response variable.
    pub variable: Identifier,
    /// The values of the key that no candidate can give, a pair as its two
    /// ends with a space between them.
    pub values: BTreeSet<String>,
    /// How many values of the correct response an answer holds at most,
    /// where the item scores only one that holds them all, and they are more.
    pub most: Option<u64>,
    /// The options of the interaction, in document order.
    pub options: Vec<Identifier>,
    /// Where the declaration of the variable was read from.
    pub location: Location,
}

impl AssessmentItem {
    /// The response variables, in document order, whose correct response, or
    /// whose mapping where it gives points, holds a value that no candidate
    /// can give: one that names no option of the interaction, or a pair that
    /// it does not let a candidate make. With them that whose correct response
    /// a standard response processing template asks for, and which holds more
    /// values than an answer, or an option more often than an answer uses it.
    /// A correct response that template processing sets, and the key of an
    /// interaction that lists no options, are not among them.
    ///
    /// ```
    /// use provatia_qti::AssessmentItem;
    ///
    /// let item = AssessmentItem::read(
    ///     r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="moons" title="Moons of Mars" time-dependent="false">
    ///   <qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="identifier">
    ///     <qti-correct-response><qti-value>C</qti-value></qti-correct-response>
    ///   </qti-response-declaration>
    ///   <qti-item-body>
    ///     <qti-choice-interaction response-identifier="RESPONSE">
    ///       <qti-simple-choice identifier="A">Phobos</qti-simple-choice>
    ///       <qti-simple-choice identifier="B">Deimos</qti-simple-choice>
    ///     </qti-choice-interaction>
    ///   </qti-item-body>
    /// </qti-assessment-item>"#,
    /// )?;
    /// let [key] = &item.unmatched_keys()[..] else { panic!("one variable") };
    /// assert_eq!(key.variable.as_str(), "RESPONSE");
    /// assert!(key.values.iter().eq(["C"]));
    /// assert_eq!(key.options.len(), 2);
    /// # Ok::<(), provatia_qti::DocumentError>(())
    /// ```
    #[must_use]
    pub fn unmatched_keys(&self) -> Vec<UnmatchedKey> {
        let offers = Offer::of_each(self);
        let corrected = self.corrected_by_template();
        let asked_for = self.asked_for();
        self.response_declarations
            .iter()
            .filter_map(|declaration| {
                let offer = offers.get(&declaration.identifier)?;
                let values: BTreeSet<_> = declared_correct(declaration, &corrected)
                    .chain(worth_points(declaration))
                    .filter(|value| !offer.holds(value))
                    .map(|value| ends(value).collect::<Vec<_>>().join(" "))
                    .collect();
                let most = asked_for
                    .filter(|asked_for| asked_for.identifier == declaration.identifier)
                    .and_then(|_| {
                        offer.exceeded_by(
                            &declared_correct(declaration, &corrected).collect::<Vec<_>>(),
                        )
                    });
                (!values.is_empty() || most.is_some()).then(|| UnmatchedKey {
                    variable: declaration.identifier.clone(),
                    values,
                    most,
                    options: offer.options.iter().copied().cloned().collect(),
                    location: declaration.location,
                })
            })
            .collect()
    }

    /// Whether the item can be seen to give every response no points: a
    /// standard response processing template scores it, and compares its
    /// response with one that no candidate can give, or maps it, and nothing
    /// that a candidate can give is worth more than 0.
    #[must_use]
    pub fn scores_nobody(&self) -> bool {
        let Some((template, declaration)) = self.scored_by_template() else {
            return false;
        };
        let offers = Offer::of_each(self);
        let offer = offers.get(&declaration.identifier);
        let can_be_given = |value: &str| offer.is_none_or(|offer| offer.holds(value));
        match template {
            StandardTemplate::MatchCorrect | StandardTemplate::MatchBasic => {
                let corrected = self.corrected_by_template();
                let correct: Vec<_> = declared_correct(declaration, &corrected).collect();
                !correct.iter().copied().all(can_be_given)
                    || offer.is_some_and(|offer| offer.exceeded_by(&correct).is_some())
            }
            StandardTemplate::MapResponse | StandardTemplate::MapResponseFeedback => {
                let Some(mapping) = &declaration.mapping else {
                    return false;
                };
                let attributes = &mapping.attributes;
                let mut given_to_all = attributes
                    .default_value
                    .iter()
                    .chain(&attributes.lower_bound);
                !given_to_all.any(is_positive) && !worth_points(declaration).any(can_be_given)
            }
            StandardTemplate::MapResponsePoint => false,
        }
    }

    /// The standard response processing template that scores the item, with
    /// the response variable it reads.
    fn scored_by_template(&self) -> Option<(StandardTemplate, &ResponseDeclaration)> {
        let template = self.response_processing.as_ref()?.standard_template()?;
        let response = self.response_declaration(&Identifier::from_static("RESPONSE"))?;
        Some((template, response))
    }

    /// The response variable of which only the whole correct response scores,
    /// as a standard template compares the two.
    fn asked_for(&self) -> Option<&ResponseDeclaration> {
        let (template, response) = self.scored_by_template()?;
        matches!(
            template,
            StandardTemplate::MatchCorrect | StandardTemplate::MatchBasic
        )
        .then_some(response)
    }
}

/// What an interaction lists for a candidate to choose from.
pub(super) struct Offer<'i> {
    options: Vec<&'i Identifier>,
    names: HashSet<&'i str>,
    /// The pairs it lets a candidate make, where an answer holds pairs.
    pairs: Option<Pairs<'i>>,
    /// How many values an answer holds at most.
    most: u64,
}

impl<'i> Offer<'i> {
    /// The offer of each interaction of `item` that lists its options, by the
    /// response variable it is bound to.
    pub(super) fn of_each(item: &'i AssessmentItem) -> HashMap<&'i Identifier, Self> {
        let mut offers: HashMap<_, Self> = HashMap::new();
        let Some(body) = &item.item_body else {
            return offers;
        };
        body.visit(|part| {
            let Some(response) = part.response_identifier() else {
                return;
            };
            let mut options = Vec::new();
            part.visit_content(&mut |inner| {
                options.extend(inner.choice().map(|choice| &choice.identifier));
            });
            if options.is_empty() {
                return;
            }
            offers.insert(
                response,
                Self {
                    names: options.iter().map(|option| option.as_str()).collect(),
                    options,
                    pairs: Pairs::of(part),
                    most: unlimited(most_values(part)),
                },
            );
        });
        offers
    }

    /// Whether a candidate can give `value`, an identifier or a pair.
    pub(super) fn holds(&self, value: &str) -> bool {
        match &self.pairs {
            Some(pairs) => pair(value).is_some_and(|pair| pairs.made_of(pair).is_some()),
            None => ends(value).all(|end| self.names.contains(end)),
        }
    }

    /// Whether each value that a candidate can give is one of those that
    /// `named` holds for. Pairs are not gone through.
    pub(super) fn is_each(&self, named: impl Fn(&str) -> bool) -> bool {
        self.pairs.is_none() && self.names.iter().all(|name| named(name))
    }

    /// How many of `key`, the values of a correct response, an answer holds
    /// at most, when they are more.
    fn exceeded_by(&self, key: &[&str]) -> Option<u64> {
        let count = |values: usize| u64::try_from(values).unwrap_or(u64::MAX);
        let most = match &self.pairs {
            // One that no candidate can make is reported by itself.
            Some(_) if !key.iter().all(|value| self.holds(value)) => u64::MAX,
            Some(pairs) => pairs.most_of(key.iter().copied().filter_map(pair)),
            None => count(
                key.iter()
                    .flat_map(|value| ends(value))
                    .collect::<HashSet<_>>()
                    .len(),
            ),
        };
        let most = most.min(self.most);
        (count(key.len()) > most).then_some(most)
    }
}

/// How many options or pairs the interaction `part` takes; 0 sets no limit.
fn most_values(part: BodyPart<'_>) -> u64 {
    match part {
        BodyPart::ChoiceInteraction(interaction) => interaction.max_choices(),
        BodyPart::GraphicOrderInteraction(interaction) => interaction.max_choices(),
        BodyPart::HotspotInteraction(interaction) => interaction.max_choices(),
        BodyPart::HottextInteraction(interaction) => interaction.max_choices(),
        BodyPart::OrderInteraction(interaction) => interaction.max_choices(),
        BodyPart::AssociateInteraction(interaction) => interaction.max_associations(),
        BodyPart::GapMatchInteraction(interaction) => interaction.max_associations(),
        BodyPart::GraphicAssociateInteraction(interaction) => interaction.max_associations(),
        BodyPart::GraphicGapMatchInteraction(interaction) => interaction.max_associations(),
        BodyPart::MatchInteraction(interaction) => interaction.max_associations(),
        _ => 0,
    }
}

/// The identifiers that `value` holds: one, or the two ends of a pair.
fn ends(value: &str) -> impl Iterator<Item = &str> {
    value.split_ascii_whitespace()
}

fn pair(value: &str) -> Option<[&str; 2]> {
    ends(value).collect::<Vec<_>>().try_into().ok()
}

/// The values of the correct response of `declaration`, or none when
/// template processing sets another: `corrected` are the variables whose
/// correct response it sets.
fn declared_correct<'i>(
    declaration: &'i ResponseDeclaration,
    corrected: &HashSet<&Identifier>,
) -> impl Iterator<Item = &'i str> + use<'i> {
    let declared = declaration.correct_response.as_ref();
    declared
        .filter(|_| !corrected.contains(&declaration.identifier))
        .into_iter()
        .flat_map(|correct| &correct.values)
        .map(|value| value.value.text())
}

/// The values that the mapping of `declaration` gives points for.
fn worth_points(declaration: &ResponseDeclaration) -> impl Iterator<Item = &str> {
    declaration
        .mapping
        .iter()
        .flat_map(|mapping| &mapping.entries)
        .filter(|entry| is_positive(&entry.mapped_value))
        .map(|entry| entry.map_key.as_str())
}

fn is_positive(value: &Lexical<f64>) -> bool {
    *value.value() > 0.0
}
