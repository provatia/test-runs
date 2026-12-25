//! Examinations: one version of a test of the item bank, offered within a
//! window to the candidate records entered in it, which publication gives a
//! delivery in the kernel and each entry an access code.

pub mod access_codes;
pub(crate) mod awaited;
pub(crate) mod breaks;
pub mod changes;
pub mod closing;
pub mod context;
pub mod deletion;
pub(crate) mod endpoints;
pub mod entries;
mod entry_numbers;
pub(crate) mod held;
pub mod kernel_requests;
pub mod linking;
pub mod moves;
pub(crate) mod offered_test;
pub mod part_schedule;
mod practice;
pub mod publication;
pub mod rank;
pub mod retention;
mod settings;
mod storage;
pub mod supports;
pub mod window;
pub(crate) mod withdrawals;

use provatia_kernel_client::DeliveryId;
use serde_json::json;
use time::OffsetDateTime;

use self::context::ContextValues;
use self::linking::LinkingItems;
use self::part_schedule::ScheduledPart;
use self::rank::Rank;
use self::supports::OfferedSupports;
use self::window::Window;
use crate::cohort_scoring::settings::CohortScore;
use crate::id::{ExaminationId, TestId};
use crate::marking::settings::MarkingSettings;
use crate::records::Event;
use crate::records::event_type::EventType;

pub(crate) use self::settings::MAX_TITLE_CHARACTERS;
pub use self::settings::{
    Admission, CandidatesRead, DeviceCheck, ExaminationTitle, NewExamination, ResultsReleased,
    SolutionsShown,
};
pub use self::storage::{
    ContentReferences, Delivered, ExaminationOrder, ExaminationQuery, delete, insert, list,
    list_by_delivery, list_closing_by, list_kept_at_close, list_published,
    list_published_deliveries, load, load_any_closing_by, load_any_kept_at_close,
    load_safe_exam_browser_configuration, lock, lock_by_delivery, lock_each, lock_shared, update,
    update_delivery, update_end_changes, update_rescored, update_state, update_suspended,
};

provatia_api::named_values! {
    /// The state of an examination.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum ExaminationState("a state of an examination", "The state of an examination.") {
        /// Being prepared; no candidate enters it.
        Draft = "draft",
        /// Published, with its delivery and its access codes.
        Published = "published",
        /// Closed; no attempt starts.
        Closed = "closed",
    }
}

/// An examination.
#[derive(Debug, Clone)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each holds of an examination or not, apart from the others"
)]
pub struct Examination {
    /// Its identifier.
    pub id: ExaminationId,
    /// Its title.
    pub title: String,
    /// The test it offers.
    pub test: TestId,
    /// The version of the test it offers.
    pub test_version: i32,
    /// Its window.
    pub window: Window,
    /// The attempts each entry may make.
    pub attempt_limit: i32,
    /// How its responses are marked.
    pub marking: MarkingSettings,
    /// What its candidates read once their result is released.
    pub candidates_read: CandidatesRead,
    /// Who admits its entries.
    pub admission: Admission,
    /// What its candidates check before Start.
    pub device_check: DeviceCheck,
    /// Whether a candidate's end waits until every question is answered.
    pub end_waits_for_answers: bool,
    /// Whether the first option a candidate chooses in a question of one
    /// choice is their final answer.
    pub answers_final_when_chosen: bool,
    /// The share of its attempts, in per cent from 1 to 99, that may draw
    /// an item while enough others remain, if it has an exposure limit.
    pub exposure_limit_percent: Option<i32>,
    /// The minutes, from 0 to 1,440, that the breaks of one attempt may take
    /// together, for the candidates whose PNP document grants them,
    /// if they are limited.
    pub break_minutes: Option<i32>,
    /// The minutes after which its start code changes, if its candidates
    /// start with one.
    pub start_code_minutes: Option<i32>,
    /// When each test part of its test opens and closes, in the test's
    /// order; none when empty.
    pub part_schedule: Vec<ScheduledPart>,
    /// The QTI identifiers of the items it shares with other examinations
    /// on purpose.
    pub linking_items: LinkingItems,
    /// The minutes before the end of a time limit at which a candidate is
    /// warned.
    pub time_warning_minutes: i32,
    /// The supports it offers every candidate, if any.
    pub offered_supports: Option<OfferedSupports>,
    /// When its results are released.
    pub results_released: ResultsReleased,
    /// When its candidates read the solutions, where they read them.
    pub solutions_shown: Option<SolutionsShown>,
    /// Whether its candidates may cancel a result.
    pub candidates_may_cancel: bool,
    /// Its state.
    pub state: ExaminationState,
    /// Its delivery in the kernel, once published.
    pub delivery: Option<DeliveryId>,
    /// How many changes of its delivery's end, schedule, or Browser Exam
    /// Keys have been recorded.
    pub end_changes: i32,
    /// Whether the kernel has accepted to rescore it, so that its delivery
    /// lists item versions in the place of its test's.
    pub rescored: bool,
    /// Whether every attempt of it is suspended, from an invigilator's
    /// suspension until their resumption, so that no candidate starts one.
    pub suspended: bool,
    /// The values of context variables its attempts start with.
    pub context_values: ContextValues,
    /// The cohort scores it states.
    pub cohort_scores: Vec<CohortScore>,
    /// How it ranks its entries, if it does.
    pub rank: Option<Rank>,
    /// Whether its score board is on.
    pub score_board: bool,
    /// Whether each final result it releases is issued as a score report.
    pub score_reports: bool,
    /// Whether its candidates read the comments of their markers.
    pub marker_comments_shown: bool,
    /// Whether its attempts are taken in Safe Exam Browser.
    pub safe_exam_browser: bool,
    /// The Browser Exam Keys of the versions of Safe Exam Browser its
    /// candidates run.
    pub browser_exam_keys: Vec<String>,
    /// The Config Key of its configuration of Safe Exam Browser, once
    /// published.
    pub config_key: Option<String>,
    /// When it was created.
    pub created_at: OffsetDateTime,
}

impl Examination {
    /// Whether the candidate of an attempt completed now may still keep or
    /// cancel its result (`specs/platform/results` "Cancelling a result").
    #[must_use]
    pub fn choosing(&self) -> bool {
        self.candidates_may_cancel && self.state != ExaminationState::Closed
    }

    /// The event of the type `kind` that a change of the examination
    /// records, holding its state after it.
    #[must_use]
    pub fn event(&self, kind: EventType) -> Event {
        Event {
            kind,
            resource: self.id.to_string(),
            state: json!({
                "state": self.state,
                "delivery": self.delivery.as_ref().map(ToString::to_string),
            }),
        }
    }
}
