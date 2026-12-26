//! What pages, score reports, and exports call an outcome: the
//! `interpretation` its test declares, which in an imported test has any
//! length (`specs/platform/results` "Length of an outcome's label").

use provatia_kernel_client::OutcomeDescription;

/// The most characters of a label: those of the title of a section, the
/// longest that a test assembled here gives an outcome, and of which the one
/// page of a score report holds as many as a candidate reads.
const MAX_CHARACTERS: usize = 200;

/// The label its test gives `outcome`, if it gives one.
pub(crate) fn label_of(outcome: &OutcomeDescription) -> Option<String> {
    outcome.interpretation.as_deref().map(shortened)
}

/// `label`, or its beginning and an ellipsis when it is longer than a label
/// may be.
pub(crate) fn shortened(label: &str) -> String {
    if label.chars().nth(MAX_CHARACTERS).is_none() {
        return label.to_owned();
    }
    let beginning: String = label.chars().take(MAX_CHARACTERS - 1).collect();
    format!("{}…", beginning.trim_end())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_label_longer_than_200_characters_is_its_beginning_and_an_ellipsis() {
        let longest = "é".repeat(200);
        assert_eq!(shortened(&longest), longest);
        assert_eq!(
            shortened(&format!("{longest}é")),
            format!("{}…", "é".repeat(199))
        );
    }
}
