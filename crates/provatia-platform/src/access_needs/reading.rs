//! What a PNP document states: the access needs, and the names of the rest.

use provatia_qti::pnp::{
    AdditionalTime, EnvironmentDetail, LanguageSupport, Magnification, MagnificationScope,
    NamedSupport, PnpDocument, PnpEntry, ReadingType, SetMember, Spoken, SpokenSetting, Support,
    SupportName, TextAppearance, TextAppearanceSetting,
};
use serde::Serialize;
use utoipa::ToSchema;

use super::{AccessNeeds, MoreTime, Need, SupportNeed};

/// The size of text, in points, for which a `font-size` without a value
/// stands.
const DEFAULT_FONT_SIZE: f64 = 12.0;

/// The least `font-size` that is in points: one below it is a multiple of
/// the default (interpretation INT-103 of the conformance suite).
const LEAST_POINTS: f64 = 6.0;

/// What a PNP document states besides access needs, which the platform
/// keeps in it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, ToSchema)]
pub(crate) struct OtherNeeds {
    /// What it states or names, each by the name of its element, that of a
    /// setting after its support's and a slash, as
    /// `text-appearance/font-color`, and an element of another namespace as
    /// `ext:` and its name.
    pub(crate) stated: Vec<String>,
    /// The supports it prohibits, by the names of their elements.
    pub(crate) prohibited: Vec<String>,
}

/// The access needs the stored PNP document `text` states, and what it
/// states besides; none of either without a document.
///
/// # Panics
///
/// Panics if `text` is no PNP document, which nothing stored is.
pub(crate) fn stated_in(text: Option<&str>) -> (AccessNeeds, OtherNeeds) {
    text.map_or_default(|text| {
        let document = PnpDocument::read(text).expect("a stored PNP document reads");
        (AccessNeeds::read(&document), OtherNeeds::read(&document))
    })
}

impl AccessNeeds {
    /// The access needs `document` states.
    pub(crate) fn read(document: &PnpDocument) -> Self {
        let named = document.named_supports();
        let needs = |supports: &[NamedSupport<'_>]| -> Vec<SupportNeed> {
            Need::ALL
                .into_iter()
                .filter(|need| supports.contains(&NamedSupport::Defined(need.support_name())))
                .filter_map(|need| stated(document, need))
                .collect()
        };
        let active = needs(&named.active);
        let mut offered = needs(&named.offered);
        // One that is on may be turned off as well, so that naming it as an
        // option too says nothing more.
        offered.retain(|need| !active.contains(need));
        Self {
            more_time: more_time(document),
            breaks: document.grants_breaks(),
            interface_languages: document
                .content
                .iter()
                .filter_map(|entry| match entry {
                    PnpEntry::Support(Support::Language(
                        LanguageSupport::LanguageOfInterface,
                        mode,
                    )) => mode.xml_lang.as_str().trim().parse().ok(),
                    _ => None,
                })
                .collect(),
            active,
            offered,
        }
    }

    /// Whether it states `need`.
    fn states(&self, need: Need) -> bool {
        self.active
            .iter()
            .chain(&self.offered)
            .any(|stated| stated.support == need)
    }
}

impl OtherNeeds {
    /// What `document` states besides its access needs.
    pub(crate) fn read(document: &PnpDocument) -> Self {
        let needs = AccessNeeds::read(document);
        let mut others = Self::default();
        for entry in &document.content {
            match entry {
                PnpEntry::Support(support) => others.note_support(support, &needs),
                PnpEntry::Extension(element) => {
                    others.note(SetMember::Extension(element.clone()).to_string());
                }
                PnpEntry::Set(_) => {}
            }
        }
        let named = document.named_supports();
        // The time and the languages are needs, whatever set names them.
        let read = [
            SupportName::AdditionalTestingTime,
            SupportName::Language(LanguageSupport::LanguageOfInterface),
        ]
        .into_iter()
        .chain(
            Need::ALL
                .into_iter()
                .filter(|need| needs.states(*need))
                .map(Need::support_name),
        )
        .map(NamedSupport::Defined)
        .collect::<Vec<_>>();
        for support in named.active.iter().chain(&named.offered) {
            if !read.contains(support) {
                others.note(support.to_string());
            }
        }
        others.prohibited = named.prohibited.iter().map(ToString::to_string).collect();
        others
    }

    /// Names `name` once.
    fn note(&mut self, name: String) {
        if !self.stated.contains(&name) {
            self.stated.push(name);
        }
    }

    /// Names what `support` states beyond `needs`.
    fn note_support(&mut self, support: &Support, needs: &AccessNeeds) {
        let settings: Vec<&str> = match support {
            Support::HazardAvoidance(_) => return self.note("hazard-avoidance".to_owned()),
            Support::Environment(environment) => {
                let details = environment
                    .details
                    .iter()
                    .filter_map(|detail| match detail {
                        EnvironmentDetail::Description(_) => Some("description"),
                        EnvironmentDetail::Medical(_) => Some("medical"),
                        EnvironmentDetail::Software(_) => Some("software"),
                        EnvironmentDetail::Hardware(_) => Some("hardware"),
                        EnvironmentDetail::Breaks(_) => None,
                    });
                for detail in details {
                    self.note(format!("environment/{detail}"));
                }
                return;
            }
            // A prohibited one is named with what the document prohibits.
            Support::AdditionalTestingTime(_)
            | Support::Language(LanguageSupport::LanguageOfInterface, _) => return,
            Support::TextAppearance(appearance) => appearance_settings(appearance),
            Support::Spoken(spoken) => spoken_settings(spoken),
            Support::LineReader(reader) => reader
                .highlight_color
                .iter()
                .map(|_| "highlight-color")
                .collect(),
            Support::InvertDisplayPolarity(polarity) => [
                polarity.foreground.as_ref().map(|_| "foreground"),
                polarity.background.as_ref().map(|_| "background"),
            ]
            .into_iter()
            .flatten()
            .collect(),
            _ => Vec::new(),
        };
        let Some(name) = support.name() else { return };
        let is_read = Need::ALL
            .into_iter()
            .any(|need| need.support_name() == name && needs.states(need));
        if !is_read && settings.is_empty() {
            self.note(name.token().to_owned());
        }
        for setting in settings {
            self.note(format!("{}/{setting}", name.token()));
        }
    }
}

/// The additional testing time `document` gives.
fn more_time(document: &PnpDocument) -> Option<MoreTime> {
    // What is stored was checked, so that a time the kernel would refuse is
    // read as none only from a document no record holds.
    AdditionalTime::declared(document)
        .ok()
        .flatten()
        .map(|time| match time {
            AdditionalTime::Multiplier(multiplier) => MoreTime::Multiplier {
                multiplier: multiplier.factor(),
            },
            AdditionalTime::Minutes(minutes) => MoreTime::Minutes { minutes },
            AdditionalTime::Unlimited => MoreTime::Unlimited,
        })
}

/// `need` as `document` gives its setting, or `None` where the player does
/// nothing without the setting it lacks.
fn stated(document: &PnpDocument, need: Need) -> Option<SupportNeed> {
    let support = document.content.iter().find_map(|entry| match entry {
        PnpEntry::Support(support) if support.name() == Some(need.support_name()) => Some(support),
        _ => None,
    });
    let bare = SupportNeed::of(need);
    match need {
        Need::TextAppearance => {
            let Some(Support::TextAppearance(appearance)) = support else {
                return None;
            };
            font_size(appearance).map(|size| SupportNeed {
                font_size: Some(size),
                ..bare
            })
        }
        Need::Magnification => match support {
            Some(Support::Magnification(Magnification {
                scope: MagnificationScope::AllContent(zoom),
                ..
            })) => zoom
                .zoom_amount
                .as_ref()
                .map(|amount| *amount.value())
                .filter(|amount| amount.is_finite() && *amount > 0.0)
                .map(|amount| SupportNeed {
                    zoom: Some(amount),
                    ..bare
                }),
            _ => None,
        },
        Need::Spoken => match support {
            Some(Support::Spoken(spoken)) if is_read_aloud(spoken) => Some(bare),
            _ => None,
        },
        Need::ScreenReader => match support {
            Some(Support::Spoken(spoken)) if is_read_aloud(spoken) => None,
            _ => Some(bare),
        },
        Need::KeywordTranslation | Need::SignLanguage => match support {
            Some(Support::Language(_, mode)) => {
                let language = mode.xml_lang.as_str().trim().parse().ok()?;
                Some(SupportNeed {
                    language: Some(language),
                    ..bare
                })
            }
            _ => None,
        },
        _ => Some(bare),
    }
}

/// The size, in points, of text whose `font-size` is `size`, to a
/// thousandth, as binary arithmetic makes the last digits inexact.
fn points(size: f64) -> f64 {
    if size < LEAST_POINTS {
        (size * DEFAULT_FONT_SIZE * 1000.0).round() / 1000.0
    } else {
        size
    }
}

/// The `font-size` that shows text at `points`.
pub(super) fn font_size_of(points: f64) -> f64 {
    if points < LEAST_POINTS {
        points / DEFAULT_FONT_SIZE
    } else {
        points
    }
}

/// The size of text `appearance` gives, in points, unless nothing could be
/// read at it.
fn font_size(appearance: &TextAppearance) -> Option<f64> {
    appearance
        .settings
        .iter()
        .find_map(|setting| match setting {
            TextAppearanceSetting::FontSize(size) => Some(
                size.as_ref()
                    .map_or(DEFAULT_FONT_SIZE, |size| points(*size.value())),
            ),
            _ => None,
        })
        .filter(|size| size.is_finite() && *size > 0.0)
}

/// Whether the player reads aloud by `spoken`, and not the candidate's own
/// screen reader.
fn is_read_aloud(spoken: &Spoken) -> bool {
    spoken.settings.iter().any(|setting| {
        matches!(
            setting,
            SpokenSetting::ReadingType(Some(ReadingType::ComputerReadAloud))
        )
    })
}

/// The settings of `appearance` but the size of the text.
fn appearance_settings(appearance: &TextAppearance) -> Vec<&'static str> {
    appearance
        .settings
        .iter()
        .filter_map(|setting| match setting {
            TextAppearanceSetting::FontSize(_) => None,
            TextAppearanceSetting::BackgroundColor(_) => Some("background-color"),
            TextAppearanceSetting::FontColor(_) => Some("font-color"),
            TextAppearanceSetting::FontFace(_) => Some("font-face"),
            TextAppearanceSetting::LineSpacing(_) => Some("line-spacing"),
            TextAppearanceSetting::LineHeight(_) => Some("line-height"),
            TextAppearanceSetting::LetterSpacing(_) => Some("letter-spacing"),
            TextAppearanceSetting::UniformFontSizing => Some("uniform-font-sizing"),
            TextAppearanceSetting::WordSpacing(_) => Some("word-spacing"),
            TextAppearanceSetting::WordWrapping => Some("word-wrapping"),
        })
        .collect()
}

/// The settings of `spoken` with a value of their own; the profile requires
/// an indication of links and an echo of typing, `none` where there is none.
fn spoken_settings(spoken: &Spoken) -> Vec<&'static str> {
    use provatia_qti::pnp::{LinkIndication, TypingEcho};
    spoken
        .settings
        .iter()
        .filter_map(|setting| match setting {
            SpokenSetting::RestrictionType(Some(_)) => Some("restriction-type"),
            SpokenSetting::SpeechRate(Some(_)) => Some("speech-rate"),
            SpokenSetting::Pitch(Some(_)) => Some("pitch"),
            SpokenSetting::Volume(Some(_)) => Some("volume"),
            SpokenSetting::LinkIndication(link) if *link != LinkIndication::None => {
                Some("link-indication")
            }
            SpokenSetting::TypingEcho(echo) if *echo != TypingEcho::None => Some("typing-echo"),
            _ => None,
        })
        .collect()
}
