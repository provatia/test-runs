//! Views by role: the QTI views, and an item as it is to be seen in one of
//! them.

use std::collections::{HashMap, HashSet};
use std::fmt;

use crate::catalog::Catalog;
use crate::content::{BodyPart, ModalFeedback, Walk};
use crate::extension::ExtensionElement;
use crate::item::AssessmentItem;
use crate::read::FromText;
use crate::simple_types::{self, Identifier, qti_enumeration};
use crate::xml::QTI;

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

/// The QTI elements besides rubric blocks that no candidate view holds,
/// where an element kept as written holds them: nothing says when such
/// feedback is shown.
const WITHHELD_FROM_CANDIDATES: [&str; 14] = [
    "qti-area-mapping",
    "qti-context-declaration",
    "qti-correct-response",
    "qti-feedback-block",
    "qti-feedback-inline",
    "qti-mapping",
    "qti-modal-feedback",
    "qti-outcome-declaration",
    "qti-outcome-processing",
    "qti-response-processing",
    "qti-template-declaration",
    "qti-template-default",
    "qti-template-processing",
    "qti-test-feedback",
];

impl AssessmentItem {
    /// The item as it is to be seen in `view`: of its rubric blocks, only
    /// those whose `view` names it are kept. The `candidate` view also
    /// omits the correct responses and mappings of the response
    /// declarations, the outcome, template, and context declarations, whose
    /// default values can be a correct response, template processing,
    /// response processing, and feedback: inline feedback, feedback blocks,
    /// and modal feedback. Its content still names the variables it shows
    /// or binds, whose declarations it omits, so a candidate view with such
    /// content does not read back as an item, and neither does one with a
    /// gap match or hottext interaction that held nothing but feedback. The
    /// catalogs that only what is omitted refers to are omitted with it, as
    /// [`AssessmentItem::retain`] removes them.
    #[must_use]
    pub fn view(&self, view: View) -> AssessmentItem {
        self.seen(view, view != View::Candidate)
    }

    /// The `candidate` view of the item with its feedback, for a session to
    /// present as the outcomes' values decide.
    #[must_use]
    pub fn candidate_view_with_feedback(&self) -> AssessmentItem {
        self.seen(View::Candidate, true)
    }

    /// The item as it is to be seen in `view`, with or without `feedback`.
    fn seen(&self, view: View, feedback: bool) -> AssessmentItem {
        let mut item = self.clone();
        item.retain(
            |part| match part {
                BodyPart::RubricBlock(block) => block.view.0.contains(&view),
                BodyPart::FeedbackBlock(_) | BodyPart::FeedbackInline(_) => feedback,
                BodyPart::ExtensionElement(element) => shown_as_written(element, view),
                _ => true,
            },
            |_| feedback,
        );
        if view == View::Candidate {
            for declaration in &mut item.response_declarations {
                declaration.correct_response = None;
                declaration.mapping = None;
                declaration.area_mapping = None;
            }
            item.outcome_declarations.clear();
            item.template_declarations.clear();
            item.context_declarations.clear();
            item.template_processing = None;
            item.response_processing = None;
        }
        item
    }

    /// Removes each modal feedback that `keep_modal` refuses, each part of
    /// the body, of the modal feedback left, of the vendor's elements of the
    /// companion materials, and of the cards of the item's own catalogs that
    /// `keep` refuses, as
    /// [`ItemBody::retain`](crate::ItemBody::retain) does, and each of those
    /// catalogs that something referred to and that what is left does not,
    /// itself or through the cards of a catalog it refers to, since its
    /// cards give the content removed in another form.
    ///
    /// ```
    /// use provatia_qti::AssessmentItem;
    /// use provatia_qti::content::BodyPart;
    ///
    /// let mut item = AssessmentItem::read(r#"
    ///     <qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0"
    ///         identifier="mars" title="Mars" time-dependent="false">
    ///       <qti-outcome-declaration identifier="FEEDBACK" cardinality="single"
    ///           base-type="identifier"/>
    ///       <qti-item-body>
    ///         <p>Mars has two moons.</p>
    ///         <qti-feedback-block outcome-identifier="FEEDBACK" identifier="hint" show-hide="show"
    ///             data-catalog-idref="names"><qti-content-body><p>One is Phobos.</p></qti-content-body></qti-feedback-block>
    ///       </qti-item-body>
    ///       <qti-catalog-info><qti-catalog id="names"><qti-card support="spoken">
    ///         <qti-html-content>One is Phobos.</qti-html-content>
    ///       </qti-card></qti-catalog></qti-catalog-info>
    ///     </qti-assessment-item>"#)?;
    /// item.retain(|part| !matches!(part, BodyPart::FeedbackBlock(_)), |_| true);
    /// assert!(!item.to_xml().contains("Phobos"));
    /// # Ok::<(), provatia_qti::DocumentError>(())
    /// ```
    pub fn retain(
        &mut self,
        mut keep: impl FnMut(BodyPart<'_>) -> bool,
        keep_modal: impl FnMut(&ModalFeedback) -> bool,
    ) {
        let has_catalogs = self.catalog_info.is_some();
        let mut referred = HashSet::new();
        if has_catalogs {
            referred.extend(self.catalogs_shown_with_content());
            referred.extend(catalogs_named_in(&self.catalog_info));
        }
        self.modal_feedbacks.retain(keep_modal);
        self.modal_feedbacks.prune(&mut keep);
        if let Some(body) = &mut self.item_body {
            body.content.prune(&mut keep);
        }
        if let Some(materials) = &mut self.companion_materials_info {
            materials.extensions.prune(&mut keep);
        }
        if has_catalogs {
            self.catalog_info.prune(&mut keep);
            self.remove_catalogs_out_of_reach(&referred);
        }
    }

    /// Removes each of the item's own catalogs that `referred` names and
    /// that neither the item's content nor a catalog left refers to.
    fn remove_catalogs_out_of_reach(&mut self, referred: &HashSet<Identifier>) {
        let mut reached = self.catalogs_shown_with_content();
        let Some(info) = &mut self.catalog_info else {
            return;
        };
        let by_id: HashMap<&Identifier, &Catalog> = info
            .catalogs
            .iter()
            .map(|catalog| (&catalog.id, catalog))
            .collect();
        reached.extend(
            by_id
                .keys()
                .filter(|id| !referred.contains(**id))
                .map(|id| (*id).clone()),
        );
        let mut left = HashSet::new();
        while let Some(id) = reached.pop() {
            if let Some(catalog) = by_id.get(&id)
                && left.insert(id)
            {
                reached.extend(catalogs_named_in(*catalog));
            }
        }
        info.catalogs.retain(|catalog| left.contains(&catalog.id));
        if info.catalogs.is_empty() {
            self.catalog_info = None;
        }
    }

    /// The identifiers by which the item's body and modal feedback refer to
    /// catalogs.
    fn catalogs_shown_with_content(&self) -> Vec<Identifier> {
        let mut named = catalogs_named_in(&self.modal_feedbacks);
        if let Some(body) = &self.item_body {
            named.extend(catalogs_named_in(&body.content));
            named.extend(body.data_catalog_idref.clone());
        }
        named
    }
}

/// The identifiers by which `content` refers to catalogs, those in MathML,
/// SSML, and other elements kept as written included.
fn catalogs_named_in(content: &impl Walk) -> Vec<Identifier> {
    let mut named = Vec::new();
    content.walk(&mut |part| match part {
        BodyPart::ExtensionElement(element) => named.extend(catalog_named_by(element)),
        BodyPart::Math(tree) | BodyPart::Ssml(tree) => {
            tree.walk(&mut |part| {
                if let BodyPart::ExtensionElement(element) = part {
                    named.extend(catalog_named_by(element));
                }
            });
        }
        _ => named.extend(
            part.attributes()
                .and_then(|attributes| attributes.data_catalog_idref.clone()),
        ),
    });
    named
}

/// The catalog that `element`, an element kept as written, refers to, if any.
fn catalog_named_by(element: &ExtensionElement) -> Option<Identifier> {
    let reference = element.attributes.iter().find(|attribute| {
        attribute.name == "data-catalog-idref" && attribute.namespace.is_none()
    })?;
    simple_types::trimmed(&reference.value).parse().ok()
}

/// Whether `view` shows `element`, an element kept as written: every one but
/// a QTI rubric block of other views, and, to the candidate, the elements of
/// [`WITHHELD_FROM_CANDIDATES`].
fn shown_as_written(element: &ExtensionElement, view: View) -> bool {
    if element.namespace.as_deref() != Some(QTI) {
        return true;
    }
    if element.name == "qti-rubric-block" {
        return element.attributes.iter().any(|attribute| {
            attribute.name == "view"
                && attribute.namespace.is_none()
                && simple_types::tokens(&attribute.value).any(|token| token == view.token())
        });
    }
    view != View::Candidate || !WITHHELD_FROM_CANDIDATES.contains(&element.name.as_str())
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
