//! What a request sets of an examination: the bounds and values of each
//! setting, and the settings that do not go together.

use std::str::FromStr;

use provatia_api::InvalidField;
use provatia_api::text::{TextError, bounded};
use provatia_authoring::{CohortScore, Method};
use serde::Serialize;

use super::context::ContextValues;
use super::linking::LinkingItems;
use super::part_schedule::ScheduledPart;
use super::rank::Rank;
use super::supports::OfferedSupports;
use super::window::Window;
use crate::id::TestId;
use crate::marking::settings::{MarkingSettings, StatedSettings};

/// The characters an examination's title holds at most.
pub(crate) const MAX_TITLE_CHARACTERS: usize = 200;

/// The attempts an examination's attempt limit allows at least.
pub(super) const MIN_ATTEMPT_LIMIT: i32 = 1;

/// The attempts an examination's attempt limit allows at most.
pub(super) const MAX_ATTEMPT_LIMIT: i32 = 10;

/// The bounds of the minutes before the end of a time limit at which a
/// candidate is warned (`specs/platform/attempt-settings` "Time warning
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

/// The bounds of the minutes after which an examination's start code changes
/// (`specs/platform/admission` "Start code setting").
pub(super) const MIN_START_CODE_MINUTES: i32 = 5;

/// See [`MIN_START_CODE_MINUTES`].
pub(super) const MAX_START_CODE_MINUTES: i32 = 120;

/// The warning minutes of an examination that states none.
const DEFAULT_WARNING_MINUTES: i32 = 5;

/// An examination's title: 1 to 200 characters, none a control character.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, sqlx::Type)]
#[sqlx(transparent)]
pub struct ExaminationTitle(String);

impl From<ExaminationTitle> for String {
    fn from(title: ExaminationTitle) -> Self {
        title.0
    }
}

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
    pub(crate) const fn responses(self) -> bool {
        matches!(
            self,
            Self::ScoreAndResponses | Self::ScoreResponsesAndSolutions
        )
    }
}

provatia_api::named_values! {
    /// When an examination's results are released
    /// (`specs/platform/results-release` "When results are released").
    #[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
    pub(crate) enum ResultsReleased(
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
    /// When the candidates of an examination who read the solutions read them,
    /// and the explanation of each question (`specs/platform/results-release`
    /// "When solutions are shown").
    #[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
    pub(crate) enum SolutionsShown(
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
    pub(crate) enum Admission("a way of admission", "Who admits the entries of an examination.") {
        /// An invigilator admits each waiting entry.
        #[default]
        Invigilator = "invigilator",
        /// An entry is admitted as its access code is accepted.
        Automatic = "automatic",
    }
}

provatia_api::named_values! {
    /// What the candidates of an examination check before Start
    /// (`specs/platform/admission` "Device check setting").
    #[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
    pub(crate) enum DeviceCheck(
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

/// What a request sets of an examination. It is read from the columns of its
/// row, and written as one JSON object of them, which `jsonb_populate_record`
/// reads into a row, so that each value is bound to its column by name.
#[derive(Debug, Clone, PartialEq, Serialize, sqlx::FromRow)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each holds of an examination or not, apart from the others"
)]
pub struct ExaminationSettings {
    /// Its title.
    pub(crate) title: ExaminationTitle,
    /// The test it offers.
    #[serde(rename = "test_id")]
    #[sqlx(rename = "test_id")]
    pub(crate) test: TestId,
    /// The version of the test it offers.
    pub(crate) test_version: i32,
    /// Its window.
    #[serde(flatten)]
    #[sqlx(flatten)]
    pub(crate) window: Window,
    /// The attempts each entry may make, from 1 to 10.
    pub(crate) attempt_limit: i32,
    /// How its responses are marked.
    #[serde(flatten)]
    #[sqlx(flatten, try_from = "StatedSettings")]
    pub(crate) marking: MarkingSettings,
    /// What its candidates read once their result is released.
    pub candidates_read: CandidatesRead,
    /// Who admits its entries.
    pub(crate) admission: Admission,
    /// What its candidates check before Start.
    pub(crate) device_check: DeviceCheck,
    /// Whether a candidate's end waits until every question is answered.
    pub(crate) end_waits_for_answers: bool,
    /// Whether the first option a candidate chooses in a question of one
    /// choice is their final answer.
    pub(crate) answers_final_when_chosen: bool,
    /// The share of its attempts, in per cent from 1 to 99, that may draw
    /// an item while enough others remain, if it has an exposure limit.
    pub(crate) exposure_limit_percent: Option<i32>,
    /// The minutes, from 0 to 1,440, that the breaks of one attempt may take
    /// together, for the candidates whose PNP document grants them,
    /// if they are limited.
    pub(crate) break_minutes: Option<i32>,
    /// The minutes after which its start code changes, if its candidates
    /// start with one.
    pub(crate) start_code_minutes: Option<i32>,
    /// When each test part of its test opens and closes, in the test's
    /// order; none when empty.
    #[sqlx(json)]
    pub(crate) part_schedule: Vec<ScheduledPart>,
    /// The QTI identifiers of the items it shares with other examinations
    /// on purpose.
    #[sqlx(json)]
    pub(crate) linking_items: LinkingItems,
    /// The minutes before the end of a time limit at which a candidate is
    /// warned.
    pub(crate) time_warning_minutes: i32,
    /// The supports it offers every candidate, if any.
    pub(crate) offered_supports: Option<OfferedSupports>,
    /// When its results are released.
    pub(crate) results_released: ResultsReleased,
    /// When its candidates read the solutions, where they read them.
    pub(crate) solutions_shown: Option<SolutionsShown>,
    /// Whether its candidates may cancel a result.
    pub(crate) candidates_may_cancel: bool,
    /// The values of context variables its attempts start with.
    #[sqlx(try_from = "String")]
    pub(crate) context_values: ContextValues,
    /// The cohort scores it states.
    #[sqlx(json)]
    pub(crate) cohort_scores: Vec<CohortScore>,
    /// How it ranks its entries, if it does.
    #[sqlx(json(nullable))]
    pub(crate) rank: Option<Rank>,
    /// Whether its score board is on.
    pub(crate) score_board: bool,
    /// Whether each final result it releases is issued as a score report.
    pub(crate) score_reports: bool,
    /// Whether its candidates read the comments of their markers.
    pub(crate) marker_comments_shown: bool,
    /// Whether its attempts are taken in Safe Exam Browser.
    pub(crate) safe_exam_browser: bool,
    /// The Browser Exam Keys of the versions of Safe Exam Browser its
    /// candidates run, in lower-case hexadecimal; none where it is not
    /// taken in the browser.
    pub(crate) browser_exam_keys: Vec<String>,
}

/// Gives `held` the value a request states in its place, if it states one.
pub(super) fn set<T>(held: &mut T, stated: Option<T>) {
    if let Some(stated) = stated {
        *held = stated;
    }
}

/// The member that names a fault of two settings, either of which a request
/// may set.
#[derive(Debug, Clone, Copy)]
pub(super) struct FaultMembers {
    /// That of solutions shown when they cannot be.
    pub(super) solutions: &'static str,
    /// That of score reports of results that candidates do not read.
    pub(super) reports: &'static str,
    /// That of comments on results that candidates do not read.
    pub(super) comments: &'static str,
}

impl FaultMembers {
    /// Those of a creation, which sets each setting.
    pub(super) const OF_CREATION: Self = Self {
        solutions: "solutions_shown",
        reports: "score_reports",
        comments: "marker_comments_shown",
    };
}

impl ExaminationSettings {
    /// The settings of an examination titled `title`, of the version of the
    /// test and within the window, whose creation states no other.
    #[must_use]
    pub fn new(
        title: ExaminationTitle,
        (test, test_version): (TestId, i32),
        window: Window,
    ) -> Self {
        Self {
            title,
            test,
            test_version,
            window,
            attempt_limit: 1,
            marking: MarkingSettings::OneMarker,
            candidates_read: CandidatesRead::Nothing,
            admission: Admission::default(),
            device_check: DeviceCheck::default(),
            end_waits_for_answers: false,
            answers_final_when_chosen: false,
            exposure_limit_percent: None,
            break_minutes: None,
            start_code_minutes: None,
            part_schedule: Vec::new(),
            linking_items: LinkingItems::new(),
            time_warning_minutes: DEFAULT_WARNING_MINUTES,
            offered_supports: None,
            results_released: ResultsReleased::default(),
            solutions_shown: None,
            candidates_may_cancel: false,
            context_values: ContextValues::default(),
            cohort_scores: Vec::new(),
            rank: None,
            score_board: false,
            score_reports: false,
            marker_comments_shown: false,
            safe_exam_browser: false,
            browser_exam_keys: Vec::new(),
        }
    }

    /// Has candidates who read the solutions read them when `stated` says, or
    /// else when they did, from the close where they read none before; and
    /// those who read none, at no time, unless `stated` says otherwise.
    pub(super) fn show_solutions(&mut self, stated: Option<SolutionsShown>) {
        let read = self.candidates_read == CandidatesRead::ScoreResponsesAndSolutions;
        let held = self.solutions_shown.unwrap_or_default();
        self.solutions_shown = stated.or(read.then_some(held));
    }

    /// The settings that do not go together, each named at its member, or at
    /// that of `members`.
    ///
    /// `specs/platform/results-release` says why under "When results are
    /// released", "Cancelling offered", "Rank of an examination", "When
    /// solutions are shown", "Score board setting", and "Comments of markers
    /// shown", `specs/platform/score-reports` under "Reports of an
    /// examination", and `specs/platform/safe-exam-browser` under "Safe Exam
    /// Browser with an invigilator" and "Browser Exam Keys of an examination".
    /// A draft lists its Browser Exam Keys once staff have computed them with
    /// its configuration, so only one that is `published` needs them.
    pub(super) fn faults(&self, members: FaultMembers, published: bool) -> Vec<InvalidField> {
        let read_nothing = self.candidates_read == CandidatesRead::Nothing;
        let at_completion = self.results_released == ResultsReleased::AtCompletion;
        let standardised =
            (self.cohort_scores.iter()).any(|score| score.method == Method::Standardised);
        let rank_shown = (self.rank.as_ref()).is_some_and(|rank| rank.shown_to_candidates);
        let solutions = self.solutions_fault();
        let in_browser = self.safe_exam_browser;
        let has_keys = !self.browser_exam_keys.is_empty();
        let faults = [
            (
                at_completion && standardised,
                "results_released",
                "must be by_staff in an examination that states a standardised cohort score, \
                 which is computed over the cohort after its close",
            ),
            (
                self.candidates_may_cancel && read_nothing,
                "candidates_may_cancel",
                "must be false in an examination whose candidates read nothing",
            ),
            (
                rank_shown && read_nothing,
                "rank/shown_to_candidates",
                "must be false in an examination whose candidates read nothing",
            ),
            (
                solutions.is_some(),
                members.solutions,
                solutions.unwrap_or_default(),
            ),
            (
                self.score_board && (!at_completion || read_nothing),
                "score_board",
                "may be on only where results are released at_completion and candidates read \
                 something of them",
            ),
            (
                self.score_reports && read_nothing,
                members.reports,
                "score reports need candidates who read something of their results",
            ),
            (
                self.marker_comments_shown && read_nothing,
                members.comments,
                "markers' comments need candidates who read something of their results",
            ),
            (
                in_browser && self.admission == Admission::Automatic,
                "safe_exam_browser",
                "must be false in an examination that admits automatically, since an \
                 invigilator resumes what the browser's check suspends",
            ),
            (
                !in_browser && has_keys,
                "browser_exam_keys",
                "must be empty in an examination not taken in Safe Exam Browser",
            ),
            (
                published && in_browser && !has_keys,
                "browser_exam_keys",
                "must list at least one key of an examination taken in Safe Exam Browser",
            ),
        ];
        faults
            .into_iter()
            .filter(|(at_fault, ..)| *at_fault)
            .map(|(_, member, fault)| InvalidField::new(format!("/{member}"), fault))
            .collect()
    }

    /// Why solutions are not shown when the settings say: where candidates
    /// read none; and, as each result is released, where a candidate could
    /// take the items again, or be ranked, after reading them.
    fn solutions_fault(&self) -> Option<&'static str> {
        let shown = self.solutions_shown?;
        if self.candidates_read != CandidatesRead::ScoreResponsesAndSolutions {
            return Some("must be omitted in an examination whose candidates read no solutions");
        }
        if shown != SolutionsShown::AtCompletion {
            None
        } else if self.results_released != ResultsReleased::AtCompletion {
            Some("solutions at completion need results released at completion")
        } else if self.attempt_limit != 1 {
            Some("solutions at completion need an attempt limit of 1")
        } else if self.rank.is_some() {
            Some("solutions at completion leave the entries unranked")
        } else if self.score_board {
            Some("solutions at completion leave the score board off")
        } else {
            None
        }
    }

    /// The test it offers, and the number of its version, as the kernel
    /// names them.
    ///
    /// # Panics
    ///
    /// Panics if its version is below 1, which a request does not give.
    pub(crate) fn tested(&self) -> (provatia_kernel_client::TestId, u32) {
        (
            provatia_kernel_client::TestId::from(self.test.to_string()),
            u32::try_from(self.test_version).expect("a test version is positive"),
        )
    }
}
