//! Admission: a candidate's access code, accepted, makes their entry wait
//! and gives their browser an entry token, with which it follows the
//! entry's state until an invigilator admits it; the candidate then starts
//! their attempt, which the kernel starts, or goes on with the one open. The
//! module owns no table, and composes the entries, their tokens,
//! examinations, and candidate records that entering, admitting, and
//! starting read.

mod allowance;
pub(crate) mod bearer;
pub(crate) mod candidate;
pub(crate) mod endpoints;
pub mod entry_tokens;
mod penalty;
pub(crate) mod start_codes;
pub(crate) mod unanswered_starts;

use provatia_service::sealing::SealingKeys;
use serde::Serialize;
use std::collections::{BTreeMap, HashSet};
use std::fmt;
use thiserror::Error;
use utoipa::ToSchema;

use provatia_kernel_client::{Attempt, AttemptId, CandidateId, DeliveryId, TestId};
use provatia_qti::pnp::PnpDocument;
use serde_json::json;
use sqlx::{PgConnection, PgPool};
use time::OffsetDateTime;

use self::allowance::{CandidatePart, TestOfEntry};
use self::entry_tokens::{EntryToken, EntryTokenEnd, Standing};
use self::penalty::CandidatePenalty;
use crate::candidates;
use crate::database::directory_transaction;
use crate::examinations::context::ContextValues;
use crate::examinations::entries::{
    self, AdmittedAttempt, AttemptEnd, Entry, EntryQuery, EntryState, StartedAttempt,
};
use crate::examinations::kernel_requests::{self, Asked};
use crate::examinations::supports::OfferedSupports;
use crate::examinations::window::Window;
use crate::examinations::{
    self, Admission, CandidatesRead, DeviceCheck, Examination, ExaminationState, ResultsReleased,
    SolutionsShown, access_codes,
};
use crate::id::{EntryId, ExaminationId, OrganizationId};
use crate::organizations;
use crate::records::Event;
use crate::records::event_type::EventType;
use crate::results::candidate::CandidateOutcome;
use crate::results::ranks::DecidingAttempt;

/// The entry whose access code the candidate typed as `typed`, with its
/// organisation, if an entry of the installation has it.
pub(crate) async fn entry_of_code(
    pool: &PgPool,
    key: &SealingKeys,
    typed: &str,
) -> Result<Option<(OrganizationId, EntryId)>, sqlx::Error> {
    let Some(code) = access_codes::read(typed) else {
        return Ok(None);
    };
    let mut directory = directory_transaction(pool).await?;
    let digests: Vec<_> = key
        .each()
        .map(|key| access_codes::digest(key, code.as_bytes()))
        .collect();
    let found = entries::load_by_access_code(&mut directory, &digests).await?;
    directory.commit().await?;
    Ok(found)
}

/// What an accepted access code did.
pub(crate) struct Entered {
    /// The entry's examination.
    pub(crate) examination: Examination,
    /// The secret of the entry token issued.
    pub(crate) entry_token: String,
    /// The entry token issued.
    pub(crate) token: EntryToken,
    /// The state the code moved the entry to: `waiting`, or `admitted` in
    /// an examination that admits automatically; `None` after the end of
    /// admission, which leaves an entry with no open attempt as it is.
    pub(crate) moved_to: Option<EntryState>,
    /// The open attempt that its candidate goes on with, at once or once an
    /// invigilator admits the entry again, if any.
    pub(crate) open_attempt: Option<AttemptId>,
}

impl fmt::Debug for Entered {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Entered")
            .field("examination", &self.examination.id)
            .field("token", &self.token)
            .field("moved_to", &self.moved_to)
            .finish_non_exhaustive()
    }
}

/// An access code that is not accepted, which changed nothing.
#[derive(Debug, Error)]
pub(crate) enum EntryError {
    /// No entry has it, or its examination is a draft.
    #[error("no entry of a published or closed examination has the access code")]
    Unknown,
    /// Its entry is withdrawn.
    #[error("the entry is withdrawn from the examination")]
    Withdrawn,
    /// The examination, or the entry's room of the name, opens at the time
    /// given.
    #[error("the examination is not open")]
    NotOpen(OffsetDateTime, Option<String>),
    /// The entry has made the attempts the examination allows.
    #[error("the entry has made as many attempts as the examination allows")]
    AttemptLimitReached,
    /// Staff terminated the entry's last attempt.
    #[error("staff terminated the last attempt of the entry, so it makes no other")]
    Terminated,
    /// The entry was moved to the examination of the title, which opens at
    /// the time given.
    #[error("the entry was moved to another examination")]
    Moved(String, OffsetDateTime),
    /// The database failed.
    #[error("the entry cannot be read or changed")]
    Database(#[from] sqlx::Error),
}

/// Accepts the access code of `entry`, of `organization`, which `transaction`
/// acts for, and issues an entry token. In a published examination, an entry
/// whose attempt is open waits for admission at any time, and any other from
/// `opens_at` to `closes_at` while it has attempts left and staff did not
/// terminate its last (`specs/platform/admission` "No attempt after a
/// termination"); the entry token it waited with before ends, and so does the
/// one it was admitted with when no attempt is open, which would start one. In
/// an examination that admits automatically, the entry is admitted at once,
/// and the entry token it was admitted with before ends. After the end of
/// admission, before it for an entry that may make no other attempt and whose
/// candidate may read what was released as the last was completed, and while a
/// result of it awaits its candidate's choice (`specs/platform/results-release`
/// "Access code while the choice is open" and "Cancelled result kept after
/// all"), an entry with no open attempt stays as it is, and the entry token
/// reads it, its released results, and the result to choose.
///
/// The examination is locked before the entry, as its close locks them, so
/// that no entry comes to wait in an examination being closed.
///
/// # Errors
///
/// Returns why the access code is not accepted, or the database's error.
pub(crate) async fn enter(
    transaction: &mut PgConnection,
    (organization, entry): (OrganizationId, EntryId),
) -> Result<Entered, EntryError> {
    let found = entries::load(transaction, entry)
        .await?
        .ok_or(EntryError::Unknown)?;
    let examination = examinations::lock_shared(transaction, found.examination)
        .await?
        .ok_or(EntryError::Unknown)?;
    let locked = entries::lock(transaction, entry)
        .await?
        .ok_or(EntryError::Unknown)?;
    if locked.state == EntryState::Withdrawn {
        // `specs/platform/admission` "Code of a moved entry" and "Code of a
        // withdrawn entry".
        return Err(
            match examinations::moves::moved_to(transaction, entry).await? {
                Some((title, opens_at)) => EntryError::Moved(title, opens_at),
                None => EntryError::Withdrawn,
            },
        );
    }
    if examination.state == ExaminationState::Draft {
        return Err(EntryError::Unknown);
    }
    let attempts = if locked.open_attempt || locked.attempts == 0 {
        Vec::new()
    } else {
        entries::list_attempts_of(transaction, entry).await?
    };
    let last = last_completed(&attempts);
    // `specs/platform/results-release` "Result read before the close".
    let has_ended = !locked.open_attempt && attempts_left(&examination, &locked, last) == 0;
    let read_before_close = examination.settings.results_released == ResultsReleased::AtCompletion
        && results_readable(&locked, &examination)
        && has_ended;
    // One cancelled may be chosen again at any time, so that no attempt waits
    // for it.
    let choosing = match result_choice(&attempts, &examination) {
        Some(ResultChoice::Open) => true,
        Some(ResultChoice::Reopened) => has_ended,
        Some(ResultChoice::Kept | ResultChoice::Cancelled) | None => false,
    };
    let window = examination.window_in(locked.room.as_deref());
    let waiting = examination.state == ExaminationState::Published
        && (locked.open_attempt || examination.read_at < window.closes_at())
        && !read_before_close
        && !choosing;
    if waiting && !locked.open_attempt {
        if examination.read_at < window.opens_at() {
            return Err(EntryError::NotOpen(window.opens_at(), locked.room));
        }
        if last.is_some_and(|last| last.terminated) {
            return Err(EntryError::Terminated);
        }
        if locked.attempts >= i64::from(examination.settings.attempt_limit) {
            return Err(EntryError::AttemptLimitReached);
        }
    }
    let moved_to = waiting.then_some(match examination.settings.admission {
        Admission::Invigilator => EntryState::Waiting,
        Admission::Automatic => EntryState::Admitted,
    });
    if let Some(to) = moved_to {
        // The browser admitted before keeps an open attempt until an
        // invigilator admits this one; one that would start an attempt, and
        // any under automatic admission, ends now.
        let ended = [entry];
        let (waiting, replaced) = (Standing::Waiting, Standing::Replaced);
        entry_tokens::update_standing(transaction, &ended, waiting, replaced).await?;
        if !locked.open_attempt || to == EntryState::Admitted {
            let admitted = Standing::Admitted;
            entry_tokens::update_standing(transaction, &ended, admitted, replaced).await?;
        }
        if locked.state != to {
            let changes = [(entry, to)];
            entries::update_state(transaction, &changes, &[locked.state]).await?;
        }
    }
    let standing = match moved_to {
        Some(EntryState::Admitted) => Standing::Admitted,
        Some(_) => Standing::Waiting,
        None => Standing::Reading,
    };
    Ok(Entered {
        examination,
        entry_token: entry_tokens::insert(transaction, organization, entry, standing).await?,
        token: EntryToken { entry, standing },
        moved_to,
        open_attempt: locked.attempt.filter(|_| waiting && locked.open_attempt),
    })
}

provatia_api::named_values! {
    /// Where the choice to keep or cancel a result of an entry stands.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub(crate) enum ResultChoice(
        "a state of a result's choice",
        "Where the choice to keep or cancel the result of the entry's last completed attempt stands, or that of \
         the last one cancelled that may be kept after all."
    ) {
        /// The candidate may keep or cancel it until the examination closes.
        Open = "open",
        /// It is kept, by the candidate or by the close.
        Kept = "kept",
        /// The candidate cancelled it, and it is not released.
        Cancelled = "cancelled",
        /// The candidate cancelled it, and a rescoring has changed its scores
        /// since: it stays cancelled, and the candidate may keep it at any time.
        Reopened = "reopened",
    }
}

/// Where the choice of a result among those of `attempts`, those of an entry of
/// `examination` in the order they started, stands, where the examination
/// offers the choice.
fn result_choice(attempts: &[AdmittedAttempt], examination: &Examination) -> Option<ResultChoice> {
    let last = last_completed(attempts).filter(|_| examination.settings.candidates_may_cancel)?;
    let choice = match result_to_choose(attempts, examination) {
        Some(made) if made.cancelled() => ResultChoice::Reopened,
        Some(_) => ResultChoice::Open,
        None if last.cancelled() => ResultChoice::Cancelled,
        // A result not chosen by the close is kept.
        None => ResultChoice::Kept,
    };
    Some(choice)
}

/// The one of `attempts`, those of an entry of `examination` in the order they
/// started, whose result its candidate is to keep or cancel first: the last
/// completed, until they chose or the examination closed, and then the last one
/// they cancelled that they may keep after all.
pub(crate) fn result_to_choose<'a>(
    attempts: &'a [AdmittedAttempt],
    examination: &Examination,
) -> Option<&'a AdmittedAttempt> {
    last_completed(attempts)
        .filter(|last| last.chosen.is_none() && examination.choosing())
        .or_else(|| attempts.iter().rfind(|made| made.reopened))
        .filter(|_| examination.settings.candidates_may_cancel)
}

/// The last of `attempts`, in the order they started, that is completed.
pub(crate) fn last_completed(attempts: &[AdmittedAttempt]) -> Option<&AdmittedAttempt> {
    attempts.iter().rev().find(|attempt| attempt.completed)
}

/// What a candidate reads of their entry.
#[derive(Debug, Clone, PartialEq, Serialize, ToSchema)]
#[schema(as = CandidateEntry)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each holds of an entry or not, apart from the others"
)]
pub(crate) struct Followed {
    /// The entry's state, as the browser of the entry token stands to it:
    /// while the entry waits for another browser, the one admitted before
    /// reads `admitted`.
    pub(crate) state: EntryState,
    /// Whether the entry has an attempt that is not completed, which goes on
    /// once the entry is admitted, its time running meanwhile; an admitted
    /// entry without one waits for its candidate to start it.
    pub(crate) attempt_open: bool,
    /// How the entry's last attempt ended, once the state is `completed`,
    /// where it is known. An examination may be `closed` before that: a
    /// page that waits for it asks on while `attempt_open` is true.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    pub(crate) attempt_end: Option<AttemptEnd>,
    /// The examination's state: once it is `closed`, the candidate takes
    /// no attempt and may read only released results.
    pub(crate) examination_state: ExaminationState,
    /// Whether the examination is suspended, and starts no attempt until an
    /// invigilator resumes it.
    pub(crate) examination_suspended: bool,
    /// Whether the examination admits no entry to a new attempt: it is
    /// closed, or its `closes_at` has passed.
    pub(crate) admission_closed: bool,
    /// Whether the candidate may read results of the entry, which
    /// `GET /v1/entry/results` returns: they are released, and the
    /// examination lets its candidates read them.
    pub(crate) results_readable: bool,
    /// What the examination lets its candidates read once their result is
    /// released, without the solutions where its test shows none.
    pub(crate) candidates_read: CandidatesRead,
    /// Who admits the examination's entries, whom a candidate whose details
    /// are not theirs tells.
    pub(crate) admitted_by: Admission,
    /// What the candidate checks before Start, on the start page.
    pub(crate) device_check: DeviceCheck,
    /// When the examination releases its results: by staff after its close,
    /// or as each attempt is completed.
    pub(crate) results_released: ResultsReleased,
    /// Whether the examination's candidates may cancel a result.
    pub(crate) candidates_may_cancel: bool,
    /// Whether a start of the examination's attempts carries the start
    /// code that the invigilator announces.
    pub(crate) start_code: bool,
    /// Where the choice to keep or cancel the result of the entry's last
    /// completed attempt stands, where the examination offers the choice and
    /// an attempt is completed: `open` until the candidate chooses with
    /// `POST /v1/entry/attempts/{attempt}/choice`, or the examination closes;
    /// and `reopened` where a rescoring changed one they cancelled, which they
    /// may keep at any time.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    pub(crate) result_choice: Option<ResultChoice>,
    /// The examination, where its score board is on, whose board is at
    /// `board.html#` and its identifier beside the candidate pages, and
    /// shows the entry's number and released values.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(value_type = Option<ExaminationId>, required = false, nullable = false)]
    pub(crate) score_board: Option<ExaminationId>,
    /// Whether the examination is taken in Safe Exam Browser, whose end
    /// page offers to leave the browser at `quit.html` beside the candidate
    /// pages.
    pub(crate) safe_exam_browser: bool,
    /// The candidate's name.
    pub(crate) name: String,
    /// The candidate's reference.
    pub(crate) reference: String,
    /// The entry's number, by which a page that names no candidate shows it,
    /// drawn at random with its first access code.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false, minimum = 1, maximum = 999_999)]
    pub(crate) entry_number: Option<i32>,
    /// The name of the organisation that holds the examination.
    pub(crate) organization_name: String,
    /// The examination's title.
    pub(crate) examination_title: String,
    /// The languages the candidate's PNP document asks an interface to
    /// use, as its `language-of-interface` elements give them, in order;
    /// none without one.
    pub(crate) interface_languages: Vec<String>,
    /// The room the candidate sits in, where staff named one.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    pub(crate) room: Option<String>,
    /// Until when the entry may start an attempt, or when the examination
    /// closed, where that came first.
    #[serde(with = "time::serde::rfc3339")]
    pub(crate) closes_at: OffsetDateTime,
    /// When the examination closes, for every entry, or closed, where that
    /// came first: staff release results after it, and solutions shown at
    /// the close are shown from it.
    #[serde(with = "time::serde::rfc3339")]
    pub(crate) examination_closes_at: OffsetDateTime,
    /// When every attempt ends, whatever time it has left, where the
    /// examination states it.
    #[serde(
        with = "time::serde::rfc3339::option",
        skip_serializing_if = "Option::is_none"
    )]
    #[schema(required = false, nullable = false)]
    pub(crate) ends_at: Option<OffsetDateTime>,
    /// The test parts that open and close by the clock, in order, of those
    /// that an attempt of the entry is presented, and all of the test where
    /// the kernel does not describe it within 1 second; none where the time of
    /// the test begins with its attempt.
    pub(crate) part_schedule: Vec<CandidatePart>,
    /// How many attempts the entry has made, an open one included.
    #[schema(minimum = 0)]
    pub(crate) attempts: i64,
    /// How many attempts the entry may make.
    #[schema(minimum = 1, maximum = 10)]
    pub(crate) attempt_limit: i32,
    /// Which of its attempts the rank counts, where the examination states
    /// one.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    pub(crate) ranked_attempt: Option<DecidingAttempt>,
    /// When its candidates read the solutions, where they read them.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    pub(crate) solutions_shown: Option<SolutionsShown>,
    /// Whether the kernel described the test within 1 second. Where it did
    /// not, `maximum_seconds`, `limited_parts_seconds`, `questions`, `to_pass`,
    /// `penalty`, and the titles of the test parts may lack what they would
    /// tell.
    pub(crate) test_described: bool,
    /// The seconds an attempt may take in the test parts it is presented,
    /// without breaks and with the candidate's additional time; absent where
    /// nothing limits it, or the kernel does not describe the test within 1
    /// second.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false, minimum = 0)]
    pub(crate) maximum_seconds: Option<u64>,
    /// The seconds it may take, reckoned as `maximum_seconds`, in those of
    /// these parts that have a maximum time, where others have none and
    /// nothing limits the whole, `part_schedule` included; absent otherwise.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false, minimum = 0)]
    pub(crate) limited_parts_seconds: Option<u64>,
    /// How many questions an attempt has; absent where attempts may differ
    /// in it, as by a selection among sets of different sizes, a rule, or a
    /// CAT engine, or the kernel does not describe the test within 1 second.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false, minimum = 0)]
    pub(crate) questions: Option<u32>,
    /// The scores that candidates read, each without a value, each of which
    /// has to reach its `pass_score` to pass, by the version of the test that
    /// gives the results; none where candidates read no result, or the kernel
    /// does not describe the test within 1 second.
    pub(crate) to_pass: Vec<CandidateOutcome>,
    /// Where a wrong answer can take points away, and whether a question left
    /// unanswered can, by the version of the test that gives the results, with
    /// the questions that it holds: one that a rescoring corrected alone is told
    /// as it was. Absent where the test and its questions show that neither
    /// does, or the kernel does not describe the test within 1 second.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    pub(crate) penalty: Option<CandidatePenalty>,
    /// What the time, the test parts, the questions, the scores to pass, and
    /// the penalty are told from.
    #[serde(skip)]
    #[schema(ignore)]
    test_of_entry: TestOfEntry,
}

/// The examination an entry was moved to, as the refusal of its access code
/// names it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub(crate) struct ExaminationMovedTo {
    /// Its title.
    pub(crate) title: String,
    /// When its candidate may enter there: the hours of their room, or else
    /// the examination's.
    #[serde(with = "time::serde::rfc3339")]
    pub(crate) opens_at: OffsetDateTime,
}

/// All that an entry token reads once it has ended, until it expires: how,
/// and what the page that says so shows. Whoever holds it may be the wrong
/// person, as after a refusal, so it holds nothing that tells of the
/// candidate but the languages the page is shown in, and what their access
/// code tells of a move.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub(crate) struct EndedEntryToken {
    /// How it ended.
    pub(crate) ended: EntryTokenEnd,
    /// How the entry's attempt ended, where the entry token ended with it and
    /// that is known.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    pub(crate) attempt_end: Option<AttemptEnd>,
    /// Where the candidate is entered now, where the entry was moved to another
    /// examination.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    pub(crate) moved_to: Option<ExaminationMovedTo>,
    /// Whether the examination admits no entry to a new attempt by now.
    pub(crate) admission_closed: bool,
    /// What the examination lets its candidates read once their result is
    /// released, without the solutions where its test shows none.
    pub(crate) candidates_read: CandidatesRead,
    /// Whether the examination is taken in Safe Exam Browser, which the
    /// page of a completed attempt offers to leave.
    pub(crate) safe_exam_browser: bool,
    /// The name of the organisation that holds the examination.
    pub(crate) organization_name: String,
    /// The languages the candidate's PNP document asks an interface to use,
    /// in order.
    pub(crate) interface_languages: Vec<String>,
    /// The test and its version, which may show no solutions.
    #[serde(skip)]
    #[schema(ignore)]
    test: (TestId, u32),
}

/// What an entry token reads.
#[derive(Debug, Clone, PartialEq, Serialize, ToSchema)]
#[serde(untagged)]
pub(crate) enum FollowedEntry {
    /// The entry, until the entry token ends.
    Entry(Box<Followed>),
    /// How the entry token ended.
    Ended(EndedEntryToken),
}

/// What `token`, of the organisation `transaction` acts for, reads.
pub(crate) async fn read(
    transaction: &mut PgConnection,
    token: EntryToken,
) -> Result<Option<FollowedEntry>, sqlx::Error> {
    let Some(entry) = entries::load(transaction, token.entry).await? else {
        return Ok(None);
    };
    let Some(examination) = examinations::load(transaction, entry.examination).await? else {
        return Ok(None);
    };
    read_of(transaction, token, &entry, examination).await
}

/// As [`read`], with the entry of `token`, `entry`, and its `examination`
/// read already in `transaction`.
pub(crate) async fn read_of(
    transaction: &mut PgConnection,
    token: EntryToken,
    entry: &Entry,
    examination: Examination,
) -> Result<Option<FollowedEntry>, sqlx::Error> {
    let Some(ended) = token.standing.end() else {
        let followed = followed_of(transaction, token, entry, examination).await?;
        return Ok(followed.map(|followed| FollowedEntry::Entry(Box::new(followed))));
    };
    let record = candidates::load_with_document(transaction, entry.candidate_record).await?;
    let organization_name = organizations::load_name(transaction).await?;
    let attempt_end = match ended {
        // The close completes an entry that waits before its attempt.
        EntryTokenEnd::Completed if entry.open_attempt && entry.state == EntryState::Completed => {
            None
        }
        EntryTokenEnd::Completed => entries::load_last_end(transaction, entry.id).await?,
        EntryTokenEnd::Refused | EntryTokenEnd::Replaced => None,
    };
    let moved_to = if entry.state == EntryState::Withdrawn {
        examinations::moves::moved_to(transaction, entry.id).await?
    } else {
        None
    };
    Ok(record.map(|(_, document)| {
        FollowedEntry::Ended(EndedEntryToken {
            ended,
            attempt_end,
            moved_to: moved_to.map(|(title, opens_at)| ExaminationMovedTo { title, opens_at }),
            admission_closed: admission_closed(&examination, entry),
            candidates_read: examination.settings.candidates_read,
            safe_exam_browser: examination.settings.safe_exam_browser,
            organization_name,
            interface_languages: interface_languages(document.as_ref()),
            test: examination.settings.tested(),
        })
    }))
}

/// The languages `document`, a candidate's, asks an interface to use, in the
/// order written; none without a document.
fn interface_languages(document: Option<&PnpDocument>) -> Vec<String> {
    document.map_or_else(Vec::new, |document| {
        document.interface_languages().map(str::to_owned).collect()
    })
}

/// Whether `examination` admits `entry` to no new attempt.
fn admission_closed(examination: &Examination, entry: &Entry) -> bool {
    let window = examination.window_in(entry.room.as_deref());
    examination.state == ExaminationState::Closed || window.closes_at() <= examination.read_at
}

/// How many attempts more `entry`, of `examination`, may start, whose last
/// completed attempt is `last`: none once staff terminated that one
/// (`specs/platform/admission` "No attempt after a termination").
pub(crate) fn attempts_left(
    examination: &Examination,
    entry: &Entry,
    last: Option<&AdmittedAttempt>,
) -> i64 {
    if admission_closed(examination, entry) || last.is_some_and(|last| last.terminated) {
        return 0;
    }
    (i64::from(examination.settings.attempt_limit) - entry.attempts).max(0)
}

/// What the candidate reads of `entry`, of `examination`, with `token`,
/// which has not ended. The browser that holds the open attempt reads the
/// entry as `admitted` until that is completed, also while the entry waits for
/// another browser, and once the close has completed it so.
pub(crate) async fn followed_of(
    transaction: &mut PgConnection,
    token: EntryToken,
    entry: &Entry,
    examination: Examination,
) -> Result<Option<Followed>, sqlx::Error> {
    let record = candidates::load_with_document(transaction, entry.candidate_record).await?;
    let attempts = if examination.settings.candidates_may_cancel && entry.attempts > 0 {
        entries::list_attempts_of(transaction, entry.id).await?
    } else {
        Vec::new()
    };
    let organization_name = organizations::load_name(transaction).await?;
    let state = if token.standing == Standing::Admitted && entry.open_attempt {
        EntryState::Admitted
    } else {
        entry.state
    };
    let attempt_end = if state == EntryState::Completed && !entry.open_attempt {
        entries::load_last_end(transaction, entry.id).await?
    } else {
        None
    };
    let window = examination.settings.window_in(entry.room.as_deref());
    let closed_at = examination.closed_at;
    let or_closed = |hour| closed_at.map_or(hour, |closed| closed.min(hour));
    Ok(record.map(|(record, document)| Followed {
        state,
        attempt_open: entry.open_attempt,
        attempt_end,
        examination_state: examination.state,
        examination_suspended: examination.holds_starts(),
        admission_closed: admission_closed(&examination, entry),
        results_readable: results_readable(entry, &examination),
        candidates_read: examination.settings.candidates_read,
        admitted_by: examination.settings.admission,
        device_check: examination.settings.device_check,
        results_released: examination.settings.results_released,
        candidates_may_cancel: examination.settings.candidates_may_cancel,
        start_code: examination.settings.start_code_minutes.is_some(),
        result_choice: result_choice(&attempts, &examination),
        score_board: examination.settings.score_board.then_some(examination.id),
        safe_exam_browser: examination.settings.safe_exam_browser,
        name: record.name,
        reference: record.reference,
        entry_number: entry.number,
        organization_name,
        interface_languages: interface_languages(document.as_ref()),
        room: entry.room.clone(),
        closes_at: or_closed(window.closes_at()),
        examination_closes_at: or_closed(examination.settings.window.closes_at()),
        ends_at: window.ends_at(),
        part_schedule: (examination.settings.part_schedule.iter())
            .map(CandidatePart::from)
            .collect(),
        attempts: entry.attempts,
        attempt_limit: examination.settings.attempt_limit,
        ranked_attempt: (examination.settings.rank.as_ref())
            .map(|_| DecidingAttempt::of(examination.settings.solutions_shown)),
        solutions_shown: examination.settings.solutions_shown,
        test_described: false,
        maximum_seconds: None,
        limited_parts_seconds: None,
        questions: None,
        to_pass: Vec::new(),
        penalty: None,
        test_of_entry: TestOfEntry::of(entry, &examination, document.as_ref()),
        examination_title: examination.settings.title.into(),
    }))
}

/// Whether the candidate of `entry` may read results of it: they are
/// released, and `examination`, the entry's, lets its candidates read some.
pub(crate) fn results_readable(entry: &Entry, examination: &Examination) -> bool {
    entry.released_at.is_some() && examination.settings.candidates_read != CandidatesRead::Nothing
}

/// What a published examination gives the attempts of its entries.
#[derive(Debug, PartialEq)]
pub(crate) struct Offer {
    /// The examination.
    pub(crate) examination: ExaminationId,
    /// Its delivery.
    pub(crate) delivery: DeliveryId,
    /// From when, and until when, an attempt of the entry may start.
    pub(crate) window: Window,
    /// The minutes after which its start code changes, if its attempts
    /// start with one.
    pub(crate) start_code_minutes: Option<i32>,
    /// Whether every attempt is suspended, so that none starts.
    pub(crate) suspended: bool,
    /// The values of context variables the attempts start with.
    pub(crate) context_values: ContextValues,
    /// The supports offered to every candidate, which each attempt starts
    /// with beside the candidate's own.
    pub(crate) offered_supports: Option<OfferedSupports>,
    /// When the examination was read.
    pub(crate) read_at: OffsetDateTime,
}

/// An entry of a published examination as a start reads it: what the
/// kernel starts its attempt with.
#[derive(Debug, PartialEq)]
pub(crate) struct Candidacy {
    /// What the examination gives it.
    pub(crate) offer: Offer,
    /// The candidate identifier of the entry's candidate record.
    pub(crate) candidate: CandidateId,
    /// The PNP document of the entry's candidate record, if any.
    pub(crate) pnp_document: Option<String>,
    /// The seconds the entry's attempt adds to each timed unit named.
    pub(crate) additional_seconds: BTreeMap<String, u32>,
    /// The entry's room, which its attempt's items read as the environment
    /// identifier (`specs/platform/attempt-settings` "Context of the
    /// attempts").
    pub(crate) room: Option<String>,
}

/// What a start of `entry`, read in `transaction`, asks the kernel with,
/// if its examination is published and no close of it is asked for.
pub(crate) async fn candidacy(
    transaction: &mut PgConnection,
    entry: Entry,
) -> Result<Option<Candidacy>, sqlx::Error> {
    if kernel_requests::load_any(transaction, entry.examination, Asked::Close).await? {
        return Ok(None);
    }
    let Some(offer) = examinations::load(transaction, entry.examination)
        .await?
        .filter(|examination| examination.state == ExaminationState::Published)
        .and_then(|examination| {
            Some(Offer {
                examination: examination.id,
                window: examination.window_in(entry.room.as_deref()),
                start_code_minutes: examination.settings.start_code_minutes,
                suspended: examination.holds_starts(),
                delivery: examination.delivery?,
                // `specs/platform/entries` "Context of an entry".
                context_values: examination
                    .settings
                    .context_values
                    .with(&entry.context_values),
                offered_supports: examination.settings.offered_supports,
                read_at: examination.read_at,
            })
        })
    else {
        return Ok(None);
    };
    let Some(record) = candidates::load(transaction, entry.candidate_record).await? else {
        return Ok(None);
    };
    let pnp_document = candidates::load_pnp_documents(transaction, &[record.id])
        .await?
        .remove(&record.id);
    Ok(Some(Candidacy {
        offer,
        candidate: record.candidate,
        pnp_document,
        additional_seconds: entry.additional_seconds,
        room: entry.room,
    }))
}

/// What the browser of an entry token may do with the entry's attempt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Taking {
    /// Take the open attempt.
    Open(AttemptId),
    /// Start an attempt: the entry is admitted with none open.
    Unstarted,
    /// Nothing: the browser was not admitted, or the attempt is completed.
    Nothing,
}

/// What the browser of `token` may do with the attempt of its entry,
/// `entry`, if it has one.
pub(crate) fn taking_of(token: EntryToken, entry: Option<&Entry>) -> Taking {
    let Some(entry) = entry.filter(|_| token.standing == Standing::Admitted) else {
        return Taking::Nothing;
    };
    match entry.attempt.clone().filter(|_| entry.open_attempt) {
        Some(attempt) => Taking::Open(attempt),
        None if entry.state == EntryState::Admitted => Taking::Unstarted,
        None => Taking::Nothing,
    }
}

/// Admits each of `entries` that waits, and returns those it admitted. An
/// admitted entry goes on with its open attempt, or waits for its candidate
/// to start one. The entry token each waited with is admitted from then on,
/// and the one admitted before ends.
///
/// # Errors
///
/// Returns the database's error.
pub async fn admit(
    transaction: &mut PgConnection,
    entries: &[EntryId],
) -> Result<HashSet<EntryId>, sqlx::Error> {
    if entries.is_empty() {
        return Ok(HashSet::new());
    }
    let changes: Vec<_> = entries
        .iter()
        .map(|entry| (*entry, EntryState::Admitted))
        .collect();
    let admitted = entries::update_state(transaction, &changes, &[EntryState::Waiting]).await?;
    let admitted_now: Vec<EntryId> = admitted.iter().copied().collect();
    for (from, to) in [
        (Standing::Admitted, Standing::Replaced),
        (Standing::Waiting, Standing::Admitted),
    ] {
        entry_tokens::update_standing(transaction, &admitted_now, from, to).await?;
    }
    Ok(admitted)
}

/// What a start of an attempt recorded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Started {
    /// The attempts the entry has made.
    pub(crate) attempts: i64,
    /// Whether the attempt is new to the entry, which a repeated start is
    /// not.
    pub(crate) new: bool,
}

/// The published examination `examination`, locked until `transaction` ends,
/// so that its close, or a suspension of every attempt, either finds a start
/// that the transaction records or is seen here. `None` from when a close is
/// asked for, after which no start is recorded.
async fn lock_starting(
    transaction: &mut PgConnection,
    examination: ExaminationId,
) -> Result<Option<Examination>, sqlx::Error> {
    let locked = examinations::lock_shared(transaction, examination).await?;
    // Read once the lock is held: a statement that waits for it would see
    // the requests as they were before the wait.
    let closing = kernel_requests::load_any(transaction, examination, Asked::Close).await?;
    Ok(locked.filter(|locked| locked.state == ExaminationState::Published && !closing))
}

/// Records `attempt`, which the kernel started for the
/// candidate of the entry of the entry token `secret`, or returned as their
/// open one, as the entry's. `None` when the entry is no longer admitted
/// with the entry token, as when its admission ended, or its access code
/// was entered again, while the kernel was asked.
pub(crate) async fn start(
    transaction: &mut PgConnection,
    organization: OrganizationId,
    secret: &str,
    attempt: StartedAttempt<'_>,
) -> Result<Option<Started>, sqlx::Error> {
    let Some(token) = entry_tokens::load_holding(transaction, secret).await? else {
        return Ok(None);
    };
    if token.standing != Standing::Admitted {
        return Ok(None);
    }
    Ok(
        entries::insert_attempt(transaction, organization, token.entry, attempt)
            .await?
            .map(|(attempts, new)| Started { attempts, new }),
    )
}

/// Records `attempt`, which the kernel completed in the delivery of
/// `examination` before its start was recorded, as one of the entry of its
/// candidate, as [`start`] would, and returns the event that it was started
/// when it is new. An entry no longer admitted keeps no attempt, as in
/// [`start`], nor does any from when a close of its examination is asked for.
pub(crate) async fn start_completed(
    transaction: &mut PgConnection,
    organization: OrganizationId,
    examination: ExaminationId,
    attempt: &Attempt,
) -> Result<Option<Event>, sqlx::Error> {
    if lock_starting(transaction, examination).await?.is_none() {
        return Ok(None);
    }
    let Some(entry) =
        entries::load_id_by_candidate(transaction, examination, &attempt.candidate).await?
    else {
        return Ok(None);
    };
    // No candidate was given it, to take a break from.
    let started = StartedAttempt {
        id: &attempt.id,
        started_at: attempt.created_at,
        grants_breaks: false,
    };
    let Some((_, new)) = entries::insert_attempt(transaction, organization, entry, started).await?
    else {
        return Ok(None);
    };
    entries::update_starting_until(transaction, entry, None).await?;
    Ok(new.then(|| started_event(examination, entry, &attempt.id)))
}

/// The event that the candidate of `entry`, of `examination`, started
/// `attempt`.
pub(crate) fn started_event(
    examination: ExaminationId,
    entry: EntryId,
    attempt: &AttemptId,
) -> Event {
    Event {
        kind: EventType::AttemptStarted,
        resource: entry.to_string(),
        state: json!({
            "examination": examination,
            "state": EntryState::Admitted,
            "attempt": attempt,
        }),
    }
}

/// Completes each of `entries`, admitted or waiting, whose attempt is
/// completed, and returns those that were one of them; the entry token each
/// waited with ends.
pub(crate) async fn complete(
    transaction: &mut PgConnection,
    entries: &[EntryId],
) -> Result<HashSet<EntryId>, sqlx::Error> {
    let changes: Vec<_> = entries
        .iter()
        .map(|entry| (*entry, EntryState::Completed))
        .collect();
    let from = [EntryState::Admitted, EntryState::Waiting];
    leave_waiting(transaction, &changes, &from, Standing::Completed).await
}

/// Ends the admission to new attempts of the entries of `examination` that
/// `has_ended` tells: refuses each waiting one with no open attempt, as
/// [`refuse`] does, makes each admitted one with none `absent`, or `completed`
/// when it has made an attempt, ending the entry token it was admitted with,
/// and returns each, with its state.
pub(crate) async fn end_admission(
    transaction: &mut PgConnection,
    examination: ExaminationId,
    has_ended: impl Fn(&Entry) -> bool,
) -> Result<Vec<(EntryId, EntryState)>, sqlx::Error> {
    let mut waiting = list_waiting(transaction, examination).await?;
    waiting.retain(|entry| !entry.open_attempt && has_ended(entry));
    let mut ended = refuse(transaction, &waiting).await?;
    // A start that is being recorded comes before the end of admission.
    entries::lock_in_state(transaction, examination, EntryState::Admitted).await?;
    let query = EntryQuery {
        state: Some(EntryState::Admitted),
        ..EntryQuery::of(examination)
    };
    let mut unstarted = entries::list(transaction, &query).await?;
    unstarted.retain(|entry| !entry.open_attempt && has_ended(entry));
    let changes: Vec<_> = unstarted
        .iter()
        .map(|entry| (entry.id, state_without(entry, EntryState::Absent)))
        .collect();
    let moved = entries::update_state(transaction, &changes, &[EntryState::Admitted]).await?;
    let moved_now: Vec<EntryId> = moved.iter().copied().collect();
    entry_tokens::update_standing(
        transaction,
        &moved_now,
        Standing::Admitted,
        Standing::Refused,
    )
    .await?;
    ended.extend(
        changes
            .into_iter()
            .filter(|(entry, _)| moved.contains(entry)),
    );
    Ok(ended)
}

/// The state of `entry` once it waits no longer, or is admitted no longer to
/// start an attempt: `admitted` with an open attempt, `completed` when it has
/// made one, and `unattempted` otherwise.
const fn state_without(entry: &Entry, unattempted: EntryState) -> EntryState {
    if entry.open_attempt {
        EntryState::Admitted
    } else if entry.attempts > 0 {
        EntryState::Completed
    } else {
        unattempted
    }
}

/// The event that `entry`, of `examination`, was refused, which left it in
/// `state`.
pub(crate) fn refused_event(
    examination: ExaminationId,
    entry: EntryId,
    state: EntryState,
) -> Event {
    Event {
        kind: EventType::EntryRefused,
        resource: entry.to_string(),
        state: json!({ "examination": examination, "state": state }),
    }
}

/// Refuses each of `entries` that is waiting, which ends the entry token it
/// waited with, and returns it with the state it has from then: `admitted`
/// with an open attempt, `completed` when it has made one, and `refused`
/// otherwise.
pub(crate) async fn refuse(
    transaction: &mut PgConnection,
    entries: &[Entry],
) -> Result<Vec<(EntryId, EntryState)>, sqlx::Error> {
    let mut changes: Vec<_> = entries
        .iter()
        .map(|entry| (entry.id, state_without(entry, EntryState::Refused)))
        .collect();
    let from = [EntryState::Waiting];
    let refused = leave_waiting(transaction, &changes, &from, Standing::Refused).await?;
    changes.retain(|(entry, _)| refused.contains(entry));
    Ok(changes)
}

/// Ends each entry token of `entry`, which is given as it was before its
/// withdrawal: it reads from then on that the entry's attempt was completed,
/// if the last is or was open, and otherwise that the entry was refused.
pub(crate) async fn end_entry_tokens(
    transaction: &mut PgConnection,
    entry: &Entry,
) -> Result<(), sqlx::Error> {
    let ended = if entry.open_attempt || entry.state == EntryState::Completed {
        Standing::Completed
    } else {
        Standing::Refused
    };
    for standing in [Standing::Admitted, Standing::Reading] {
        entry_tokens::update_standing(transaction, &[entry.id], standing, ended).await?;
    }
    Ok(())
}

/// Ends each entry token of `entry` for those who entered with the access
/// code it had, but the one that holds its open attempt unless `puts_out`, and
/// returns the state that leaves the entry in, when it was waiting, or admitted
/// with no attempt open.
pub(crate) async fn replace_entry_tokens(
    transaction: &mut PgConnection,
    entry: &Entry,
    puts_out: bool,
) -> Result<Option<EntryState>, sqlx::Error> {
    entry_tokens::replace(transaction, entry.id, entry.open_attempt && !puts_out).await?;
    let state = state_without(entry, EntryState::Absent);
    let from = [EntryState::Waiting, EntryState::Admitted];
    let moved = entries::update_state(transaction, &[(entry.id, state)], &from).await?;
    Ok((state != entry.state && moved.contains(&entry.id)).then_some(state))
}

/// Completes each waiting entry of `examination` whose attempt is open, as
/// its close does once the kernel completes every attempt, and returns it.
pub(crate) async fn complete_waiting(
    transaction: &mut PgConnection,
    examination: ExaminationId,
) -> Result<Vec<Entry>, sqlx::Error> {
    let mut waiting = list_waiting(transaction, examination).await?;
    waiting.retain(|entry| entry.open_attempt);
    let ids: Vec<EntryId> = waiting.iter().map(|entry| entry.id).collect();
    let completed = complete(transaction, &ids).await?;
    waiting.retain(|entry| completed.contains(&entry.id));
    Ok(waiting)
}

/// Moves each entry of `changes` that is in one of `from` to the state given
/// with it, gives the entry token it waits with, if any, the standing `to`,
/// and returns those it moved.
async fn leave_waiting(
    transaction: &mut PgConnection,
    changes: &[(EntryId, EntryState)],
    from: &[EntryState],
    to: Standing,
) -> Result<HashSet<EntryId>, sqlx::Error> {
    if changes.is_empty() {
        return Ok(HashSet::new());
    }
    let moved = entries::update_state(transaction, changes, from).await?;
    let entries: Vec<EntryId> = moved.iter().copied().collect();
    entry_tokens::update_standing(transaction, &entries, Standing::Waiting, to).await?;
    Ok(moved)
}

/// The waiting entries of `examination`, of the organisation `transaction`
/// acts for, in order of identifier.
async fn list_waiting(
    transaction: &mut PgConnection,
    examination: ExaminationId,
) -> Result<Vec<Entry>, sqlx::Error> {
    let query = EntryQuery {
        state: Some(EntryState::Waiting),
        ..EntryQuery::of(examination)
    };
    entries::list(transaction, &query).await
}
