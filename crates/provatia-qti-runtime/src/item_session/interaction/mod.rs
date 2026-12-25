//! The interactions of an item in the form the runtime validates responses
//! against: what each can produce, found once, when the item's content is
//! built.

mod choice;
mod constraint;
mod end_attempt;
mod file;
mod media;
mod pair;
mod point;
mod portable;
mod slider;
mod text;

pub use constraint::Violation;
pub(crate) use constraint::{Constraint, constraints};
pub(crate) use end_attempt::EndAttempt;
pub(crate) use media::Media;
pub(crate) use text::{read_typed, string_binding, typed_strings};

use std::collections::BTreeMap;
use std::fmt;

use choice::Selection;
use file::FileUpload;
use pair::{Association, Pairing};
use point::Points;
use provatia_qti::content::BodyPart;
use provatia_qti::{AssessmentItem, Identifier, MimeType, Pair, VariableValue};
use slider::Slider;
use text::Text;

use crate::image::ItemImages;
use crate::support::ItemSupportError;

/// An interaction, by the responses it can produce.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Interaction {
    /// A choice, graphic order, hotspot, hottext, inline choice, or order
    /// interaction.
    Selection(Selection),
    /// A text entry or extended text interaction.
    Text(Text),
    /// A gap match, graphic gap match, or match interaction.
    Association(Association),
    /// An associate or graphic associate interaction.
    Pairing(Pairing),
    /// A position object or select point interaction.
    Points(Points),
    /// A slider interaction.
    Slider(Slider),
    /// A drawing or upload interaction.
    File(FileUpload),
    /// A media interaction.
    Media(Media),
    /// An end-attempt interaction.
    EndAttempt(EndAttempt),
    /// A portable custom interaction: any value of the cardinality and base
    /// type of its variable.
    Portable,
}

impl Interaction {
    /// The response to record of `value`, a response of the cardinality and
    /// base type of the variable the interaction is bound to, once checked
    /// as one the interaction can produce: `value` itself, or, for a record
    /// of a text interaction, the record it derives from the `stringValue`.
    pub(crate) fn validate(&self, value: VariableValue) -> Result<VariableValue, InvalidResponse> {
        match self {
            Interaction::Selection(selection) => selection.validate(&value)?,
            Interaction::Text(text) => return text.validate(value),
            Interaction::Association(association) => association.validate(&value)?,
            Interaction::Pairing(pairing) => pairing.validate(&value)?,
            Interaction::Points(points) => points.validate(&value)?,
            Interaction::Slider(slider) => slider.validate(&value)?,
            Interaction::File(upload) => upload.validate(&value)?,
            Interaction::Media(_) => return Err(InvalidResponse::PlayCount),
            Interaction::EndAttempt(_) => return Err(InvalidResponse::EndAttempt),
            Interaction::Portable => {}
        }
        Ok(value)
    }
}

/// The upper bound on a count that an interaction's `max-choices`,
/// `max-associations`, or `max-plays`, or a choice's `match-max`, sets: 0
/// sets no limit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Limit(u64);

impl Limit {
    /// The limit an attribute of `most` gives.
    pub(crate) const fn of(most: u64) -> Self {
        Self(most)
    }

    /// Whether `count` of the things is within the limit.
    pub(crate) fn admits(self, count: usize) -> bool {
        self.0 == 0 || u64::try_from(count).is_ok_and(|count| count <= self.0)
    }

    /// The attribute the limit was given by, 0 for none.
    pub(crate) const fn most(self) -> u64 {
        self.0
    }
}

/// Why a response is not one its interaction can produce. A number a
/// variant holds is the limit the response passes, as its interaction's
/// attribute gives it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InvalidResponse {
    /// It names this choice, which the interaction does not offer.
    NotAChoice(Identifier),
    /// It selects this choice more than once.
    RepeatedChoice(Identifier),
    /// It selects more choices than `max-choices`.
    TooManyChoices(u64),
    /// Its strings pass `max-strings`.
    TooManyStrings(u64),
    /// It is a record without a `stringValue`.
    NoStringValue,
    /// It is a record holding this field, which the interaction does not
    /// derive from its `stringValue`, or another value than it derives
    /// (interpretation INT-039).
    RecordField(Identifier),
    /// It holds a number a candidate cannot have typed: an infinity or NaN,
    /// or another than the one the string its interaction captures in its
    /// `string-identifier` variable reads as (interpretation INT-039).
    UntypedNumber,
    /// It holds this pair, which joins no source of the interaction to a
    /// target, such as a choice of a match interaction's first set to one of
    /// its second, or no two choices of an associate interaction.
    UnknownAssociation(Pair),
    /// It holds this pair, whose choices the match group of one of them
    /// excludes.
    ExcludedAssociation(Pair),
    /// It holds this pair twice, and the interaction makes each pair once.
    RepeatedAssociation(Pair),
    /// It puts a choice in more pairs than its `match-max`, or a gap holds
    /// more than one choice.
    OverusedChoice {
        /// The choice.
        choice: Identifier,
        /// The number of pairs it may be in.
        allowed: u64,
    },
    /// Its pairs pass `max-associations`.
    TooManyAssociations(u64),
    /// Its points pass the `max-choices` of a select point or position
    /// object interaction.
    TooManyPoints(u64),
    /// It lies outside the bounds of its slider.
    OutsideBounds,
    /// It lies off the steps of its slider.
    OffStep,
    /// It is a file of this media type, which the interaction does not
    /// accept.
    MediaType(MimeType),
    /// It is given to a media interaction, whose response counts the plays
    /// of its media, and which only playing it sets.
    PlayCount,
    /// It is given to an end-attempt interaction, whose response only
    /// ending an attempt sets.
    EndAttempt,
}

impl fmt::Display for InvalidResponse {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            InvalidResponse::NotAChoice(choice) => {
                write!(f, "names {choice}, which its interaction does not offer")
            }
            InvalidResponse::RepeatedChoice(choice) => {
                write!(f, "selects {choice} more than once")
            }
            InvalidResponse::TooManyChoices(allowed) => {
                write!(f, "selects more than the {allowed} choices allowed")
            }
            InvalidResponse::TooManyStrings(allowed) => {
                write!(f, "holds more than the {allowed} strings allowed")
            }
            InvalidResponse::NoStringValue => f.write_str("is a record without a stringValue"),
            InvalidResponse::RecordField(field) => write!(
                f,
                "holds a value of the field {field} that its interaction does not derive"
            ),
            InvalidResponse::UntypedNumber => {
                f.write_str("holds a number other than the candidate can have typed")
            }
            InvalidResponse::UnknownAssociation(pair) => write!(
                f,
                "holds the pair {} {}, which its interaction does not make",
                pair.first, pair.second
            ),
            InvalidResponse::ExcludedAssociation(pair) => write!(
                f,
                "holds the pair {} {}, which a match group excludes",
                pair.first, pair.second
            ),
            InvalidResponse::RepeatedAssociation(pair) => write!(
                f,
                "holds the pair {} {} more than once",
                pair.first, pair.second
            ),
            InvalidResponse::OverusedChoice { choice, allowed } => {
                write!(f, "puts {choice} in more than its {allowed} pairs")
            }
            InvalidResponse::TooManyAssociations(allowed) => {
                write!(f, "holds more than the {allowed} pairs allowed")
            }
            InvalidResponse::TooManyPoints(allowed) => {
                write!(f, "holds more than the {allowed} points allowed")
            }
            InvalidResponse::OutsideBounds => f.write_str("lies outside the bounds of its slider"),
            InvalidResponse::OffStep => f.write_str("lies off the steps of its slider"),
            InvalidResponse::MediaType(media_type) => write!(
                f,
                "is a file of type {media_type}, which its interaction does not accept"
            ),
            InvalidResponse::PlayCount => {
                f.write_str("counts the plays of its media, which only playing it sets")
            }
            InvalidResponse::EndAttempt => {
                f.write_str("is set only by ending an attempt through its interaction")
            }
        }
    }
}

/// The interactions of `item`, by each response variable it binds, or the
/// first element of its body, in document order, that this runtime does
/// not run, or the first variable two interactions bind.
pub(crate) fn interactions(
    item: &AssessmentItem,
    images: &ItemImages,
) -> Result<BTreeMap<Identifier, Interaction>, ItemSupportError> {
    let mut found = BTreeMap::new();
    let mut failure = None;
    if let Some(body) = &item.item_body {
        body.visit(|part| {
            if failure.is_some() {
                return;
            }
            match interaction(part, images) {
                Ok(Some(bound)) => {
                    for (response, interaction) in
                        std::iter::once(bound).chain(string_binding(part))
                    {
                        if found.insert(response.clone(), interaction).is_some() {
                            failure = Some(ItemSupportError::SharedBinding(response.clone()));
                        }
                    }
                }
                Ok(None) => {}
                Err(unsupported) => failure = Some(unsupported),
            }
        });
    }
    match failure {
        Some(failure) => Err(failure),
        None => Ok(found),
    }
}

/// An interaction of the model, bound to a response variable.
trait Bound {
    /// The response variable the interaction is bound to, and the responses
    /// it can produce.
    fn bound(&self) -> (&Identifier, Interaction);
}

/// The interaction `part` is, with the response variable it is bound to;
/// `None` for a part that is no interaction and that this runtime runs; or
/// why this runtime does not run the part.
fn interaction<'p>(
    part: BodyPart<'p>,
    images: &ItemImages,
) -> Result<Option<(&'p Identifier, Interaction)>, ItemSupportError> {
    let unsupported = |element| Err(ItemSupportError::Construct(element));
    Ok(Some(match part {
        BodyPart::AssociateInteraction(interaction) => interaction.bound(),
        BodyPart::ChoiceInteraction(interaction) => interaction.bound(),
        BodyPart::DrawingInteraction(interaction) => FileUpload::drawing(interaction, images)?,
        BodyPart::EndAttemptInteraction(interaction) => interaction.bound(),
        BodyPart::ExtendedTextInteraction(interaction) => interaction.bound(),
        BodyPart::GapMatchInteraction(interaction) => interaction.bound(),
        BodyPart::GraphicAssociateInteraction(interaction) => interaction.bound(),
        BodyPart::GraphicGapMatchInteraction(interaction) => interaction.bound(),
        BodyPart::GraphicOrderInteraction(interaction) => interaction.bound(),
        BodyPart::HotspotInteraction(interaction) => interaction.bound(),
        BodyPart::HottextInteraction(interaction) => interaction.bound(),
        BodyPart::InlineChoiceInteraction(interaction) => interaction.bound(),
        BodyPart::MatchInteraction(interaction) => interaction.bound(),
        BodyPart::MediaInteraction(interaction) => interaction.bound(),
        BodyPart::OrderInteraction(interaction) => interaction.bound(),
        BodyPart::PortableCustomInteraction(interaction) => interaction.bound(),
        BodyPart::PositionObjectInteraction(interaction) => interaction.bound(),
        BodyPart::SelectPointInteraction(interaction) => interaction.bound(),
        BodyPart::SliderInteraction(interaction) => Slider::bound(interaction)?,
        BodyPart::TextEntryInteraction(interaction) => interaction.bound(),
        BodyPart::UploadInteraction(interaction) => interaction.bound(),
        BodyPart::CustomInteraction(_) => return unsupported("qti-custom-interaction"),
        BodyPart::RubricBlock(_)
        | BodyPart::FeedbackBlock(_)
        | BodyPart::FeedbackInline(_)
        | BodyPart::PrintedVariable(_)
        | BodyPart::TemplateBlock(_)
        | BodyPart::TemplateInline(_)
        | BodyPart::AssociableHotspot(_)
        | BodyPart::Gap(_)
        | BodyPart::GapImg(_)
        | BodyPart::GapText(_)
        | BodyPart::HotspotChoice(_)
        | BodyPart::Hottext(_)
        | BodyPart::InlineChoice(_)
        | BodyPart::SimpleAssociableChoice(_)
        | BodyPart::SimpleChoice(_)
        | BodyPart::Audio(_)
        | BodyPart::Object(_)
        | BodyPart::Video(_)
        | BodyPart::Source(_)
        | BodyPart::Track(_)
        | BodyPart::InteractionModules(_)
        | BodyPart::FileHref(_)
        | BodyPart::PositionObjectStage(_)
        | BodyPart::Img(_)
        | BodyPart::Prompt(_)
        | BodyPart::Label(_)
        | BodyPart::TestRubricBlock(_)
        | BodyPart::CatalogInfo(_)
        | BodyPart::Card(_)
        | BodyPart::Include(_)
        | BodyPart::Html(_)
        | BodyPart::Math(_)
        | BodyPart::Ssml(_)
        | BodyPart::ExtensionElement(_)
        | BodyPart::Stylesheet(_) => return Ok(None),
    }))
}

/// The interactions of an item with `declarations` whose body is `body`.
#[cfg(test)]
fn interactions_of(declarations: &str, body: &str) -> BTreeMap<Identifier, Interaction> {
    let item = AssessmentItem::read(&format!(
        r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="i" title="t" time-dependent="false">{declarations}<qti-item-body>{body}</qti-item-body></qti-assessment-item>"#
    ))
    .expect("the item reads");
    interactions(&item, &ItemImages::new()).expect("the runtime runs the interactions")
}

/// Whether `interaction` takes `value` as a response.
#[cfg(test)]
fn checked(interaction: &Interaction, value: &VariableValue) -> Result<(), InvalidResponse> {
    interaction.validate(value.clone()).map(drop)
}
