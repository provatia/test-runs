//! The support `spoken`: how content is spoken.

use super::choice;
use super::support::AccessMode;
use super::vocabulary::{Extensible, LinkIndication, ReadingType, RestrictionType, TypingEcho};
use crate::diagnostics::excerpt;
use crate::element::element;
use crate::element::read::Reporter;
use crate::simple_types::Lexical;
use crate::xml::Element;

/// `spoken`: how content is spoken.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Spoken {
    /// The access modes the support replaces, in the order written.
    pub replaces: Vec<AccessMode>,
    /// The settings, in the order written: one `reading-type`,
    /// `link-indication`, and `typing-echo` each (interpretation INT-008 of
    /// the conformance suite), any number of `restriction-type`, and at
    /// most one of each other.
    pub settings: Vec<SpokenSetting>,
}

element!(Spoken [] { replaces, settings });

/// A setting of `spoken`. A setting whose element the profile gives a
/// default holds `None` when its element is empty, which stands for the
/// default: `screen-reader` for `reading-type`, `unrestricted` for
/// `restriction-type`, 180 for `speech-rate`, and 0.5 for `pitch` and
/// `volume`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SpokenSetting {
    /// `reading-type`: by what material is read aloud.
    ReadingType(Option<ReadingType>),
    /// `restriction-type`: what reading aloud is restricted to.
    RestrictionType(Option<Extensible<RestrictionType>>),
    /// `speech-rate`, in words per minute.
    SpeechRate(Option<Lexical<i64>>),
    /// `pitch`, from 0 for low to 1 for high.
    Pitch(Option<Lexical<f64>>),
    /// `volume`, at most 1, which is full volume.
    Volume(Option<Lexical<f64>>),
    /// `link-indication`: how speech marks a link.
    LinkIndication(LinkIndication),
    /// `typing-echo`: what speech repeats of the candidate's typing.
    TypingEcho(TypingEcho),
}

choice!(each SpokenSetting {
    ReadingType(reading) = "reading-type" #[required],
    RestrictionType(restriction) = "restriction-type" #[repeatable],
    SpeechRate(rate) = "speech-rate",
    Pitch(pitch) = "pitch",
    Volume(volume) = "volume",
    LinkIndication(link) = "link-indication" #[required],
    TypingEcho(echo) = "typing-echo" #[required],
} checked by volume_is_at_most_one);

/// The type of `volume` admits numbers no greater than 1. XML Schema orders
/// NaN with no other value, so NaN fails the bound too.
fn volume_is_at_most_one(reporter: &mut Reporter, child: &Element, setting: &SpokenSetting) {
    if let SpokenSetting::Volume(Some(volume)) = setting
        && (volume.value().is_nan() || *volume.value() > 1.0)
    {
        reporter.report(
            child.position,
            format!(
                "{} is \"{}\"; expected a number no greater than 1",
                child.qualified,
                excerpt(&volume.to_string())
            ),
        );
    }
}
