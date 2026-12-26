//! The feature identifiers of the QTI 3 Conformance Certification Guide, as
//! its Appendix A "QTI 3.0 Feature List" lists them, and what section 3 of
//! the guide requires of each: the tables of section 3.1 by level, read as
//! interpretation INT-024 states, and the table of section 3.3 for Elevated
//! Accessibility certification, read as interpretation INT-058 states. A
//! test compares the table with the guide that `conformance/fetch-sources.sh`
//! fetches.

use std::fmt;

use Requirement::{Advanced, Basic, Elective, ElevatedAccessibility};

/// Each identifier of Appendix A, in its order, with what the guide requires
/// of the feature.
const FEATURES: [(&str, Requirement); 150] = [
    // A.1 QTI Tests
    ("T-1", Advanced),
    ("T-2", Advanced),
    ("T-3", Elective),
    ("T-4", Basic),
    ("T-5", Advanced),
    ("T-6", Elective),
    ("T-7", Basic),
    ("T-8", Elective),
    ("T-9", Advanced),
    ("T-10", Elective),
    ("T-11", Elective),
    ("T-12", Advanced),
    ("T-13", Advanced),
    ("T-14", Basic),
    // A.2 QTI Sections
    ("S-0", Basic),
    ("S-1", Advanced),
    ("S-2", Elective),
    ("S-3", Advanced),
    ("S-4", Advanced),
    ("S-5", Advanced),
    ("S-6", Elective),
    ("S-7", Basic),
    ("S-8", Elective),
    ("S-9", Advanced),
    // A.3 QTI 3.0 Items
    ("I-0", Basic),
    ("I-1", Basic),
    ("I-2", Basic),
    ("I-3", Elective),
    ("I-4", Advanced),
    ("I-5", Elective),
    ("I-6", Elective),
    ("I-7", Basic),
    ("I-8", Basic),
    ("I-9a", Advanced),
    ("I-9b", Basic),
    ("I-10", Elective),
    ("I-11", Advanced),
    ("I-12", Elective),
    ("I-13", Elective),
    ("I-14", Advanced),
    ("I-15", Elective),
    ("I-16", Elective),
    ("I-17", Advanced),
    ("I-18", Advanced),
    ("I-19", Basic),
    ("I-20", Advanced),
    // A.4 QTI 3.0 Interactions
    ("Q-1", Elective),
    ("Q-2", Basic),
    ("Q-3", Elective),
    ("Q-4", Elective),
    ("Q-5", Basic),
    ("Q-6", Advanced),
    ("Q-7", Elective),
    ("Q-8", Advanced),
    ("Q-9", Elective),
    ("Q-10", Advanced),
    ("Q-11", Advanced),
    ("Q-12", Advanced),
    ("Q-13", Advanced),
    ("Q-14", Elective),
    ("Q-15", Elective),
    ("Q-16", Elective),
    ("Q-17", Elective),
    ("Q-18", Elective),
    ("Q-19", Elective),
    ("Q-20", Basic),
    ("Q-21", Elective),
    ("Q-31", Elective),
    ("Q-32", Elective),
    // A.5 QTI 3.0 Accessibility
    ("A-1", Basic),
    ("A-2a", ElevatedAccessibility),
    ("A-2b", Elective),
    ("A-3a", Elective),
    ("A-3b", Elective),
    ("A-4a", Elective),
    ("A-4b", Elective),
    ("A-5", Elective),
    ("A-6", ElevatedAccessibility),
    ("A-7", Elective),
    ("A-8", ElevatedAccessibility),
    ("A-9", ElevatedAccessibility),
    ("A-10a", ElevatedAccessibility),
    ("A-10b", Elective),
    ("A-11", ElevatedAccessibility),
    ("A-12", Elective),
    ("A-13a", Elective),
    ("A-13b", Advanced),
    ("A-15", Advanced),
    ("A-16", Elective),
    ("A-17", Elective),
    ("A-18", Elective),
    ("A-19", Elective),
    ("A-20", Elective),
    ("A-21", Elective),
    ("A-22", Elective),
    ("A-23", Elective),
    ("A-24", Elective),
    ("A-25", Elective),
    ("A-26", Elective),
    ("A-27", Elective),
    ("A-28", Elective),
    ("A-29", ElevatedAccessibility),
    ("A-30a", Advanced),
    ("A-30b", Elective),
    ("A-31", Elective),
    ("A-32", Elective),
    ("A-33", Elective),
    ("A-34", Elective),
    ("A-35", Elective),
    ("A-36", ElevatedAccessibility),
    ("A-37", Elective),
    ("A-38", Elective),
    ("A-39", Elective),
    ("A-40a", ElevatedAccessibility),
    ("A-40b", ElevatedAccessibility),
    ("A-40c", Elective),
    ("A-40d", Elective),
    ("A-40e", Elective),
    ("A-40f", Elective),
    ("A-41", ElevatedAccessibility),
    ("A-42a", Advanced),
    ("A-42b", Elective),
    ("A-43", Elective),
    ("A-44", ElevatedAccessibility),
    ("A-45", Elective),
    ("A-46", Elective),
    ("A-47", Elective),
    // A.6 QTI Metadata
    ("M-1", Elective),
    ("M-2", Elective),
    ("M-3", Elective),
    ("M-4", Elective),
    ("M-5", Elective),
    ("M-6", Elective),
    ("M-7", Elective),
    ("M-8", Elective),
    ("M-9", Elective),
    ("M-10", Elective),
    // A.7 Content Packaging
    ("P-1", Basic),
    ("P-2", Elective),
    ("P-3", Elective),
    ("P-4", Basic),
    ("P-5", Elective),
    ("P-6", Elective),
    ("P-7", Advanced),
    ("P-8", Elective),
    ("P-9", Elective),
    ("P-10", Elective),
    ("P-11", Advanced),
    ("P-12", Elective),
    ("P-13", Elective),
];

/// What the guide requires of a feature, the features of the Basic level
/// first and those of neither level last.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Requirement {
    /// Section 3.1 requires it at the Basic level, and so at the Advanced
    /// level, which includes the Basic.
    Basic,
    /// Section 3.1 requires it at the Advanced level and not at the Basic.
    Advanced,
    /// Section 3.3 requires it for Elevated Accessibility certification and
    /// neither level requires it. Section 3.3 calls only the other
    /// accessibility features elective.
    ElevatedAccessibility,
    /// Nothing requires it, which section 3.2 calls elective.
    Elective,
}

impl Requirement {
    /// Every requirement, in the order the conformance report lists them.
    pub(crate) const ALL: [Requirement; 4] = [Basic, Advanced, ElevatedAccessibility, Elective];
}

impl fmt::Display for Requirement {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Basic => "Basic",
            Advanced => "Advanced",
            ElevatedAccessibility => "Elevated Accessibility",
            Elective => "elective",
        })
    }
}

/// An identifier of Appendix A, such as `Q-2`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Identifier(usize);

impl Identifier {
    /// Every identifier, in the order of Appendix A.
    pub(crate) fn all() -> impl Iterator<Item = Identifier> {
        (0..FEATURES.len()).map(Identifier)
    }

    /// The identifier `text`, or `None` when Appendix A does not list it.
    pub(crate) fn parse(text: &str) -> Option<Self> {
        FEATURES
            .iter()
            .position(|(listed, _)| *listed == text)
            .map(Identifier)
    }

    /// What the guide requires of the feature.
    pub(crate) fn requirement(self) -> Requirement {
        FEATURES[self.0].1
    }
}

impl fmt::Display for Identifier {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(FEATURES[self.0].0)
    }
}

/// The level at which a fixture carrying `features` counts, as
/// interpretation INT-058 reads the guide: the lowest that requires each of
/// them, and none when neither level requires one or when it carries none.
pub(crate) fn level_of(features: &[Identifier]) -> Option<Requirement> {
    features
        .iter()
        .map(|feature| feature.requirement())
        .max()
        .filter(|requirement| *requirement <= Advanced)
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use provatia_qti::Feature;

    use super::*;

    #[test]
    fn every_feature_a_document_can_use_is_listed() {
        let unlisted: Vec<&str> = Feature::ALL
            .iter()
            .map(|feature| feature.token())
            .filter(|token| Identifier::parse(token).is_none())
            .collect();
        assert_eq!(unlisted, Vec::<&str>::new());
    }

    #[test]
    fn an_identifier_appendix_a_does_not_list_is_none() {
        assert_eq!(Identifier::parse("Q-22"), None);
    }

    /// The rows of the tables of `page` between the section numbered
    /// `from` and the one numbered `to`, each row as the text of its
    /// cells, of the rows whose first cell is an identifier.
    fn rows(page: &str, from: &str, to: Option<&str>) -> Vec<Vec<String>> {
        let heading = |number: &str| {
            page.rfind(&format!("<bdi class=\"secno\">{number} </bdi>"))
                .unwrap_or_else(|| panic!("the guide has section {number}"))
        };
        let start = heading(from);
        let part = &page[start..to.map_or(page.len(), heading)];
        part.split("<tr")
            .skip(1)
            .map(|row| {
                let row = row.split("</tr>").next().unwrap_or_default();
                row.split("<td")
                    .skip(1)
                    .map(|cell| {
                        let cell = cell.split_once('>').map_or("", |(_, rest)| rest);
                        let cell = cell.split("</td>").next().unwrap_or_default();
                        let mut text = String::new();
                        let mut inside = false;
                        for character in cell.chars() {
                            match character {
                                '<' => inside = true,
                                '>' => inside = false,
                                _ if !inside => text.push(character),
                                _ => {}
                            }
                        }
                        text.split_whitespace().collect::<Vec<_>>().join(" ")
                    })
                    .collect::<Vec<String>>()
            })
            .filter(|cells| {
                cells.first().is_some_and(|first| {
                    first.split_once('-').is_some_and(|(letter, number)| {
                        letter.len() == 1 && number.starts_with(|it: char| it.is_ascii_digit())
                    })
                })
            })
            .collect()
    }

    /// The table holds the identifiers of Appendix A of the guide as
    /// `conformance/fetch-sources.sh` fetches it, in their order, and
    /// requires of each what the tables of its sections 3.1 and 3.3 do, as
    /// interpretation INT-024 reads the row of S-2 in section 3.1 as S-1.
    #[test]
    fn the_table_is_appendix_a_and_section_3_of_the_guide() {
        let page = crate::read(
            &Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../conformance/sources/www.imsglobal.org/spec/qti/v3p0/conf"),
        )
        .expect("the guide is read; run conformance/fetch-sources.sh");
        let appendix: Vec<String> = rows(&page, "A.", None)
            .into_iter()
            .map(|cells| cells[0].clone())
            .collect();
        let listed: Vec<&str> = FEATURES.iter().map(|(identifier, _)| *identifier).collect();
        assert_eq!(appendix, listed);
        let levels = rows(&page, "3.1", Some("3.2"));
        let elevated = rows(&page, "3.3", Some("3.4"));
        for (identifier, requirement) in FEATURES {
            let read_as = |cell: &str| if cell == "S-2" { "S-1" } else { cell }.to_owned();
            let row = levels.iter().find(|cells| read_as(&cells[0]) == identifier);
            let required_at = |column: usize| {
                row.is_some_and(|cells| cells.get(column).is_some_and(|cell| cell.starts_with('R')))
            };
            let expected = if required_at(2) {
                Basic
            } else if required_at(3) {
                Advanced
            } else if elevated.iter().any(|cells| cells[0] == identifier) {
                ElevatedAccessibility
            } else {
                Elective
            };
            assert_eq!(requirement, expected, "{identifier}");
        }
    }
}
