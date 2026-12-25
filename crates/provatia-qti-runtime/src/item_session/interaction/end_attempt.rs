//! The end-attempt interaction, through which the candidate ends an
//! attempt, such as to ask for a hint.

use provatia_qti::Identifier;
use provatia_qti::content::EndAttemptInteraction;

use super::{Bound, Interaction};

/// A control that ends the attempt and sets its response variable to true;
/// any other end of the attempt sets the variable to false (QTI 3.0.1
/// information model, section 5.45). Only ending the attempt sets the
/// variable, so a response given otherwise is rejected.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct EndAttempt {
    counts: bool,
}

impl EndAttempt {
    /// Whether an attempt ended through the control counts, as its
    /// `count-attempt` says; absent, it does (interpretation INT-046).
    pub(crate) fn counts(&self) -> bool {
        self.counts
    }
}

impl Bound for EndAttemptInteraction {
    fn bound(&self) -> (&Identifier, Interaction) {
        let end = EndAttempt {
            counts: self
                .count_attempt
                .as_ref()
                .is_none_or(|counts| *counts.value()),
        };
        (&self.response_identifier, Interaction::EndAttempt(end))
    }
}
