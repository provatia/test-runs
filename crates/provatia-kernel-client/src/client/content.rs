//! The tenant's content: items, tests, sections, and stimuli, the roots that
//! hold them, and the packages they come and go in.

use bytes::Bytes;
use reqwest::RequestBuilder;
use reqwest::header::{CONTENT_TYPE, IF_MATCH};
use serde::Serialize;
use serde::de::{Error as _, IgnoredAny};

use super::{Client, Download, HttpClient, MERGE_PATCH_MEDIA_TYPE, Tagged, joined};
use crate::error::RequestError;
use crate::identifiers::{ContentIdentifier, Cursor};
use crate::lists::{ListOrder, ListQuery, Page};
use crate::messages::{
    ContentDescription, ContentId, ContentKind, ContentObject, ContentSummary, CreateRoot,
    DeliveryOfContent, ExportContent, Import, ItemToPlace, OutcomeDescription, ReferringContent,
    Root, RootId, SectionToPlace, SupersededContent, TestId, Topic, UpdateContent,
};

/// The media type of a content package's archive.
const ZIP_MEDIA_TYPE: &str = "application/zip";

/// The media type of a QTI document.
const XML_MEDIA_TYPE: &str = "application/xml";

/// Maximum QTI document the client reads whole, in bytes: 2 MiB, the longest
/// the kernel takes, alone or in a package, as `docs/kernel.md` "Limits" gives
/// it.
const MAX_DOCUMENT_BYTES: usize = 2 * 1024 * 1024;

/// Maximum answer to an import the client reads, in bytes: 151 MB, for the
/// 65,535 entries a package may have (`qti/content-packages` "Archive
/// limits"), each named by a path of up to 1,024 bytes, which JSON writes
/// in at most 2,048, and 256 bytes beside.
const MAX_IMPORT_BYTES: usize = 65_535 * 2_304;

/// Maximum root the client reads, in bytes: 4.6 MB, for the 1,000 items and
/// the 1,000 sections the kernel places in one, each at a path as long as one
/// of [`MAX_IMPORT_BYTES`], and 256 bytes beside.
const MAX_ROOT_BYTES: usize = 2 * 1_000 * 2_304;

/// Maximum description of a content version the client reads, in bytes:
/// chosen, more than twice the memory of 128 MiB that a test may take with
/// everything it pins (`docs/kernel.md` "Limits").
const MAX_DESCRIPTION_BYTES: usize = 300_000_000;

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

/// What a package is to the content that has the QTI identifiers of its
/// documents.
#[derive(Debug, Default, Serialize)]
pub struct ImportQuery<'a> {
    /// Whether its documents are new versions of that content. The kernel
    /// refuses a package with one that differs from it otherwise.
    pub new_versions: bool,
    /// What goes before each of its identifiers, which keeps its documents
    /// apart from that content, or `None` for nothing.
    pub identifier_prefix: Option<&'a str>,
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
            .json(&UpdateContent {
                topic: Some(topic.map(str::to_owned)),
            });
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
        content: &ContentId,
        query: &ListQuery<'_>,
    ) -> Result<Page<ReferringContent>, RequestError> {
        let request = self.get(&["content", content.as_str(), "references"]);
        self.send(request.query(query)).await
    }

    /// A page of what version `version` of `test` pins in an earlier version
    /// than its latest, oldest first. Needs the scope `content:read`.
    pub async fn list_superseded_content(
        &self,
        test: &TestId,
        version: u32,
        query: &ListQuery<'_>,
    ) -> Result<Page<SupersededContent>, RequestError> {
        let version = version.to_string();
        let request = self.get(&[
            "content",
            test.as_str(),
            "versions",
            &version,
            "superseded-content",
        ]);
        self.send(request.query(query)).await
    }

    /// A page of the deliveries whose test version pins a version of `content`,
    /// an item or a stimulus, the latest first. Needs the scope
    /// `deliveries:read`.
    pub async fn list_content_deliveries<I: ContentIdentifier>(
        &self,
        content: &I,
        query: &ListQuery<'_>,
    ) -> Result<Page<DeliveryOfContent>, RequestError> {
        let request = self.get(&["content", content.borrow(), "deliveries"]);
        self.send(request.query(query)).await
    }

    /// A page of the tenant's tests that `query` asks for, newest first.
    /// Needs the scope `content:read`.
    pub async fn list_tests(
        &self,
        query: &TestQuery<'_>,
    ) -> Result<Page<ContentSummary<TestId>>, RequestError> {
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

    /// Version `version` of `content`, its document as the kernel stores it, to
    /// pass on. Needs the scope `content:read`.
    pub async fn get_content_version<I: ContentIdentifier>(
        &self,
        content: &I,
        version: u32,
    ) -> Result<Download, RequestError> {
        let version = version.to_string();
        let url = self.url(&["content", content.borrow(), "versions", &version]);
        self.download(self.http.downloads.get(url)).await
    }

    /// The document of version `version` of `content`, read whole: the kernel
    /// stores none of more than 2 MiB. Needs the scope `content:read`.
    pub async fn read_content_version<I: ContentIdentifier>(
        &self,
        content: &I,
        version: u32,
    ) -> Result<String, RequestError> {
        let version = version.to_string();
        let request = self.get(&["content", content.borrow(), "versions", &version]);
        let answer = self.exchange(request, MAX_DOCUMENT_BYTES, false).await?;
        String::from_utf8(answer.body).map_err(|error| RequestError::MalformedBody {
            status: answer.status,
            error: serde_json::Error::custom(error),
        })
    }

    /// Imports the content package `archive`, a ZIP archive that is to the
    /// content held what `query` says, into a root of its own. A request repeated with the same `idempotency_key` within
    /// 24 hours imports nothing and returns what the first imported. Each has
    /// [`HttpClient::UPLOAD_TIMEOUT`]. Needs the scope `content:write`.
    ///
    /// # Errors
    ///
    /// Returns the kernel's refusal, such as `invalid_content` naming each
    /// fault of the package, or the failure of the request.
    pub async fn import_package(
        &self,
        archive: impl Into<Bytes>,
        query: &ImportQuery<'_>,
        idempotency_key: &str,
    ) -> Result<Import, RequestError> {
        let request = self
            .post_once(&["packages"], idempotency_key)
            .query(query)
            .header(CONTENT_TYPE, ZIP_MEDIA_TYPE)
            .body(archive.into())
            .timeout(HttpClient::UPLOAD_TIMEOUT);
        // Each item and each asset takes some 250 bytes of the answer, which
        // for a package of 2,000 of both passes a mebibyte.
        self.send_passing_over_within(request, MAX_IMPORT_BYTES)
            .await
    }

    /// The content package of `content`: a test version, with what it
    /// pins, or a set of item versions, with the stimuli they refer to.
    /// Needs the scope `content:read`.
    pub async fn export_package(&self, content: &ExportContent) -> Result<Download, RequestError> {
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
            .json(&CreateRoot {
                items: Some(items.to_vec()),
                sections: Some(sections.to_vec()),
            });
        self.send_within(request, MAX_ROOT_BYTES).await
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
    /// `idempotency_key` within 24 hours stores nothing. Each has
    /// [`HttpClient::UPLOAD_TIMEOUT`]. Needs the scope `content:write`.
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
            .body(file.into())
            .timeout(HttpClient::UPLOAD_TIMEOUT);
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
