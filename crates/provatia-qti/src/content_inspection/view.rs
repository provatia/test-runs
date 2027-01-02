//! An item as it is to be seen in one of the QTI views, and what a candidate
//! is shown beside it.

use std::collections::{HashMap, HashSet};

use crate::catalog::Catalog;
use crate::content::{BodyPart, BodyPartMut, ModalFeedback, TestRubricBlock, Walk};
use crate::extension::ExtensionElement;
use crate::item::{AssessmentItem, AssessmentStimulus};
use crate::simple_types::{self, ExtensionAttribute, Identifier, View};
use crate::test::TestFeedback;
use crate::xml::QTI;

/// The QTI elements besides rubric blocks that no candidate view holds,
/// where an element kept as written holds them: nothing says when such
/// feedback is shown, or to whom the cards of such a catalog.
const WITHHELD_FROM_CANDIDATES: [&str; 29] = [
    "qti-area-mapping",
    "qti-catalog-info",
    "qti-context-declaration",
    "qti-correct-response",
    "qti-exit-response",
    "qti-exit-template",
    "qti-exit-test",
    "qti-feedback-block",
    "qti-feedback-inline",
    "qti-lookup-outcome-value",
    "qti-mapping",
    "qti-modal-feedback",
    "qti-outcome-condition",
    "qti-outcome-declaration",
    "qti-outcome-processing",
    "qti-outcome-processing-fragment",
    "qti-response-condition",
    "qti-response-processing",
    "qti-response-processing-fragment",
    "qti-set-correct-response",
    "qti-set-default-value",
    "qti-set-outcome-value",
    "qti-set-template-value",
    "qti-template-condition",
    "qti-template-constraint",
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
    /// and modal feedback. It omits what authors and their tools write for
    /// themselves, which may tell the answer: the titles, of which the XSD
    /// requires the item's, so that it is left empty; the name and version of
    /// the tool; and the labels of all but the tracks and the companion
    /// materials, which name these to the candidate. Its content still names
    /// the variables it shows or binds, whose declarations it omits, so a
    /// candidate view with such content does not read back as an item, and
    /// neither does one with a gap match or hottext interaction that held
    /// nothing but feedback. Of the item's catalogs it holds those that
    /// [`AssessmentItem::retain`] keeps.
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
            remove_authors_marks(&mut item);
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

    /// Removes each modal feedback that `keep_modal` refuses, then each part
    /// of the item's content that `keep` refuses, as
    /// [`ItemBody::retain`](crate::ItemBody::retain) does: of its body, its
    /// modal feedback, the vendor's elements of its companion materials, and
    /// the cards of its catalogs. Of the catalogs, wherever they stand, those
    /// are left that what is left refers to, itself or through a card of
    /// another catalog left: the cards of the others give what is removed in
    /// another form.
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
        self.modal_feedbacks.retain(keep_modal);
        self.prune(&mut keep);
        let body = self.item_body.as_ref();
        let on_body = body.and_then(|body| body.data_catalog_idref.clone());
        remove_catalogs_out_of_reach(self, on_body);
    }
}

impl AssessmentStimulus {
    /// The stimulus as a candidate is to see it: without what the `candidate`
    /// view of an item omits of what authors and their tools write for
    /// themselves, as [`AssessmentItem::view`] says.
    #[must_use]
    pub fn candidate_view(&self) -> AssessmentStimulus {
        let mut stimulus = self.clone();
        remove_labels(&mut stimulus);
        stimulus.label = None;
        stimulus.stimulus_body.attributes.label = None;
        stimulus.tool_name = None;
        stimulus.tool_version = None;
        stimulus.title.clear();
        stimulus
    }
}

impl TestFeedback {
    /// Removes each part of the feedback's content that `keep` refuses, and
    /// each catalog that nothing left refers to, as
    /// [`AssessmentItem::retain`] does of an item.
    pub fn retain(&mut self, mut keep: impl FnMut(BodyPart<'_>) -> bool) {
        self.prune(&mut keep);
        remove_catalogs_out_of_reach(self, None);
    }
}

impl TestRubricBlock {
    /// Removes each part of the rubric block's content that `keep` refuses,
    /// and each catalog that nothing left refers to, as
    /// [`AssessmentItem::retain`] does of an item.
    pub fn retain(&mut self, mut keep: impl FnMut(BodyPart<'_>) -> bool) {
        self.prune(&mut keep);
        remove_catalogs_out_of_reach(self, None);
    }
}

/// Removes from `item` its titles, its labels, and the name and version of the
/// tool.
pub(super) fn remove_authors_marks(item: &mut AssessmentItem) {
    remove_labels(item);
    item.label = None;
    if let Some(body) = &mut item.item_body {
        body.label = None;
    }
    item.tool_name = None;
    item.tool_version = None;
    item.title.clear();
    for stimulus in &mut item.stimulus_refs {
        stimulus.title = None;
    }
}

/// Removes the labels that authoring tools give the parts of `document`,
/// wherever they stand. A `track` keeps its own, which names it to the
/// candidate, and so does what an element kept as written holds.
fn remove_labels(document: &mut impl Walk) {
    document.walk_mut(&mut |part| match part {
        BodyPartMut::Track(_) => {}
        BodyPartMut::PrintedVariable(printed) => printed.label = None,
        part => {
            if let Some(attributes) = part.attributes() {
                attributes.label = None;
            }
        }
    });
}

/// Removes each catalog of `document`, wherever it stands, that is not
/// `named` and that neither content outside the catalogs refers to nor a card
/// of a catalog left.
fn remove_catalogs_out_of_reach(document: &mut impl Walk, named: Option<Identifier>) {
    let mut found = Found::default();
    found.within(document);
    found.named.extend(named);
    let mut left = HashSet::new();
    while let Some(id) = found.named.pop() {
        if let Some(catalog) = found.catalogs.get(&id).copied()
            && left.insert(id)
        {
            found.within(catalog);
        }
    }
    document.walk_mut(&mut |part| {
        if let BodyPartMut::CatalogInfo(info) = part {
            info.catalogs.retain(|catalog| left.contains(&catalog.id));
        }
    });
    document.prune(
        &mut |part| !matches!(part, BodyPart::CatalogInfo(info) if info.catalogs.is_empty()),
    );
}

/// The catalogs of a document, and the references to them met so far.
#[derive(Default)]
struct Found<'a> {
    catalogs: HashMap<&'a Identifier, &'a Catalog>,
    named: Vec<Identifier>,
}

impl<'a> Found<'a> {
    /// Adds the catalogs inside `node`, and the references of `node` and of
    /// what it holds beside them, those in MathML, SSML, and other elements
    /// kept as written included.
    fn within(&mut self, node: &'a dyn Walk) {
        match node.part() {
            Some(BodyPart::CatalogInfo(info)) => {
                let catalogs = info.catalogs.iter();
                self.catalogs
                    .extend(catalogs.map(|catalog| (&catalog.id, catalog)));
                return;
            }
            Some(BodyPart::Math(tree) | BodyPart::Ssml(tree)) => self.within(tree),
            Some(BodyPart::ExtensionElement(element)) => {
                self.named.extend(catalog_named_by(element));
            }
            Some(part) => self.named.extend(
                part.attributes()
                    .and_then(|attributes| attributes.data_catalog_idref.clone()),
            ),
            None => {}
        }
        node.children(&mut |child| self.within(child));
    }
}

/// The catalog that `element`, an element kept as written, refers to, if any.
fn catalog_named_by(element: &ExtensionElement) -> Option<Identifier> {
    let mut attributes = element.attributes.iter();
    let reference = attributes.find(|attribute| is_catalog_reference(attribute))?;
    Identifier::from_xml(&reference.value).ok()
}

/// Whether `attribute`, of an element kept as written, names a catalog.
pub(super) fn is_catalog_reference(attribute: &ExtensionAttribute) -> bool {
    attribute.name == "data-catalog-idref" && attribute.namespace.is_none()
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
