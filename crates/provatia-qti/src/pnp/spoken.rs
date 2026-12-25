//! The support `spoken`: how content is spoken.

use super::support::AccessMode;
use super::vocabulary::{Extensible, LinkIndication, ReadingType, RestrictionType, TypingEcho};
use super::{choice, unordered};
use crate::diagnostics::excerpt;
use crate::element::read::{Children, Read, Reporter};
use crate::element::{ChildField, element};
use crate::simple_types::Lexical;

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

element!(Spoken = "spoken" [] { replaces, settings });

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

choice!(SpokenSetting {
    ReadingType(reading) = "reading-type",
    RestrictionType(restriction) = "restriction-type",
    SpeechRate(rate) = "speech-rate",
    Pitch(pitch) = "pitch",
    Volume(volume) = "volume",
    LinkIndication(link) = "link-indication",
    TypingEcho(echo) = "typing-echo",
});

impl ChildField for Vec<SpokenSetting> {
    fn read_from(reporter: &mut Reporter, children: &mut Children<'_>) -> Read<Self> {
        let repeatable = &["restriction-type"];
        let required = &["reading-type", "link-indication", "typing-echo"];
        unordered(
            reporter,
            children,
            repeatable,
            required,
            |reporter, child| {
                let read = SpokenSetting::read(reporter, child)?;
                // The type of `volume` admits numbers no greater than 1. XML
                // Schema orders NaN with no other value, so NaN fails the bound
                // too.
                if let Ok(SpokenSetting::Volume(Some(volume))) = &read
                    && (volume.value().is_nan() || *volume.value() > 1.0)
                {
                    return Some(reporter.reject(
                        child.position,
                        format!(
                            "{} is \"{}\"; expected a number no greater than 1",
                            child.qualified,
                            excerpt(&volume.to_string())
                        ),
                    ));
                }
                Some(read)
            },
        )
    }
}
