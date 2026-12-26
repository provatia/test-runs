//! The tenant's content: items, tests, sections, and stimuli, the roots that
//! hold them, and the packages they come and go in.

use std::collections::BTreeMap;

use bytes::Bytes;
use reqwest::RequestBuilder;
use reqwest::header::{CONTENT_TYPE, IF_MATCH};
use serde::de::IgnoredAny;
use serde::{Deserialize, Serialize};
use serde_json::json;
use time::OffsetDateTime;

use super::{Client, Download, MERGE_PATCH_MEDIA_TYPE, Tagged, joined};
use crate::error::RequestError;
use crate::identifiers::{
    ContentIdentifier, Cursor, DeliveryId, ItemId, QtiIdentifier, ResourceId, RootId, SectionId,
    StimulusId, TestId,
};
use crate::lists::{ListOrder, ListQuery, Page};

/// The media type of a content package's archive.
const ZIP_MEDIA_TYPE: &str = "application/zip";

/// The media type of a QTI document.
const XML_MEDIA_TYPE: &str = "application/xml";

/// Maximum QTI document the client reads whole, in bytes: 2 MiB, the longest
/// the kernel takes alone, as `docs/kernel-api/conventions.md` gives it. One
/// that came in a package may be longer.
const MAX_DOCUMENT_BYTES: usize = 2 * 1024 * 1024;

/// Maximum answer to an import the client reads, in bytes: 151 MB, for the
/// 65,535 entries a package may have (`qti/content-packages` "Archive
/// limits"), each named by a path of up to 1,024 bytes, which JSON writes
/// in at most 2,048, and 256 bytes beside.
const MAX_IMPORT_BYTES: usize = 65_535 * 2_304;

/// Maximum description of a content version the client reads, in bytes:
/// three times the 100 MB a document of a package may have, since an element
/// of the document is described in less, a `qti-custom-operator` of 22
/// bytes in 61.
const MAX_DESCRIPTION_BYTES: usize = 300_000_000;

/// A test in a list of content, as of its latest version.
#[derive(Debug, PartialEq, Deserialize)]
pub struct TestSummary {
    /// The test's identifier.
    pub id: TestId,
    /// Its QTI identifier.
    pub qti_identifier: String,
    /// The title of its latest version.
    pub title: String,
    /// The number of that version, its versions being numbered from 1.
    pub version: u32,
    /// Who, other than processing, scores an outcome of that version or of
    /// an item it pins; empty where processing scores them all.
    pub external_scored: Vec<ExternalScored>,
}

/// The item version an item reference of a test version pins.
#[derive(Debug, Clone, Deserialize)]
pub struct PinnedItem {
    /// The `identifier` of the `qti-assessment-item-ref`.
    pub reference: String,
    /// The item.
    pub item: ItemId,
    /// The number of its version.
    pub version: u32,
}

/// What the import of a content package stored: each content object it
/// created or gave a new version, as of that version, each kind in order of
/// path.
#[derive(Debug, Deserialize)]
pub struct Import {
    /// The root that holds the package's content.
    pub root: RootId,
    /// The tests.
    pub tests: Vec<ContentObject<TestId>>,
    /// The sections kept as documents of their own.
    pub sections: Vec<ContentObject<SectionId>>,
    /// The items.
    pub items: Vec<ContentObject<ItemId>>,
    /// The shared stimuli.
    pub stimuli: Vec<ContentObject<StimulusId>>,
}

/// The kind of a content object.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum ContentKind {
    /// An assessment item.
    Item,
    /// An assessment test.
    Test,
    /// An assessment section kept as a document of its own.
    Section,
    /// A shared stimulus.
    Stimulus,
}

/// What one answer to an item gives its outcome variable `SCORE`, such as an
/// option chosen or a gap filled, from the worst to the best.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub struct AnswerScores {
    /// What the worst answer gives: less than 0 where it takes something
    /// away, and more than 0 where every answer gives something.
    pub minimum: f64,
    /// What the best answer gives.
    pub maximum: f64,
}

/// A content object as a list of content shows it.
#[derive(Debug, Deserialize)]
pub struct ContentSummary {
    /// Its identifier, with the prefix of its kind.
    pub id: ResourceId,
    /// Its kind.
    pub kind: ContentKind,
    /// The QTI identifier of its latest version.
    pub qti_identifier: String,
    /// The title of its latest version.
    pub title: String,
    /// The number of its latest version: its versions are numbered from 1
    /// to it.
    pub version: u32,
    /// Each kind of interaction an item's latest version holds, in order of
    /// first use: the name of its element, such as `qti-choice-interaction`,
    /// and for a portable custom interaction its type after a colon. Empty
    /// for content of another kind.
    #[serde(default)]
    pub interactions: Vec<String>,
    /// The maximum an item's latest version declares for its outcome
    /// variable `SCORE`, if any.
    pub maximum_score: Option<f64>,
    /// What one answer to an item's latest version gives, each range once;
    /// empty where its document does not show it, and for content of another
    /// kind.
    #[serde(default)]
    pub answer_scores: Vec<AnswerScores>,
    /// The topic of an item that has one.
    pub topic: Option<String>,
    /// When it was created.
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
}

/// A topic that at least one item has.
#[derive(Debug, PartialEq, Eq, Deserialize)]
pub struct Topic {
    /// The topic, as it was first written.
    pub topic: String,
}

/// A content object whose latest version refers to another.
#[derive(Debug, Deserialize)]
pub struct ReferringContent {
    /// Its identifier, with the prefix of its kind.
    pub id: ResourceId,
    /// Its kind.
    pub kind: ContentKind,
    /// The `identifier` of its documents.
    pub qti_identifier: String,
    /// The title of its latest version.
    pub title: String,
    /// The number of its latest version.
    pub version: u32,
    /// The number of each version it refers to of the content object asked
    /// for, in order, at least one.
    pub referenced_versions: Vec<u32>,
    /// Of a test, each section document it pins whose own latest version
    /// refers to the content object asked for.
    #[serde(default)]
    pub through: Vec<ReferringSection>,
}

/// A section document through which a test refers to a content object.
#[derive(Debug, Deserialize)]
pub struct ReferringSection {
    /// Its identifier.
    pub id: SectionId,
    /// The title of its latest version.
    pub title: String,
    /// The number of each version that version refers to, in order, at least
    /// one.
    pub referenced_versions: Vec<u32>,
}

/// A delivery whose test version pins a version of an item.
#[derive(Debug, Deserialize)]
pub struct DeliveryOfItem {
    /// The delivery.
    pub delivery: DeliveryId,
    /// The number of each version of the item that scores its attempts, in
    /// order, at least one.
    pub versions: Vec<u32>,
    /// Whether the item is annulled there.
    pub annulled: bool,
}

/// A content object as of one of its versions, the latest unless another was
/// asked for, identified by an identifier of the type `I`.
#[derive(Debug, Clone, Deserialize)]
pub struct ContentObject<I = ResourceId> {
    /// Its identifier, with the prefix of its kind.
    pub id: I,
    /// The QTI identifier of the version.
    pub qti_identifier: String,
    /// The title of the version.
    pub title: String,
    /// The number of the version, counted from 1.
    pub version: u32,
    /// The root that holds the version.
    pub root: RootId,
    /// The path of the version within the root.
    pub path: String,
    /// The topic of an item that has one.
    pub topic: Option<String>,
    /// What is wrong with the key of an item's version, if anything is.
    pub key_fault: Option<KeyFault>,
    /// The kinds of companion material an item's version declares, each
    /// once; empty for content of another kind.
    #[serde(default)]
    pub companion_materials: Vec<CompanionMaterialKind>,
    /// The item version each item reference of a test pins; empty for
    /// content of another kind.
    #[serde(default = "Vec::new")]
    pub items: Vec<PinnedItem>,
    /// The section versions a test pins, each at every path the test's root
    /// holds it at; empty for content of another kind.
    #[serde(default = "Vec::new")]
    pub sections: Vec<PlacedSection>,
    /// When it was created.
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
}

/// What a content version declares and uses, read without executing it.
#[derive(Debug, Deserialize)]
pub struct ContentDescription {
    /// The title the version declares.
    pub title: String,
    /// The QTI identifier the version declares.
    pub qti_identifier: QtiIdentifier,
    /// The root that holds the version.
    pub root: RootId,
    /// The version's path within the root.
    pub path: String,
    /// The outcome variables it declares.
    pub outcomes: Vec<OutcomeDescription>,
    /// What one answer to an item gives, as
    /// [`ContentSummary::answer_scores`].
    #[serde(default)]
    pub answer_scores: Vec<AnswerScores>,
    /// Each kind of interaction it uses, named as in
    /// [`ContentSummary::interactions`], in order of first use.
    pub interactions: Vec<String>,
    /// Its context variables, in order of first declaration: a test's own,
    /// then those of the items its version pins, each type of a variable
    /// once.
    pub context_variables: Vec<ContextVariableDescription>,
    /// Whether its content plays a sound, that of a test counting the items,
    /// the section documents, and the shared stimuli its version pins.
    pub plays_sound: bool,
    /// The sections whose items a CAT engine chooses.
    pub adaptive_sections: Vec<AdaptiveSectionDescription>,
    /// The identifiers of the features of the QTI 3 Conformance
    /// Certification Guide its document uses, such as `Q-2`.
    pub features: Vec<String>,
    /// Each element of its document whose behaviour QTI leaves to a vendor,
    /// and the first in each item and section document that a test version
    /// pins, or that a section document's references name.
    pub vendor_extensions: Vec<VendorExtensionDescription>,
    /// What is wrong with the key of an item, if anything is.
    pub key_fault: Option<KeyFault>,
    /// Each response variable of an item whose key no candidate can give, in
    /// document order.
    #[serde(default)]
    pub unmatched_keys: Vec<UnmatchedKeyDescription>,
    /// Each companion material an item declares, by kind.
    #[serde(default)]
    pub companion_materials: Vec<CompanionMaterialDescription>,
    /// The test parts and sections of a test; `None` for another kind of
    /// content.
    pub structure: Option<TestStructure>,
    /// Each item a test version pins, in the order of their QTI identifiers,
    /// each once; empty for another kind of content.
    pub items: Vec<DescribedItem>,
    /// How many questions the item of each item reference of a test stands
    /// for, by the reference's identifier. An item it leaves out is one
    /// question.
    #[serde(default)]
    pub questions: BTreeMap<QtiIdentifier, u32>,
}

impl ContentDescription {
    /// The outcome variable `identifier`, if declared.
    #[must_use]
    pub fn outcome(&self, identifier: &str) -> Option<&OutcomeDescription> {
        self.outcomes
            .iter()
            .find(|outcome| outcome.identifier.as_str() == identifier)
    }

    /// Whether it describes a test of whose questions a review can show a
    /// solution.
    #[must_use]
    pub fn shows_solutions(&self) -> bool {
        (self.structure.as_ref()).is_some_and(|test| test.shows_solutions)
    }
}

/// An outcome variable as declared.
#[derive(Debug, PartialEq, Deserialize)]
pub struct OutcomeDescription {
    /// The variable's identifier.
    pub identifier: QtiIdentifier,
    /// How many values it holds.
    pub cardinality: Cardinality,
    /// The type of its values; `None` for a record.
    pub base_type: Option<BaseType>,
    /// The least value it normally takes, when declared.
    pub minimum: Option<f64>,
    /// The greatest value it normally takes, when declared.
    pub maximum: Option<f64>,
    /// Who, other than response processing, gives it its value, when
    /// declared.
    pub external_scored: Option<ExternalScored>,
    /// The audiences its `view` names, such as `candidate`, when declared.
    pub view: Option<Vec<String>>,
    /// What its value means, when its `interpretation` says.
    pub interpretation: Option<String>,
}

/// A context variable as declared.
#[derive(Debug, PartialEq, Deserialize)]
pub struct ContextVariableDescription {
    /// The variable's identifier.
    pub identifier: QtiIdentifier,
    /// How many values it holds.
    pub cardinality: Cardinality,
    /// The type of its values; `None` for a record.
    pub base_type: Option<BaseType>,
}

/// Who, other than response processing, gives an outcome its value, as
/// QTI's `external-scored` declares it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub enum ExternalScored {
    /// A person scores it.
    Human,
    /// A program other than the one delivering the item scores it.
    ExternalMachine,
}

/// The test parts and sections of a test, in order.
#[derive(Debug, PartialEq, Deserialize)]
pub struct TestStructure {
    /// The test's own time limits.
    pub time_limits: TimeLimits,
    /// Whether a review can show the solution of any of its questions.
    pub shows_solutions: bool,
    /// Its test parts.
    pub parts: Vec<PartStructure>,
}

/// The time limits of a test, a test part, or a section, in seconds.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub struct TimeLimits {
    /// The least time, when declared.
    pub minimum_seconds: Option<f64>,
    /// The time limit, when declared.
    pub maximum_seconds: Option<f64>,
}

/// A test part, with its sections.
#[derive(Debug, PartialEq, Deserialize)]
pub struct PartStructure {
    /// Its identifier.
    pub identifier: QtiIdentifier,
    /// Its title, when it has one.
    pub title: Option<String>,
    /// How a candidate moves through its items.
    pub navigation_mode: NavigationMode,
    /// When its responses are processed.
    pub submission_mode: SubmissionMode,
    /// Its own time limits.
    pub time_limits: TimeLimits,
    /// The context variable that chooses it for a candidate, where its only
    /// pre-condition asks whether that holds its identifier.
    pub chosen_by: Option<QtiIdentifier>,
    /// Its sections in document order, each section a section holds after
    /// it.
    pub sections: Vec<SectionStructure>,
}

/// A section of a test part.
#[derive(Debug, PartialEq, Deserialize)]
pub struct SectionStructure {
    /// How many sections hold it: 0 for one its test part holds.
    pub depth: u32,
    /// Its identifier.
    pub identifier: QtiIdentifier,
    /// Its title.
    pub title: String,
    /// Its own time limits.
    pub time_limits: TimeLimits,
    /// The identifier of each item reference it holds itself, in document
    /// order.
    pub item_references: Vec<QtiIdentifier>,
    /// How many of its members its selection presents, when it selects.
    pub presented: Option<i32>,
}

/// An item a test version pins, as its document declares it.
#[derive(Debug, PartialEq, Deserialize)]
pub struct DescribedItem {
    /// Its QTI identifier.
    pub qti_identifier: QtiIdentifier,
    /// Its title.
    pub title: String,
}

/// How a candidate moves through the items of a test part, as QTI declares
/// it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub enum NavigationMode {
    /// In order, without returning to an item left.
    Linear,
    /// To any item, in any order.
    Nonlinear,
}

/// When the responses of a test part are processed, as QTI declares it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub enum SubmissionMode {
    /// Those of each item, when it is submitted.
    Individual,
    /// Those of every item, when the test part ends.
    Simultaneous,
}

/// An element of a document whose behaviour QTI leaves to a vendor.
#[derive(Debug, PartialEq, Deserialize)]
pub struct VendorExtensionDescription {
    /// The element's name, such as `qti-custom-interaction`.
    pub kind: String,
    /// The path within the root of the document that holds it.
    pub path: String,
    /// The title of that document.
    pub title: String,
    /// The line it is at, counted from 1.
    pub line: u32,
    /// The column it is at, counted from 1 in characters.
    pub column: u32,
}

/// What is wrong with the key of an item.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum KeyFault {
    /// No response to the item scores.
    ScoresNobody,
    /// Its key holds a value that no candidate can give, and may still give
    /// points for another.
    UnmatchedKey,
}

/// A response variable whose key no candidate can give.
#[derive(Debug, PartialEq, Deserialize)]
pub struct UnmatchedKeyDescription {
    /// The response variable.
    pub variable: QtiIdentifier,
    /// The values of its key that no candidate can give: an identifier that
    /// is no option, or a pair that the interaction does not make, such as
    /// `T1 G3`.
    pub values: Vec<String>,
    /// How many values of the correct response a candidate can give at most,
    /// where only the whole of it scores, and it holds more.
    pub most: Option<u64>,
    /// The identifiers of the options, in document order.
    pub options: Vec<String>,
    /// The line its declaration begins on, counted from 1.
    pub line: u32,
    /// The column its declaration begins at, counted from 1 in characters.
    pub column: u32,
}

/// A kind of companion material that an item declares.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CompanionMaterialKind {
    /// A calculator.
    Calculator,
    /// A ruler.
    Rule,
    /// A protractor.
    Protractor,
    /// A file, such as a table to read.
    DigitalMaterial,
    /// A thing a candidate is handed, such as a globe.
    PhysicalMaterial,
}

/// A material that an item declares for its candidates.
#[derive(Debug, PartialEq, Deserialize)]
pub struct CompanionMaterialDescription {
    /// Its kind.
    pub kind: CompanionMaterialKind,
    /// What its author calls it, if anything.
    pub title: Option<String>,
}

/// How many values a variable holds, as QTI declares it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub enum Cardinality {
    /// One value.
    Single,
    /// A set of values.
    Multiple,
    /// A list of values.
    Ordered,
    /// Named fields.
    Record,
}

/// The type of a variable's values, as QTI declares it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub enum BaseType {
    /// `true` or `false`.
    Boolean,
    /// A pair of identifiers in an order.
    DirectedPair,
    /// A length of time.
    Duration,
    /// A file.
    File,
    /// A number.
    Float,
    /// An identifier.
    Identifier,
    /// A whole number.
    Integer,
    /// A pair of identifiers in no order.
    Pair,
    /// A point of a graphic.
    Point,
    /// Text.
    String,
    /// A URI.
    Uri,
}

/// A section whose items a CAT engine chooses.
#[derive(Debug, PartialEq, Deserialize)]
pub struct AdaptiveSectionDescription {
    /// The section's QTI identifier.
    pub identifier: QtiIdentifier,
}

/// An item to place in a new root, for the documents of the root to refer
/// to.
#[derive(Debug, Serialize)]
pub struct ItemToPlace {
    /// The item, which another root stored.
    pub item: ItemId,
    /// The number of the version to place; the item's latest when `None`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub version: Option<u32>,
}

/// A section to place in a new root, for the documents of the root to refer
/// to.
#[derive(Debug, Serialize)]
pub struct SectionToPlace {
    /// The section, which another root stored.
    pub section: SectionId,
    /// The number of the version to place; the section's latest when
    /// `None`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub version: Option<u32>,
}

/// A root, which holds documents and assets at paths.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Root {
    /// The root's identifier.
    pub id: RootId,
    /// The items placed in it, in the order of the request that created
    /// it, without those deleted since.
    pub items: Vec<PlacedItem>,
    /// The sections placed in it, likewise.
    pub sections: Vec<PlacedSection>,
}

/// An item version placed in a root.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct PlacedItem {
    /// The item.
    pub item: ItemId,
    /// The number of its version.
    pub version: u32,
    /// The path within the root by which the root's documents refer to it.
    pub path: String,
}

/// A section version placed in a root.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct PlacedSection {
    /// The section.
    pub section: SectionId,
    /// The number of its version.
    pub version: u32,
    /// The path within the root by which the root's documents refer to it.
    pub path: String,
}

/// What an export writes as a content package.
#[derive(Debug, Serialize)]
#[serde(untagged)]
pub enum ExportContent<'a> {
    /// A test version, with the sections, items, and stimuli it pins.
    TestVersion {
        /// The test.
        test: &'a TestId,
        /// The number of its version.
        test_version: u32,
    },
    /// A set of up to 1,000 item versions.
    ItemVersions {
        /// The item versions.
        items: &'a [ExportedItem],
    },
}

/// An item version an export writes.
#[derive(Debug, Serialize)]
pub struct ExportedItem {
    /// The item.
    pub item: ItemId,
    /// The number of its version.
    pub version: u32,
}

/// What a list of the tenant's content asks for.
#[derive(Debug, Default, Serialize)]
pub struct ContentQuery<'a> {
    /// The identifiers of the content objects, up to 100, or none for any.
    #[serde(serialize_with = "joined", skip_serializing_if = "<[_]>::is_empty")]
    pub ids: &'a [&'a str],
    /// The kind of content, or `None` for every kind.
    pub kind: Option<ContentKind>,
    /// The QTI identifier of a content object's latest version, or `None`
    /// for any.
    pub qti_identifier: Option<&'a str>,
    /// Text the title of a content object's latest version contains,
    /// compared without regard to case, or `None` for any.
    pub title: Option<&'a str>,
    /// Kinds of interaction, up to 30, of which an item holds at least one,
    /// or none for any content. A kind is the name of its element, followed
    /// for a portable custom interaction by a colon and its type.
    #[serde(serialize_with = "joined", skip_serializing_if = "<[_]>::is_empty")]
    pub interactions: &'a [&'a str],
    /// Kinds of interaction, up to 30, beside which an item holds another,
    /// or none for any content.
    #[serde(serialize_with = "joined", skip_serializing_if = "<[_]>::is_empty")]
    pub interactions_except: &'a [&'a str],
    /// The topic of an item, compared without regard to case, or `None` for
    /// any content.
    pub topic: Option<&'a str>,
    /// Which content object leads.
    pub order: ListOrder,
    /// The content objects of a page, from 1 to 100, or `None` for 100.
    pub limit: Option<u16>,
    /// The `next_cursor` of the page read before this one, or `None` for
    /// the first page.
    pub cursor: Option<&'a Cursor>,
}

/// What a list of the tenant's tests asks for.
#[derive(Debug, Default, Serialize)]
pub struct TestQuery<'a> {
    /// The identifiers of the tests, up to 100, or none for any.
    #[serde(serialize_with = "joined", skip_serializing_if = "<[_]>::is_empty")]
    pub ids: &'a [&'a str],
    /// Text the title of a test's latest version contains, compared
    /// without regard to case, or `None` for every test.
    pub title: Option<&'a str>,
    /// The tests of a page, from 1 to 100, or `None` for 100.
    pub limit: Option<u16>,
    /// The `next_cursor` of the page of tests read before this one, or
    /// `None` for the first page.
    pub cursor: Option<&'a Cursor>,
}

impl Client {
    /// What version `version` of `content` declares and uses, read without
    /// executing it. Needs the scope `content:read`.
    pub async fn describe_content_version<I: ContentIdentifier>(
        &self,
        content: &I,
        version: u32,
    ) -> Result<ContentDescription, RequestError> {
        let version = version.to_string();
        let path = [
            "content",
            content.borrow(),
            "versions",
            &version,
            "description",
        ];
        self.send_passing_over_within(self.get(&path), MAX_DESCRIPTION_BYTES)
            .await
    }

    /// A page of the tenant's content that `query` asks for, in the order it
    /// names. Needs the scope `content:read`.
    pub async fn list_content(
        &self,
        query: &ContentQuery<'_>,
    ) -> Result<Page<ContentSummary>, RequestError> {
        self.send(self.get(&["content"]).query(query)).await
    }

    /// Gives `item` the topic `topic`, of 1 to 100 characters, or takes from
    /// it the one it has with `None`, made on the item of the tag `if_match`,
    /// as a read or a change of it answered, or on any with
    /// [`ANY_TAG`](super::ANY_TAG); and returns it with its tag. Needs the
    /// scope `content:write`.
    ///
    /// # Errors
    ///
    /// Returns the kernel's refusal, such as `precondition_failed` for an
    /// item changed since `if_match` was read, or the failure of the request.
    pub async fn change_topic<I: ContentIdentifier>(
        &self,
        item: &I,
        topic: Option<&str>,
        if_match: &str,
    ) -> Result<Tagged<ContentObject<I>>, RequestError> {
        let url = self.url(&["content", item.borrow()]);
        let request = self
            .authorized(self.http.requests.patch(url))
            .header(CONTENT_TYPE, MERGE_PATCH_MEDIA_TYPE)
            .header(IF_MATCH, if_match)
            .json(&json!({ "topic": topic }));
        self.send_tagged(request).await
    }

    /// A page of the topics that items have, in the order in which they were
    /// first written. Needs the scope `content:read`.
    pub async fn list_topics(&self, query: &ListQuery<'_>) -> Result<Page<Topic>, RequestError> {
        self.send(self.get(&["topics"]).query(query)).await
    }

    /// A page of the content objects whose latest versions refer to a version
    /// of `content`, oldest first: the tests that pin it, the sections that
    /// hold a reference to an item or a section, and the items that present a
    /// stimulus. Needs the scope `content:read`.
    pub async fn list_references(
        &self,
        content: &ResourceId,
        query: &ListQuery<'_>,
    ) -> Result<Page<ReferringContent>, RequestError> {
        let request = self.get(&["content", content.as_str(), "references"]);
        self.send(request.query(query)).await
    }

    /// A page of the deliveries whose test version pins a version of `item`,
    /// the latest first. Needs the scope `deliveries:read`.
    pub async fn list_item_deliveries(
        &self,
        item: &ItemId,
        query: &ListQuery<'_>,
    ) -> Result<Page<DeliveryOfItem>, RequestError> {
        let request = self.get(&["content", item.as_str(), "deliveries"]);
        self.send(request.query(query)).await
    }

    /// A page of the tenant's tests that `query` asks for, newest first.
    /// Needs the scope `content:read`.
    pub async fn list_tests(
        &self,
        query: &TestQuery<'_>,
    ) -> Result<Page<TestSummary>, RequestError> {
        let request = self
            .get(&["content"])
            .query(&[("kind", ContentKind::Test)])
            .query(&[("order", ListOrder::NewestFirst)])
            .query(query);
        self.send(request).await
    }

    /// The content object `content`, as of its latest version. Needs the
    /// scope `content:read`.
    pub async fn get_content<I: ContentIdentifier>(
        &self,
        content: &I,
    ) -> Result<ContentObject<I>, RequestError> {
        self.send(self.get(&["content", content.borrow()])).await
    }

    /// The content object `content`, as of its latest version, with the tag
    /// a change of it as read sends. Needs the scope `content:read`.
    pub async fn get_tagged_content<I: ContentIdentifier>(
        &self,
        content: &I,
    ) -> Result<Tagged<ContentObject<I>>, RequestError> {
        self.send_tagged(self.get(&["content", content.borrow()]))
            .await
    }

    /// The content object `content`, as of its version `version`. Needs the
    /// scope `content:read`.
    pub async fn get_content_as_of<I: ContentIdentifier>(
        &self,
        content: &I,
        version: u32,
    ) -> Result<ContentObject<I>, RequestError> {
        let request = self.get(&["content", content.borrow()]);
        self.send(request.query(&[("version", version)])).await
    }

    /// Version `version` of `content`, its document byte for byte as it was
    /// submitted, to pass on. Needs the scope `content:read`.
    pub async fn get_content_version<I: ContentIdentifier>(
        &self,
        content: &I,
        version: u32,
    ) -> Result<Download, RequestError> {
        let version = version.to_string();
        let url = self.url(&["content", content.borrow(), "versions", &version]);
        self.download(self.http.downloads.get(url)).await
    }

    /// The document of version `version` of `content`, or `None` when it is
    /// longer than the 2 MiB the kernel takes of one alone, as one that came
    /// in a package may be. Needs the scope `content:read`.
    pub async fn read_content_version<I: ContentIdentifier>(
        &self,
        content: &I,
        version: u32,
    ) -> Result<Option<Vec<u8>>, RequestError> {
        let version = version.to_string();
        let request = self.get(&["content", content.borrow(), "versions", &version]);
        match self.exchange(request, MAX_DOCUMENT_BYTES, false).await {
            Ok(answer) => Ok(Some(answer.body)),
            Err(RequestError::OversizedBody { .. }) => Ok(None),
            Err(error) => Err(error),
        }
    }

    /// Imports the content package `archive`, a ZIP archive, into a root of
    /// its own. A request repeated with the same `idempotency_key` within
    /// 24 hours imports nothing and returns what the first imported. Needs
    /// the scope `content:write`.
    ///
    /// # Errors
    ///
    /// Returns the kernel's refusal, such as `invalid_content` naming each
    /// fault of the package, or the failure of the request.
    pub async fn import_package(
        &self,
        archive: impl Into<Bytes>,
        idempotency_key: &str,
    ) -> Result<Import, RequestError> {
        let request = self
            .post_once(&["packages"], idempotency_key)
            .header(CONTENT_TYPE, ZIP_MEDIA_TYPE)
            .body(archive.into());
        // Each item and each asset takes some 250 bytes of the answer, which
        // for a package of 2,000 of both passes a mebibyte.
        self.send_passing_over_within(request, MAX_IMPORT_BYTES)
            .await
    }

    /// The content package of `content`: a test version, with what it
    /// pins, or a set of item versions, with the stimuli they refer to, each
    /// document byte for byte as stored. Needs the scope `content:read`.
    pub async fn export_package(
        &self,
        content: &ExportContent<'_>,
    ) -> Result<Download, RequestError> {
        let request = self.http.downloads.post(self.url(&["exports"]));
        self.download(request.json(content)).await
    }

    /// Deletes the content object `content` with every version of it. Needs
    /// the scope `content:write`.
    ///
    /// # Errors
    ///
    /// Returns the kernel's refusal, such as `content_in_use` with what
    /// references the content in its `referenced_by`, or the failure of
    /// the request.
    pub async fn delete_content<I: ContentIdentifier>(
        &self,
        content: &I,
    ) -> Result<(), RequestError> {
        self.delete(&["content", content.borrow()]).await
    }

    /// Creates a root holding `items` and `sections`, each in the version it
    /// names, for the documents created in the root to refer to, or an
    /// empty root when there are none. A request repeated with the same
    /// `idempotency_key` within 24 hours creates nothing and returns the
    /// root the first created. Needs the scope `content:write`.
    ///
    /// # Errors
    ///
    /// Returns the kernel's refusal, which names each version the tenant
    /// lacks, or the failure of the request.
    pub async fn create_root(
        &self,
        items: &[ItemToPlace],
        sections: &[SectionToPlace],
        idempotency_key: &str,
    ) -> Result<Root, RequestError> {
        let request = self
            .post_once(&["roots"], idempotency_key)
            .json(&json!({ "items": items, "sections": sections }));
        self.send(request).await
    }

    /// Creates the content object, of an identifier of the type `I`, that the
    /// QTI document `document` is, at `path` of `root`, within which its
    /// references resolve. A request repeated with the same
    /// `idempotency_key` within 24 hours creates nothing and returns what the
    /// first created. Needs the scope `content:write`.
    ///
    /// # Errors
    ///
    /// Returns the kernel's refusal, such as `invalid_content` naming each
    /// violation, or the failure of the request.
    pub async fn create_content<I: ContentIdentifier>(
        &self,
        place: (&RootId, &str),
        document: String,
        idempotency_key: &str,
    ) -> Result<ContentObject<I>, RequestError> {
        let request = self.post_once(&["content"], idempotency_key);
        self.store_document(request, place, document).await
    }

    /// Stores the QTI document `document`, of the kind and the QTI identifier
    /// of `content`, as its next version, at `path` of `root`: a path of the
    /// content object, or one that holds nothing. Where `follows` gives the
    /// number of the version it is to follow, it is refused with
    /// `stale_version` once there is a later one. Repeated and refused as
    /// [`Self::create_content`]. Needs the scope `content:write`.
    ///
    /// # Errors
    ///
    /// Returns the kernel's refusal, or the failure of the request.
    pub async fn create_content_version<I: ContentIdentifier>(
        &self,
        (content, follows): (&I, Option<u32>),
        place: (&RootId, &str),
        document: String,
        idempotency_key: &str,
    ) -> Result<ContentObject<I>, RequestError> {
        let request = self
            .post_once(&["content", content.borrow(), "versions"], idempotency_key)
            .query(&[("follows", follows)]);
        self.store_document(request, place, document).await
    }

    /// Stores `file`, of `media_type`, as an asset at `path` of `root`, which
    /// the root's documents then refer to. A request repeated with the same
    /// `idempotency_key` within 24 hours stores nothing. Needs the scope
    /// `content:write`.
    ///
    /// # Errors
    ///
    /// Returns the kernel's refusal, such as `invalid_request` for a root it
    /// does not hold, or the failure of the request.
    pub async fn create_asset(
        &self,
        root: &RootId,
        path: &str,
        media_type: &str,
        file: impl Into<Bytes>,
        idempotency_key: &str,
    ) -> Result<(), RequestError> {
        let request = self
            .post_once(&["assets"], idempotency_key)
            .query(&[("root", root.as_str()), ("path", path)])
            .header(CONTENT_TYPE, media_type)
            .body(file.into());
        self.send::<IgnoredAny>(request).await.map(drop)
    }

    /// The file at `path` of `root`, a document or an asset, in its media
    /// type. Needs the scope `content:read`.
    pub async fn get_root_file(&self, root: &RootId, path: &str) -> Result<Download, RequestError> {
        let url = self.url(&["roots", root.as_str(), "file"]);
        let request = self.http.downloads.get(url).query(&[("path", path)]);
        self.download(request).await
    }

    /// Sends `document` with `request`, to be stored at `path` of `root`.
    async fn store_document<I: ContentIdentifier>(
        &self,
        request: RequestBuilder,
        (root, path): (&RootId, &str),
        document: String,
    ) -> Result<ContentObject<I>, RequestError> {
        let request = request
            .query(&[("root", root.as_str()), ("path", path)])
            .header(CONTENT_TYPE, XML_MEDIA_TYPE)
            .body(document);
        self.send(request).await
    }
}
