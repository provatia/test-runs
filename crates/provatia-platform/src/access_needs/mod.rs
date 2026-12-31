//! The access needs a PNP document states, as a person states them: read
//! from the document of a candidate record or of the supports an examination
//! offers, and written into it (`specs/platform/candidates` "Access needs of
//! a candidate record").
//!
//! The document is what is stored and sent. Only what the kernel or the
//! player acts on in an attempt of the platform is an access need; the rest
//! of a document is named, and stays in it.

mod reading;
mod requests;
mod writing;

use provatia_qti::Language;
use provatia_qti::pnp::{LanguageSupport, OnScreenTool, SimpleSupport, SupportName};
use serde::Serialize;
use utoipa::ToSchema;

pub(crate) use reading::{OtherNeeds, stated_in};
pub(crate) use requests::{UpdateAccessNeeds, changed, offered, read_change};

provatia_api::named_values! {
    /// A support the player gives in an attempt of the platform, by the name
    /// of its element in a PNP document, or, of the two that `spoken` is, the
    /// second by the name of its reading type.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
    pub(crate) enum Need(
        "a support the player gives",
        "A support the player gives a candidate, by the name of its element in a PNP document, and \
         `screen-reader`, another reading type of `spoken`, by the name of that."
    ) {
        /// Text of another size.
        TextAppearance = "text-appearance",
        /// Everything larger, pictures included.
        Magnification = "magnification",
        /// The theme of high contrast.
        HighContrast = "high-contrast",
        /// Light text on a dark ground.
        InvertDisplayPolarity = "invert-display-polarity",
        /// Reading aloud by the browser's speech.
        Spoken = "spoken",
        /// The candidate's own screen reader, for which recordings that would
        /// start by themselves wait until the candidate plays them.
        ScreenReader = "screen-reader",
        /// A band over the line being read.
        LineReader = "line-reader",
        /// One column at every width.
        LayoutSingleColumn = "layout-single-column",
        /// Choices hidden until each is uncovered.
        AnswerMasking = "answer-masking",
        /// Explanations of words, where a question holds them.
        Glossary = "glossary-on-screen",
        /// Translations of words, where a question holds them.
        KeywordTranslation = "keyword-translation",
        /// The captions of a video, where it has them.
        Captions = "captions",
        /// The transcript of a sound or a video, where a question holds it.
        Transcript = "transcript",
        /// Sign language, where a question holds it.
        SignLanguage = "sign-language",
        /// The browser's checking of spelling.
        SpellChecker = "spell-checker-on-screen",
        /// Notes on highlighted text.
        NoteTaking = "note-taking-on-screen",
    }
}

impl Need {
    /// The name of its element in a PNP document, which holds one of the needs
    /// that share a name.
    const fn support_name(self) -> SupportName {
        match self {
            Self::TextAppearance => SupportName::TextAppearance,
            Self::Magnification => SupportName::Magnification,
            Self::HighContrast => SupportName::Simple(SimpleSupport::HighContrast),
            Self::InvertDisplayPolarity => SupportName::InvertDisplayPolarity,
            Self::Spoken | Self::ScreenReader => SupportName::Spoken,
            Self::LineReader => SupportName::LineReader,
            Self::LayoutSingleColumn => SupportName::Simple(SimpleSupport::LayoutSingleColumn),
            Self::AnswerMasking => SupportName::Simple(SimpleSupport::AnswerMasking),
            Self::Glossary => SupportName::OnScreenTool(OnScreenTool::Glossary),
            Self::KeywordTranslation => SupportName::Language(LanguageSupport::KeywordTranslation),
            Self::Captions => SupportName::Simple(SimpleSupport::Captions),
            Self::Transcript => SupportName::Simple(SimpleSupport::Transcript),
            Self::SignLanguage => SupportName::Language(LanguageSupport::SignLanguage),
            Self::SpellChecker => SupportName::OnScreenTool(OnScreenTool::SpellChecker),
            Self::NoteTaking => SupportName::OnScreenTool(OnScreenTool::NoteTaking),
        }
    }
}

/// A support, with the one setting it takes, if it takes one.
#[derive(Debug, Clone, PartialEq, Serialize, ToSchema)]
pub(crate) struct SupportNeed {
    /// The support.
    pub(crate) support: Need,
    /// Of `text-appearance`, the size of the text in points, where 12 is the
    /// size without it.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false, exclusive_minimum = 0)]
    pub(crate) font_size: Option<f64>,
    /// Of `magnification`, how many times as large everything is.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false, exclusive_minimum = 0)]
    pub(crate) zoom: Option<f64>,
    /// Of `keyword-translation` and `sign-language`, the language, as a
    /// BCP 47 tag.
    #[serde(
        skip_serializing_if = "Option::is_none",
        serialize_with = "optional_tag"
    )]
    #[schema(value_type = String, required = false, nullable = false)]
    pub(crate) language: Option<Language>,
}

impl SupportNeed {
    /// `support` without a setting.
    pub(crate) const fn of(support: Need) -> Self {
        Self {
            support,
            font_size: None,
            zoom: None,
            language: None,
        }
    }
}

/// The testing time a candidate has beyond that of others, which every
/// maximum time of a test takes.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, ToSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(crate) enum MoreTime {
    /// Each maximum time is multiplied.
    Multiplier {
        /// By how much, from 1.
        #[schema(minimum = 1)]
        multiplier: f64,
    },
    /// Minutes are added to each maximum time.
    Minutes {
        /// How many.
        minutes: u32,
    },
    /// No maximum time applies.
    Unlimited,
}

/// What a candidate needs in an attempt.
#[derive(Debug, Clone, Default, PartialEq, Serialize, ToSchema)]
pub(crate) struct AccessNeeds {
    /// The additional testing time, absent for none.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    pub(crate) more_time: Option<MoreTime>,
    /// Whether the candidate may take breaks, for as long as the
    /// `break_minutes` of the examination allow.
    pub(crate) breaks: bool,
    /// The languages of the interface, as BCP 47 tags, the first the player
    /// has being the one it shows. A change states at most 20, and a PNP
    /// document may name more.
    #[serde(serialize_with = "tags")]
    #[schema(value_type = Vec<String>)]
    pub(crate) interface_languages: Vec<Language>,
    /// The supports that are on from the start, none of them among those
    /// offered.
    pub(crate) active: Vec<SupportNeed>,
    /// The supports the candidate may turn on.
    pub(crate) offered: Vec<SupportNeed>,
}

/// Writes `languages` as their tags.
fn tags<S: serde::Serializer>(languages: &[Language], serializer: S) -> Result<S::Ok, S::Error> {
    serializer.collect_seq(languages.iter().map(Language::as_str))
}

/// Writes `language` as its tag.
#[expect(clippy::ref_option, reason = "serde gives a field by reference")]
fn optional_tag<S: serde::Serializer>(
    language: &Option<Language>,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    language
        .as_ref()
        .map(Language::as_str)
        .serialize(serializer)
}

#[cfg(test)]
mod tests {
    use provatia_qti::pnp::PnpDocument;

    use super::*;

    /// A PNP document of `content`.
    fn pnp(content: &str) -> String {
        format!(
            r#"<access-for-all-pnp xmlns="http://www.imsglobal.org/xsd/qti/qtiv3p0/imsafa3p0pnp_v1p0">{content}</access-for-all-pnp>"#
        )
    }

    /// What the document `text` states, as needs and as the rest.
    fn read(text: &str) -> (AccessNeeds, OtherNeeds) {
        let document = PnpDocument::read(text).expect("a PNP document");
        (AccessNeeds::read(&document), OtherNeeds::read(&document))
    }

    /// Text of `points`.
    fn text(points: f64) -> SupportNeed {
        SupportNeed {
            font_size: Some(points),
            ..SupportNeed::of(Need::TextAppearance)
        }
    }

    /// `need` with the setting it takes.
    fn with_setting(need: Need) -> SupportNeed {
        match need {
            Need::TextAppearance => text(24.0),
            Need::Magnification => SupportNeed {
                zoom: Some(1.5),
                ..SupportNeed::of(need)
            },
            Need::KeywordTranslation | Need::SignLanguage => SupportNeed {
                language: Some("ja".parse().expect("a language")),
                ..SupportNeed::of(need)
            },
            _ => SupportNeed::of(need),
        }
    }

    /// Every need with the setting it takes, `spoken` being that of the two
    /// needs which share its element: the first eight on, the others offered.
    fn all(spoken: Need) -> (Vec<SupportNeed>, Vec<SupportNeed>) {
        let mut active: Vec<SupportNeed> = Need::ALL
            .into_iter()
            .filter(|need| need.support_name() != SupportName::Spoken || *need == spoken)
            .map(with_setting)
            .collect();
        let offered = active.split_off(8);
        (active, offered)
    }

    #[test]
    fn every_need_is_read_as_it_was_written() {
        for time in [
            None,
            Some(MoreTime::Multiplier { multiplier: 1.25 }),
            Some(MoreTime::Minutes { minutes: 15 }),
            Some(MoreTime::Unlimited),
        ] {
            let (active, offered) = all(Need::Spoken);
            let needs = AccessNeeds {
                more_time: time,
                breaks: true,
                interface_languages: vec!["id".parse().expect("a language")],
                active,
                offered,
            };
            let written = needs.written_into(None).expect("a document");
            assert_eq!(read(&written), (needs, OtherNeeds::default()), "{written}");
        }
    }

    /// `platform/candidates#Screen reader in the place of reading aloud`
    #[test]
    fn a_screen_reader_and_reading_aloud_take_each_others_place() {
        let given = |need: Need| {
            let (active, offered) = all(need);
            AccessNeeds {
                active,
                offered,
                ..AccessNeeds::default()
            }
        };
        let mut held = pnp("<spoken><reading-type/><speech-rate>120</speech-rate>\
             <link-indication>none</link-indication><typing-echo>none</typing-echo></spoken>\
             <activate-at-initialization-set><spoken/></activate-at-initialization-set>");
        assert_eq!(
            read(&held).0.active,
            [SupportNeed::of(Need::ScreenReader)],
            "the default of the reading type"
        );
        for need in [Need::Spoken, Need::ScreenReader, Need::Spoken] {
            held = given(need).written_into(Some(&held)).expect("a document");
            assert_eq!(read(&held).0, given(need), "{held}");
            assert_eq!(held.matches("<spoken>").count(), 1, "{held}");
        }
        // Named without its element, it has the default too.
        let named = pnp("<activate-as-option-set><spoken/></activate-as-option-set>");
        let (needs, others) = read(&named);
        assert_eq!(needs.offered, [SupportNeed::of(Need::ScreenReader)]);
        assert_eq!(others, OtherNeeds::default());
    }

    /// The sizes of the QTI 3 Best Practices and Implementation Guide, and
    /// one that only a multiple of the default states.
    #[test]
    fn a_size_of_text_is_in_points_however_a_document_states_it() {
        for (size, points) in [("1.6", 19.2), ("18", 18.0), ("6", 6.0)] {
            let held = pnp(&format!(
                "<text-appearance><font-size>{size}</font-size></text-appearance>"
            ));
            assert_eq!(read(&held).0.active, [text(points)], "{size}");
        }
        let small = AccessNeeds {
            active: vec![text(5.0)],
            ..AccessNeeds::default()
        };
        let written = small.written_into(None).expect("a document");
        assert_eq!(read(&written).0, small, "{written}");
    }

    /// `platform/candidates#Document from elsewhere changed`
    #[test]
    fn what_is_no_need_stays_and_is_named_without_its_value() {
        let held = pnp(
            "<text-appearance><font-color>#FFFF00</font-color><font-size>18</font-size></text-appearance>\
             <environment><medical>insulin pump</medical></environment>\
             <activate-at-initialization-set><text-appearance/></activate-at-initialization-set>\
             <prohibit-set><captions/></prohibit-set>",
        );
        let (mut needs, others) = read(&held);
        assert_eq!(needs.active, [text(18.0)]);
        assert_eq!(
            others.stated,
            ["text-appearance/font-color", "environment/medical"]
        );
        assert_eq!(others.prohibited, ["captions"]);

        needs.active = vec![text(24.0)];
        let written = needs.written_into(Some(&held)).expect("a document");
        assert_eq!(read(&written), (needs, others));
        assert!(
            written.contains("#FFFF00") && written.contains("insulin pump"),
            "{written}"
        );
    }

    /// `platform/candidates#Needs unchanged`
    #[test]
    fn a_document_that_states_the_needs_already_stays_as_written() {
        let held = pnp(
            "<!-- by hand -->\n<line-reader highlight-color=\"#FF0\"/><captions/>\
             <activate-as-option-set><line-reader/><captions/></activate-as-option-set>",
        );
        let (mut needs, _) = read(&held);
        needs.offered.reverse();
        assert_eq!(needs.written_into(Some(&held)), Some(held));
    }

    /// `platform/candidates#Last need removed`
    #[test]
    fn a_document_left_without_a_statement_is_none() {
        let every = AccessNeeds {
            more_time: Some(MoreTime::Unlimited),
            breaks: true,
            interface_languages: vec!["en".parse().expect("a language")],
            active: all(Need::ScreenReader).0,
            offered: all(Need::ScreenReader).1,
        }
        .written_into(None);
        assert_eq!(AccessNeeds::default().written_into(every.as_deref()), None);
        assert_eq!(AccessNeeds::default().written_into(None), None);
    }

    #[test]
    fn a_support_turned_from_on_to_offered_keeps_its_other_settings() {
        let held = pnp(
            "<spoken><reading-type>computer-read-aloud</reading-type><speech-rate>120</speech-rate>\
             <link-indication>none</link-indication><typing-echo>none</typing-echo></spoken>\
             <activate-at-initialization-set><spoken/></activate-at-initialization-set>",
        );
        let (mut needs, others) = read(&held);
        assert_eq!(others.stated, ["spoken/speech-rate"]);
        needs.offered = std::mem::take(&mut needs.active);
        let written = needs.written_into(Some(&held)).expect("a document");
        assert_eq!(read(&written), (needs, others));
    }

    #[test]
    fn a_need_stated_is_prohibited_no_longer() {
        let held = pnp(
            "<additional-testing-time><fixed-minutes>5</fixed-minutes></additional-testing-time>\
             <prohibit-set><additional-testing-time/><captions/></prohibit-set>",
        );
        let (none, others) = read(&held);
        assert_eq!(none, AccessNeeds::default());
        assert_eq!(others.prohibited, ["additional-testing-time", "captions"]);
        let needs = AccessNeeds {
            more_time: Some(MoreTime::Minutes { minutes: 5 }),
            active: vec![SupportNeed::of(Need::Captions)],
            ..none
        };
        let written = needs.written_into(Some(&held)).expect("a document");
        assert_eq!(read(&written), (needs, OtherNeeds::default()));
    }

    #[test]
    fn a_support_assigned_in_no_support_set_is_on_and_goes_with_its_need() {
        let held = pnp(
            "<answer-masking/><language-of-interface xml:lang=\"id\"/><line-reader/>\
             <activate-as-option-set><line-reader/></activate-as-option-set>",
        );
        let (mut needs, others) = read(&held);
        assert_eq!(needs.active, [SupportNeed::of(Need::AnswerMasking)]);
        assert_eq!(needs.offered, [SupportNeed::of(Need::LineReader)]);
        assert_eq!(others, OtherNeeds::default());

        needs.offered = std::mem::take(&mut needs.active);
        let written = needs.written_into(Some(&held)).expect("a document");
        assert_eq!(read(&written), (needs, OtherNeeds::default()));
        assert_eq!(AccessNeeds::default().written_into(Some(&written)), None);
    }

    #[test]
    fn a_support_the_player_does_nothing_with_is_no_need() {
        let (needs, others) = read(&pnp(
            "<magnification/><braille><delivery-mode>refreshable</delivery-mode></braille><keyword-emphasis/>\
             <activate-at-initialization-set><magnification/><calculator-on-screen/></activate-at-initialization-set>",
        ));
        assert_eq!(needs, AccessNeeds::default());
        assert_eq!(
            others.stated,
            [
                "magnification",
                "braille",
                "keyword-emphasis",
                "calculator-on-screen"
            ]
        );
    }
}
