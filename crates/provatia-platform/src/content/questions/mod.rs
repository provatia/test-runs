//! Questions: items of the item bank as staff write and read them, by a
//! kind, texts, and answers, without the words of QTI
//! (`specs/platform/questions`). The kernel holds a question as its QTI
//! document alone, from which it is read again.

pub mod documents;
pub(crate) mod endpoints;
pub mod files;
pub(crate) mod passages;
pub(crate) mod places;
pub(crate) mod requests;
pub(crate) mod storing;

provatia_api::named_values! {
    /// The kind of a question.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum QuestionKind("a kind of question", "The kind of a question.") {
        /// Options, one of them right, of which a candidate chooses one.
        OneAnswer = "one_answer",
        /// Options, one or more of them right, of which a candidate chooses
        /// as many as they think right.
        SeveralAnswers = "several_answers",
        /// Statements, for each of which a candidate chooses a column, or
        /// which they match with one or several.
        Statements = "statements",
        /// A number or a text that a candidate types.
        Typed = "typed",
        /// A text that a candidate writes and a marker scores.
        Essay = "essay",
        /// An answer that a candidate records and a marker scores.
        Spoken = "spoken",
        /// A text with gaps that a candidate fills.
        Gaps = "gaps",
        /// Words of a text, of which a candidate marks the right ones.
        Words = "words",
        /// Places on a picture, of which a candidate chooses the right ones.
        Places = "places",
        /// Places on a picture, on which a candidate puts words or pictures.
        Labels = "labels",
        /// Parts, each of another kind.
        Parts = "parts",
    }
}
