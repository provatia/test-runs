//! The QTI views: the roles that content or a variable is for.

use std::fmt;

use super::{FromText, qti_enumeration};
use crate::simple_types;

qti_enumeration! {
    /// A role for which content or a variable is intended.
    View {
        /// The author of the content.
        Author = "author",
        /// The candidate.
        Candidate = "candidate",
        /// A proctor of the assessment.
        Proctor = "proctor",
        /// A scorer.
        Scorer = "scorer",
        /// A constructor of tests.
        TestConstructor = "testConstructor",
        /// A tutor.
        Tutor = "tutor",
    }
}

/// A space-separated list of views, which may be empty.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Views(pub Vec<View>);

impl fmt::Display for Views {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        simple_types::write_list(f, &self.0)
    }
}

impl FromText for Views {
    const EXPECTED: &'static str =
        "a space-separated list of author, candidate, proctor, scorer, testConstructor, and tutor";

    fn from_text(text: &str) -> Option<Self> {
        simple_types::tokens(text)
            .map(View::from_text)
            .collect::<Option<_>>()
            .map(Views)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_list_of_no_view_is_one() {
        assert_eq!(Views::from_text(" "), Some(Views(Vec::new())));
        assert_eq!(Views::from_text("candidate everyone"), None);
    }

    #[test]
    fn the_expected_text_of_a_list_of_views_names_every_view() {
        for view in View::ALL {
            assert!(Views::EXPECTED.contains(view.token()), "{view}");
        }
    }
}
