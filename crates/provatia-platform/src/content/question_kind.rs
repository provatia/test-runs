//! The kinds by which the questions of the item bank are found, each of some
//! kinds of QTI interaction.

use provatia_qti::InteractionKind;

use super::questions::documents::spoken::RECORDING;

provatia_api::named_values! {
    /// A kind of question, by what a candidate does with it.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum QuestionKind(
        "a kind of question",
        "A kind of question, by the interactions of its item: `choice`; `statements`, a match; `typed`, a text \
         entry; `essay`, an extended text; `spoken`, the portable custom interaction that records an answer; \
         `gaps`, an inline choice or a gap match; `words`, a hot text; `picture`, a hot spot or another \
         interaction on a picture; or `other`."
    ) {
        /// Options to choose from.
        Choice = "choice",
        /// Statements, each put in a column, or pairs.
        Statements = "statements",
        /// A word or a number to type.
        Typed = "typed",
        /// A text to write.
        Essay = "essay",
        /// An answer to record.
        Spoken = "spoken",
        /// Gaps of a text, filled from a list or a bank.
        Gaps = "gaps",
        /// Words of a text to mark.
        Words = "words",
        /// Places on a picture.
        Picture = "picture",
        /// Anything else.
        Other = "other",
    }
}

/// The interactions that the items of a list hold.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Interactions {
    /// One of these.
    Among(Vec<String>),
    /// One beside these.
    Except(Vec<String>),
}

impl QuestionKind {
    /// The kind of an interaction, or `None` for a sound or a video, which
    /// asks nothing.
    fn of(interaction: InteractionKind) -> Option<Self> {
        Some(match interaction {
            InteractionKind::Media => return None,
            InteractionKind::Choice => Self::Choice,
            InteractionKind::Match => Self::Statements,
            InteractionKind::TextEntry => Self::Typed,
            InteractionKind::ExtendedText => Self::Essay,
            InteractionKind::InlineChoice | InteractionKind::GapMatch => Self::Gaps,
            InteractionKind::Hottext => Self::Words,
            InteractionKind::Hotspot
            | InteractionKind::SelectPoint
            | InteractionKind::PositionObject
            | InteractionKind::GraphicAssociate
            | InteractionKind::GraphicGapMatch
            | InteractionKind::GraphicOrder => Self::Picture,
            InteractionKind::Associate
            | InteractionKind::Custom
            | InteractionKind::Drawing
            | InteractionKind::EndAttempt
            | InteractionKind::Order
            | InteractionKind::PortableCustom
            | InteractionKind::Slider
            | InteractionKind::Upload => Self::Other,
        })
    }

    /// Each name that the kernel gives an interaction of a known kind, with
    /// that kind. The interaction that records has one of its own among the
    /// portable custom ones, whose other names no list can hold.
    fn named() -> impl Iterator<Item = (String, Option<Self>)> {
        let recording = format!("{}:{RECORDING}", InteractionKind::PortableCustom.token());
        InteractionKind::ALL
            .iter()
            .filter(|interaction| **interaction != InteractionKind::PortableCustom)
            .map(|interaction| (interaction.token().to_owned(), Self::of(*interaction)))
            .chain([(recording, Some(Self::Spoken))])
    }

    /// The kinds of question that content with `interactions`, by the names
    /// the kernel gives them, asks, each once and in order of first use. A
    /// name that is not known, such as one a later kernel added, is of the
    /// kind `other`.
    #[must_use]
    pub fn of_content(interactions: &[String]) -> Vec<Self> {
        let named: Vec<_> = Self::named().collect();
        let mut kinds = Vec::new();
        for name in interactions {
            let known = named.iter().find(|(known, _)| known == name);
            let kind = known.map_or(Some(Self::Other), |(_, kind)| *kind);
            if let Some(kind) = kind.filter(|kind| !kinds.contains(kind)) {
                kinds.push(kind);
            }
        }
        kinds
    }

    /// The interactions of this kind. Those of `other` cannot all be named,
    /// so they are what the other kinds leave.
    #[must_use]
    pub fn interactions(self) -> Interactions {
        let names = |is_wanted: &dyn Fn(Option<Self>) -> bool| {
            Self::named()
                .filter(|(_, kind)| is_wanted(*kind))
                .map(|(name, _)| name)
                .collect()
        };
        if self == Self::Other {
            Interactions::Except(names(&|kind| kind != Some(Self::Other)))
        } else {
            Interactions::Among(names(&|kind| kind == Some(self)))
        }
    }
}
