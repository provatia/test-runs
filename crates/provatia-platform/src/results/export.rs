//! The export of an examination's results as comma-separated values, with
//! `results:read`, which the audit trail records. It is read, written, and
//! sent a part of the entries at a time.

use std::collections::{HashMap, HashSet};

use axum::extract::rejection::QueryRejection;
use axum::extract::{Query, State};
use axum::http::header::CONTENT_TYPE;
use axum::response::IntoResponse;
use futures_util::{StreamExt, stream};
use provatia_kernel_client::{AttemptId, Client, OutcomeDescription, QtiIdentifier};
use serde::Deserialize;
use serde_json::Value;
use sqlx::PgConnection;
use time::OffsetDateTime;

use super::endpoints::{AdmittedEntry, published_or_closed, with_attempts};
use super::files::BegunFile;
use super::ranks;
use super::{NumberedAttempt, Results, Standing, TestResult, Values};
use crate::access::Scope;
use crate::api::authenticated::Authenticated;
use crate::api::change::{Access, Changed, change};
use crate::api::kernel;
use crate::api::parts::body_of;
use crate::api::path_id::PathId;
use crate::api::problem::{ApiError, ReadingProblems};
use crate::candidates::{CandidateRecord, groups};
use crate::content::outcome_labels::label_of;
use crate::csv;
use crate::database::{organization_snapshot, organization_transaction};
use crate::examinations::Examination;
use crate::examinations::entries::{self, AdmittedAttempt, EntryQuery, EntryState};
use crate::examinations::offered_test::described_scoring;
use crate::examinations::rank::Rank;
use crate::id::{CandidateRecordId, EntryId, ExaminationId, OrganizationId};
use crate::imports;
use crate::kernel::ATTEMPTS_A_REQUEST;
use crate::records::AuditRecord;
use crate::results;
use crate::score_reports::{self, NumbersByAttempt};
use crate::state::ApiState;
use crate::text::{starts_as_formula, time};
use crate::turns::SharedTurn;

/// The entries of a part, whose results one request names where each has one
/// attempt.
const ENTRIES_A_PART: usize = ATTEMPTS_A_REQUEST;

/// The entries whose attempts are held at once as the ranks are read. Chosen,
/// not measured.
const RANKED_AT_ONCE: usize = 1_000;

/// The columns before those of the test's outcomes.
const COLUMNS: [&str; 11] = [
    "reference",
    "name",
    "room",
    "groups",
    "attempt",
    "attempt_id",
    "status",
    "started_at",
    "completed_at",
    "released_at",
    "withdrawn",
];

/// Those after [`COLUMNS`]: `terminated` in each export, and the others in
/// some.
const COLUMNS_OF_SOME: [&str; 7] = [
    "report_number",
    "withdrawn_report_numbers",
    "sections_cut_short",
    "terminated",
    "rank",
    "rank_final",
    "within_cut",
];

/// How an export is asked for.
#[derive(Debug, Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub(crate) struct ExportQuery {
    /// With `true`, the column of an outcome is named by what the test says
    /// it means, its `interpretation`, for people to read, with the
    /// identifier after it in parentheses where another column has the same. An
    /// outcome without one, or with one that a spreadsheet program would read
    /// as a formula, keeps its identifier.
    #[param(value_type = Option<bool>, nullable = false)]
    labels: Option<String>,
    /// With `true`, each entry that is not withdrawn and whose candidate made
    /// no attempt before the export began has a row too, with its state as
    /// `status`, such as `absent` or `refused`, and nothing of an attempt.
    #[param(value_type = Option<bool>, nullable = false)]
    without_attempt: Option<String>,
}

#[utoipa::path(
    get,
    path = "/examinations/{examination}/results/export",
    operation_id = "export_results",
    tag = "results",
    summary = "Export the results of an examination",
    description = "The results of a published or closed examination as comma-separated values: a first line that \
                   names the columns `reference`, `name`, `room`, `groups`, `attempt`, `attempt_id`, `status`, \
                   `started_at`, `completed_at`, `released_at`, `withdrawn`, `report_number` and `withdrawn_report_numbers` in one with score reports, `sections_cut_short` in one whose test has an adaptive section, `terminated`, `rank` and `rank_final` in an examination that ranks, `within_cut` in one whose rank states a cut, empty until the ranks are final, and each outcome the test declares, and a \
                   row for each attempt, and on request for each candidate who made none, in the order of the candidates' references. The rank of an entry stands in the row of the attempt it is ranked by, and is empty where that attempt's result has changed since the ranks were computed. The names of the groups the candidate is in stand with `;` between two. \
                   `report_number` is that of the report issued for the attempt, and `withdrawn_report_numbers` are those withdrawn since, with a space between two: once the examination is deleted, nothing else tells them. \
                   The sections a CAT engine's failure cut short are named by their QTI \
                   identifiers, with a space between two. An outcome that is \
                   a single value is written as it is, and any other in the JSON binding of QTI values, as is a \
                   string that a spreadsheet program would read as a formula or that starts with `{`; one without a value is empty. The export is \
                   recorded in the audit trail. It is sent as it is written, a part of up to 100 entries at a time: a \
                   failure of the kernel after the first part, or a rescoring or a computation of the cohort scores \
                   that began or ended since, ends the answer before its last chunk.",
    params(("examination" = ExaminationId, Path, description = "The examination"), ExportQuery),
    responses(
        (status = 200, description = "The results", body = String, content_type = "text/csv"),
        (status = 422, description = "`labels` or `without_attempt` is neither `true` nor `false`: `invalid_request`"),
        (status = 409, description = "The examination is a draft: `examination_not_published`; or no result of it counts while it is rescored: `rescoring_in_progress`; or while its cohort scores are computed: `cohort_scoring_in_progress`"),
        ReadingProblems,
    ),
    security(("staff_session" = ["results:read"]), ("platform_credential" = ["results:read"])),
)]
pub(crate) async fn export(
    State(state): State<ApiState>,
    authenticated: Authenticated,
    PathId(examination): PathId<ExaminationId>,
    query: Result<Query<ExportQuery>, QueryRejection>,
) -> Result<impl IntoResponse, ApiError> {
    let Query(query) = query?;
    let [has_labels, with_unattempted] = imports::flags([
        ("labels", query.labels.as_deref()),
        ("without_attempt", query.without_attempt.as_deref()),
    ])?;
    let organization = authenticated.organization();
    let actor = authenticated.actor();
    let read = (examination, Scope::ResultsRead);
    let turn = results::turn(&state, organization).await?;
    let (mut transaction, mut found, _) =
        published_or_closed(&state, organization, actor, read).await?;
    if found.settings.rank.is_some() {
        // Before the snapshot the export reads, which writes nothing.
        transaction.commit().await?;
        let mut computing = organization_transaction(state.pool(), organization).await?;
        ranks::update_due(&mut computing, examination).await?;
        computing.commit().await?;
        (transaction, found, _) = published_or_closed(&state, organization, actor, read).await?;
    }
    let mut entries: Vec<Held> =
        entries::list_exported(&mut transaction, examination, with_unattempted)
            .await?
            .into_iter()
            .map(|entry| Held {
                entry: entry.id,
                released_at: entry.released_at,
                withdrawn: entry.state == EntryState::Withdrawn,
                unattempted: (!entry.attempted).then_some(entry.state),
                ranked: None,
            })
            .collect();
    let ranking = match &found.settings.rank {
        Some(rank) => Some(Ranking::load(&mut transaction, rank, &mut entries).await?),
        None => None,
    };
    let reports = found.settings.score_reports
        || score_reports::has_any(&mut transaction, examination).await?;
    let of = (organization, examination);
    let file = BegunFile::begin(&mut transaction, &state.database, of).await?;
    let client = kernel::client_in(&state, &mut transaction, organization).await?;
    transaction.commit().await?;
    let description = described_scoring(&state, &client, organization, &found)
        .await
        .map_err(|error| kernel::failure(&error))?;

    let outcomes: Vec<String> = description
        .outcomes
        .iter()
        .map(|outcome| outcome.identifier.as_str().to_owned())
        .collect();
    let headings = headings(&description.outcomes, has_labels);
    let adaptive = !description.adaptive_sections.is_empty();
    let database = state.database.clone();
    let export = Export {
        _turn: turn,
        state,
        organization,
        client,
        entries: entries.into_iter(),
        reports,
        adaptive,
        outcomes,
        headings,
        examination: found,
        ranking,
    };
    // The columns go with the first part.
    let columns = Some(export.columns());
    let parts = stream::try_unfold((export, columns), async |(mut export, columns)| {
        let part = export.next_part().await?;
        let written = match (columns, part) {
            (Some(columns), part) => columns + &part.unwrap_or_default(),
            (None, Some(part)) => part,
            (None, None) => return Ok(None),
        };
        Ok::<_, ApiError>(Some((written, (export, None))))
    });
    let written = body_of(file.of(parts).boxed()).await?;
    change(
        &database,
        organization,
        actor,
        Access::Scope(Scope::ResultsRead),
        async |_| {
            let record = AuditRecord::new("examination.export_results", &examination);
            Ok(Changed::recorded(
                ([(CONTENT_TYPE, csv::MEDIA_TYPE)], written),
                record,
            ))
        },
    )
    .await
}

/// What an export keeps of a result.
struct Kept {
    /// The cell of each outcome of the test, in order.
    cells: Vec<String>,
    /// What of it a rank is computed from, in an examination that ranks.
    basis: Option<Box<str>>,
}

/// An export that is being written.
struct Export {
    _turn: SharedTurn,
    state: ApiState,
    organization: OrganizationId,
    client: Client,
    /// The entries not written yet, in the order of their candidates'
    /// references.
    entries: std::vec::IntoIter<Held>,
    /// Whether the examination issues score reports, or did.
    reports: bool,
    /// Whether the test has a section whose items a CAT engine chooses, whose
    /// failure may have cut one short.
    adaptive: bool,
    /// The identifiers of the test's outcomes, in order.
    outcomes: Vec<String>,
    /// What their columns are named.
    headings: Vec<String>,
    examination: Examination,
    /// What took ranks away, in an examination that ranks.
    ranking: Option<Ranking>,
}

/// An entry as it stood when the export began, of which its rows are written
/// whatever has changed since.
struct Held {
    entry: EntryId,
    released_at: Option<OffsetDateTime>,
    withdrawn: bool,
    /// Its state, where its candidate had made no attempt.
    unattempted: Option<EntryState>,
    ranked: Option<Ranked>,
}

/// The rank of an entry.
struct Ranked {
    rank: u32,
    is_final: bool,
    /// Whether the entry is within the cut, where the rank states one.
    within_cut: Option<bool>,
    /// The number of the attempt it is ranked by, which takes less room than
    /// its identifier.
    attempt: usize,
    /// What it was computed from.
    basis: Box<str>,
}

impl Ranked {
    /// Whether it stands in the row of `attempt`: that of the one it was
    /// computed from, whose result is final and has not changed since
    /// (`specs/platform/ranks` "Rank beside its result").
    fn is_of(&self, attempt: &NumberedAttempt<Kept>) -> bool {
        let result = attempt.result.as_ref();
        let result = result.filter(|result| result.standing == Standing::Final);
        let basis = result.and_then(|result| result.outcomes.basis.as_ref());
        self.attempt == attempt.number && basis == Some(&self.basis)
    }
}

/// What had taken a rank away when the export began. A row takes it from
/// here, as it takes the rank from [`Held`], so that none shows a rank beside
/// what took it away since.
struct Ranking {
    /// Whether the rank states a cut.
    cut: bool,
    /// The attempts a request had terminated.
    terminated: HashSet<AttemptId>,
    /// The attempts whose results were cancelled.
    cancelled: HashSet<AttemptId>,
}

impl Ranking {
    /// That of an examination that ranks by `rank`, each of whose entries
    /// `entries`, of the organisation `transaction` acts for, is given its
    /// rank.
    async fn load(
        transaction: &mut PgConnection,
        rank: &Rank,
        entries: &mut [Held],
    ) -> Result<Self, sqlx::Error> {
        let mut ranking = Self {
            cut: rank.cut.is_some(),
            terminated: HashSet::new(),
            cancelled: HashSet::new(),
        };
        for some in entries.chunks_mut(RANKED_AT_ONCE) {
            let ids: Vec<EntryId> = some.iter().map(|held| held.entry).collect();
            let admitted = entries::list_attempts_of_each(transaction, &ids).await?;
            let each = admitted.iter().map(|(id, all)| (*id, all.as_slice()));
            let mut ranks = ranks::list(transaction, each).await?;
            for held in some {
                held.ranked = ranks.remove(&held.entry).and_then(|computed| {
                    let placed = computed.placed;
                    let mut numbered = admitted[&held.entry].iter().zip(1..);
                    let (_, attempt) = numbered.find(|(one, _)| one.id == placed.attempt)?;
                    Some(Ranked {
                        rank: placed.rank,
                        is_final: placed.is_final,
                        within_cut: placed.cut.map(|cut| cut.within),
                        attempt,
                        basis: computed.basis,
                    })
                });
            }
            for attempt in admitted.into_values().flatten() {
                if attempt.cancelled() {
                    ranking.cancelled.insert(attempt.id.clone());
                }
                if attempt.terminated {
                    ranking.terminated.insert(attempt.id);
                }
            }
        }
        Ok(ranking)
    }

    /// Gives `attempt`, read since, the termination and the cancellation it
    /// had at the moment of the ranks.
    fn restore(&self, attempt: &mut AdmittedAttempt) {
        attempt.terminated = self.terminated.contains(&attempt.id);
        if attempt.cancelled() && !self.cancelled.contains(&attempt.id) {
            attempt.chosen = None;
        }
    }
}

impl Export {
    /// The first line, which names the columns.
    fn columns(&self) -> String {
        let ranking = self.ranking.as_ref();
        let [
            report,
            withdrawn_reports,
            sections_cut_short,
            terminated,
            rank,
            rank_final,
            within_cut,
        ] = COLUMNS_OF_SOME;
        let reports = self.reports.then_some([report, withdrawn_reports]);
        let rank = ranking.map(|_| [rank, rank_final]);
        let cut = ranking.and_then(|ranking| ranking.cut.then_some(within_cut));
        let cut_short = self.adaptive.then_some(sections_cut_short);
        csv::write([COLUMNS
            .iter()
            .copied()
            .chain(reports.into_iter().flatten())
            .chain(cut_short)
            .chain([terminated])
            .chain(rank.into_iter().flatten())
            .chain(cut)
            .chain(self.headings.iter().map(String::as_str))])
    }

    /// The rows of the next part, or `None` once every part is written.
    ///
    /// # Errors
    ///
    /// Returns the failure of the database or of the kernel.
    async fn next_part(&mut self) -> Result<Option<String>, ApiError> {
        let part = self.entries.by_ref().take(ENTRIES_A_PART);
        let held: HashMap<EntryId, Held> = part.map(|held| (held.entry, held)).collect();
        if held.is_empty() {
            return Ok(None);
        }
        let ids: Vec<EntryId> = held.keys().copied().collect();
        let mut transaction = organization_snapshot(self.state.pool(), self.organization).await?;
        let query = EntryQuery {
            entries: Some(&ids),
            ..EntryQuery::default()
        };
        let entries = entries::list(&mut transaction, &query).await?;
        let mut entries = with_attempts(&mut transaction, entries).await?;
        let records: Vec<CandidateRecordId> = entries
            .iter()
            .map(|entered| entered.entry.candidate_record)
            .collect();
        let beside = Beside {
            held,
            groups: groups::list_names(&mut transaction, &records).await?,
            reports: if self.reports {
                Some(score_reports::list_numbers(&mut transaction, &ids).await?)
            } else {
                None
            },
        };
        transaction.commit().await?;
        if let Some(ranking) = &self.ranking {
            for attempt in entries.iter_mut().flat_map(|entered| &mut entered.admitted) {
                ranking.restore(attempt);
            }
        }
        entries.sort_by(|a, b| a.record.reference.cmp(&b.record.reference));
        // Each attempt is named, as the kernel may have completed one whose
        // completion the platform has not read yet; one in progress has no
        // result.
        let named: Vec<&AdmittedAttempt> = entries
            .iter()
            .flat_map(|entered| &entered.admitted)
            .collect();
        let outcomes: Vec<&str> = self.outcomes.iter().map(String::as_str).collect();
        let rank = self.examination.settings.rank.as_ref();
        let keep = |values: Values| Kept {
            cells: cells(&values, &outcomes),
            basis: rank.map(|rank| ranks::basis_of(rank, &values)),
        };
        let rules = (self.state.kernel).rules(&self.client, self.organization);
        let mut read = results::read(rules, &self.examination, &named, keep)
            .await
            .map_err(|error| kernel::failure(&error))?;
        for result in read.values_mut() {
            result.leave_out_unsettled(&outcomes);
        }
        Ok(Some(written(
            entries,
            &beside,
            read,
            self.ranking.as_ref().map(|ranking| ranking.cut),
            (self.adaptive, outcomes.len()),
        )))
    }
}

/// What the columns of `outcomes` are named: by their identifiers, or, where
/// the export `has_labels`, by their `interpretation`, beside the identifier
/// where another column has the same name, one of those that stand before them
/// in some exports too. One without it, or whose `interpretation` a spreadsheet
/// program would read as a formula, keeps its identifier.
fn headings(outcomes: &[OutcomeDescription], has_labels: bool) -> Vec<String> {
    let label = |outcome: &OutcomeDescription| {
        label_of(outcome).filter(|label| has_labels && !starts_as_formula(label))
    };
    let labels: Vec<Option<String>> = outcomes.iter().map(label).collect();
    let named = || outcomes.iter().zip(&labels);
    let mut columns: HashMap<&str, u32> = HashMap::new();
    let of_exports = COLUMNS.into_iter().chain(COLUMNS_OF_SOME);
    let of_outcomes =
        named().map(|(outcome, label)| label.as_deref().unwrap_or(outcome.identifier.as_str()));
    for name in of_exports.chain(of_outcomes) {
        *columns.entry(name).or_default() += 1;
    }
    named()
        .map(|(outcome, label)| {
            let identifier = outcome.identifier.as_str();
            match label {
                Some(label) if columns[label.as_str()] > 1 => format!("{label} ({identifier})"),
                Some(label) => label.clone(),
                None => identifier.to_owned(),
            }
        })
        .collect()
}

impl TestResult<Kept> {
    /// Empties the cell of each of `outcomes`, the columns, that rests on a
    /// score still awaited, which counts as 0 until it is given.
    fn leave_out_unsettled(&mut self, outcomes: &[&str]) {
        for (cell, outcome) in self.outcomes.cells.iter_mut().zip(outcomes) {
            if (self.unsettled.iter()).any(|unsettled| unsettled.as_str() == *outcome) {
                cell.clear();
            }
        }
    }
}

/// What the rows of a part tell beside the results.
struct Beside {
    held: HashMap<EntryId, Held>,
    /// The names of the groups of each candidate that is in any.
    groups: HashMap<CandidateRecordId, Vec<String>>,
    /// The numbers of the reports, where the examination has any.
    reports: Option<NumbersByAttempt>,
}

/// The values of `outcomes`, the columns of the test's outcomes, among
/// `values`.
fn cells(values: &Values, outcomes: &[&str]) -> Vec<String> {
    outcomes
        .iter()
        .map(|identifier| {
            values
                .get(*identifier)
                .map_or_default(|value| cell(&value.0))
        })
        .collect()
}

/// The rows of the results of `entries`, each taken from `read`, and of those
/// without an attempt, as comma-separated values, with what stands beside them,
/// two cells of the `reports` of the attempt where the examination has any, one
/// of the sections cut short of an `adaptive` test, one of whether a request
/// terminated the attempt, one of the rank, and one of whether that is final
/// where the examination ranks, one of whether the entry is within the cut
/// where that has a `cut`, and `count` cells of outcomes.
fn written(
    entries: Vec<AdmittedEntry>,
    Beside {
        held,
        groups,
        reports,
    }: &Beside,
    mut read: Results<Kept>,
    cut: Option<bool>,
    (adaptive, count): (bool, usize),
) -> String {
    let reports = reports.as_ref();
    let rows = entries.into_iter().flat_map(|entered| {
        let held = &held[&entered.entry.id];
        let attempts = results::numbered(entered.admitted, &mut read);
        let record = entered.record;
        let groups = groups.get(&entered.entry.candidate_record);
        let place = [
            entered.entry.room.unwrap_or_default(),
            groups.map_or_default(|names| names.join(";")),
        ];
        let unattempted = held.unattempted.filter(|_| attempts.is_empty());
        let unattempted = unattempted.map(|state| {
            let of_reports = reports.map_or(0, |_| 2);
            let of_ranks = cut.map_or(0, |cut| 2 + usize::from(cut));
            let more = of_reports + usize::from(adaptive) + 1 + of_ranks + count;
            row_without_attempt((&record, &place), state, more)
        });
        let of_attempts = attempts.into_iter().map(move |attempt| {
            let ranked = cut.map(|cut| {
                let ranked = held.ranked.as_ref();
                let ranked = ranked.filter(|ranked| ranked.is_of(&attempt));
                let rank = ranked.map_or_default(|ranked| ranked.rank.to_string());
                let is_final = ranked.map_or_default(|ranked| ranked.is_final.to_string());
                let within = cut.then(|| {
                    ranked
                        .and_then(|ranked| ranked.within_cut)
                        .map_or_default(|within| within.to_string())
                });
                [rank, is_final].into_iter().chain(within)
            });
            let cut_short = adaptive.then(|| {
                attempt.result.as_ref().map_or_default(|result| {
                    let sections: Vec<&str> = result
                        .sections_cut_short
                        .iter()
                        .map(QtiIdentifier::as_str)
                        .collect();
                    sections.join(" ")
                })
            });
            let numbers = reports.map(|reports| {
                let of_it = reports.get(&attempt.attempt.id);
                of_it.map_or_default(|of_it| [of_it.issued.clone(), of_it.withdrawn.join(" ")])
            });
            let stated = (numbers.into_iter().flatten())
                .chain(cut_short)
                .chain([attempt.attempt.terminated.to_string()]);
            row(
                (&record, &place, held),
                attempt,
                (stated.chain(ranked.into_iter().flatten()), count),
            )
        });
        unattempted.into_iter().chain(of_attempts)
    });
    csv::write(rows)
}

/// The row of an entry in `state` whose candidate, of `record`, made no
/// attempt, whose room and groups `place` holds, with `more` empty cells after
/// those of [`COLUMNS`].
fn row_without_attempt(
    (record, place): (&CandidateRecord, &[String; 2]),
    state: EntryState,
    more: usize,
) -> Vec<String> {
    let mut row = vec![
        record.reference.clone(),
        record.name.clone(),
        place[0].clone(),
        place[1].clone(),
        String::new(),
        String::new(),
        state.to_string(),
        String::new(),
        String::new(),
        String::new(),
        false.to_string(),
    ];
    row.resize(COLUMNS.len() + more, String::new());
    row
}

/// The row of `attempt` of the entry `held`, of the candidate of `record`,
/// whose room and groups `place` holds, with the cells `stated`, of the
/// reports, the sections cut short, the termination, the rank, and the cut,
/// where the export has them. The `count` cells of the outcomes of one in
/// progress are empty.
fn row(
    (record, place, held): (&CandidateRecord, &[String; 2], &Held),
    attempt: NumberedAttempt<Kept>,
    (stated, count): (impl Iterator<Item = String>, usize),
) -> Vec<String> {
    let (standing, completed_at, cells) = match attempt.result {
        Some(result) => (
            result.standing,
            Some(result.completed_at),
            result.outcomes.cells,
        ),
        None => (Standing::InProgress, None, vec![String::new(); count]),
    };
    let mut row = vec![
        record.reference.clone(),
        record.name.clone(),
        place[0].clone(),
        place[1].clone(),
        attempt.number.to_string(),
        attempt.attempt.id.to_string(),
        standing.to_string(),
        time(attempt.attempt.started_at),
        completed_at.map_or_default(time),
        held.released_at.map_or_default(time),
        held.withdrawn.to_string(),
    ];
    row.extend(stated);
    row.extend(cells);
    row
}

/// The value `value`, in the JSON binding of QTI values, as a cell holds it:
/// one that starts with `{` is always in that binding, so that whoever reads
/// the cell tells it from a text.
pub(super) fn cell(value: &Value) -> String {
    let single = value
        .get("base")
        .map(|base| base.as_object().and_then(|typed| typed.values().next()));
    match single {
        Some(None) => String::new(),
        Some(Some(Value::String(text))) if !starts_as_formula(text) && !text.starts_with('{') => {
            text.clone()
        }
        Some(Some(number @ Value::Number(_))) => number.to_string(),
        Some(Some(Value::Bool(truth))) => truth.to_string(),
        _ => value.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use provatia_kernel_testing::answer;
    use serde_json::json;

    use super::*;

    /// platform/results#Label that another column has as its name
    #[test]
    fn a_label_that_names_another_column_stands_beside_its_identifier() {
        let outcomes: Vec<OutcomeDescription> = [
            ("SCORE", None),
            ("TOTAL", Some("SCORE")),
            ("PLACE", Some("rank")),
            ("RATIOS", Some("Skor")),
            ("ALGEBRA", Some("Skor")),
            ("PASSED", Some("Lulus")),
        ]
        .into_iter()
        .map(|(identifier, label)| {
            let mut declared = json!({ "identifier": identifier });
            if let Some(label) = label {
                declared["interpretation"] = json!(label);
            }
            let declared = answer("OutcomeDescription", declared);
            serde_json::from_value(declared).expect("a declared outcome")
        })
        .collect();

        assert_eq!(
            headings(&outcomes, true),
            [
                "SCORE",
                "SCORE (TOTAL)",
                "rank (PLACE)",
                "Skor (RATIOS)",
                "Skor (ALGEBRA)",
                "Lulus",
            ]
        );
        assert_eq!(headings(&outcomes, false)[1..3], ["TOTAL", "PLACE"]);
    }

    /// platform/results#Outcome that starts as a formula
    #[test]
    fn a_single_value_is_written_as_it_is_and_any_other_as_json() {
        for (value, written) in [
            (json!({ "base": { "float": 32.5 } }), "32.5"),
            (json!({ "base": { "integer": -1 } }), "-1"),
            (json!({ "base": { "boolean": true } }), "true"),
            (json!({ "base": { "identifier": "PASSED" } }), "PASSED"),
            (json!({ "base": { "string": "B, good" } }), "B, good"),
            (json!({ "base": null }), ""),
            (
                json!({ "base": { "string": "=1+1" } }),
                r#"{"base":{"string":"=1+1"}}"#,
            ),
            (
                json!({ "base": { "string": r#"{"base":{"string":"# } }),
                r#"{"base":{"string":"{\"base\":{\"string\":"}}"#,
            ),
            (
                json!({ "list": { "identifier": ["A", "C"] } }),
                r#"{"list":{"identifier":["A","C"]}}"#,
            ),
        ] {
            assert_eq!(cell(&value), written);
        }
    }
}
