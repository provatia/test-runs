//! The tenant's content: items, tests, sections, and stimuli, the roots that
//! hold them, and the packages they come and go in.

use std::collections::BTreeMap;

use bytes::Bytes;
use reqwest::header::{CONTENT_TYPE, IF_MATCH};
use serde::de::IgnoredAny;
use serde::{Deserialize, Serialize};
use serde_json::json;
use time::OffsetDateTime;

use super::{Client, Download, MERGE_PATCH_MEDIA_TYPE, Tagged, joined};
use crate::error::RequestError;
use crate::identifiers::{
    Cursor, ItemId, Page, QtiIdentifier, ResourceId, RootId, SectionId, StimulusId, TestId,
};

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
}

/// A test, as of one of its versions.
#[derive(Debug, Deserialize)]
pub struct Test {
    /// The test's identifier.
    pub id: TestId,
    /// The number of the version.
    pub version: u32,
    /// The QTI identifier of the test.
    pub qti_identifier: String,
    /// The root of the version.
    pub root: RootId,
    /// The path of the version within the root.
    pub path: String,
    /// The item version each item reference of the version pins.
    pub items: Vec<PinnedItem>,
    /// The section versions the version pins, each at every path the
    /// version's root holds it at.
    pub sections: Vec<PlacedSection>,
}

/// The item version an item reference of a test version pins.
#[derive(Debug, Deserialize)]
pub struct PinnedItem {
    /// The `identifier` of the `qti-assessment-item-ref`.
    pub reference: String,
    /// The item.
    pub item: ItemId,
    /// The number of its version.
    pub version: u32,
}

/// A content object an import created or gave a new version, as of the
/// version the import stored, identified by an identifier of the type `I`.
#[derive(Debug, Deserialize)]
pub struct Imported<I> {
    /// Its identifier.
    pub id: I,
    /// The QTI identifier of the version.
    pub qti_identifier: String,
    /// The title of the version.
    pub title: String,
    /// The number of the version, counted from 1.
    pub version: u32,
}

/// What the import of a content package stored, each kind of content
/// object in order of path.
#[derive(Debug, Deserialize)]
pub struct Import {
    /// The root that holds the package's content.
    pub root: RootId,
    /// The tests.
    pub tests: Vec<Imported<TestId>>,
    /// The sections kept as documents of their own.
    pub sections: Vec<Imported<SectionId>>,
    /// The items.
    pub items: Vec<Imported<ItemId>>,
    /// The shared stimuli.
    pub stimuli: Vec<Imported<StimulusId>>,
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
    /// The topic of an item that has one.
    pub topic: Option<String>,
    /// When it was created.
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
}

/// Which object of a list of content leads.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ContentOrder {
    /// The one created first.
    #[default]
    OldestFirst,
    /// The one created last.
    NewestFirst,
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
}

/// The page of a list that is not narrowed.
#[derive(Debug, Default, Serialize)]
pub struct ListQuery<'a> {
    /// The entries of a page, from 1 to 100, or `None` for 100.
    pub limit: Option<u16>,
    /// The `next_cursor` of the page read before this one, or `None` for
    /// the first page.
    pub cursor: Option<&'a Cursor>,
}

/// A content object, as of its latest version.
#[derive(Debug, Clone, Deserialize)]
pub struct ContentObject {
    /// Its identifier, with the prefix of its kind.
    pub id: ResourceId,
    /// The QTI identifier of its latest version.
    pub qti_identifier: String,
    /// The title of its latest version.
    pub title: String,
    /// The number of its latest version: its versions are numbered from 1
    /// to it.
    pub version: u32,
    /// The root that holds that version.
    pub root: RootId,
    /// The path of that version within the root.
    pub path: String,
    /// The topic of an item that has one.
    pub topic: Option<String>,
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
    /// Each kind of interaction it uses, named as in
    /// [`ContentSummary::interactions`], in order of first use.
    pub interactions: Vec<String>,
    /// Its context variables, in order of first declaration: a test's own,
    /// then those of the items its version pins, each type of a variable
    /// once.
    pub context_variables: Vec<ContextVariableDescription>,
    /// The sections whose items a CAT engine chooses.
    pub adaptive_sections: Vec<AdaptiveSectionDescription>,
    /// The identifiers of the features of the QTI 3 Conformance
    /// Certification Guide its document uses, such as `Q-2`.
    pub features: Vec<String>,
    /// Each element of its document whose behaviour QTI leaves to a vendor.
    pub vendor_extensions: Vec<VendorExtensionDescription>,
    /// Each processing rule of its document that never gives its variable a
    /// value.
    pub misfit_rules: Vec<MisfitRuleDescription>,
    /// The test parts and sections of a test; `None` for another kind of
    /// content.
    pub structure: Option<TestStructure>,
    /// The QTI identifier of each item a test version pins, in order, each
    /// once; empty for another kind of content.
    pub items: Vec<QtiIdentifier>,
    /// How many questions the item of each item reference of a test stands
    /// for, by the reference's identifier. An item it leaves out is one
    /// question.
    #[serde(default)]
    pub questions: BTreeMap<QtiIdentifier, u32>,
}

impl ContentDescription {
    /// The outcome variable `identifier`, if declared.
    ///
    /// # Examples
    ///
    /// ```
    /// use provatia_kernel_client::ContentDescription;
    ///
    /// let description: ContentDescription = serde_json::from_str(
    ///     r#"{ "title": "Planets", "qti_identifier": "planets",
    ///          "root": "rot_01m92px12qfcma3avvey6jgs5a", "path": "test.xml",
    ///          "outcomes": [], "interactions": [], "context_variables": [],
    ///          "adaptive_sections": [], "features": [], "items": [], "vendor_extensions": [], "misfit_rules": [] }"#,
    /// )?;
    /// assert_eq!(description.outcome("SCORE"), None);
    /// # Ok::<(), serde_json::Error>(())
    /// ```
    #[must_use]
    pub fn outcome(&self, identifier: &str) -> Option<&OutcomeDescription> {
        self.outcomes
            .iter()
            .find(|outcome| outcome.identifier.as_str() == identifier)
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
    /// The line it is at, counted from 1.
    pub line: u32,
    /// The column it is at, counted from 1 in characters.
    pub column: u32,
}

/// A processing rule that sets a variable to a value the variable cannot
/// hold.
#[derive(Debug, PartialEq, Deserialize)]
pub struct MisfitRuleDescription {
    /// The variable the rule sets.
    pub variable: QtiIdentifier,
    /// The cardinality and base type the variable declares, such as `single
    /// float`.
    pub declared: String,
    /// Those of the value the rule gives, each where the document tells it.
    pub given: String,
    /// The line the rule is at, counted from 1.
    pub line: u32,
    /// The column it is at, counted from 1 in characters.
    pub column: u32,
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
    /// A set of up to 100 item versions.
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
    pub order: ContentOrder,
    /// The content objects of a page, from 1 to 100, or `None` for 100.
    pub limit: Option<u16>,
    /// The `next_cursor` of the page read before this one, or `None` for
    /// the first page.
    pub cursor: Option<&'a Cursor>,
}

/// What a list of the tenant's tests asks for.
#[derive(Debug, Default, Serialize)]
pub struct TestQuery<'a> {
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
    /// What version `version` of the content object `content` of the kind
    /// `kind` declares and uses, read without executing it. Needs the scope
    /// `content:read`.
    pub async fn describe_content_version(
        &self,
        kind: ContentKind,
        content: &ResourceId,
        version: u32,
    ) -> Result<ContentDescription, RequestError> {
        self.describe(collection(kind), content.as_str(), version)
            .await
    }

    /// What version `version` of `test` declares. Needs the scope
    /// `content:read`.
    pub async fn describe_test_version(
        &self,
        test: &TestId,
        version: u32,
    ) -> Result<ContentDescription, RequestError> {
        self.describe("tests", test.as_str(), version).await
    }

    /// What version `version` of `item` declares: its outcome variables,
    /// each with its cardinality, base type, and normal range. Needs the
    /// scope `content:read`.
    pub async fn describe_item_version(
        &self,
        item: &ItemId,
        version: u32,
    ) -> Result<ContentDescription, RequestError> {
        self.describe("items", item.as_str(), version).await
    }

    /// A page of the tenant's content that `query` asks for, oldest first.
    /// Needs the scope `content:read`.
    pub async fn list_content(
        &self,
        query: &ContentQuery<'_>,
    ) -> Result<Page<ContentSummary>, RequestError> {
        self.send(self.get(&["content"]).query(query)).await
    }

    /// `item`, as of its latest version, with the tag that a change of it
    /// states. Needs the scope `content:read`.
    pub async fn get_item(&self, item: &ItemId) -> Result<Tagged<ContentObject>, RequestError> {
        self.send_tagged(self.get(&["items", item.as_str()])).await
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
    pub async fn change_topic(
        &self,
        item: &ItemId,
        topic: Option<&str>,
        if_match: &str,
    ) -> Result<Tagged<ContentObject>, RequestError> {
        let request = self
            .authorized(
                self.http
                    .requests
                    .patch(self.url(&["items", item.as_str()])),
            )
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

    /// A page of the tenant's tests that `query` asks for, oldest first.
    /// Needs the scope `content:read`.
    pub async fn list_tests(
        &self,
        query: &TestQuery<'_>,
    ) -> Result<Page<TestSummary>, RequestError> {
        let request = self
            .get(&["content"])
            .query(&[("kind", ContentKind::Test)])
            .query(query);
        self.send(request).await
    }

    /// The content object `content` of the kind `kind`, as of its latest
    /// version. Needs the scope `content:read`.
    pub async fn get_content(
        &self,
        kind: ContentKind,
        content: &ResourceId,
    ) -> Result<ContentObject, RequestError> {
        self.send(self.get(&[collection(kind), content.as_str()]))
            .await
    }

    /// Version `version` of the content object `content` of the kind
    /// `kind`, its document byte for byte as it was submitted, to pass on.
    /// Needs the scope `content:read`.
    pub async fn get_content_version(
        &self,
        kind: ContentKind,
        content: &ResourceId,
        version: u32,
    ) -> Result<Download, RequestError> {
        let version = version.to_string();
        let path = [collection(kind), content.as_str(), "versions", &version];
        self.download(self.http.downloads.get(self.url(&path)))
            .await
    }

    /// The document of version `version` of `test`, or `None` when it is
    /// longer than the 2 MiB the kernel takes of one alone, as one that came
    /// in a package may be. Needs the scope `content:read`.
    pub async fn read_test_version(
        &self,
        test: &TestId,
        version: u32,
    ) -> Result<Option<Vec<u8>>, RequestError> {
        self.read_document("tests", test.as_str(), version).await
    }

    /// The document of version `version` of the content object `content` of
    /// `kind`, or `None` when it is longer than the 2 MiB the kernel takes of
    /// one alone, as one that came in a package may be. Needs the scope
    /// `content:read`.
    pub async fn read_content_version(
        &self,
        kind: ContentKind,
        content: &ResourceId,
        version: u32,
    ) -> Result<Option<Vec<u8>>, RequestError> {
        self.read_document(collection(kind), content.as_str(), version)
            .await
    }

    /// The document of version `version` of the content object `id` of
    /// `collection`, unless it is longer than [`MAX_DOCUMENT_BYTES`].
    async fn read_document(
        &self,
        collection: &str,
        id: &str,
        version: u32,
    ) -> Result<Option<Vec<u8>>, RequestError> {
        let version = version.to_string();
        let path = [collection, id, "versions", &version];
        match self
            .exchange(self.get(&path), MAX_DOCUMENT_BYTES, false)
            .await
        {
            Ok(answer) => Ok(Some(answer.body)),
            Err(RequestError::OversizedBody { .. }) => Ok(None),
            Err(error) => Err(error),
        }
    }

    /// The test `test`, as of its latest version. Needs the scope
    /// `content:read`.
    pub async fn get_test(&self, test: &TestId) -> Result<Test, RequestError> {
        self.send(self.get(&["tests", test.as_str()])).await
    }

    /// The test `test`, as of its version `version`. Needs the scope
    /// `content:read`.
    pub async fn get_test_as_of(&self, test: &TestId, version: u32) -> Result<Test, RequestError> {
        let request = self.get(&["tests", test.as_str()]);
        self.send(request.query(&[("version", version)])).await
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
    /// pins, or a set of item versions, each document byte for byte as
    /// stored. Needs the scope `content:read`.
    pub async fn export_package(
        &self,
        content: &ExportContent<'_>,
    ) -> Result<Download, RequestError> {
        let request = self.http.downloads.post(self.url(&["exports"]));
        self.download(request.json(content)).await
    }

    /// Deletes the content object `content` of the kind `kind` with every
    /// version of it. Needs the scope `content:write`.
    ///
    /// # Errors
    ///
    /// Returns the kernel's refusal, such as `content_in_use` with what
    /// references the content in its `referenced_by`, or the failure of
    /// the request.
    pub async fn delete_content(
        &self,
        kind: ContentKind,
        content: &ResourceId,
    ) -> Result<(), RequestError> {
        self.delete(&[collection(kind), content.as_str()]).await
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

    /// Creates a content object of `kind` from the QTI document `document` at
    /// `path` of `root`, whose references resolve within the root, as its
    /// first version. A request repeated with the same `idempotency_key`
    /// within 24 hours creates nothing and returns what the first created.
    /// Needs the scope `content:write`.
    ///
    /// # Errors
    ///
    /// Returns the kernel's refusal, such as `invalid_content` naming each
    /// violation, or the failure of the request.
    pub async fn create_content(
        &self,
        kind: ContentKind,
        (root, path): (&RootId, &str),
        document: String,
        idempotency_key: &str,
    ) -> Result<ContentObject, RequestError> {
        let created = (&[collection(kind)][..], None);
        self.store_document(created, (root, path), document, idempotency_key)
            .await
    }

    /// Stores the QTI document `document` as the next version of the content
    /// object `content` of `kind`, at `path` of `root`: a path of the content
    /// object, or one that holds nothing. A test's names with `follows` the
    /// number of the version it is to follow, and is refused with
    /// `stale_version` once the test has a later one. Repeated and refused as
    /// [`Self::create_content`]. Needs the scope `content:write`.
    ///
    /// # Errors
    ///
    /// Returns the kernel's refusal, or the failure of the request.
    pub async fn create_content_version(
        &self,
        (kind, content, follows): (ContentKind, &ResourceId, Option<u32>),
        place: (&RootId, &str),
        document: String,
        idempotency_key: &str,
    ) -> Result<ContentObject, RequestError> {
        let versions = [collection(kind), content.as_str(), "versions"];
        self.store_document((&versions, follows), place, document, idempotency_key)
            .await
    }

    /// Sends `document` to the endpoint at `endpoint`, to be stored at `path`
    /// of `root`, as the version after `follows` where it is given.
    async fn store_document(
        &self,
        (endpoint, follows): (&[&str], Option<u32>),
        (root, path): (&RootId, &str),
        document: String,
        idempotency_key: &str,
    ) -> Result<ContentObject, RequestError> {
        let request = self
            .post_once(endpoint, idempotency_key)
            .query(&[("root", root.as_str()), ("path", path)])
            .query(&[("follows", follows)])
            .header(CONTENT_TYPE, XML_MEDIA_TYPE)
            .body(document);
        self.send(request).await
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

    /// Creates a test from the QTI document `document` at `path` of `root`,
    /// whose references resolve within the root, as the first version of a
    /// new test. A request repeated with the same `idempotency_key` within
    /// 24 hours creates nothing and returns the test the first created.
    /// Needs the scope `content:write`.
    ///
    /// # Errors
    ///
    /// Returns the kernel's refusal, such as `invalid_content` naming each
    /// violation, or the failure of the request.
    pub async fn create_test(
        &self,
        root: &RootId,
        path: &str,
        document: String,
        idempotency_key: &str,
    ) -> Result<Test, RequestError> {
        let request = self
            .post_once(&["tests"], idempotency_key)
            .query(&[("root", root.as_str()), ("path", path)])
            .header(CONTENT_TYPE, XML_MEDIA_TYPE)
            .body(document);
        self.send(request).await
    }

    /// Creates the next version of the test `test` from the QTI document
    /// `document`, which declares the test's QTI identifier, at `path` of
    /// `root`, and returns the test as of that version. A request repeated
    /// with the same `idempotency_key` within 24 hours creates nothing.
    /// Needs the scope `content:write`.
    ///
    /// # Errors
    ///
    /// Returns the kernel's refusal, such as `invalid_content` naming each
    /// violation, or the failure of the request.
    pub async fn create_test_version(
        &self,
        test: &TestId,
        (root, path): (&RootId, &str),
        document: String,
        idempotency_key: &str,
    ) -> Result<Test, RequestError> {
        let request = self
            .post_once(&["tests", test.as_str(), "versions"], idempotency_key)
            .query(&[("root", root.as_str()), ("path", path)])
            .header(CONTENT_TYPE, XML_MEDIA_TYPE)
            .body(document);
        self.send(request).await
    }

    /// What version `version` of the content object `id` of `collection`
    /// declares and uses.
    async fn describe(
        &self,
        collection: &str,
        id: &str,
        version: u32,
    ) -> Result<ContentDescription, RequestError> {
        let version = version.to_string();
        let path = [collection, id, "versions", &version, "description"];
        self.send_passing_over_within(self.get(&path), MAX_DESCRIPTION_BYTES)
            .await
    }
}

/// The collection of the kernel's API that holds content objects of
/// `kind`.
const fn collection(kind: ContentKind) -> &'static str {
    match kind {
        ContentKind::Item => "items",
        ContentKind::Test => "tests",
        ContentKind::Section => "sections",
        ContentKind::Stimulus => "stimuli",
    }
}
