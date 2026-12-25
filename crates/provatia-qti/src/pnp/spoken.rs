//! The support `spoken`: how content is spoken.

use super::support::{AccessMode, read_access_modes, write_access_modes};
use super::vocabulary::{Extensible, LinkIndication, ReadingType, RestrictionType, TypingEcho};
use super::{defaulted, pnp_local, unordered, write_defaulted, write_value};
use crate::diagnostics::excerpt;
use crate::element::read::{self, Attributes, Children, Read, Reporter};
use crate::element::write::{WriteXml, Writer, WrittenAttributes};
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

impl Spoken {
    pub(super) fn read(reporter: &mut Reporter, element: &Element) -> Read<Self> {
        Attributes::new(element).finish(reporter);
        let mut children = Children::new(reporter, element);
        let replaces = read_access_modes(reporter, element, &mut children);
        let settings = unordered(
            reporter,
            element,
            children,
            &["restriction-type"],
            &["reading-type", "link-indication", "typing-echo"],
            |reporter, child| {
                Some(match pnp_local(&child.name)? {
                    "reading-type" => defaulted(reporter, child).map(SpokenSetting::ReadingType),
                    "restriction-type" => {
                        defaulted(reporter, child).map(SpokenSetting::RestrictionType)
                    }
                    "speech-rate" => defaulted(reporter, child).map(SpokenSetting::SpeechRate),
                    "pitch" => defaulted(reporter, child).map(SpokenSetting::Pitch),
                    "volume" => volume(reporter, child).map(SpokenSetting::Volume),
                    "link-indication" => {
                        read::simple_value(reporter, child).map(SpokenSetting::LinkIndication)
                    }
                    "typing-echo" => {
                        read::simple_value(reporter, child).map(SpokenSetting::TypingEcho)
                    }
                    _ => return None,
                })
            },
        );
        Ok(Self {
            replaces,
            settings: settings?,
        })
    }
}

impl WriteXml for Spoken {
    fn write(&self, writer: &mut Writer) {
        writer.elements("spoken", WrittenAttributes::new(), |writer| {
            write_access_modes(writer, &self.replaces);
            for setting in &self.settings {
                match setting {
                    SpokenSetting::ReadingType(reading) => {
                        write_defaulted(writer, "reading-type", reading.as_ref());
                    }
                    SpokenSetting::RestrictionType(restriction) => {
                        write_defaulted(writer, "restriction-type", restriction.as_ref());
                    }
                    SpokenSetting::SpeechRate(rate) => {
                        write_defaulted(writer, "speech-rate", rate.as_ref());
                    }
                    SpokenSetting::Pitch(pitch) => write_defaulted(writer, "pitch", pitch.as_ref()),
                    SpokenSetting::Volume(volume) => {
                        write_defaulted(writer, "volume", volume.as_ref());
                    }
                    SpokenSetting::LinkIndication(link) => {
                        write_value(writer, "link-indication", link);
                    }
                    SpokenSetting::TypingEcho(echo) => write_value(writer, "typing-echo", echo),
                }
            }
        });
    }
}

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

/// Reads `volume`, whose type admits numbers no greater than 1.
fn volume(reporter: &mut Reporter, element: &Element) -> Read<Option<Lexical<f64>>> {
    let volume: Option<Lexical<f64>> = defaulted(reporter, element)?;
    // XML Schema orders NaN with no other value, so NaN fails the bound too.
    if let Some(volume) = &volume
        && (volume.value().is_nan() || *volume.value() > 1.0)
    {
        return reporter.reject(
            element.position,
            format!(
                "{} is \"{}\"; expected a number no greater than 1",
                element.qualified,
                excerpt(&volume.to_string())
            ),
        );
    }
    Ok(volume)
}
