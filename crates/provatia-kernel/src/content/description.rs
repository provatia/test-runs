//! The description of a content version, as the API represents what
//! `provatia_qti` describes: what its document declares and uses, read
//! without executing it, with the documents a test or a section document
//! refers to.

use std::collections::{BTreeMap, BTreeSet};

use axum::Json;
use axum::extract::rejection::PathRejection;
use axum::extract::{Path, State};
use provatia_qti::{
    AssessmentItem, AssessmentSection, AssessmentTest, CompanionMaterialsInfo, ContextVariable,
    Description, DocumentKind, Identifier, Outcome, PartStructure, Penalty, SectionStructure,
    TestStructure, TimeLimitsDescription, VendorExtension,
};
use provatia_qti_package::{reading_bytes, resolve_href};
use provatia_service::transactions::uninterrupted;
use serde::{Serialize, Serializer};
use utoipa::ToSchema;
use utoipa::openapi::RefOr;
use utoipa::openapi::schema::{ObjectBuilder, Schema, Type};

use super::creation::DocumentTurns;
use super::documents::Document;
use super::item_summary::{AnswerScores, KeyFault};
use super::references::{self, Referenced};
use super::versions::{self, VersionPath};
use super::{Location, documents, interactions};
use crate::api::blocking;
use crate::api::problem::{ApiCredentialProblems, ApiError};
use crate::database::{Transaction, tenant_transaction};
use crate::id::{ContentId, ContentKind, RootId, TestId};
use crate::tenancy::authentication::Credential;
use crate::tenancy::scope::Scope;

/// Defines a type of the API that holds a `provatia_qti` enumeration and is
/// written as the enumeration's token. Its schema lists the tokens, and its
/// comment describes them there.
macro_rules! qti_token {
    ($(#[doc = $description:literal])+ $name:ident) => {
        $(#[doc = $description])+
        #[derive(Debug)]
        pub(crate) struct $name(pub(crate) provatia_qti::$name);

        impl Serialize for $name {
            fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
                serializer.serialize_str(self.0.token())
            }
        }

        impl utoipa::PartialSchema for $name {
            fn schema() -> RefOr<Schema> {
                ObjectBuilder::new()
                    .schema_type(Type::String)
                    .description(Some(concat!($($description),+).trim()))
                    .enum_values(Some(
                        provatia_qti::$name::ALL.iter().map(|value| value.token()),
                    ))
                    .into()
            }
        }

        impl ToSchema for $name {}
    };
}

qti_token!(
    /// How many values a variable holds: its QTI `cardinality` token.
    Cardinality
);
qti_token!(
    /// The type of a variable's values: its QTI `base-type` token.
    BaseType
);
qti_token!(
    /// Who, other than response processing, gives an outcome its value:
    /// its QTI `external-scored` token.
    ExternalScored
);
qti_token!(
    /// How a candidate moves through a test part: its QTI `navigation-mode`
    /// token.
    NavigationMode
);
qti_token!(
    /// When the responses of a test part are processed: its QTI
    /// `submission-mode` token.
    SubmissionMode
);
qti_token!(
    /// An element whose behaviour QTI leaves to a vendor, by its name.
    VendorExtensionKind
);
qti_token!(
    /// A kind of companion material that an item declares: a calculator, a
    /// ruler, a protractor, a file, or a thing that a candidate is handed.
    CompanionMaterialKind
);

/// The vendor-defined extensions that a description lists at most. One keeps a
/// test from a delivery, and each states a path and a title of up to 1,024
/// characters, of which the 100,000 elements of a document would make hundreds
/// of megabytes.
const MAX_EXTENSIONS: usize = 100;

/// What a content version declares and uses, read without executing it.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct ContentDescription {
    /// The kind of content.
    kind: ContentKind,
    /// The QTI identifier the version declares.
    #[schema(value_type = String)]
    qti_identifier: Identifier,
    /// The title the version declares.
    title: String,
    /// The root that holds the version.
    root: RootId,
    /// The version's path within the root.
    path: String,
    /// What is wrong with the key of an item; absent where nothing is.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    key_fault: Option<KeyFault>,
    /// What one answer to an item gives its `SCORE`, such as an option chosen
    /// or a gap filled: one range, or several, each once, where parts of the
    /// item score otherwise; empty where its document does not show it, and
    /// for content of another kind.
    answer_scores: Vec<AnswerScores>,
    /// Each response variable of an item whose key no candidate can give, in
    /// document order.
    unmatched_keys: Vec<UnmatchedKeyDescription>,
    /// Each response variable of an item whose mapping holds entries that no
    /// answer reaches, in document order.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    #[schema(required = false)]
    hidden_entries: Vec<HiddenEntriesDescription>,
    /// Each companion material an item declares, by kind.
    companion_materials: Vec<CompanionMaterialDescription>,
    /// Its outcome variables, in the order declared.
    outcomes: Vec<OutcomeDescription>,
    /// Each kind of interaction it uses, in order of first use: the name of
    /// its element, such as `qti-choice-interaction`, followed for a
    /// portable custom interaction by a colon and its
    /// `custom-interaction-type-identifier`. Those of a test are those of
    /// the items its version pins, and those of a section document those of
    /// the items its references name.
    interactions: Vec<String>,
    /// Its context variables, in order of first declaration: for a test,
    /// its own and then those of the items its version pins, and for a
    /// section document, those of the items its references name. A variable
    /// declared with another cardinality or base type elsewhere is listed
    /// with each.
    context_variables: Vec<ContextVariableDescription>,
    /// Whether its content plays a sound: an `audio`, a `video`, or an
    /// `object` whose media type is of either. That of a test counts the
    /// items, the section documents, and the shared stimuli its version
    /// pins, and that of a section document the items and section documents
    /// its references name; an item leaves its shared stimuli to theirs. What
    /// a portable custom interaction plays does not count, since its document
    /// does not say.
    plays_sound: bool,
    /// The sections whose items a CAT engine chooses, in document order,
    /// those of the section documents a test version pins or a section
    /// document's references name included; empty for an item or a
    /// stimulus.
    adaptive_sections: Vec<AdaptiveSectionDescription>,
    /// Each use in its document of an element whose behaviour QTI leaves to
    /// a vendor, in document order, and then the first in each item and
    /// section document that a test version pins, or that a section
    /// document's references name, in the order of their paths: the first 100
    /// of all. No test that leads to one is delivered.
    vendor_extensions: Vec<VendorExtensionDescription>,
    /// The test parts and sections of a test, with their time limits;
    /// absent for another kind of content.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    structure: Option<TestStructureDescription>,
    /// Each item a test version pins, those of the section documents it pins
    /// included, in the order of their QTI identifiers, each once; empty for
    /// another kind of content.
    items: Vec<DescribedItem>,
    /// How many questions the item of each item reference stands for, none
    /// or several, as its `data-questions` states, by the reference's
    /// identifier, those of the section documents included. An item it leaves
    /// out is one question.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    #[schema(required = false, value_type = BTreeMap<String, usize>)]
    questions: BTreeMap<Identifier, usize>,
}

impl ContentDescription {
    /// The description of a version of `kind` stored at `location`, from
    /// what `provatia_qti` describes of its document: its `description`, and
    /// its vendor-defined `extensions`.
    fn new(
        kind: ContentKind,
        location: Location,
        description: Description,
        extensions: Vec<VendorExtension>,
    ) -> Self {
        let (sections, structure) = match description.kind {
            DocumentKind::Test(sections, structure) => (Some(sections), Some(structure)),
            DocumentKind::Section(sections) => (Some(sections), None),
            DocumentKind::Item(..) | DocumentKind::Stimulus => (None, None),
        };
        let (adaptive_sections, questions) =
            sections.map_or_default(|sections| (sections.adaptive_sections, sections.questions));
        let vendor_extensions = extensions
            .into_iter()
            .take(MAX_EXTENSIONS)
            .filter_map(|extension| {
                VendorExtensionDescription::of(&location.path, &description.title, extension)
            })
            .collect();
        let adaptive_sections = adaptive_sections
            .into_iter()
            .map(|section| AdaptiveSectionDescription {
                identifier: section.identifier,
                engine: section.engine,
            })
            .collect();
        Self {
            kind,
            qti_identifier: description.identifier,
            title: description.title,
            root: location.root,
            path: location.path,
            key_fault: None,
            answer_scores: Vec::new(),
            unmatched_keys: Vec::new(),
            hidden_entries: Vec::new(),
            companion_materials: Vec::new(),
            outcomes: description
                .outcomes
                .into_iter()
                .map(OutcomeDescription::from)
                .collect(),
            interactions: interactions::names(&description.interactions),
            context_variables: description
                .context_variables
                .into_iter()
                .map(ContextVariableDescription::from)
                .collect(),
            plays_sound: description.plays_sound,
            adaptive_sections,
            vendor_extensions,
            structure: structure.map(TestStructureDescription::from),
            items: Vec::new(),
            questions,
        }
    }

    /// Lists `extensions` too, those of the documents that its own names, up
    /// to [`MAX_EXTENSIONS`] in all.
    fn extend_extensions(&mut self, extensions: Vec<VendorExtensionDescription>) {
        self.vendor_extensions.extend(extensions);
        self.vendor_extensions.truncate(MAX_EXTENSIONS);
    }
}

#[utoipa::path(
    get,
    path = "/content/{content}/versions/{version}/description",
    operation_id = "describe_content_version",
    tag = "content",
    summary = "Describe a version of a content object",
    description = "What the version declares and uses, read without executing it: its outcome variables with their declared ranges, the interactions of an item or of the items a test pins or a section document refers to, the adaptive sections with the CAT engine each references, those of the section documents a test pins included, and its uses of elements whose behaviour QTI leaves to a vendor, with the first of each document that a test pins or a section document refers to.",
    params(
        ("content" = ContentId, Path, description = "The content object"),
        ("version" = u32, Path, minimum = 1, description = "The version's number, counted from 1")
    ),
    responses(
        (status = 200, description = "The version's description", body = ContentDescription),
        (status = 422, description = "The version is of a section document that takes too much memory with what it leads to: `invalid_content`, naming it in `errors`; or the query holds a parameter that the endpoint does not take: `invalid_request`"),
        ApiCredentialProblems,
    ),
    security(("api_credential" = ["content:read"])),
)]
pub(crate) async fn describe(
    credential: Credential,
    State(DocumentTurns(documents)): State<DocumentTurns>,
    path: Result<Path<VersionPath>, PathRejection>,
) -> Result<Json<ContentDescription>, ApiError> {
    credential.require(Scope::ContentRead)?;
    let Path(path) = path?;
    let turn = documents.take().await?;
    // Reading goes on when the client leaves, so the turn does too.
    uninterrupted(async move {
        let _turn = turn;
        read(&credential, path).await.map(Json)
    })
    .await
}

/// The description of the version that `path` names.
async fn read(credential: &Credential, path: VersionPath) -> Result<ContentDescription, ApiError> {
    let mut transaction = tenant_transaction(&credential.database, credential.tenant).await?;
    let (id, stored) = versions::load(&mut transaction, path).await?;
    let location = stored.location;
    let document: Document = documents::read_stored_one(&location, &stored.document).await?;
    let description = match document {
        Document::Item(item) => {
            blocking::run(move || {
                let extensions = item.vendor_extensions();
                let description = item.describe();
                Ok(ContentDescription {
                    key_fault: KeyFault::of(&item),
                    answer_scores: AnswerScores::of(&item),
                    unmatched_keys: unmatched_keys(&item),
                    hidden_entries: hidden_entries(&item),
                    companion_materials: companion_materials(&item),
                    ..ContentDescription::new(id.kind, location, description, extensions)
                })
            })
            .await?
        }
        Document::Stimulus(stimulus) => {
            blocking::run(move || {
                let description = stimulus.describe();
                Ok(ContentDescription::new(
                    id.kind,
                    location,
                    description,
                    Vec::new(),
                ))
            })
            .await?
        }
        Document::Test(test) => {
            let version = (TestId::from(id.uuid), stored.version);
            describe_test(&mut transaction, version, location, test).await?
        }
        Document::Section(section) => describe_section(&mut transaction, location, section).await?,
    };
    transaction.commit().await?;
    Ok(description)
}

/// The description of the version `(id, version)` of a test, whose document
/// `test` is stored at `location`, with the items and section documents that
/// the version pins.
async fn describe_test(
    transaction: &mut Transaction,
    (id, version): (TestId, i32),
    location: Location,
    test: AssessmentTest,
) -> Result<ContentDescription, ApiError> {
    let referenced = references::read_pinned(transaction, id, version).await?;
    blocking::run(move || {
        let documents = ByReference {
            referenced: &referenced,
            path: &location.path,
        };
        let description = test.describe(
            |document, href| documents.item(document, href),
            |document, href| documents.section(document, href),
        );
        let extensions = test.vendor_extensions();
        let items: BTreeMap<&Identifier, &Description> = referenced
            .items
            .values()
            .map(|item| (&item.description.identifier, &item.description))
            .collect();
        let items = items.into_values().map(DescribedItem::of).collect();
        let plays_sound = description.plays_sound || referenced.plays_sound;
        let mut described =
            ContentDescription::new(ContentKind::Test, location.clone(), description, extensions);
        described.extend_extensions(extensions_in(&referenced));
        Ok(ContentDescription {
            plays_sound,
            items,
            ..described
        })
    })
    .await
}

/// The description of the section document `section`, stored at `location`,
/// with the items and section documents its references name now, by path
/// within its root.
async fn describe_section(
    transaction: &mut Transaction,
    location: Location,
    section: AssessmentSection,
) -> Result<ContentDescription, ApiError> {
    let document = (&location, reading_bytes(&section.to_xml()));
    let referenced = references::resolve_section(transaction, document, &section).await?;
    blocking::run(move || {
        let documents = ByReference {
            referenced: &referenced,
            path: &location.path,
        };
        let description = section.describe(
            |document, href| documents.item(document, href),
            |document, href| documents.section(document, href),
        );
        let extensions = section.vendor_extensions();
        let mut described = ContentDescription::new(
            ContentKind::Section,
            location.clone(),
            description,
            extensions,
        );
        described.extend_extensions(extensions_in(&referenced));
        Ok(described)
    })
    .await
}

/// An item a test version pins, as its document declares it.
#[derive(Debug, Serialize, ToSchema)]
struct DescribedItem {
    /// Its QTI identifier.
    #[schema(value_type = String)]
    qti_identifier: Identifier,
    /// Its title.
    title: String,
    /// Its outcome variables that something other than response processing
    /// gives their values, in the order declared.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    #[schema(required = false)]
    externally_scored: Vec<OutcomeDescription>,
}

impl DescribedItem {
    /// The item that `description` describes.
    fn of(description: &Description) -> Self {
        let outcomes = description.outcomes.iter();
        Self {
            qti_identifier: description.identifier.clone(),
            title: description.title.clone(),
            externally_scored: outcomes
                .filter(|outcome| outcome.external_scored.is_some())
                .cloned()
                .map(OutcomeDescription::from)
                .collect(),
        }
    }
}

/// A response variable whose key no candidate can give.
#[derive(Debug, Serialize, ToSchema)]
struct UnmatchedKeyDescription {
    /// The response variable.
    #[schema(value_type = String)]
    variable: Identifier,
    /// The values of its correct response, or of its mapping where that gives
    /// points, that no candidate can give, in alphabetical order: an
    /// identifier that is no option, or a pair that the interaction does not
    /// make, such as `T1 G3`.
    #[schema(value_type = Vec<String>)]
    values: BTreeSet<String>,
    /// How many values of its correct response a candidate can give at most,
    /// where it holds more; absent otherwise.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    most: Option<u64>,
    /// The identifiers of the options, in document order.
    #[schema(value_type = Vec<String>)]
    options: Vec<Identifier>,
    /// The line its declaration begins on, counted from 1.
    line: usize,
    /// The column its declaration begins at, counted from 1.
    column: usize,
}

/// The keys of `item` that no candidate can give.
fn unmatched_keys(item: &AssessmentItem) -> Vec<UnmatchedKeyDescription> {
    let keys = item.unmatched_keys().into_iter();
    // Every stored document was read from its text, which gives each
    // declaration the position it was read from.
    keys.filter_map(|key| {
        let position = key.location.position()?;
        Some(UnmatchedKeyDescription {
            variable: key.variable,
            values: key.values,
            most: key.most,
            options: key.options,
            line: position.line(),
            column: position.column(),
        })
    })
    .collect()
}

/// The entries that no answer reaches in the mapping of a response variable.
#[derive(Debug, Serialize, ToSchema)]
struct HiddenEntriesDescription {
    /// The response variable.
    #[schema(value_type = String)]
    variable: Identifier,
    /// The `map-key` of each, in document order: an entry before it matches
    /// every answer that it matches, and gives another value.
    keys: Vec<String>,
}

/// The entries of the mappings of `item` that no answer reaches.
fn hidden_entries(item: &AssessmentItem) -> Vec<HiddenEntriesDescription> {
    let hidden = item.hidden_entries().into_iter();
    hidden
        .map(|hidden| HiddenEntriesDescription {
            variable: hidden.variable,
            keys: hidden.keys,
        })
        .collect()
}

/// A material that an item declares for its candidates.
#[derive(Debug, Serialize, ToSchema)]
struct CompanionMaterialDescription {
    /// Its kind.
    kind: CompanionMaterialKind,
    /// What its author calls it: the label of a file, and the description of
    /// anything else; absent where there is none.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    title: Option<String>,
}

/// The companion materials that `item` declares.
fn companion_materials(item: &AssessmentItem) -> Vec<CompanionMaterialDescription> {
    let declared = item.companion_materials_info.iter();
    declared
        .flat_map(CompanionMaterialsInfo::materials)
        .map(|(kind, title)| CompanionMaterialDescription {
            kind: CompanionMaterialKind(kind),
            title: title.map(str::to_owned),
        })
        .collect()
}

/// A section whose items a CAT engine chooses.
#[derive(Debug, Serialize, ToSchema)]
struct AdaptiveSectionDescription {
    /// The `identifier` of its `qti-assessment-section`.
    #[schema(value_type = String)]
    identifier: Identifier,
    /// The `href` of its `qti-adaptive-engine-ref`, which names the CAT
    /// engine, as written.
    engine: String,
}

/// The test parts and sections of a test, in order.
#[derive(Debug, Serialize, ToSchema)]
struct TestStructureDescription {
    /// The test's own time limits.
    time_limits: TimeLimitsSeconds,
    /// Whether a review can show the solution of any of its questions: the
    /// item session control in force for it has `allow-review` and
    /// `show-solution` true.
    shows_solutions: bool,
    /// What the rules of the test itself may take for a wrong answer, and for
    /// none, beside what those of its items do; absent where they take nothing.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    penalty: Option<PenaltyDescription>,
    /// Its test parts.
    parts: Vec<PartStructureDescription>,
}

impl From<TestStructure> for TestStructureDescription {
    fn from(structure: TestStructure) -> Self {
        Self {
            time_limits: structure.time_limits.into(),
            shows_solutions: structure.shows_solutions,
            penalty: structure.penalty.map(Into::into),
            parts: structure.parts.into_iter().map(Into::into).collect(),
        }
    }
}

/// The time limits of a test, a test part, or a section, in seconds.
#[derive(Debug, Serialize, ToSchema)]
struct TimeLimitsSeconds {
    /// Its `min-time`, when declared.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    minimum_seconds: Option<f64>,
    /// Its `max-time`, its time limit, when declared.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    maximum_seconds: Option<f64>,
}

impl From<TimeLimitsDescription> for TimeLimitsSeconds {
    fn from(limits: TimeLimitsDescription) -> Self {
        Self {
            minimum_seconds: limits.minimum_seconds,
            maximum_seconds: limits.maximum_seconds,
        }
    }
}

/// A test part, with its sections.
#[derive(Debug, Serialize, ToSchema)]
struct PartStructureDescription {
    /// The `identifier` of its `qti-test-part`.
    #[schema(value_type = String)]
    identifier: Identifier,
    /// Its `title`, when it has one.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    title: Option<String>,
    /// How a candidate moves through its items.
    navigation_mode: NavigationMode,
    /// When its responses are processed.
    submission_mode: SubmissionMode,
    /// Its own time limits.
    time_limits: TimeLimitsSeconds,
    /// The context variable that chooses it for a candidate, one of several
    /// identifiers, where its only `qti-pre-condition` asks whether they hold
    /// its own.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(value_type = String, required = false, nullable = false)]
    chosen_by: Option<Identifier>,
    /// Whether an attempt that is given no value of that variable is presented
    /// the part, because the variable's default holds its identifier; stated
    /// with `chosen_by`.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    presented_unchosen: Option<bool>,
    /// Its sections in document order, those its sections hold, inline or
    /// in a section document the version pins, each after the section
    /// that holds it.
    sections: Vec<SectionStructureDescription>,
}

impl From<PartStructure> for PartStructureDescription {
    fn from(part: PartStructure) -> Self {
        let choice = part.chosen_by;
        Self {
            identifier: part.identifier,
            title: part.title,
            navigation_mode: NavigationMode(part.navigation_mode),
            submission_mode: SubmissionMode(part.submission_mode),
            time_limits: part.time_limits.into(),
            presented_unchosen: choice.as_ref().map(|choice| choice.presented_unchosen),
            chosen_by: choice.map(|choice| choice.variable),
            sections: part
                .sections
                .into_iter()
                .map(SectionStructureDescription::from)
                .collect(),
        }
    }
}

/// A section of a test part.
#[derive(Debug, Serialize, ToSchema)]
struct SectionStructureDescription {
    /// How many sections hold it: 0 for one its test part holds, and one
    /// more than the nearest section before it of one less for one that
    /// section holds.
    depth: usize,
    /// The `identifier` of its `qti-assessment-section`.
    #[schema(value_type = String)]
    identifier: Identifier,
    /// Its title.
    title: String,
    /// Whether candidates are told of it.
    visible: bool,
    /// Its own time limits.
    time_limits: TimeLimitsSeconds,
    /// The `identifier` of each item reference it holds itself, in
    /// document order.
    #[schema(value_type = Vec<String>)]
    item_references: Vec<Identifier>,
    /// How many of its members its selection presents, when it selects.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    presented: Option<i32>,
    /// What a wrong answer to an item it holds itself takes, and no answer;
    /// absent where the documents of its items show that neither takes points.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    penalty: Option<PenaltyDescription>,
}

/// That a wrong answer, or none, takes points away, or may.
#[derive(Debug, Serialize, ToSchema)]
struct PenaltyDescription {
    /// What a wrong answer takes: `points` where each question of which one
    /// takes some shows it.
    wrong_answer: Cost,
    /// What a question left unanswered takes: `points` where one shows it.
    no_answer: Cost,
}

provatia_api::named_values! {
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum Cost(
        "what an answer takes",
        "What an answer takes from the score."
    ) {
        /// Nothing.
        Nothing = "nothing",
        /// Perhaps points: the rules hold what can take some, and do not show
        /// when they do.
        NotShown = "not_shown",
        /// Points.
        Points = "points",
    }
}

impl From<Penalty> for PenaltyDescription {
    fn from(penalty: Penalty) -> Self {
        let [wrong_answer, no_answer] =
            [penalty.wrong_answer, penalty.no_answer].map(|cost| match cost {
                provatia_qti::Cost::Nothing => Cost::Nothing,
                provatia_qti::Cost::NotShown => Cost::NotShown,
                provatia_qti::Cost::Points => Cost::Points,
            });
        Self {
            wrong_answer,
            no_answer,
        }
    }
}

impl From<SectionStructure> for SectionStructureDescription {
    fn from(section: SectionStructure) -> Self {
        Self {
            depth: section.depth,
            identifier: section.identifier,
            title: section.title,
            visible: section.visible,
            time_limits: section.time_limits.into(),
            item_references: section.item_references,
            presented: section.presented,
            penalty: section.penalty.map(Into::into),
        }
    }
}

/// A use of an element whose behaviour QTI leaves to a vendor.
#[derive(Debug, Serialize, ToSchema)]
struct VendorExtensionDescription {
    /// The element.
    kind: VendorExtensionKind,
    /// The path within the root of the document that holds it.
    path: String,
    /// The title of that document.
    title: String,
    /// The line it is at in that document, counted from 1.
    line: usize,
    /// The column it is at, counted from 1 in characters.
    column: usize,
}

impl VendorExtensionDescription {
    /// The description of `extension` in the document at `path` titled
    /// `title`. Every stored document was read from its text, which gives
    /// each extension the position it was read from.
    fn of(path: &str, title: &str, extension: VendorExtension) -> Option<Self> {
        let position = extension.location.position()?;
        Some(Self {
            kind: VendorExtensionKind(extension.kind),
            path: path.to_owned(),
            title: title.to_owned(),
            line: position.line(),
            column: position.column(),
        })
    }
}

/// The first vendor-defined extension of each document that `referenced`
/// holds, in the order of their paths.
fn extensions_in(referenced: &Referenced) -> Vec<VendorExtensionDescription> {
    let sections = referenced.sections.iter().map(|(path, held)| {
        let extension = held.section.vendor_extensions().first().copied();
        (path, held.section.title.as_str(), extension)
    });
    let items = referenced
        .items
        .iter()
        .map(|(path, item)| (path, item.description.title.as_str(), item.vendor_extension));
    let mut extensions: Vec<_> = sections
        .chain(items)
        .filter_map(|(path, title, extension)| {
            VendorExtensionDescription::of(path, title, extension?)
        })
        .collect();
    extensions.sort_by(|one, other| one.path.cmp(&other.path));
    extensions
}

/// An outcome variable as declared.
#[derive(Debug, Serialize, ToSchema)]
struct OutcomeDescription {
    /// The `identifier` of its `qti-outcome-declaration`.
    #[schema(value_type = String)]
    identifier: Identifier,
    /// How many values it holds.
    cardinality: Cardinality,
    /// The type of its values; absent for a record.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    base_type: Option<BaseType>,
    /// The least value it normally takes, when declared.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    minimum: Option<f64>,
    /// The greatest value it normally takes, when declared.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    maximum: Option<f64>,
    /// The least value that counts as mastered, its `mastery-value`, when
    /// declared.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    mastery: Option<f64>,
    /// Who, other than response processing, gives it its value, when its
    /// declaration's `external-scored` names one.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    external_scored: Option<ExternalScored>,
    /// The audiences its declaration's `view` names, such as `candidate`,
    /// when it declares one.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    view: Option<Vec<String>>,
    /// What its value means, when its declaration's `interpretation` says.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    interpretation: Option<String>,
    /// The `source-value` of each entry of its lookup table that no number
    /// reaches, in document order, since an entry before it matches every
    /// number that it matches, and gives another value.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    #[schema(required = false)]
    unreached_entries: Vec<String>,
}

impl From<Outcome> for OutcomeDescription {
    fn from(outcome: Outcome) -> Self {
        Self {
            identifier: outcome.identifier,
            cardinality: Cardinality(outcome.cardinality),
            base_type: outcome.base_type.map(BaseType),
            minimum: outcome.minimum,
            maximum: outcome.maximum,
            mastery: outcome.mastery,
            external_scored: outcome.external_scored.map(ExternalScored),
            view: outcome
                .view
                .map(|views| views.0.iter().map(ToString::to_string).collect()),
            interpretation: outcome.interpretation,
            unreached_entries: outcome.unreached_entries,
        }
    }
}

/// A context variable as declared.
#[derive(Debug, Serialize, ToSchema)]
struct ContextVariableDescription {
    /// The `identifier` of its `qti-context-declaration`.
    #[schema(value_type = String)]
    identifier: Identifier,
    /// How many values it holds.
    cardinality: Cardinality,
    /// The type of its values; absent for a record.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    base_type: Option<BaseType>,
}

impl From<ContextVariable> for ContextVariableDescription {
    fn from(variable: ContextVariable) -> Self {
        Self {
            identifier: variable.identifier,
            cardinality: Cardinality(variable.cardinality),
            base_type: variable.base_type.map(BaseType),
        }
    }
}

/// The documents a test or a section document at `path` refers to, which
/// give the description of the item and the section document a reference
/// names, from the name of the section document that holds it, or `None`
/// for the document at `path`, and its `href`, as `provatia_qti` describes
/// a test or a section document with them.
struct ByReference<'r> {
    referenced: &'r Referenced,
    path: &'r str,
}

impl<'r> ByReference<'r> {
    /// The description of the item the reference `href` of `document`
    /// names.
    fn item(&self, document: Option<&str>, href: &str) -> Option<&'r Description> {
        let resolved = resolve_href(document.unwrap_or(self.path), href)?;
        let held = self.referenced.items.get(resolved.as_str())?;
        Some(&held.description)
    }

    /// The section document the reference `href` of `document` names, with
    /// the path that names it.
    fn section(
        &self,
        document: Option<&str>,
        href: &str,
    ) -> Option<(&'r str, &'r AssessmentSection)> {
        let resolved = resolve_href(document.unwrap_or(self.path), href)?;
        let held = self.referenced.sections.get(resolved.as_str())?;
        Some((held.path.as_str(), &held.section))
    }
}
