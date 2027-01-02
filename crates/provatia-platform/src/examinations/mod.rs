//! Examinations: one version of a test of the item bank, offered within a
//! window to the candidate records entered in it, which publication gives a
//! delivery in the kernel and each entry an access code.

pub mod access_codes;
pub(crate) mod awaited;
pub(crate) mod changed_content;
pub mod changes;
pub mod closing;
pub(crate) mod context;
pub(crate) mod cut_short;
pub mod deletion;
pub(crate) mod endpoints;
pub mod entries;
mod entry_numbers;
pub(crate) mod entry_times;
pub(crate) mod held;
pub mod kernel_requests;
pub(crate) mod moves;
pub(crate) mod needs;
pub(crate) mod offered_test;
pub(crate) mod part_schedule;
mod postponement;
mod practice;
pub mod publication;
pub(crate) mod rank;
pub mod retention;
pub(crate) mod room_change;
pub(crate) mod rooms;
mod settings;
mod shared_items;
mod storage;
pub(crate) mod supports;
mod suspension;
pub(crate) mod taken_along;
pub(crate) mod test_times;
pub mod window;
pub(crate) mod withdrawals;

use provatia_kernel_client::DeliveryId;
use serde_json::json;
use time::OffsetDateTime;

use crate::id::ExaminationId;
use crate::kernel::HeldIdentifier;
use crate::outages::KernelOutage;
use crate::records::Event;
use crate::records::event_type::EventType;

pub(crate) use self::postponement::postpone;
pub use self::settings::CandidatesRead;
pub use self::settings::ExaminationSettings;
pub(crate) use self::settings::{
    Admission, DeviceCheck, ExaminationTitle, MAX_TITLE_CHARACTERS, ResultsReleased, SolutionsShown,
};
use self::storage::delete;
pub use self::storage::insert;
pub use self::storage::list_by_delivery;
pub use self::storage::load;
pub use self::storage::update_delivery;
pub(crate) use self::storage::{
    Delivered, ExaminationOrder, ExaminationQuery, held_back, is_intervened_since, list,
    list_awaiting_release, list_closing_by, list_published, list_published_deliveries,
    list_rescored_deliveries, load_any_awaiting_release, load_any_keeping_results,
    load_any_past_admission, load_each, load_safe_exam_browser_configuration, lock,
    lock_by_delivery, lock_each, lock_shared, update, update_downloaded_config_key,
    update_end_changes, update_intervened, update_rescored,
};
pub(crate) use self::suspension::{resume, suspend};

provatia_api::named_values! {
    /// The state of an examination.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub(crate) enum ExaminationState("a state of an examination", "The state of an examination.") {
        /// Being prepared; no candidate enters it.
        Draft = "draft",
        /// Published, with its delivery and its access codes.
        Published = "published",
        /// Closed; no attempt starts.
        Closed = "closed",
    }
}

/// Why no result of an examination counts now, whatever the kernel holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, sqlx::Type)]
#[sqlx(type_name = "text", rename_all = "snake_case")]
pub(crate) enum HeldBack {
    /// It is being rescored: what a rescoring changed is not taken in, or its
    /// acceptance is not known.
    Rescoring,
    /// Its cohort scores are being computed, or are about to be.
    Computing,
    /// Its cohort scores await a mark, the close, or a change, since the
    /// computation of those that the kernel may hold counts no more, or was
    /// refused.
    CohortScores,
}

impl HeldBack {
    /// Whether it ends by itself, so that what is made of the results, such as
    /// a score report, is left until then as it is.
    pub(crate) fn passes(self) -> bool {
        matches!(self, Self::Rescoring | Self::Computing)
    }
}

/// An examination.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct Examination {
    /// Its identifier.
    #[sqlx(rename = "examination_id")]
    pub id: ExaminationId,
    /// What requests set of it.
    #[sqlx(flatten)]
    pub(crate) settings: ExaminationSettings,
    /// Its state.
    pub(crate) state: ExaminationState,
    /// Its delivery in the kernel, once published.
    #[sqlx(rename = "delivery_id", try_from = "HeldIdentifier")]
    pub(crate) delivery: Option<DeliveryId>,
    /// How many changes of its delivery's end, schedule, or Browser Exam
    /// Keys have been recorded.
    pub(crate) end_changes: i32,
    /// Of the rescorings the kernel lists for its delivery, how many had
    /// ended when the assessment platform last took in what they changed;
    /// `None` before the first is accepted.
    pub(crate) rescorings_ended: Option<i32>,
    /// The later version of its test whose scoring gives its results, once a
    /// rescoring with it has ended.
    pub(crate) scored_test_version: Option<i32>,
    /// Why none of its results counts, where that is so
    /// ([`Standing`](crate::results::Standing)).
    pub(crate) held_back: Option<HeldBack>,
    /// Since when every attempt of it is suspended, from an invigilator's
    /// suspension until their resumption: no candidate starts one meanwhile.
    pub(crate) suspended_at: Option<OffsetDateTime>,
    /// The Config Key of its configuration of Safe Exam Browser, once
    /// published.
    #[sqlx(rename = "safe_exam_browser_config_key")]
    pub(crate) config_key: Option<String>,
    /// The Config Key of its configuration that staff downloaded last while
    /// it was a draft.
    pub(crate) downloaded_config_key: Option<String>,
    /// The Config Key of the configuration they had downloaded last as its
    /// Browser Exam Keys were listed, from which a browser computed them.
    pub(crate) keys_config_key: Option<String>,
    /// When it was created.
    pub(crate) created_at: OffsetDateTime,
    /// When it was closed, once it is.
    pub(crate) closed_at: Option<OffsetDateTime>,
    /// When one of its results was released last, since its close.
    pub(crate) last_released_at: Option<OffsetDateTime>,
    /// The time of the database, whose clock every instance compares its
    /// settings with, as the transaction that read it began.
    pub(crate) read_at: OffsetDateTime,
    /// The outages of the kernel since it opened and until its close, the
    /// earliest first; none while it is a draft, or read in a list.
    #[sqlx(json)]
    pub(crate) outages: Vec<KernelOutage>,
}

impl Examination {
    /// Whether the candidate of an attempt completed now may still keep or
    /// cancel its result (`specs/platform/results-release` "Cancelling a
    /// result").
    pub(crate) fn choosing(&self) -> bool {
        self.settings.candidates_may_cancel && self.state != ExaminationState::Closed
    }

    /// Whether it is published and suspended, so that it starts no attempt.
    pub(crate) fn holds_starts(&self) -> bool {
        self.suspended_at.is_some() && self.state == ExaminationState::Published
    }

    /// The event of the type `kind` that a change of the examination
    /// records, holding its state after it.
    pub(crate) fn event(&self, kind: EventType) -> Event {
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
