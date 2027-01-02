//! The supports an examination offers to every candidate: a PNP document that
//! only offers supports as options, which each attempt starts with beside the
//! candidate record's own (`specs/platform/attempt-settings` "Supports offered
//! to every candidate").

use provatia_qti::DocumentError;
use provatia_qti::pnp::{
    PnpDocument, PnpEntry, SetKind, SetMember, Support, SupportName, SupportSet,
};
use serde::Serialize;
use serde_json::Value;
use thiserror::Error;

use crate::access_needs::{AccessNeeds, SupportNeed};
use crate::candidates::MAX_PNP_DOCUMENT_BYTES;

/// The bytes of UTF-8 the document of the offered supports holds at most.
const MAX_OFFERED_SUPPORTS_BYTES: usize = 8_192;

/// A PNP document that offers supports as options and does nothing else.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, sqlx::Type)]
#[sqlx(transparent)]
pub(crate) struct OfferedSupports(String);

/// Why a document cannot be an examination's offered supports.
#[derive(Debug, Error)]
pub(crate) enum OfferedSupportsError {
    /// It is longer than [`MAX_OFFERED_SUPPORTS_BYTES`].
    #[error("is longer than {MAX_OFFERED_SUPPORTS_BYTES} bytes")]
    TooLong,
    /// It is no PNP document of the QTI 3 profile.
    #[error("is no PNP document: {0}")]
    Unread(#[from] DocumentError),
    /// It activates or prohibits a support, or gives a support it does not
    /// offer, which it names.
    #[error("{0}, where an examination only offers supports as options")]
    NotOffered(String),
    /// It grants breaks, which stop a candidate's time: their own PNP
    /// document alone grants them.
    #[error("gives breaks in its environment, which only a candidate's own PNP document grants")]
    GrantsBreaks,
}

impl OfferedSupportsError {
    /// What is wrong with the member `offered_needs`, whose needs would make
    /// such a document.
    pub(super) fn of_needs(&self) -> String {
        format!("make a document of offered supports that {self}")
    }
}

impl OfferedSupports {
    /// Reads a member that must be the supports an examination offers.
    pub(super) fn of_member(value: &Value) -> Result<Self, String> {
        let text = value
            .as_str()
            .ok_or_else(|| "must be a PNP document as a string".to_owned())?;
        Self::read(text.to_owned()).map_err(|error| error.to_string())
    }

    /// The offered supports `text` states.
    ///
    /// # Errors
    ///
    /// Refuses a document longer than [`MAX_OFFERED_SUPPORTS_BYTES`], one
    /// that is no PNP document, and one that activates or prohibits a
    /// support, declares additional testing time, grants breaks, or
    /// gives a support that its `activate-as-option-set` does not name,
    /// naming the support.
    pub(crate) fn read(text: String) -> Result<Self, OfferedSupportsError> {
        if text.len() > MAX_OFFERED_SUPPORTS_BYTES {
            return Err(OfferedSupportsError::TooLong);
        }
        let document = PnpDocument::read(&text)?;
        if document.grants_breaks() {
            return Err(OfferedSupportsError::GrantsBreaks);
        }
        let offered: Vec<String> = option_set(&document)
            .into_iter()
            .flat_map(|set| &set.members)
            .map(ToString::to_string)
            .collect();
        for entry in &document.content {
            match entry {
                PnpEntry::Set(set) if set.kind != SetKind::ActivateAsOption => {
                    let named = set
                        .members
                        .iter()
                        .map(ToString::to_string)
                        .collect::<Vec<_>>()
                        .join(", ");
                    return Err(OfferedSupportsError::NotOffered(format!(
                        "{} {named}",
                        match set.kind {
                            SetKind::Prohibit => "prohibits",
                            _ => "activates at initialisation",
                        }
                    )));
                }
                PnpEntry::Set(_) => {}
                PnpEntry::Support(Support::AdditionalTestingTime(_)) => {
                    return Err(OfferedSupportsError::NotOffered(format!(
                        "declares {}",
                        SupportName::AdditionalTestingTime.token()
                    )));
                }
                PnpEntry::Support(_) | PnpEntry::Extension(_) => {
                    let name = support_given(entry);
                    if name.as_ref().is_none_or(|name| !offered.contains(name)) {
                        return Err(OfferedSupportsError::NotOffered(format!(
                            "gives {} without offering it",
                            name.as_deref().unwrap_or("a support no set names")
                        )));
                    }
                }
            }
        }
        Ok(Self(text))
    }

    /// The supports `held` offers, or none, once the access needs among them
    /// are `needs`, what else it offers kept; `None` where nothing is left.
    ///
    /// # Errors
    ///
    /// Refuses needs that make the document longer than
    /// [`MAX_OFFERED_SUPPORTS_BYTES`].
    pub(crate) fn offering(
        held: Option<&Self>,
        needs: Vec<SupportNeed>,
    ) -> Result<Option<Self>, OfferedSupportsError> {
        AccessNeeds {
            offered: needs,
            ..AccessNeeds::default()
        }
        .written_into(held.map(Self::as_str))
        .map(Self::read)
        .transpose()
    }

    /// The document's text.
    pub(crate) fn as_str(&self) -> &str {
        &self.0
    }

    /// The PNP document an attempt starts with: `own`, the candidate
    /// record's, to which each support offered here is added as an option,
    /// with its parameters, unless `own` names that support; `own` as it is
    /// where it names every one, or where the two are longer than the
    /// kernel takes.
    ///
    /// # Panics
    ///
    /// Panics if `own` is no PNP document, which a candidate record never
    /// holds.
    pub(crate) fn added_to(&self, own: Option<&str>) -> String {
        let offered = PnpDocument::read(&self.0).expect("offered supports were read");
        let mut document = own.map_or_else(
            || PnpDocument {
                content: Vec::new(),
            },
            |own| PnpDocument::read(own).expect("a candidate record holds a PNP document"),
        );
        let named: Vec<String> = document
            .content
            .iter()
            .flat_map(|entry| match entry {
                PnpEntry::Set(set) => set.members.iter().map(ToString::to_string).collect(),
                _ => Vec::from_iter(support_given(entry)),
            })
            .collect();
        let added: Vec<&SetMember> = option_set(&offered)
            .into_iter()
            .flat_map(|set| &set.members)
            .filter(|member| !named.contains(&member.to_string()))
            .collect();
        if added.is_empty()
            && let Some(own) = own
        {
            return own.to_owned();
        }
        document.content.extend(
            offered
                .content
                .iter()
                .filter(|entry| {
                    support_given(entry)
                        .is_some_and(|name| added.iter().any(|member| member.to_string() == name))
                })
                .cloned(),
        );
        let members = added.into_iter().cloned();
        if let Some(set) = document.content.iter_mut().find_map(|entry| match entry {
            PnpEntry::Set(set) if set.kind == SetKind::ActivateAsOption => Some(set),
            _ => None,
        }) {
            set.members.extend(members);
        } else {
            document.content.push(PnpEntry::Set(SupportSet {
                kind: SetKind::ActivateAsOption,
                members: members.collect(),
            }));
        }
        let joined = document.to_xml();
        match own {
            Some(own) if joined.len() > MAX_PNP_DOCUMENT_BYTES => own.to_owned(),
            _ => joined,
        }
    }
}

/// The `activate-as-option-set` of `document`, if it has one.
fn option_set(document: &PnpDocument) -> Option<&SupportSet> {
    document.content.iter().find_map(|entry| match entry {
        PnpEntry::Set(set) if set.kind == SetKind::ActivateAsOption => Some(set),
        _ => None,
    })
}

/// The support whose parameters `entry` gives, by the name a set gives it;
/// `None` for a set, and for a support no set names.
fn support_given(entry: &PnpEntry) -> Option<String> {
    match entry {
        PnpEntry::Support(support) => support.name().map(|name| name.token().to_owned()),
        PnpEntry::Extension(element) => Some(SetMember::Extension(element.clone()).to_string()),
        PnpEntry::Set(_) => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::access_needs::Need;

    /// A PNP document of `content`.
    fn pnp(content: &str) -> String {
        format!(
            r#"<access-for-all-pnp xmlns="http://www.imsglobal.org/xsd/qti/qtiv3p0/imsafa3p0pnp_v1p0">{content}</access-for-all-pnp>"#
        )
    }

    /// The offered supports of contrast and of text at 18 points.
    fn contrast_and_text() -> OfferedSupports {
        OfferedSupports::read(pnp(
            "<high-contrast/><text-appearance><font-size>18</font-size></text-appearance>\
             <activate-as-option-set><high-contrast/><text-appearance/></activate-as-option-set>",
        ))
        .expect("the document only offers")
    }

    /// The supports `text`, a PNP document, activates, offers, and
    /// prohibits, by the names of the sets.
    fn sets(text: &str) -> Vec<(SetKind, Vec<String>)> {
        PnpDocument::read(text)
            .expect("a PNP document")
            .content
            .iter()
            .filter_map(|entry| match entry {
                PnpEntry::Set(set) => Some((
                    set.kind,
                    set.members.iter().map(ToString::to_string).collect(),
                )),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn a_candidate_without_a_document_is_offered_each_support_with_its_parameters() {
        let started = contrast_and_text().added_to(None);
        assert_eq!(
            sets(&started),
            [(
                SetKind::ActivateAsOption,
                vec!["high-contrast".to_owned(), "text-appearance".to_owned()]
            )]
        );
        assert!(started.contains("<font-size>18</font-size>"), "{started}");
    }

    #[test]
    fn a_support_the_candidates_document_names_is_left_as_it_states_it() {
        let own = pnp(
            "<text-appearance><font-size>24</font-size></text-appearance>\
             <activate-at-initialization-set><text-appearance/></activate-at-initialization-set>\
             <prohibit-set><high-contrast/></prohibit-set>",
        );
        assert_eq!(contrast_and_text().added_to(Some(&own)), own);
    }

    /// platform/attempt-settings#Screen reader of a candidate offered reading aloud
    #[test]
    fn the_reading_type_a_candidate_has_holds_over_the_one_the_examination_offers() {
        for (had, offered) in [
            (Need::ScreenReader, Need::Spoken),
            (Need::Spoken, Need::ScreenReader),
        ] {
            let own = AccessNeeds {
                active: vec![SupportNeed::of(had)],
                ..AccessNeeds::default()
            }
            .written_into(None)
            .expect("a document that states a need");
            let offered = OfferedSupports::offering(None, vec![SupportNeed::of(offered)])
                .expect("a document that only offers")
                .expect("a document that offers one");
            assert_eq!(offered.added_to(Some(&own)), own);
        }
    }

    #[test]
    fn a_support_offered_beside_one_the_candidate_names_keeps_its_parameters_alone() {
        let named = |own: &str| contrast_and_text().added_to(Some(&pnp(own)));
        let text = named("<prohibit-set><high-contrast/></prohibit-set>");
        assert!(text.contains("<font-size>18</font-size>"), "{text}");
        assert_eq!(text.matches("<high-contrast").count(), 1, "{text}");
        let contrast = named("<prohibit-set><text-appearance/></prohibit-set>");
        assert_eq!(contrast.matches("<high-contrast").count(), 2, "{contrast}");
        assert!(!contrast.contains("font-size"), "{contrast}");
    }

    /// platform/attempt-settings#Candidate's document of the greatest length
    #[test]
    fn a_document_the_supports_would_make_longer_than_the_kernel_takes_is_left_as_it_is() {
        let of = |note: usize| {
            pnp(&format!(
                "<environment><medical>{}</medical></environment>",
                "a".repeat(note)
            ))
        };
        let own = of(MAX_PNP_DOCUMENT_BYTES - of(0).len());
        assert_eq!(contrast_and_text().added_to(Some(&own)), own);
    }

    /// platform/attempt-settings#Breaks among the supports offered
    #[test]
    fn a_document_that_activates_prohibits_or_adds_time_is_refused_naming_the_support() {
        for (content, named) in [
            (
                "<magnification/><activate-at-initialization-set><magnification/></activate-at-initialization-set>",
                "magnification",
            ),
            ("<prohibit-set><line-reader/></prohibit-set>", "line-reader"),
            (
                "<additional-testing-time><fixed-minutes>30</fixed-minutes></additional-testing-time>",
                "additional-testing-time",
            ),
            ("<high-contrast/>", "high-contrast"),
            (r#"<signing xmlns="urn:example"/>"#, "ext:signing"),
            ("<environment><breaks>true</breaks></environment>", "breaks"),
        ] {
            let refused = OfferedSupports::read(pnp(content)).expect_err("not only offered");
            assert!(refused.to_string().contains(named), "{refused}");
        }
    }

    #[test]
    fn a_custom_support_is_offered_with_its_parameters_unless_the_candidates_document_names_it() {
        let custom = r#"<signing xmlns="urn:example" speed="2"/>"#;
        let set = r#"<activate-as-option-set><high-contrast/><signing xmlns="urn:example"/></activate-as-option-set>"#;
        let offered = OfferedSupports::read(pnp(&format!("{custom}<high-contrast/>{set}")))
            .expect("the document only offers");

        let started = offered.added_to(None);
        assert_eq!(
            sets(&started),
            [(
                SetKind::ActivateAsOption,
                vec!["high-contrast".to_owned(), "ext:signing".to_owned()]
            )]
        );
        assert!(started.contains(r#"speed="2""#), "{started}");

        let own =
            pnp(r#"<prohibit-set><high-contrast/><signing xmlns="urn:example"/></prohibit-set>"#);
        assert_eq!(offered.added_to(Some(&own)), own);
    }

    #[test]
    fn a_document_longer_than_8192_bytes_is_refused() {
        let long = pnp(&format!(
            "<!--{}-->",
            "a".repeat(MAX_OFFERED_SUPPORTS_BYTES)
        ));
        assert!(matches!(
            OfferedSupports::read(long),
            Err(OfferedSupportsError::TooLong)
        ));
    }
}
