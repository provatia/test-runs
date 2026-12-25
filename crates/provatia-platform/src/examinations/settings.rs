//! What a request sets of an examination: the bounds and values of each
//! setting, and the settings that do not go together.

use std::str::FromStr;

use serde::Serialize;
use time::OffsetDateTime;

use super::context::ContextValues;
use super::linking::{self, LinkingItems};
use super::part_schedule::ScheduledPart;
use super::rank::Rank;
use super::supports::OfferedSupports;
use super::window::Window;
use crate::cohort_scoring::settings::{CohortScore, Method};
use crate::id::TestId;
use crate::marking::settings::{MarkingSettings, Resolution};
use crate::text::{TextError, bounded};

/// The characters an examination's title holds at most.
pub(crate) const MAX_TITLE_CHARACTERS: usize = 200;

/// The attempts an examination's attempt limit allows at least.
pub(super) const MIN_ATTEMPT_LIMIT: i32 = 1;

/// The attempts an examination's attempt limit allows at most.
pub(super) const MAX_ATTEMPT_LIMIT: i32 = 10;

/// The bounds of the minutes before the end of a time limit at which a
/// candidate is warned (`specs/platform/examinations` "Time warning
/// minutes").
pub(super) const MIN_WARNING_MINUTES: i32 = 1;

/// See [`MIN_WARNING_MINUTES`].
pub(super) const MAX_WARNING_MINUTES: i32 = 60;

/// The least share of an examination's attempts, in per cent, that its
/// exposure limit lets draw an item.
pub(super) const MIN_EXPOSURE_LIMIT_PERCENT: i32 = 1;

/// See [`MIN_EXPOSURE_LIMIT_PERCENT`].
pub(super) const MAX_EXPOSURE_LIMIT_PERCENT: i32 = 99;

/// The most minutes the breaks of one attempt may be limited to, a day, as
/// the kernel limits the `break_seconds` of a delivery.
pub(super) const MAX_BREAK_MINUTES: i32 = 1_440;

/// The bounds of the minutes after which an examination's start code
/// changes (`specs/platform/examinations` "Start code setting").
pub(super) const MIN_START_CODE_MINUTES: i32 = 5;

/// See [`MIN_START_CODE_MINUTES`].
pub(super) const MAX_START_CODE_MINUTES: i32 = 120;

/// The warning minutes of an examination that states none.
pub(super) const DEFAULT_WARNING_MINUTES: i32 = 5;

/// An examination's title: 1 to 200 characters, none a control character.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExaminationTitle(pub(super) String);

impl FromStr for ExaminationTitle {
    type Err = TextError;

    fn from_str(title: &str) -> Result<Self, Self::Err> {
        bounded(title, MAX_TITLE_CHARACTERS).map(Self)
    }
}

provatia_api::named_values! {
    /// What a candidate reads with their access code once their result is
    /// released.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum CandidatesRead(
        "a value of what candidates read",
        "What a candidate reads with their access code once their result is released."
    ) {
        /// Nothing of the result.
        Nothing = "nothing",
        /// The score.
        Score = "score",
        /// The score and their responses.
        ScoreAndResponses = "score_and_responses",
        /// The score, their responses, and the correct responses.
        ScoreResponsesAndSolutions = "score_responses_and_solutions",
    }
}

impl CandidatesRead {
    /// Whether candidates read their responses, so that they may review
    /// their attempts.
    #[must_use]
    pub const fn responses(self) -> bool {
        matches!(
            self,
            Self::ScoreAndResponses | Self::ScoreResponsesAndSolutions
        )
    }
}

provatia_api::named_values! {
    /// When an examination's results are released
    /// (`specs/platform/examinations` "When results are released").
    #[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
    pub enum ResultsReleased(
        "a value of when results are released",
        "When an examination's results are released: by a release of staff, or by the assessment \
         platform as each attempt is completed."
    ) {
        /// By a release of staff, once the examination is closed.
        #[default]
        ByStaff = "by_staff",
        /// As each attempt is completed.
        AtCompletion = "at_completion",
    }
}

provatia_api::named_values! {
    /// When the candidates of an examination who read the solutions read
    /// them, and the explanation of each question
    /// (`specs/platform/examinations` "When solutions are shown").
    #[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
    pub enum SolutionsShown(
        "a value of when solutions are shown",
        "When the candidates of an examination who read the solutions read them: every candidate from the \
         close, or each as their result is released."
    ) {
        /// Every candidate from the close.
        #[default]
        AtClose = "at_close",
        /// Each candidate as their result is released.
        AtCompletion = "at_completion",
    }
}

provatia_api::named_values! {
    /// Who admits the entries of an examination.
    #[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
    pub enum Admission("a way of admission", "Who admits the entries of an examination.") {
        /// An invigilator admits each waiting entry.
        #[default]
        Invigilator = "invigilator",
        /// An entry is admitted as its access code is accepted.
        Automatic = "automatic",
    }
}

provatia_api::named_values! {
    /// What the candidates of an examination check before Start
    /// (`specs/platform/examinations` "Device check setting").
    #[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
    pub enum DeviceCheck(
        "a device check",
        "What the candidates of an examination check before Start: nothing, that they hear a sample \
         sound, or that they hear it and hear a recording of their voice played back."
    ) {
        /// Nothing.
        #[default]
        None = "none",
        /// That they hear a sample sound.
        Sound = "sound",
        /// That they hear a sample sound and a recording of their voice
        /// played back.
        SoundAndMicrophone = "sound_and_microphone",
    }
}

/// What a request gives an examination, which a draft is created with.
#[derive(Debug, Clone, PartialEq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each holds of an examination or not, apart from the others"
)]
pub struct NewExamination {
    /// Its title.
    pub title: ExaminationTitle,
    /// The test it offers.
    pub test: TestId,
    /// The version of the test it offers.
    pub test_version: i32,
    /// Its window.
    pub window: Window,
    /// The attempts each entry may make, from 1 to 10.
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
    /// candidates run, in lower-case hexadecimal; none where it is not
    /// taken in the browser.
    pub browser_exam_keys: Vec<String>,
}

impl NewExamination {
    /// The faults of Safe Exam Browser with settings that do not go with it:
    /// admission without an invigilator, who resumes what the browser's
    /// check suspends (`specs/platform/safe-exam-browser` "Safe Exam Browser
    /// with an invigilator"); Browser Exam Keys of an examination taken in
    /// any browser; and, where `published`, no Browser Exam Key, since
    /// anyone who reads the configuration computes its Config Key ("Browser
    /// Exam Keys of an examination"). A draft lists its keys before its
    /// publication, once staff have computed them with its configuration.
    #[must_use]
    pub fn safe_exam_browser_faults(&self, published: bool) -> Vec<provatia_api::InvalidField> {
        let mut faults = Vec::new();
        if self.safe_exam_browser && self.admission == Admission::Automatic {
            faults.push(provatia_api::InvalidField::new(
                "/safe_exam_browser",
                "must be false in an examination that admits automatically, since an \
                 invigilator resumes what the browser's check suspends",
            ));
        }
        if !self.safe_exam_browser && !self.browser_exam_keys.is_empty() {
            faults.push(provatia_api::InvalidField::new(
                "/browser_exam_keys",
                "must be empty in an examination not taken in Safe Exam Browser",
            ));
        }
        if published && self.safe_exam_browser && self.browser_exam_keys.is_empty() {
            faults.push(provatia_api::InvalidField::new(
                "/browser_exam_keys",
                "must list at least one key of an examination taken in Safe Exam Browser",
            ));
        }
        faults
    }

    /// The fault of settings that do not go together: results released as
    /// each attempt is completed, which a standardised score, computed over
    /// the cohort after the close, would hold back; an ability is computed
    /// for each attempt as it is completed (`specs/platform/examinations`
    /// "When results are released").
    #[must_use]
    pub fn release_fault(&self) -> Option<provatia_api::InvalidField> {
        let standardised = self
            .cohort_scores
            .iter()
            .any(|score| score.method == Method::Standardised);
        (self.results_released == ResultsReleased::AtCompletion && standardised).then(|| {
            provatia_api::InvalidField::new(
                "/results_released",
                "must be by_staff in an examination that states a standardised cohort score, \
                 which is computed over the cohort after its close",
            )
        })
    }

    /// The fault, named at `member`, the member a request sets, of a time
    /// for solutions where candidates read none, and of solutions read as
    /// each result is released where a candidate could take the items again,
    /// or be ranked, after reading them: with results released by staff, an
    /// attempt limit above 1, or a rank (`specs/platform/examinations` "When
    /// solutions are shown" and "Solutions at completion alone").
    #[must_use]
    pub fn solutions_fault(&self, member: &str) -> Option<provatia_api::InvalidField> {
        let fault = match self.solutions_shown {
            Some(_) if self.candidates_read != CandidatesRead::ScoreResponsesAndSolutions => {
                "must be omitted in an examination whose candidates read no solutions"
            }
            Some(SolutionsShown::AtCompletion)
                if self.results_released != ResultsReleased::AtCompletion =>
            {
                "solutions at completion need results released at completion"
            }
            Some(SolutionsShown::AtCompletion) if self.attempt_limit != 1 => {
                "solutions at completion need an attempt limit of 1"
            }
            Some(SolutionsShown::AtCompletion) if self.rank.is_some() => {
                "solutions at completion leave the entries unranked"
            }
            Some(SolutionsShown::AtCompletion) if self.score_board => {
                "solutions at completion leave the score board off"
            }
            _ => return None,
        };
        Some(provatia_api::InvalidField::new(format!("/{member}"), fault))
    }

    /// The fault of a result its candidates may cancel where they read
    /// nothing (`specs/platform/examinations` "Cancelling offered").
    #[must_use]
    pub fn cancel_fault(&self) -> Option<provatia_api::InvalidField> {
        (self.candidates_may_cancel && self.candidates_read == CandidatesRead::Nothing).then(|| {
            provatia_api::InvalidField::new(
                "/candidates_may_cancel",
                "must be false in an examination whose candidates read nothing",
            )
        })
    }

    /// The fault, named at `member`, the member a request sets, of results
    /// issued as score reports where candidates read nothing of them
    /// (`specs/platform/score-reports` "Reports of an examination").
    #[must_use]
    pub fn reports_fault(&self, member: &str) -> Option<provatia_api::InvalidField> {
        (self.score_reports && self.candidates_read == CandidatesRead::Nothing).then(|| {
            provatia_api::InvalidField::new(
                format!("/{member}"),
                "score reports need candidates who read something of their results",
            )
        })
    }

    /// The fault, named at `member`, the member a request sets, of markers'
    /// comments shown to candidates who read nothing of their results
    /// (`specs/platform/examinations` "Comments of markers shown").
    #[must_use]
    pub fn comments_fault(&self, member: &str) -> Option<provatia_api::InvalidField> {
        (self.marker_comments_shown && self.candidates_read == CandidatesRead::Nothing).then(|| {
            provatia_api::InvalidField::new(
                format!("/{member}"),
                "markers' comments need candidates who read something of their results",
            )
        })
    }

    /// The fault of a rank its candidates read where they read nothing
    /// (`specs/platform/examinations` "Rank of an examination").
    #[must_use]
    pub fn rank_fault(&self) -> Option<provatia_api::InvalidField> {
        (self.candidates_read == CandidatesRead::Nothing
            && self
                .rank
                .as_ref()
                .is_some_and(|rank| rank.shown_to_candidates))
        .then(|| {
            provatia_api::InvalidField::new(
                "/rank/shown_to_candidates",
                "must be false in an examination whose candidates read nothing",
            )
        })
    }

    /// The fault of a score board on where results are not released as
    /// each attempt is completed, or where candidates read nothing of them
    /// (`specs/platform/examinations` "Score board setting").
    #[must_use]
    pub fn board_fault(&self) -> Option<provatia_api::InvalidField> {
        (self.score_board
            && (self.results_released != ResultsReleased::AtCompletion
                || self.candidates_read == CandidatesRead::Nothing))
            .then(|| {
                provatia_api::InvalidField::new(
                    "/score_board",
                    "may be on only where results are released at_completion and candidates \
                     read something of them",
                )
            })
    }

    /// The test it offers, and the number of its version, as the kernel
    /// names them.
    ///
    /// # Panics
    ///
    /// Panics if its version is below 1, which a request does not give.
    #[must_use]
    pub fn tested(&self) -> (provatia_kernel_client::TestId, u32) {
        (
            provatia_kernel_client::TestId::from(self.test.to_string()),
            u32::try_from(self.test_version).expect("a test version is positive"),
        )
    }

    /// What it gives an examination, as one JSON object of its columns.
    ///
    /// # Panics
    ///
    /// Never: each value is written as JSON.
    pub(super) fn columns(&self) -> serde_json::Value {
        let marking = self.marking.stated();
        serde_json::to_value(Settings {
            title: &self.title.0,
            test_id: self.test.to_string(),
            test_version: self.test_version,
            opens_at: self.window.opens_at(),
            closes_at: self.window.closes_at(),
            ends_at: self.window.ends_at(),
            attempt_limit: self.attempt_limit,
            candidates_read: self.candidates_read,
            context_values: self.context_values.to_json(),
            markers: marking.markers,
            tolerance: marking.tolerance,
            resolution: marking.resolution,
            cohort_scores: &self.cohort_scores,
            results_released: self.results_released,
            admission: self.admission,
            rank: self.rank.as_ref(),
            end_waits_for_answers: self.end_waits_for_answers,
            time_warning_minutes: self.time_warning_minutes,
            offered_supports: self.offered_supports.as_ref().map(OfferedSupports::as_str),
            solutions_shown: self.solutions_shown,
            candidates_may_cancel: self.candidates_may_cancel,
            score_board: self.score_board,
            answers_final_when_chosen: self.answers_final_when_chosen,
            score_reports: self.score_reports,
            marker_comments_shown: self.marker_comments_shown,
            exposure_limit_percent: self.exposure_limit_percent,
            break_minutes: self.break_minutes,
            part_schedule: &self.part_schedule,
            linking_items: linking::to_database(&self.linking_items),
            safe_exam_browser: self.safe_exam_browser,
            browser_exam_keys: &self.browser_exam_keys,
            device_check: self.device_check,
            start_code_minutes: self.start_code_minutes,
        })
        .expect("an examination's settings are written as JSON")
    }
}

/// What a request gives an examination, by the names of its columns, as
/// one JSON object that `jsonb_populate_record` reads into a row, so that
/// each value is bound to its column by name.
#[derive(Serialize)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each holds of an examination or not, apart from the others"
)]
struct Settings<'a> {
    title: &'a str,
    test_id: String,
    test_version: i32,
    #[serde(with = "time::serde::rfc3339")]
    opens_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339")]
    closes_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339::option")]
    ends_at: Option<OffsetDateTime>,
    attempt_limit: i32,
    candidates_read: CandidatesRead,
    context_values: String,
    markers: i32,
    tolerance: Option<f64>,
    resolution: Option<Resolution>,
    cohort_scores: &'a [CohortScore],
    results_released: ResultsReleased,
    admission: Admission,
    rank: Option<&'a Rank>,
    end_waits_for_answers: bool,
    time_warning_minutes: i32,
    offered_supports: Option<&'a str>,
    solutions_shown: Option<SolutionsShown>,
    candidates_may_cancel: bool,
    score_board: bool,
    answers_final_when_chosen: bool,
    score_reports: bool,
    marker_comments_shown: bool,
    exposure_limit_percent: Option<i32>,
    break_minutes: Option<i32>,
    part_schedule: &'a [ScheduledPart],
    linking_items: Vec<&'a str>,
    safe_exam_browser: bool,
    browser_exam_keys: &'a [String],
    device_check: DeviceCheck,
    start_code_minutes: Option<i32>,
}
