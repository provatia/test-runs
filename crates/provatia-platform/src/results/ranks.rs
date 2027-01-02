//! The rank of each entry of an examination that states one and is not
//! withdrawn (`specs/platform/ranks` "Rank") nor left without one by a
//! termination ("No rank of a terminated attempt") or a score that never
//! came ("No rank without a score"), and whether it is within
//! the rank's cut ("Cut by rank"), computed from the outcomes the follower
//! keeps of each attempt's result, so that a read of a rank asks nothing of
//! the kernel. A computation reads every attempt of the examination, so a
//! change of what ranks depend on, such as a result, a choice, or a
//! withdrawal, only makes one due ([`make_due`]), which the queue's worker
//! makes, as work of the kind [`Kind::Ranks`], for every change since the
//! last. The close, a change of the examination's rank, a release, the end of
//! a rescoring, and an export need the ranks as they are then, and compute
//! them at once (`update`, `update_due`). Each rank is kept with what it was
//! computed from, so that none is shown beside a result that has changed
//! since ([`Computed::beside`]). Once the examination is closed and none of its
//! entries is still to be ranked, the ranks are final (`specs/platform/ranks`
//! "Final rank"), and what each entry then has is kept apart, by which a later
//! change of it is told ("Final rank that changed"). Whoever is erased while
//! ranked stays counted, by the scores alone that the rank compares
//! ("Erased candidates in a rank", [`keep_erased`]). The module owns the
//! tables `rankings`, `entry_ranks`, and `final_ranks`.

use std::cmp::Ordering;
use std::collections::HashMap;
use std::time::Duration;

use provatia_kernel_client::AttemptId;
use provatia_qti::Identifier;
use serde::Serialize;
use sqlx::types::Json;
use sqlx::{PgConnection, PgPool};
use time::OffsetDateTime;
use utoipa::ToSchema;

use super::{Results, Standing, Values};
use crate::database::organization_transaction;
use crate::decimals::settled;
use crate::examinations::entries::{AdmittedAttempt, Choice, Unsettled, is_final};
use crate::examinations::rank::{Cut, Rank};
use crate::examinations::{HeldBack, SolutionsShown, held_back};
use crate::id::{EntryId, ExaminationId, OrganizationId};
use crate::invigilation::interventions::terminated;
use crate::queue::{self, Kind};

/// How long after a computation of an examination's ranks the changes since
/// make another due, at the earliest. With the wait of the queue's worker
/// between looks, a change shows within the 30 seconds `specs/platform/ranks`
/// "Ranks while results change" allows. Chosen, not measured.
const COMPUTATION_INTERVAL: Duration = Duration::from_secs(15);

/// The values of the outcomes a rank compares, in its order, `None` for one
/// without a numeric value.
type Compared = Vec<Option<f64>>;

/// What a rank compares of a final result, and whether that holds true the
/// outcome of eligibility of the rank's cut.
type Held = (Compared, bool);

/// What a rank compares of each final result, by its attempt.
type Finals = HashMap<AttemptId, Held>;

/// Where an entry stands among those its examination ranks.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
#[schema(as = RankOfEntry)]
pub(crate) struct Placed {
    /// Its rank, from 1, shared by the entries equal to it in every outcome
    /// the examination ranks by; the rank after them counts them all, as in
    /// 1, 2, 2, 4.
    #[schema(minimum = 1)]
    pub(crate) rank: u32,
    /// How many entries of the examination are ranked, with those whose
    /// candidate was erased while they were.
    #[schema(minimum = 1)]
    pub(crate) ranked: u32,
    /// Whether the rank is final: the examination is closed, and `to_rank` is
    /// 0. Until then it is the rank so far.
    #[serde(rename = "final")]
    pub(crate) is_final: bool,
    /// How many entries of the examination are still to be ranked, by an
    /// attempt in progress or a result that is not final.
    pub(crate) to_rank: u32,
    /// When the entry's final rank, or its place as to the cut, last became
    /// another than the final one before it, since its results were released;
    /// absent where it did not, and while the rank is not final.
    #[serde(
        with = "time::serde::rfc3339::option",
        skip_serializing_if = "Option::is_none"
    )]
    #[schema(required = false, nullable = false)]
    pub(crate) changed_at: Option<OffsetDateTime>,
    /// The attempt it is ranked by: of its completed ones whose result is not
    /// cancelled the last or, where solutions are shown `at_completion`, the
    /// first.
    #[schema(value_type = crate::id::AttemptId)]
    pub(crate) attempt: AttemptId,
    /// Where it stands as to the cut, where the rank states one, once the rank
    /// is final.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    pub(crate) cut: Option<CutStanding>,
}

/// The place a computation gives an entry, or somebody erased.
#[derive(Debug)]
struct Position<'a> {
    rank: u32,
    /// The entry, and the attempt it is ranked by; `None` of somebody erased.
    of: Option<(EntryId, &'a AttemptId)>,
    /// What it is ranked by.
    held: &'a Held,
    /// Whether it is within the cut, where the rank states one.
    within_cut: Option<bool>,
}

/// A rank as the last computation left it.
#[derive(Debug)]
pub(crate) struct Computed {
    pub(crate) placed: Placed,
    /// What of the result it was computed from, as [`basis_of`] gives it.
    pub(crate) basis: Box<str>,
}

impl Computed {
    /// The rank as it is shown beside `results`, in an examination that ranks
    /// by `rank`: none where the result it was computed from has changed
    /// since, or is not final (`specs/platform/ranks` "Rank beside its
    /// result").
    pub(crate) fn beside(self, rank: Option<&Rank>, results: &Results) -> Option<Placed> {
        let result = results.get(&self.placed.attempt)?;
        self.beside_one(rank, (result.standing, &result.outcomes))
    }

    /// The rank, as [`Self::beside`] gives it, beside the result it was
    /// computed from, which stands at `standing` and holds `outcomes`.
    pub(super) fn beside_one(
        mut self,
        rank: Option<&Rank>,
        (standing, outcomes): (Standing, &Values),
    ) -> Option<Placed> {
        let rank = rank?;
        if let Some(cut) = &mut self.placed.cut {
            cut.eligible = is_eligible(rank, outcomes);
        }
        let counts = standing == Standing::Final && basis_of(rank, outcomes) == self.basis;
        counts.then_some(self.placed)
    }
}

/// What the place of a result by `rank` is computed from, of its test
/// outcomes `outcomes`, as one text.
pub(super) fn basis_of(rank: &Rank, outcomes: &Values) -> Box<str> {
    as_text(&compared_by(rank, &numeric_outcomes(outcomes)))
}

/// Whether a result with the test outcomes `outcomes` counts for the cut of
/// `rank`.
fn is_eligible(rank: &Rank, outcomes: &Values) -> bool {
    let asks = rank.cut.as_ref().is_some_and(|cut| cut.eligible.is_some());
    !asks || compared_by(rank, &numeric_outcomes(outcomes)).1
}

/// The values `compared`, each as [`higher_first`] compares it, and whether
/// the result `is_eligible` for the cut, as one text.
fn as_text((compared, is_eligible): &Held) -> Box<str> {
    let values = compared
        .iter()
        .map(|value| value.map_or_default(|value| settled(value).to_string()));
    values
        .chain([is_eligible.to_string()])
        .collect::<Vec<_>>()
        .join(" ")
        .into()
}

/// Where a ranked entry stands as to the cut of its examination's rank.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
#[schema(as = CutOfEntry)]
pub(crate) struct CutStanding {
    /// Whether it is within the cut.
    pub(crate) within: bool,
    /// How many entries of the examination are within the cut.
    pub(crate) entries_within: u32,
    /// Whether its result counts for the cut: it holds true the outcome that
    /// the cut names as `eligible`, or the cut names none. One that does not
    /// is outside it at any rank.
    pub(crate) eligible: bool,
}

provatia_api::named_values! {
    /// Which of an entry's completed attempts that are not cancelled decides
    /// its rank, and its row of the score board.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub(crate) enum DecidingAttempt(
        "the attempt that decides a rank",
        "Which completed attempt of an entry whose result is not cancelled decides its rank."
    ) {
        /// The first, before which its candidate read no solution.
        First = "first",
        /// The last.
        Last = "last",
    }
}

impl DecidingAttempt {
    /// That of an examination that shows its solutions at `shown`
    /// (`specs/platform/ranks` "Rank by the first attempt").
    pub(crate) fn of(shown: Option<SolutionsShown>) -> Self {
        if shown == Some(SolutionsShown::AtCompletion) {
            Self::First
        } else {
            Self::Last
        }
    }

    /// The one among `attempts`, those of an entry in the order they started.
    /// A terminated one decides, cancelled or not, and leaves the entry
    /// without a rank (`specs/platform/ranks` "No rank of a terminated
    /// attempt").
    pub(crate) fn among(self, attempts: &[AdmittedAttempt]) -> Option<&AdmittedAttempt> {
        self.of_those(attempts, |attempt| attempt.completed)
    }

    /// As [`Self::among`], of those of `attempts` that `counts` names.
    fn of_those(
        self,
        attempts: &[AdmittedAttempt],
        counts: impl Fn(&AdmittedAttempt) -> bool,
    ) -> Option<&AdmittedAttempt> {
        let mut decide = attempts
            .iter()
            .filter(|attempt| counts(attempt) && (attempt.terminated || !attempt.cancelled()));
        match self {
            Self::First => decide.next(),
            Self::Last => decide.next_back(),
        }
    }
}

/// The place of each entry of `admitted`, by what `finals` holds of the result
/// of its attempt that is `deciding`, unless that one was terminated, once that
/// result is final, with the score the rank compares first, and, where its
/// candidate is `choosing` still, kept; and among them that of each of the
/// `erased`, by what is kept of theirs. They are in the order of their ranks.
fn ranks<'a>(
    admitted: &'a HashMap<EntryId, Vec<AdmittedAttempt>>,
    finals: &'a Finals,
    erased: &'a [Held],
    (deciding, choosing): (DecidingAttempt, bool),
) -> Vec<Position<'a>> {
    let entered = admitted.iter().filter_map(|(entry, attempts)| {
        let attempt = deciding
            .among(attempts)
            .filter(|attempt| !attempt.terminated)?;
        let held = finals.get(&attempt.id)?;
        let chosen = !choosing || attempt.chosen.is_some();
        chosen.then_some((Some((*entry, &attempt.id)), held))
    });
    let mut placed: Vec<Position<'_>> = entered
        .chain(erased.iter().map(|held| (None, held)))
        .filter(|(_, (compared, _))| has_score(compared))
        .map(|(of, held)| Position {
            rank: 1,
            of,
            held,
            within_cut: None,
        })
        .collect();
    placed.sort_by(|first, second| higher_first(&first.held.0, &second.held.0));
    for index in 1..placed.len() {
        let before = &placed[index - 1];
        let tied = higher_first(&before.held.0, &placed[index].held.0) == Ordering::Equal;
        placed[index].rank = if tied {
            before.rank
        } else {
            u32::try_from(index + 1).unwrap_or(u32::MAX)
        };
    }
    placed
}

/// Whether an entry that made `attempts`, in the order they started, is still
/// to be ranked, or ranked by another of them, where `is_final` says whether
/// the result of one is: by the attempt that is `deciding` once each is
/// completed, while it is in progress, its result is not final, or its
/// candidate is `choosing` still and has not kept it. A terminated one ranks
/// no entry.
pub(super) fn is_to_be_ranked(
    attempts: &[AdmittedAttempt],
    is_final: impl Fn(&AdmittedAttempt) -> bool,
    (deciding, choosing): (DecidingAttempt, bool),
) -> bool {
    deciding
        .of_those(attempts, |_| true)
        .is_some_and(|decides| {
            let is_chosen = !choosing || decides.chosen.is_some();
            !(decides.completed && (decides.terminated || is_final(decides) && is_chosen))
        })
}

/// Whether a result of which a rank compares `compared` has the score it is
/// ranked by, the first of them.
fn has_score(compared: &Compared) -> bool {
    compared.first().is_some_and(Option::is_some)
}

/// Whether a result that holds `outcomes` can be ranked by `rank`.
pub(super) fn is_ranked_by(rank: &Rank, outcomes: &Values) -> bool {
    has_score(&compared_by(rank, &numeric_outcomes(outcomes)).0)
}

/// Places each of `placed`, which stand in the order of their ranks, within
/// `cut` or outside it: within when the result it is ranked by is eligible, or
/// `cut` names no outcome of eligibility, and fewer eligible ones rank above it
/// than the cut's bound, so that every entry tied at the cut is within it.
fn place_in_cut(placed: &mut [Position<'_>], cut: &Cut) {
    let bound = cut.bound();
    let mut above = 0;
    for tied in placed.chunk_by_mut(|first, second| first.rank == second.rank) {
        let is_within = above < bound;
        for placed in tied {
            let is_eligible = cut.eligible.is_none() || placed.held.1;
            placed.within_cut = Some(is_eligible && is_within);
            above += u64::from(is_eligible);
        }
    }
}

/// Makes a computation of the ranks of each of `examinations` that states a
/// rank due, after a change that `transaction` made of what they depend on:
/// now, or `COMPUTATION_INTERVAL` after the last. It is called after every
/// other lock the transaction takes.
///
/// It holds off, until the transaction ends, a computation and a change of the
/// rank, and waits for one at work: the computation then reads this change,
/// and an examination whose rank is being stated is found to state it.
///
/// # Errors
///
/// Returns the database's error.
pub async fn make_due(
    transaction: &mut PgConnection,
    examinations: &[ExaminationId],
) -> Result<(), sqlx::Error> {
    if examinations.is_empty() {
        return Ok(());
    }
    let mut ids = examinations.to_vec();
    ids.sort_unstable();
    ids.dedup();
    sqlx::query(
        "SELECT pg_advisory_xact_lock_shared(hashtextextended('ranks ' || examination_id, 0))
         FROM unnest($1::uuid[]) AS examination_id",
    )
    .bind(&ids)
    .execute(&mut *transaction)
    .await?;
    // One due already is queued.
    let made: Vec<OffsetDateTime> = sqlx::query_scalar(
        "INSERT INTO rankings (organization_id, examination_id, ranked, due_at)
         SELECT organization_id, examination_id, 0, now() FROM examinations
         WHERE examination_id = ANY($1) AND rank IS NOT NULL ORDER BY examination_id
         ON CONFLICT (organization_id, examination_id) DO UPDATE
         SET due_at = greatest(excluded.due_at, rankings.computed_at + make_interval(secs => $2))
         WHERE rankings.due_at IS NULL
         RETURNING due_at",
    )
    .bind(&ids)
    .bind(COMPUTATION_INTERVAL.as_secs_f64())
    .fetch_all(&mut *transaction)
    .await?;
    if let Some(due_at) = made.into_iter().min() {
        queue::insert(transaction, Kind::Ranks, due_at).await?;
    }
    Ok(())
}

/// The query of each attempt, as a [`RankedRow`], of the entries `$of`, but
/// those withdrawn, in the order they started.
macro_rules! ranked_rows {
    ($of:literal) => {
        concat!(
            "SELECT attempts.entry_id, attempts.attempt_id, attempts.started_at,
                    attempts.completed_at IS NOT NULL, attempts.chosen,
                    ",
            is_final!("attempts"),
            ", attempts.numeric_outcomes, ",
            terminated!("attempts"),
            " FROM entries JOIN entry_attempts AS attempts USING (organization_id, entry_id)
             WHERE entries.state <> 'withdrawn' AND ",
            $of,
            " ORDER BY attempts.started_at, attempts.attempt_id"
        )
    };
}

/// What a rank compares of the result of somebody who is being erased, by
/// outcome, with that of eligibility where it is true, and their examination.
pub(crate) type Erased = (ExaminationId, Json<HashMap<String, f64>>);

/// An entry, as [`load_erased`] reads it: its examination, and by what that
/// ranks: its rank, when its solutions are shown, and whether its candidates
/// may still cancel a result.
type LeavingRow = (
    EntryId,
    ExaminationId,
    Json<Rank>,
    Option<SolutionsShown>,
    bool,
);

/// What [`keep_erased`] is to keep of `entries`, which `transaction` has locked
/// and is about to erase: of each that is ranked. It goes by their results,
/// since the ranks last computed may lack a change that waits for the next
/// computation, but for an examination whose ranks are left as they are
/// ([`update`]), which has those ranked that were.
///
/// # Errors
///
/// Returns the database's error.
pub(crate) async fn load_erased(
    transaction: &mut PgConnection,
    entries: &[EntryId],
) -> Result<Vec<Erased>, sqlx::Error> {
    let stated: Vec<LeavingRow> = sqlx::query_as(concat!(
        "SELECT entry_id, examination_id, rank, solutions_shown,
                candidates_may_cancel AND examination.state <> 'closed'
         FROM entries AS entry
         JOIN examinations AS examination USING (organization_id, examination_id)
         WHERE entry_id = ANY($1) AND rank IS NOT NULL AND (",
        held_back!("examination"),
        " IS NULL OR EXISTS (SELECT FROM entry_ranks AS ranked
                             WHERE ranked.entry_id = entry.entry_id))"
    ))
    .bind(entries)
    .fetch_all(&mut *transaction)
    .await?;
    let mut rows: Vec<RankedRow> = sqlx::query_as(ranked_rows!("entries.entry_id = ANY($1)"))
        .bind(entries)
        .fetch_all(transaction)
        .await?;
    let mut erased = Vec::new();
    for (entry, examination, Json(rank), shown, choosing) in stated {
        let own = rows.extract_if(.., |row| row.0 == entry);
        let (admitted, finals) = by_entry(own, &rank);
        let by = (DecidingAttempt::of(shown), choosing);
        if let Some(placed) = ranks(&admitted, &finals, &[], by).first() {
            let (compared, is_eligible) = placed.held;
            let compared = rank.outcomes.iter().zip(compared);
            let eligibility = rank.cut.as_ref().and_then(|cut| cut.eligible.as_ref());
            let kept = compared
                .filter_map(|(outcome, value)| Some((outcome, (*value)?)))
                .chain(eligibility.filter(|_| *is_eligible).map(|held| (held, 1.0)))
                .map(|(outcome, value)| (outcome.as_str().to_owned(), value));
            erased.push((examination, Json(kept.collect())));
        }
    }
    Ok(erased)
}

/// Has the ranks count each of `erased`, whom `transaction` has erased since
/// [`load_erased`], once it has made those ranks due ([`make_due`]). What is
/// kept stands in the order of its values, which tells nothing of who was
/// erased first.
///
/// # Errors
///
/// Returns the database's error.
pub(crate) async fn keep_erased(
    transaction: &mut PgConnection,
    erased: Vec<Erased>,
) -> Result<(), sqlx::Error> {
    if erased.is_empty() {
        return Ok(());
    }
    let (examinations, kept): (Vec<_>, Vec<_>) = erased.into_iter().unzip();
    sqlx::query(
        "UPDATE rankings
         SET erased = (SELECT jsonb_agg(each ORDER BY each)
                       FROM jsonb_array_elements(rankings.erased || leaving.kept) AS each)
         FROM (SELECT examination_id, jsonb_agg(kept) AS kept
               FROM unnest($1::uuid[], $2::jsonb[]) AS leaving (examination_id, kept)
               GROUP BY examination_id) AS leaving
         WHERE rankings.examination_id = leaving.examination_id",
    )
    .bind(&examinations)
    .bind(&kept)
    .execute(transaction)
    .await?;
    Ok(())
}

/// When the first computation of ranks of the organisation `transaction` acts
/// for is due, or `None` when none is.
pub(crate) async fn load_due(
    transaction: &mut PgConnection,
) -> Result<Option<OffsetDateTime>, sqlx::Error> {
    sqlx::query_scalar("SELECT min(due_at) FROM rankings")
        .fetch_one(transaction)
        .await
}

/// Computes the ranks of each examination of `organization` that are due at
/// `now`, each in a transaction of its own.
///
/// # Errors
///
/// Returns the database's error.
pub async fn compute_due(
    pool: &PgPool,
    organization: OrganizationId,
    now: OffsetDateTime,
) -> Result<(), sqlx::Error> {
    let mut transaction = organization_transaction(pool, organization).await?;
    let due: Vec<ExaminationId> = sqlx::query_scalar(
        "SELECT examination_id FROM rankings WHERE due_at <= $1 ORDER BY due_at",
    )
    .bind(now)
    .fetch_all(&mut *transaction)
    .await?;
    transaction.commit().await?;
    for examination in due {
        let mut transaction = organization_transaction(pool, organization).await?;
        update_due(&mut transaction, examination).await?;
        transaction.commit().await?;
    }
    Ok(())
}

/// As [`update`], where a change has made a computation due, whenever it is.
pub(crate) async fn update_due(
    transaction: &mut PgConnection,
    examination: ExaminationId,
) -> Result<(), sqlx::Error> {
    let due: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT FROM rankings WHERE examination_id = $1 AND due_at IS NOT NULL)",
    )
    .bind(examination)
    .fetch_one(&mut *transaction)
    .await?;
    if due {
        update(transaction, examination).await?;
    }
    Ok(())
}

/// Locks the ranks of `examination`, of the organisation `transaction` acts
/// for, against every computation of them, and against every change of what
/// they depend on. It is called after every other lock the transaction takes.
pub(super) async fn lock(
    transaction: &mut PgConnection,
    examination: ExaminationId,
) -> Result<(), sqlx::Error> {
    sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended('ranks ' || $1::uuid, 0))")
        .bind(examination)
        .execute(transaction)
        .await?;
    Ok(())
}

/// Computes and writes the ranks of `examination`, or deletes them when it
/// states no rank, from what the organisation `transaction` acts for holds
/// now. It locks them, as [`lock`] does, before it reads that, so that of two
/// at once the later sees the earlier.
///
/// While the examination is rescored, or its cohort scores are computed, no
/// result of it counts, and no rank is shown beside one: the ranks are left as
/// they are, until the end of that makes them due ([`resume`](super::resume)).
pub(crate) async fn update(
    transaction: &mut PgConnection,
    examination: ExaminationId,
) -> Result<(), sqlx::Error> {
    lock(transaction, examination).await?;
    // What it ranks by, when its solutions are shown, whether its candidates
    // may still choose, what is kept of those erased, and when it begins: a
    // change that waited for this computation is held by the one after, which
    // may take as long.
    let stated: Option<StatedRow> = sqlx::query_as(concat!(
        "WITH stated AS (
             SELECT rank, solutions_shown, candidates_may_cancel, state = 'closed' AS closed, ",
        held_back!("examinations"),
        " AS held_back
             FROM examinations WHERE examination_id = $1),
         unranked AS (
             DELETE FROM rankings
             WHERE examination_id = $1 AND EXISTS (SELECT FROM stated WHERE rank IS NULL))
         SELECT rank, solutions_shown, candidates_may_cancel, closed, held_back,
                coalesce((SELECT erased FROM rankings WHERE examination_id = $1), '[]'),
                clock_timestamp()
         FROM stated WHERE rank IS NOT NULL"
    ))
    .bind(examination)
    .fetch_optional(&mut *transaction)
    .await?;
    let Some((Json(rank), shown, may_cancel, closed, held_back, erased, computed_at)) = stated
    else {
        return Ok(());
    };
    if held_back.is_some_and(HeldBack::passes) {
        return Ok(());
    }
    let by = (DecidingAttempt::of(shown), may_cancel && !closed);
    let when = When {
        closed,
        counts: held_back.is_none(),
        computed_at,
    };
    let erased: Vec<Held> = erased
        .iter()
        .filter(|_| when.counts)
        .map(|numeric| compared_by(&rank, numeric))
        .collect();
    update_stated(transaction, examination, (&rank, by, &erased), when).await
}

/// What the ranks of an examination are computed by, as [`update`] reads it:
/// its rank, when its solutions are shown, whether its candidates may cancel a
/// result until the close, whether it is closed, what holds its results back,
/// what is kept of those erased, and when the computation begins.
type StatedRow = (
    Json<Rank>,
    Option<SolutionsShown>,
    bool,
    bool,
    Option<HeldBack>,
    Json<Vec<HashMap<String, f64>>>,
    OffsetDateTime,
);

/// When ranks are computed.
struct When {
    /// Whether the examination is closed.
    closed: bool,
    /// Whether its results count.
    counts: bool,
    /// When the computation begins.
    computed_at: OffsetDateTime,
}

/// Computes and writes the ranks of `examination`, which ranks by `rank` and,
/// as [`ranks`] takes them, by which attempt, whether its candidates are
/// choosing still, and with whom of those erased, as computed `when`: none,
/// unless its results count.
async fn update_stated(
    transaction: &mut PgConnection,
    examination: ExaminationId,
    (rank, by, erased): (&Rank, (DecidingAttempt, bool), &[Held]),
    when: When,
) -> Result<(), sqlx::Error> {
    let rows: Vec<RankedRow> = sqlx::query_as(ranked_rows!("entries.examination_id = $1 AND $2"))
        .bind(examination)
        .bind(when.counts)
        .fetch_all(&mut *transaction)
        .await?;
    let (admitted, finals) = by_entry(rows, rank);
    let to_rank = admitted
        .values()
        .filter(|attempts| {
            is_to_be_ranked(attempts, |attempt| finals.contains_key(&attempt.id), by)
        })
        .count();
    let is_final = when.closed && when.counts && to_rank == 0;
    let mut placed = ranks(&admitted, &finals, erased, by);
    if let Some(cut) = &rank.cut {
        place_in_cut(&mut placed, cut);
    }
    let mut entries = Vec::with_capacity(placed.len());
    let mut attempts = Vec::with_capacity(placed.len());
    let mut positions = Vec::with_capacity(placed.len());
    let mut within = Vec::with_capacity(placed.len());
    let mut bases = Vec::with_capacity(placed.len());
    for placed in &placed {
        if let Some((entry, attempt)) = placed.of {
            entries.push(entry);
            attempts.push(attempt.as_str());
            positions.push(i32::try_from(placed.rank).unwrap_or(i32::MAX));
            within.push(placed.within_cut);
            bases.push(as_text(placed.held));
        }
    }
    let entries_within = rank.cut.as_ref().map(|_| {
        let count = placed
            .iter()
            .filter(|placed| placed.within_cut == Some(true))
            .count();
        i32::try_from(count).unwrap_or(i32::MAX)
    });
    sqlx::query(
        "INSERT INTO rankings (organization_id, examination_id, ranked, to_rank, is_final,
                               within_cut, computed_at)
         VALUES (provatia_current_organization(), $1, $2, $3, $4, $5, $6)
         ON CONFLICT (organization_id, examination_id)
         DO UPDATE SET ranked = excluded.ranked, to_rank = excluded.to_rank,
                       is_final = excluded.is_final, within_cut = excluded.within_cut,
                       due_at = NULL, computed_at = excluded.computed_at",
    )
    .bind(examination)
    .bind(i32::try_from(placed.len()).unwrap_or(i32::MAX))
    .bind(i32::try_from(to_rank).unwrap_or(i32::MAX))
    .bind(is_final)
    .bind(entries_within)
    .bind(when.computed_at)
    .execute(&mut *transaction)
    .await?;
    // A join, since a plan kept for any array compares each row with each
    // element of `NOT entry_id = ANY($2)`: 15 seconds at 100,000 entries.
    sqlx::query(
        "DELETE FROM entry_ranks WHERE examination_id = $1 AND NOT EXISTS (
             SELECT FROM unnest($2::uuid[]) AS placed (entry_id)
             WHERE placed.entry_id = entry_ranks.entry_id)",
    )
    .bind(examination)
    .bind(&entries)
    .execute(&mut *transaction)
    .await?;
    // Writes the rows of which something changed, and no other.
    sqlx::query(
        "INSERT INTO entry_ranks (organization_id, entry_id, examination_id, attempt_id, rank,
                                  within_cut, basis)
         SELECT provatia_current_organization(), placed.entry_id, $1, placed.attempt_id,
                placed.rank, placed.within_cut, placed.basis
         FROM unnest($2::uuid[], $3::text[], $4::integer[], $5::boolean[], $6::text[])
              AS placed (entry_id, attempt_id, rank, within_cut, basis)
         ON CONFLICT (organization_id, entry_id) DO UPDATE
         SET attempt_id = excluded.attempt_id, rank = excluded.rank,
             within_cut = excluded.within_cut, basis = excluded.basis
         WHERE (entry_ranks.attempt_id, entry_ranks.rank, entry_ranks.within_cut,
                entry_ranks.basis)
               IS DISTINCT FROM (excluded.attempt_id, excluded.rank, excluded.within_cut,
                                 excluded.basis)",
    )
    .bind(examination)
    .bind(&entries)
    .bind(&attempts)
    .bind(&positions)
    .bind(&within)
    .bind(&bases)
    .execute(&mut *transaction)
    .await?;
    update_final(transaction, examination, is_final).await
}

/// Deletes the final ranks of entries of `examination` that are deleted, and,
/// where its ranks `are_final`, keeps them as what each entry was told, and when
/// one became another than it was. An entry left without a rank keeps the one it
/// had, with which it may come back, as one that is reinstated does.
///
/// When is the start of the transaction, which a release that computes the
/// ranks gives its results too, so that what it releases has changed nothing
/// that was read.
async fn update_final(
    transaction: &mut PgConnection,
    examination: ExaminationId,
    are_final: bool,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "DELETE FROM final_ranks AS given WHERE examination_id = $1 AND NOT EXISTS (
             SELECT FROM entries WHERE entries.entry_id = given.entry_id)",
    )
    .bind(examination)
    .execute(&mut *transaction)
    .await?;
    sqlx::query(
        "INSERT INTO final_ranks AS given (organization_id, entry_id, examination_id, rank,
                                           within_cut)
         SELECT organization_id, entry_id, examination_id, rank, within_cut
         FROM entry_ranks WHERE examination_id = $1 AND $2
         ON CONFLICT (organization_id, entry_id) DO UPDATE
         SET rank = excluded.rank, within_cut = excluded.within_cut, changed_at = now()
         WHERE (given.rank, given.within_cut) IS DISTINCT FROM (excluded.rank, excluded.within_cut)",
    )
    .bind(examination)
    .bind(are_final)
    .execute(transaction)
    .await?;
    Ok(())
}

/// An attempt of an entry, as [`ranked_rows`] reads it: the entry, the
/// attempt, when it started, whether it is completed, its candidate's choice,
/// whether its result is final, its numeric outcomes, and whether a request
/// terminated it.
type RankedRow = (
    EntryId,
    String,
    OffsetDateTime,
    bool,
    Option<Choice>,
    bool,
    Option<Json<HashMap<String, f64>>>,
    bool,
);

/// The attempts of each entry among `rows`, in their order, and what `rank`
/// compares of each whose result is final.
fn by_entry(
    rows: impl IntoIterator<Item = RankedRow>,
    rank: &Rank,
) -> (HashMap<EntryId, Vec<AdmittedAttempt>>, Finals) {
    let mut admitted: HashMap<EntryId, Vec<AdmittedAttempt>> = HashMap::new();
    let mut finals = HashMap::new();
    for (entry, attempt, started_at, completed, chosen, is_final, outcomes, terminated) in rows {
        let id = AttemptId::from(attempt);
        if let (true, Some(Json(outcomes))) = (is_final, outcomes) {
            finals.insert(id.clone(), compared_by(rank, &outcomes));
        }
        admitted.entry(entry).or_default().push(AdmittedAttempt {
            id,
            started_at,
            completed,
            chosen,
            reopened: false,
            terminated,
            not_rescored: false,
            unsettled: Unsettled::default(),
        });
    }
    (admitted, finals)
}

/// The values `rank` compares among `numeric`, the numeric outcomes of a
/// result, and whether it holds true the outcome of eligibility of the rank's
/// cut.
fn compared_by(rank: &Rank, numeric: &HashMap<String, f64>) -> Held {
    let value = |outcome: &Identifier| numeric.get(outcome.as_str()).copied();
    let eligibility = rank.cut.as_ref().and_then(|cut| cut.eligible.as_ref());
    (
        rank.outcomes.iter().map(value).collect(),
        eligibility.and_then(value) == Some(1.0),
    )
}

/// The rank of each of `entries` that is ranked, given with the attempts of
/// each in the order they started, of the organisation `transaction` acts
/// for. An entry that has none any more is left out, though the computation
/// that leaves it out is still due.
pub(crate) async fn list<'a>(
    transaction: &mut PgConnection,
    entries: impl IntoIterator<Item = (EntryId, &'a [AdmittedAttempt])>,
) -> Result<HashMap<EntryId, Computed>, sqlx::Error> {
    let made: HashMap<EntryId, &[AdmittedAttempt]> = entries
        .into_iter()
        .filter(|(_, attempts)| !attempts.is_empty())
        .collect();
    if made.is_empty() {
        return Ok(HashMap::new());
    }
    let ids: Vec<EntryId> = made.keys().copied().collect();
    let rows: Vec<RankRow> = sqlx::query_as(
        "SELECT ranked.entry_id, ranked.attempt_id, ranked.rank, ranked.within_cut, ranked.basis,
                ranking.ranked, ranking.to_rank, ranking.is_final,
                ranking.within_cut AS entries_within,
                CASE WHEN ranking.is_final AND given.changed_at > entry.released_at
                     THEN given.changed_at END AS changed_at,
                examination.solutions_shown
         FROM unnest($1::uuid[]) AS made (entry_id)
         JOIN entry_ranks AS ranked USING (entry_id)
         JOIN rankings AS ranking USING (organization_id, examination_id)
         JOIN examinations AS examination USING (organization_id, examination_id)
         JOIN entries AS entry USING (organization_id, entry_id)
         LEFT JOIN final_ranks AS given USING (organization_id, entry_id)
         WHERE entry.state <> 'withdrawn'",
    )
    .bind(&ids)
    .fetch_all(transaction)
    .await?;
    Ok(rows
        .into_iter()
        .filter(|row| {
            DecidingAttempt::of(row.solutions_shown)
                .among(made[&row.entry_id])
                .is_some_and(|decides| decides.id.as_str() == row.attempt_id)
        })
        .map(|row| (row.entry_id, row.into()))
        .collect())
}

/// A rank as [`list`] reads it.
#[derive(sqlx::FromRow)]
struct RankRow {
    entry_id: EntryId,
    /// The attempt it is ranked by.
    attempt_id: String,
    rank: i32,
    within_cut: Option<bool>,
    basis: Box<str>,
    ranked: i32,
    to_rank: i32,
    is_final: bool,
    /// How many entries are within the cut.
    entries_within: Option<i32>,
    changed_at: Option<OffsetDateTime>,
    solutions_shown: Option<SolutionsShown>,
}

impl From<RankRow> for Computed {
    fn from(row: RankRow) -> Self {
        let count = |value: i32| u32::try_from(value).expect("a count is not negative");
        let cut = row.within_cut.zip(row.entries_within);
        Self {
            placed: Placed {
                rank: count(row.rank),
                ranked: count(row.ranked),
                is_final: row.is_final,
                to_rank: count(row.to_rank),
                changed_at: row.changed_at,
                attempt: AttemptId::from(row.attempt_id),
                cut: cut
                    .filter(|_| row.is_final)
                    .map(|(within, entries_within)| CutStanding {
                        within,
                        entries_within: count(entries_within),
                        // Told of one outside it beside its result.
                        eligible: within,
                    }),
            },
            basis: row.basis,
        }
    }
}

/// The numeric values among `outcomes`, a result's test outcomes, by
/// identifier, as `entry_attempts` keeps them: a number as it is, and a
/// boolean as 1 for true and 0 for false, which a cut's eligibility reads.
pub(crate) fn numeric_outcomes(outcomes: &Values) -> HashMap<String, f64> {
    outcomes
        .iter()
        .filter_map(|(outcome, value)| {
            let boolean = || {
                let truth = value.0.get("base")?.get("boolean")?.as_bool()?;
                Some(if truth { 1.0 } else { 0.0 })
            };
            Some((
                outcome.as_str().to_owned(),
                value.number().or_else(boolean)?,
            ))
        })
        .collect()
}

/// The order of two entries' values, outcome by outcome: the higher value
/// first, compared to 8 decimals, and a missing one of a later outcome after
/// every other.
fn higher_first(first: &[Option<f64>], second: &[Option<f64>]) -> Ordering {
    first
        .iter()
        .zip(second)
        .map(|(first, second)| match (first, second) {
            (Some(first), Some(second)) => settled(*second).total_cmp(&settled(*first)),
            (Some(_), None) => Ordering::Less,
            (None, Some(_)) => Ordering::Greater,
            (None, None) => Ordering::Equal,
        })
        .find(|order| order.is_ne())
        .unwrap_or(Ordering::Equal)
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;
    use serde_json::json;
    use uuid::Uuid;

    use super::*;

    /// An attempt made: where its result stands, and its `SCORE` and `TKP`.
    type Made = (Standing, Option<f64>, Option<f64>);

    /// The attempts of each entry, and what a rank compares of the final ones.
    type Entered = (HashMap<EntryId, Vec<AdmittedAttempt>>, Finals);

    /// Entries numbered from 1, each with one completed attempt per result
    /// of `attempts`, given as its standing and its `SCORE` and `TKP`.
    fn entered(attempts: &[&[Made]]) -> Entered {
        let mut admitted = HashMap::new();
        let mut finals = HashMap::new();
        for (entry, made) in (1..).zip(attempts) {
            let entry = EntryId::from(Uuid::from_u128(entry));
            for (number, (standing, score, tkp)) in (1..).zip(made.iter()) {
                let id = AttemptId::from(format!("att_{entry}_{number}"));
                if *standing == Standing::Final {
                    finals.insert(id.clone(), (vec![*score, *tkp], true));
                }
                admitted
                    .entry(entry)
                    .or_insert_with(Vec::new)
                    .push(AdmittedAttempt {
                        id,
                        started_at: OffsetDateTime::UNIX_EPOCH,
                        completed: true,
                        chosen: (*standing == Standing::Cancelled).then_some(Choice::Cancelled),
                        reopened: false,
                        terminated: false,
                        not_rescored: false,
                        unsettled: Unsettled::default(),
                    });
            }
        }
        (admitted, finals)
    }

    /// The ranks of `entries` numbered from 1, in that order, `None` for one
    /// not ranked, and the number ranked.
    fn placed(attempts: &[&[Made]]) -> (Vec<Option<u32>>, u32) {
        let (admitted, finals) = entered(attempts);
        placed_among(&admitted, &finals, (DecidingAttempt::Last, false))
    }

    /// The ranks of the entries of `admitted`, numbered from 1, by `finals`,
    /// as [`placed`] gives them, by the attempt that is deciding, while their
    /// candidates are choosing or not.
    fn placed_among(
        admitted: &HashMap<EntryId, Vec<AdmittedAttempt>>,
        finals: &Finals,
        by: (DecidingAttempt, bool),
    ) -> (Vec<Option<u32>>, u32) {
        let ranks = ranks(admitted, finals, &[], by);
        let ranked = u32::try_from(ranks.len()).expect("a count");
        let each = (0..admitted.len())
            .map(|index| of_entry(&ranks, index).map(|placed| placed.rank))
            .collect();
        (each, ranked)
    }

    /// The place among `placed` of the entry at `index`, from 0.
    fn of_entry<'a>(placed: &'a [Position<'_>], index: usize) -> Option<&'a Position<'a>> {
        let is_its =
            |placed: &&Position<'_>| placed.of.is_some_and(|(entry, _)| entry == numbered(index));
        placed.iter().find(is_its)
    }

    /// platform/ranks#Tie broken by the next outcome
    #[test]
    fn a_tie_is_broken_by_the_next_outcome() {
        let final_with = |score, tkp| (Standing::Final, Some(score), Some(tkp));
        let attempts: [&[_]; 3] = [
            &[final_with(412.0, 170.0)],
            &[final_with(398.0, 165.0)],
            &[final_with(398.0, 172.0)],
        ];
        assert_eq!(placed(&attempts), (vec![Some(1), Some(3), Some(2)], 3));
    }

    /// platform/ranks#Tie in every outcome
    #[test]
    fn entries_equal_in_every_outcome_share_a_rank_and_the_next_counts_them() {
        let final_with = |score, tkp| (Standing::Final, Some(score), Some(tkp));
        let attempts: [&[_]; 4] = [
            &[final_with(400.0, 150.0)],
            &[final_with(380.0, 160.0)],
            &[final_with(380.0, 160.0)],
            &[final_with(350.0, 170.0)],
        ];
        assert_eq!(
            placed(&attempts),
            (vec![Some(1), Some(2), Some(2), Some(4)], 4)
        );
    }

    /// platform/ranks#Result not yet final left unranked
    #[test]
    fn an_entry_whose_result_awaits_a_mark_is_not_ranked() {
        let attempts: [&[_]; 3] = [
            &[(Standing::Final, Some(300.0), Some(100.0))],
            &[(Standing::AwaitingMarking, Some(500.0), Some(100.0))],
            &[(Standing::Final, Some(290.0), None)],
        ];
        assert_eq!(placed(&attempts), (vec![Some(1), None, Some(2)], 2));
    }

    /// platform/ranks#Ability that never came
    #[test]
    fn an_entry_without_the_first_score_of_the_rank_is_not_ranked() {
        let attempts: [&[_]; 2] = [
            &[(Standing::Final, None, Some(200.0))],
            &[(Standing::Final, Some(0.0), Some(100.0))],
        ];
        assert_eq!(placed(&attempts), (vec![None, Some(1)], 1));
    }

    /// platform/ranks#Last attempt awaiting a mark after a final one
    #[test]
    fn an_entry_is_ranked_by_its_last_completed_attempt_once_it_is_final() {
        let first = (Standing::Final, Some(400.0), Some(100.0));
        let awaiting: [&[_]; 2] = [
            &[first, (Standing::AwaitingMarking, Some(300.0), Some(100.0))],
            &[(Standing::Final, Some(350.0), Some(100.0))],
        ];
        assert_eq!(placed(&awaiting), (vec![None, Some(1)], 1));

        let marked: [&[_]; 2] = [
            &[first, (Standing::Final, Some(300.0), Some(100.0))],
            &[(Standing::Final, Some(350.0), Some(100.0))],
        ];
        assert_eq!(placed(&marked), (vec![Some(2), Some(1)], 2));
    }

    /// platform/ranks#Second attempt after the solutions
    /// platform/ranks#Second attempt that scores less
    /// platform/ranks#First attempt cancelled
    #[test]
    fn an_entry_that_reads_solutions_after_each_attempt_is_ranked_by_its_first_that_counts() {
        let final_with = |score| (Standing::Final, Some(score), Some(100.0));
        let attempts: [&[_]; 4] = [
            &[final_with(385.0), final_with(550.0)],
            &[final_with(386.0), final_with(300.0)],
            &[
                (Standing::Cancelled, Some(100.0), Some(100.0)),
                final_with(412.0),
            ],
            &[final_with(400.0)],
        ];
        let (mut admitted, finals) = entered(&attempts);
        let by_first = (DecidingAttempt::First, false);
        assert_eq!(
            placed_among(&admitted, &finals, by_first),
            (vec![Some(4), Some(3), Some(1), Some(2)], 4)
        );

        let first = EntryId::from(Uuid::from_u128(1));
        admitted.get_mut(&first).expect("an entry")[0].terminated = true;
        assert_eq!(
            placed_among(&admitted, &finals, by_first),
            (vec![None, Some(3), Some(1), Some(2)], 3)
        );
    }

    /// platform/ranks#Second attempt before its choice
    #[test]
    fn an_entry_whose_last_result_awaits_its_choice_is_ranked_once_it_is_chosen() {
        let made: [&[_]; 2] = [
            &[
                (Standing::Final, Some(400.0), Some(100.0)),
                (Standing::Final, Some(450.0), Some(100.0)),
            ],
            &[(Standing::Final, Some(420.0), Some(100.0))],
        ];
        let (mut admitted, finals) = entered(&made);
        let first = EntryId::from(Uuid::from_u128(1));
        let second = EntryId::from(Uuid::from_u128(2));
        let choose = |admitted: &mut HashMap<EntryId, Vec<AdmittedAttempt>>,
                      entry: EntryId,
                      number: usize,
                      choice: Choice| {
            admitted.get_mut(&entry).expect("an entry")[number].chosen = Some(choice);
        };
        choose(&mut admitted, first, 0, Choice::Kept);
        choose(&mut admitted, second, 0, Choice::Kept);
        assert_eq!(
            placed_among(&admitted, &finals, (DecidingAttempt::Last, true)),
            (vec![None, Some(1)], 1)
        );

        let mut kept = admitted.clone();
        choose(&mut kept, first, 1, Choice::Kept);
        assert_eq!(
            placed_among(&kept, &finals, (DecidingAttempt::Last, true)),
            (vec![Some(1), Some(2)], 2)
        );

        choose(&mut admitted, first, 1, Choice::Cancelled);
        assert_eq!(
            placed_among(&admitted, &finals, (DecidingAttempt::Last, true)),
            (vec![Some(2), Some(1)], 2)
        );
    }

    /// platform/ranks#Terminated attempt after a final one
    #[test]
    fn a_terminated_attempt_leaves_its_entry_unranked_also_once_its_result_is_cancelled() {
        let made: [&[_]; 2] = [
            &[
                (Standing::Final, Some(400.0), Some(100.0)),
                (Standing::Final, Some(300.0), Some(100.0)),
            ],
            &[(Standing::Final, Some(350.0), Some(100.0))],
        ];
        let (mut admitted, finals) = entered(&made);
        let first = EntryId::from(Uuid::from_u128(1));
        let attempts = |admitted: &mut HashMap<EntryId, Vec<AdmittedAttempt>>| {
            admitted.remove(&first).expect("an entry")
        };
        let mut second_terminated = attempts(&mut admitted);
        second_terminated[1].terminated = true;
        for chosen in [None, Some(Choice::Cancelled)] {
            second_terminated[1].chosen = chosen;
            admitted.insert(first, second_terminated.clone());
            assert_eq!(
                placed_among(&admitted, &finals, (DecidingAttempt::Last, false)),
                (vec![None, Some(1)], 1),
                "{chosen:?}"
            );
        }

        let mut first_terminated = attempts(&mut admitted);
        first_terminated[0].terminated = true;
        first_terminated[1].terminated = false;
        first_terminated[1].chosen = None;
        admitted.insert(first, first_terminated);
        assert_eq!(
            placed_among(&admitted, &finals, (DecidingAttempt::Last, false)),
            (vec![Some(2), Some(1)], 2)
        );
    }

    /// platform/ranks#Entries that nobody waits for
    #[test]
    fn neither_a_terminated_attempt_nor_a_final_one_without_a_score_is_still_to_be_ranked() {
        let made: [&[_]; 3] = [
            &[(Standing::AwaitingMarking, None, None)],
            &[(Standing::Final, None, Some(200.0))],
            &[(Standing::AwaitingMarking, None, None)],
        ];
        let (mut admitted, finals) = entered(&made);
        let entries = [1, 2, 3].map(|entry| EntryId::from(Uuid::from_u128(entry)));
        admitted.get_mut(&entries[0]).expect("an entry")[0].terminated = true;
        let is_final = |attempt: &AdmittedAttempt| finals.contains_key(&attempt.id);
        let by = (DecidingAttempt::Last, false);
        assert_eq!(
            entries.map(|entry| is_to_be_ranked(&admitted[&entry], is_final, by)),
            [false, false, true]
        );
    }

    /// Entries numbered from 1 placed at `ranks`, `None` for one not
    /// ranked, placed within the cut
    /// of `seats` places times `multiple`, of which the entries numbered in
    /// `ineligible` hold false the outcome of eligibility, where `eligible`
    /// is named: whether each is within it, and how many are.
    fn cut_of(
        ranks: &[Option<u32>],
        (seats, multiple): (u32, f64),
        (eligible, ineligible): (bool, &[usize]),
    ) -> (Vec<Option<bool>>, u32) {
        let attempt = AttemptId::from("att_1".to_owned());
        let held: Vec<Held> = (1..=ranks.len())
            .map(|entry| (Vec::new(), !ineligible.contains(&entry)))
            .collect();
        let mut placed: Vec<Position<'_>> = (0..)
            .zip(ranks)
            .filter_map(|(index, rank)| {
                Some(Position {
                    rank: (*rank)?,
                    of: Some((numbered(index), &attempt)),
                    held: &held[index],
                    within_cut: None,
                })
            })
            .collect();
        placed.sort_by_key(|placed| placed.rank);
        let cut = Cut {
            places: seats,
            multiple: crate::examinations::rank::Multiple::of(multiple).expect("a multiple"),
            label: "3 × kebutuhan".to_owned(),
            eligible: eligible.then(|| "LULUS_PG".parse().expect("an identifier")),
        };
        place_in_cut(&mut placed, &cut);
        let each = (0..ranks.len())
            .map(|index| of_entry(&placed, index)?.within_cut)
            .collect();
        let within = placed
            .iter()
            .filter(|placed| placed.within_cut == Some(true));
        let within = u32::try_from(within.count()).expect("a count");
        (each, within)
    }

    /// platform/ranks#One score computed in two ways
    #[test]
    fn entries_whose_scores_differ_only_as_floats_share_a_rank() {
        let (summed, stated): (f64, f64) = (0.1 + 0.2, 0.3);
        assert_ne!(summed, stated, "the two are different floats");
        let attempts: [&[_]; 4] = [
            &[(Standing::Final, Some(summed), Some(1.0))],
            &[(Standing::Final, Some(stated), Some(1.0))],
            &[(Standing::Final, Some(stated), Some(2.0))],
            &[(Standing::Final, Some(0.2), Some(3.0))],
        ];
        assert_eq!(
            placed(&attempts),
            (vec![Some(2), Some(2), Some(1), Some(4)], 4)
        );
    }

    /// One score by two ways of outcome processing: where the engine finds
    /// the two equal, the ranks and the cut do, and where only their last
    /// digits differ, as those of 5 / 6 and 5 times 1 / 6 do, still so.
    #[test]
    fn scores_that_the_engine_computes_alike_share_a_rank_and_a_side_of_the_cut() {
        use provatia_qti::decimal::{difference, product, quotient, sum};
        let sixth = quotient(1.0, 6.0);
        for (one, other, is_equal) in [
            (sum(&[0.2, 0.7, 0.1]), 1.0, true),
            (difference(1.0, 0.9), 0.1, true),
            (product(&[3.0, 0.1]), 0.3, true),
            (product(&[quotient(1.0, 51.0), 51.0]), 1.0, true),
            (product(&[0.0, -1.0]), -0.0, true),
            (sum(&[sixth; 5]), quotient(5.0, 6.0), false),
        ] {
            let compared = one.partial_cmp(&other);
            assert_eq!(
                compared == Some(Ordering::Equal),
                is_equal,
                "{one} and {other}"
            );
            let attempts: [&[_]; 3] = [
                &[(Standing::Final, Some(2.0), None)],
                &[(Standing::Final, Some(one), None)],
                &[(Standing::Final, Some(other), None)],
            ];
            let (ranks, _) = placed(&attempts);
            assert_eq!(ranks, [Some(1), Some(2), Some(2)], "{one} and {other}");
            let (within, _) = cut_of(&ranks, (1, 2.0), (false, &[]));
            assert_eq!(within[1], within[2], "{one} and {other}");
        }
    }

    /// platform/ranks#Eligibility corrected
    #[test]
    fn a_rank_is_shown_beside_the_values_it_was_computed_from_alone() {
        let rank: Rank = serde_json::from_value(json!({
            "outcomes": ["SCORE", "TKP"],
            "shown_to_candidates": true,
            "cut": { "places": 2, "multiple": 3.0, "label": "3 kali kebutuhan", "eligible": "PASS" },
        }))
        .expect("a rank");
        let of = |score: f64, tkp: Option<f64>, pass: bool, other: f64| -> Values {
            serde_json::from_value(json!({
                "SCORE": { "base": { "float": score } },
                "TKP": { "base": tkp.map(|tkp| json!({ "float": tkp })) },
                "PASS": { "base": { "boolean": pass } },
                "DETAIL": { "base": { "float": other } },
            }))
            .expect("values")
        };
        let ranked = of(0.1 + 0.2, None, true, 1.0);
        let computed = || Computed {
            placed: Placed {
                rank: 1,
                ranked: 3,
                is_final: true,
                to_rank: 0,
                changed_at: None,
                attempt: AttemptId::from("att_1".to_owned()),
                cut: None,
            },
            basis: basis_of(&rank, &ranked),
        };
        let beside = |standing, outcomes: &Values| {
            let shown = computed().beside_one(Some(&rank), (standing, outcomes));
            shown.is_some()
        };
        let shown = |outcomes: &Values| beside(Standing::Final, outcomes);
        assert!(shown(&ranked), "what it was computed from");
        assert!(shown(&of(0.3, None, true, 2.0)), "nothing it compares");
        assert!(!shown(&of(0.4, None, true, 1.0)), "another score");
        assert!(!shown(&of(0.3, Some(0.0), true, 1.0)), "a second one");
        assert!(!shown(&of(0.3, None, false, 1.0)), "not eligible");
        assert!(!beside(Standing::AwaitingCohortScores, &ranked), "no final");
        let beside_none = computed().beside(Some(&rank), &Results::new());
        assert_eq!(beside_none, None, "no result");
    }

    /// platform/ranks#Three times the places, with a tie at the cut
    #[test]
    fn every_entry_tied_at_the_cut_is_within_it() {
        let ranks = [1, 2, 3, 4, 5, 6, 6, 8, 9, 10].map(Some);
        let (within, count) = cut_of(&ranks, (2, 3.0), (false, &[]));
        assert_eq!(
            within,
            [
                true, true, true, true, true, true, true, false, false, false
            ]
            .map(Some)
        );
        assert_eq!(count, 7);
    }

    /// platform/ranks#Multiple that leaves a fraction
    #[test]
    fn a_fraction_of_the_places_is_rounded_down() {
        let ranks: Vec<Option<u32>> = (1..=12).map(Some).collect();
        let (within, count) = cut_of(&ranks, (7, 1.5), (false, &[]));
        let mut expected = vec![Some(true); 10];
        expected.extend([Some(false); 2]);
        assert_eq!((within, count), (expected, 10));
    }

    /// platform/ranks#Entry below a threshold
    #[test]
    fn an_entry_that_is_not_eligible_is_outside_the_cut_and_not_counted() {
        let ranks = [1, 2, 3].map(Some);
        let (within, count) = cut_of(&ranks, (1, 2.0), (true, &[1]));
        assert_eq!((within, count), ([false, true, true].map(Some).to_vec(), 2));
    }

    /// platform/ranks#Entry without a rank at the cut
    #[test]
    fn an_entry_without_a_rank_is_neither_within_nor_outside_and_not_counted() {
        let ranks = [Some(1), None, Some(2), Some(3)];
        let (within, count) = cut_of(&ranks, (1, 2.0), (false, &[]));
        assert_eq!(
            (within, count),
            (vec![Some(true), None, Some(true), Some(false)], 2)
        );
    }

    /// What completed an attempt.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum End {
        Termination,
        Other,
    }

    /// An attempt as the definition of a rank reads it: what completed it,
    /// if anything did, whether its result is final, what its candidate
    /// chose, whether it holds the outcome of eligibility true, and its two
    /// scores in hundredths, each with the steps its float lies off the
    /// decimal.
    #[derive(Debug, Clone)]
    struct Drawn {
        ended: Option<End>,
        is_final: bool,
        chosen: Option<Choice>,
        eligible: bool,
        scores: [Option<(u32, i8)>; 2],
    }

    impl Drawn {
        fn hundredths(&self) -> [Option<u32>; 2] {
            self.scores
                .map(|score| score.map(|(hundredths, _)| hundredths))
        }

        fn held(&self) -> Held {
            let compared = self
                .scores
                .iter()
                .map(|score| {
                    score.map(|(hundredths, steps)| {
                        let decimal = f64::from(hundredths) / 100.0;
                        decimal + f64::from(steps) * f64::EPSILON * decimal
                    })
                })
                .collect();
            (compared, self.eligible)
        }
    }

    fn drawn() -> impl Strategy<Value = Drawn> {
        let score = || {
            prop::option::weighted(
                0.9,
                (prop::sample::select(vec![0, 410, 415, 420]), -4_i8..=4),
            )
        };
        (
            prop_oneof![
                1 => Just(None),
                1 => Just(Some(End::Termination)),
                8 => Just(Some(End::Other)),
            ],
            prop::bool::weighted(0.85),
            prop::sample::select(vec![None, Some(Choice::Kept), Some(Choice::Cancelled)]),
            any::<bool>(),
            [score(), score()],
        )
            .prop_map(|(ended, is_final, chosen, eligible, scores)| Drawn {
                ended,
                is_final,
                chosen: chosen.filter(|_| ended.is_some()),
                eligible,
                scores,
            })
    }

    /// The entry at `index`, from 0.
    fn numbered(index: usize) -> EntryId {
        EntryId::from(Uuid::from_u128(
            u128::try_from(index + 1).expect("a number"),
        ))
    }

    /// `entries`, each with its attempts, as [`by_entry`] gives them.
    fn held(entries: &[Vec<Drawn>]) -> Entered {
        let mut admitted = HashMap::new();
        let mut finals = HashMap::new();
        for (index, attempts) in entries.iter().enumerate() {
            let mut made = Vec::new();
            for (number, attempt) in attempts.iter().enumerate() {
                let id = AttemptId::from(format!("att_{index}_{number}"));
                if attempt.ended.is_some() && attempt.is_final {
                    finals.insert(id.clone(), attempt.held());
                }
                made.push(AdmittedAttempt {
                    id,
                    started_at: OffsetDateTime::UNIX_EPOCH,
                    completed: attempt.ended.is_some(),
                    chosen: attempt.chosen,
                    reopened: false,
                    terminated: attempt.ended == Some(End::Termination),
                    not_rescored: false,
                    unsettled: Unsettled::default(),
                });
            }
            admitted.insert(numbered(index), made);
        }
        (admitted, finals)
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(1_000))]

        /// The definition counts, for each entry, those above it, on whole
        /// numbers.
        ///
        /// platform/ranks#Rank
        /// platform/ranks#Rank by the first attempt
        /// platform/ranks#No rank of a terminated attempt
        /// platform/ranks#No rank without a score
        /// platform/ranks#Equal values of a rank
        /// platform/ranks#Cut by rank
        #[test]
        fn ranks_and_cuts_are_those_of_the_definition(
            entries in prop::collection::vec(prop::collection::vec(drawn(), 0..4), 0..25),
            choosing in any::<bool>(),
            by_first in any::<bool>(),
            places in 1_u32..5,
            hundredths in prop_oneof![Just(300_u32), 100_u32..=500],
            has_threshold in any::<bool>(),
        ) {
            let (admitted, finals) = held(&entries);
            let cut = Cut {
                places,
                multiple: crate::examinations::rank::Multiple::of(f64::from(hundredths) / 100.0)
                    .expect("a multiple"),
                label: "3 × kebutuhan".to_owned(),
                eligible: has_threshold.then(|| "LULUS_PG".parse().expect("an identifier")),
            };

            let deciding = if by_first { DecidingAttempt::First } else { DecidingAttempt::Last };
            let mut placed = ranks(&admitted, &finals, &[], (deciding, choosing));
            place_in_cut(&mut placed, &cut);

            let ranked: Vec<(usize, &Drawn)> = entries
                .iter()
                .enumerate()
                .filter_map(|(index, attempts)| {
                    let cancelled = |made: &&Drawn| {
                        made.chosen == Some(Choice::Cancelled) && made.ended == Some(End::Other)
                    };
                    let mut counted = attempts
                        .iter()
                        .filter(|made| made.ended.is_some() && !cancelled(made));
                    let decides = if by_first { counted.next() } else { counted.next_back() }?;
                    if decides.ended == Some(End::Termination) {
                        return None;
                    }
                    let counts = decides.is_final && decides.scores[0].is_some();
                    (counts && (!choosing || decides.chosen.is_some()))
                        .then_some((index, decides))
                })
                .collect();
            let passes = |attempt: &Drawn| !has_threshold || attempt.eligible;
            let above = |attempt: &Drawn, counts: &dyn Fn(&Drawn) -> bool| {
                let higher = ranked
                    .iter()
                    .filter(|(_, other)| other.hundredths() > attempt.hundredths() && counts(other))
                    .count();
                u32::try_from(higher).expect("a count")
            };
            let within = |attempt: &Drawn| {
                passes(attempt) && above(attempt, &passes) < places * hundredths / 100
            };
            prop_assert_eq!(placed.len(), ranked.len());
            for (index, attempt) in &ranked {
                let found = of_entry(&placed, *index).expect("a place");
                prop_assert_eq!(found.rank, 1 + above(attempt, &|_| true));
                prop_assert_eq!(found.within_cut, Some(within(attempt)));
            }
        }

        /// Whoever is erased while ranked leaves every other place as it was.
        ///
        /// platform/ranks#Erased candidates in a rank
        #[test]
        fn an_erasure_moves_no_other_entry(
            made in prop::collection::vec(
                (prop::collection::vec(drawn(), 0..4), any::<bool>()),
                0..25,
            ),
            choosing in any::<bool>(),
            places in 1_u32..5,
            has_threshold in any::<bool>(),
        ) {
            let (entries, is_erased): (Vec<_>, Vec<bool>) = made.into_iter().unzip();
            let (mut admitted, finals) = held(&entries);
            let cut = Cut {
                places,
                multiple: crate::examinations::rank::Multiple::of(1.0).expect("a multiple"),
                label: "1 × kebutuhan".to_owned(),
                eligible: has_threshold.then(|| "LULUS_PG".parse().expect("an identifier")),
            };
            let by = (DecidingAttempt::Last, choosing);
            let places_of = |admitted: &HashMap<_, _>, erased: &[Held]| {
                let mut placed = ranks(admitted, &finals, erased, by);
                place_in_cut(&mut placed, &cut);
                let within = placed.iter().filter(|placed| placed.within_cut == Some(true));
                let counts = (placed.len(), within.count());
                let each: Vec<_> = (0..entries.len())
                    .map(|index| {
                        let placed = of_entry(&placed, index)?;
                        Some((placed.rank, placed.within_cut, placed.held.clone()))
                    })
                    .collect();
                (each, counts)
            };
            let (before, counts) = places_of(&admitted, &[]);

            let mut erased = Vec::new();
            for index in (0..entries.len()).filter(|index| is_erased[*index]) {
                admitted.remove(&numbered(index));
                erased.extend(before[index].clone().map(|(_, _, held)| held));
            }

            let (after, counts_after) = places_of(&admitted, &erased);
            prop_assert_eq!(counts_after, counts);
            for index in 0..entries.len() {
                let stands = before[index].as_ref().filter(|_| !is_erased[index]);
                prop_assert_eq!(after[index].as_ref(), stands);
            }
        }

        /// An entry is still to be ranked where another attempt than now
        /// ranks it once each is completed, and each result final, kept, and,
        /// where it was awaited, with a score.
        ///
        /// platform/ranks#Entries that nobody waits for
        #[test]
        fn an_entry_is_to_be_ranked_while_what_is_awaited_can_rank_it(
            made in prop::collection::vec(drawn(), 0..4),
            choosing in any::<bool>(),
            by_first in any::<bool>(),
        ) {
            let entry = EntryId::from(Uuid::from_u128(1));
            let deciding = if by_first { DecidingAttempt::First } else { DecidingAttempt::Last };
            let ranked_by = |made: &[Drawn], by| {
                let (admitted, finals) = held(&[made.to_vec()]);
                let is_final = |attempt: &AdmittedAttempt| finals.contains_key(&attempt.id);
                let awaits = is_to_be_ranked(&admitted[&entry], is_final, by);
                let placed = ranks(&admitted, &finals, &[], by);
                let attempt = placed.first().and_then(|placed| placed.of);
                (attempt.map(|(_, attempt)| attempt.clone()), awaits)
            };
            let settled: Vec<Drawn> = made
                .iter()
                .cloned()
                .map(|mut attempt| {
                    let is_kept = !choosing || attempt.chosen.is_some();
                    if attempt.ended.is_none() || !attempt.is_final || !is_kept {
                        attempt.scores = [Some((1, 0)); 2];
                    }
                    attempt.ended.get_or_insert(End::Other);
                    attempt.is_final = true;
                    attempt
                })
                .collect();

            let (now, awaits) = ranked_by(&made, (deciding, choosing));
            let (then, awaits_then) = ranked_by(&settled, (deciding, false));
            prop_assert_eq!(awaits, now != then);
            prop_assert!(!awaits_then);
        }
    }
}
