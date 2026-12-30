//! Opening the session of a fixture.

use std::collections::BTreeMap;
use std::collections::btree_map::Entry;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use provatia_qti::pnp::{AdditionalTime, PnpDocument};
use provatia_qti::{AssessmentSection, ContextDeclaration, Identifier};
use provatia_qti_runtime::{
    Context, ItemContent, ItemSession, ItemSetup, PartWindow, TestContent, TestSession, TestSetup,
    Timestamp,
};
use serde::de::Error as _;
use serde::{Deserialize, Deserializer};
use serde_json::Value as Json;
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

use super::value::bound_each;
use super::{Refusal, content};

/// The session of the fixture being run.
#[derive(Debug)]
pub enum OpenSession {
    /// A session of an item.
    Item {
        /// The content of the item.
        content: Box<ItemContent>,
        /// The content it was opened with, once the session was re-evaluated
        /// against another version.
        delivered: Option<Box<ItemContent>>,
        /// The session.
        session: Box<ItemSession>,
    },
    /// A session of a test.
    Test {
        /// The content of the test.
        content: Box<TestContent>,
        /// The sections of its section documents, by the identifiers of the
        /// references to them.
        sections: BTreeMap<Identifier, AssessmentSection>,
        /// The session.
        session: Box<TestSession>,
    },
}

/// The content of each test read, with the sections of its section documents,
/// by the path of its document.
pub(crate) type Tests = BTreeMap<PathBuf, (TestContent, BTreeMap<Identifier, AssessmentSection>)>;

/// What an open request asks for.
#[derive(Deserialize)]
struct Request {
    subject: Subject,
    session: Creation,
}

/// The documents of the session.
#[derive(Deserialize)]
struct Subject {
    #[serde(flatten)]
    document: Document,
    pnp: Option<PathBuf>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
enum Document {
    Item(PathBuf),
    Test(PathBuf),
}

/// How the session is created.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Creation {
    #[serde(deserialize_with = "timestamp")]
    at: Timestamp,
    seed: u64,
    #[serde(default)]
    context: SuppliedContext,
    #[serde(default)]
    additional_seconds: BTreeMap<Identifier, u64>,
    #[serde(default)]
    part_schedule: Vec<ScheduledPart>,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct SuppliedContext {
    test_identifier: Option<String>,
    candidate_identifier: Option<String>,
    environment_identifier: Option<String>,
    variables: BTreeMap<Identifier, Json>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ScheduledPart {
    test_part: Identifier,
    #[serde(deserialize_with = "timestamp")]
    opens_at: Timestamp,
    #[serde(deserialize_with = "timestamp")]
    closes_at: Timestamp,
}

/// Opens the session that `request`, an open request, asks for, with the time
/// it is created at.
///
/// # Errors
///
/// When the runtime rejects its creation or does not run its content, or the
/// request or a document it names does not read.
pub fn open(request: &Json) -> Result<(OpenSession, Timestamp), Refusal> {
    open_among(&mut Tests::new(), request)
}

/// As [`open`], reading a test that `tests` lacks into them.
pub(crate) fn open_among(
    tests: &mut Tests,
    request: &Json,
) -> Result<(OpenSession, Timestamp), Refusal> {
    let Request { subject, session } = super::read(request)?;
    let at = session.at;
    let open = match subject.document {
        Document::Item(path) => {
            let content = content::item_content(&path)?;
            let setup = ItemSetup {
                seed: session.seed,
                context: session
                    .context
                    .given(|identifier| content.item().context_declaration(identifier))?,
                template_defaults: BTreeMap::new(),
                validate_responses: false,
                max_attempts: 1,
            };
            let session =
                ItemSession::with_setup(&content, setup).map_err(|_| Refusal::Rejected)?;
            OpenSession::Item {
                content: Box::new(content),
                delivered: None,
                session: Box::new(session),
            }
        }
        Document::Test(path) => {
            let read = match tests.entry(path) {
                Entry::Occupied(read) => read.into_mut(),
                Entry::Vacant(place) => {
                    let read = content::test_content(place.key())?;
                    place.insert(read)
                }
            };
            let (content, sections) = read.clone();
            let setup = TestSetup {
                additional_time: subject
                    .pnp
                    .as_deref()
                    .map(additional_time)
                    .transpose()?
                    .flatten(),
                ..session.test_setup(&content)?
            };
            let session =
                TestSession::with_setup(&content, at, setup).map_err(|_| Refusal::Rejected)?;
            OpenSession::Test {
                content: Box::new(content),
                sections,
                session: Box::new(session),
            }
        }
    };
    Ok((open, at))
}

impl Creation {
    /// The setup of a session of `content`, without the time that the
    /// candidate's PNP document adds.
    fn test_setup(self, content: &TestContent) -> Result<TestSetup, Refusal> {
        let declared = |identifier: &Identifier| content.test().context_declaration(identifier);
        Ok(TestSetup {
            context: self.context.given(declared)?,
            unit_additional_time: self
                .additional_seconds
                .into_iter()
                .map(|(unit, seconds)| (unit, Duration::from_secs(seconds)))
                .collect(),
            part_schedule: self
                .part_schedule
                .into_iter()
                .map(|part| {
                    let window = PartWindow {
                        opens: part.opens_at,
                        closes: part.closes_at,
                    };
                    (part.test_part, window)
                })
                .collect(),
            ..TestSetup::new(self.seed)
        })
    }
}

impl SuppliedContext {
    /// The context of a session whose documents declare each context variable
    /// as `declaration` gives it.
    fn given<'d>(
        self,
        declaration: impl Fn(&Identifier) -> Option<&'d ContextDeclaration>,
    ) -> Result<Context, Refusal> {
        Ok(Context {
            test_identifier: self.test_identifier,
            candidate_identifier: self.candidate_identifier,
            environment_identifier: self.environment_identifier,
            variables: bound_each(self.variables, |variable| {
                let declared = declaration(variable)?;
                Some((declared.cardinality, declared.base_type))
            })?,
        })
    }
}

/// The time that the PNP document at `path` adds.
fn additional_time(path: &Path) -> Result<Option<AdditionalTime>, Refusal> {
    let text = fs::read_to_string(path).map_err(content::at(path.display()))?;
    let document = PnpDocument::read(&text).map_err(content::at(path.display()))?;
    AdditionalTime::declared(&document).map_err(|_| Refusal::Rejected)
}

/// The RFC 3339 date-time `text`, to the millisecond, as the runtime counts
/// time.
#[must_use]
pub fn parse_timestamp(text: &str) -> Option<Timestamp> {
    let at = OffsetDateTime::parse(text, &Rfc3339).ok()?;
    Timestamp::from_unix_nanoseconds(at.unix_timestamp_nanos())
}

fn timestamp<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Timestamp, D::Error> {
    let text = String::deserialize(deserializer)?;
    parse_timestamp(&text)
        .ok_or_else(|| D::Error::custom(format!("{text} is no RFC 3339 date-time")))
}
