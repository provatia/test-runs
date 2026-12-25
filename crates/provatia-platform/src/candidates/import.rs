//! The import of candidate records from a file of comma-separated values,
//! whose first record names the columns `reference`, `name`, and `groups`, the
//! last holding names of groups separated by `;`: it creates and changes the
//! records, and the groups they name, in one transaction
//! (`specs/platform/candidates` "Import is atomic and bounded").

use std::collections::{BTreeSet, HashMap, HashSet};
use std::fmt;

use axum::Json;
use axum::body::Body;
use axum::extract::State;
use axum::http::HeaderMap;
use serde::Serialize;
use serde_json::json;
use sqlx::PgConnection;
use utoipa::ToSchema;

use super::endpoints::require_records;
use super::groups::{self, GroupName, Member};
use super::{CandidateName, CandidateReference, NewCandidateRecord};
use crate::access::Scope;
use crate::api::authenticated::Authenticated;
use crate::api::change::{Access, Changed, authorize, change};
use crate::api::problem::{
    ApiError, CandidatesWriteAssignedChangeProblems, Problem, ServiceProblems,
};
use crate::database::Database;
use crate::id::{CandidateRecordId, GroupId, OrganizationId};
use crate::imports::{self, ImportError, MAX_ROWS};
use crate::records::event_type::EventType;
use crate::records::{Actor, AuditRecord, Event};
use crate::score_reports;

/// The groups a file names at most, each counted once.
pub const MAX_GROUPS: usize = 1_000;

/// The memberships a file gives at most, those of each row counted: 10 for
/// each of [`MAX_ROWS`]. One takes some 350 bytes while the import is made,
/// and the 580,000 that 1.3 MB of `A;B;…` gives took 201 MiB.
pub const MAX_MEMBERSHIPS: usize = 10 * MAX_ROWS;

/// The column of references.
const REFERENCE: &str = "reference";
/// The column of names.
const NAME: &str = "name";
/// The column of groups.
const GROUPS: &str = "groups";
/// The columns, as the first record names them.
const COLUMNS: [&str; 3] = [REFERENCE, NAME, GROUPS];

/// A candidate record as a row of a file gives it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportRow {
    /// The candidate's reference, which no other row of the file has.
    pub reference: CandidateReference,
    /// The candidate's name.
    pub name: CandidateName,
    /// The names of the groups the candidate record belongs to.
    pub groups: BTreeSet<GroupName>,
}

/// The rows of the file `text`, in order.
///
/// # Errors
///
/// As [`imports::read`]; the row whose groups pass [`MAX_GROUPS`] or
/// [`MAX_MEMBERSHIPS`] is invalid, and the groups of no row after it are
/// read.
pub fn read(text: &str) -> Result<Vec<ImportRow>, ImportError> {
    let mut held: HashMap<String, usize> = HashMap::new();
    let mut named = NamedGroups::default();
    imports::read(text, COLUMNS, |number, [reference, name, groups], fault| {
        let within = named.add(&groups);
        let read = row(&reference, &name, &groups, within == Ok(true), fault);
        if let Err((bound, of)) = within {
            fault(
                GROUPS,
                format!("passes the {bound} {of} that a file may give"),
            );
        }
        if let Some(earlier) = held.insert(reference, number) {
            fault(REFERENCE, format!("is the reference of row {earlier} too"));
        }
        read
    })
}

/// The groups the rows of a file read so far name.
#[derive(Debug, Default)]
struct NamedGroups {
    /// Each name, once.
    names: HashSet<String>,
    /// The memberships the rows give.
    memberships: usize,
    /// Whether the rows passed [`MAX_GROUPS`] or [`MAX_MEMBERSHIPS`].
    passed: bool,
}

impl NamedGroups {
    /// Adds the names of `groups`, unless the rows before passed a bound,
    /// and returns whether it did; or the bound they pass.
    fn add(&mut self, groups: &str) -> Result<bool, (usize, &'static str)> {
        if self.passed {
            return Ok(false);
        }
        let names = || imports::names(groups);
        self.memberships += names().count();
        self.passed = self.memberships > MAX_MEMBERSHIPS;
        if self.passed {
            return Err((MAX_MEMBERSHIPS, "memberships"));
        }
        for name in names() {
            if !self.names.contains(name) {
                self.names.insert(name.to_owned());
            }
            if self.names.len() > MAX_GROUPS {
                self.passed = true;
                return Err((MAX_GROUPS, "groups"));
            }
        }
        Ok(true)
    }
}

/// The row of these fields, unless `fault` takes a fault of it; its groups
/// are none unless `with_groups`.
fn row(
    reference: &str,
    name: &str,
    groups: &str,
    with_groups: bool,
    fault: &mut dyn FnMut(&'static str, String),
) -> Option<ImportRow> {
    let reference = reference
        .parse::<CandidateReference>()
        .map_err(|error| fault(REFERENCE, error.to_string()));
    let name = name
        .parse::<CandidateName>()
        .map_err(|error| fault(NAME, error.to_string()));
    let groups = imports::names(groups)
        .filter(|_| with_groups)
        .map(str::parse::<GroupName>)
        .collect::<Result<BTreeSet<_>, _>>()
        .map_err(|error| fault(GROUPS, format!("names a group that {error}")));
    Some(ImportRow {
        reference: reference.ok()?,
        name: name.ok()?,
        groups: groups.ok()?,
    })
}

/// What an import did with the rows of its file.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct ImportedCandidateRecords {
    /// The rows that created a candidate record.
    created: usize,
    /// The rows that changed the name or the groups of one.
    changed: usize,
    /// The rows whose candidate record was as they give it.
    unchanged: usize,
}

#[utoipa::path(
    post,
    path = "/candidate-records/import",
    operation_id = "import_candidate_records",
    tag = "candidates",
    summary = "Import candidate records",
    description = "Creates a candidate record for each row of a file whose reference no record has, and gives the \
                   record of any other row the row's name and groups, creating each group not held. A row that is \
                   invalid leaves every record as it was. A repeat of the request finds each record as its row \
                   gives it, and changes nothing.",
    request_body(content = String, content_type = "text/csv", description = "Comma-separated values in UTF-8, at most 2 MiB and 10,000 rows after the first line, which is `reference,name,groups`; `groups` holds names of groups separated by `;`, at most 1,000 names in the file, and 100,000 in its rows together"),
    responses(
        (status = 200, description = "What the import did with the rows", body = ImportedCandidateRecords),
        (status = 400, description = "The body cannot be read, or is not UTF-8: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        CandidatesWriteAssignedChangeProblems,
        (status = 409, description = "Another request created a candidate record with a reference of the file meanwhile: `reference_in_use`, or a group with a name of it: `group_name_in_use`; the request may be repeated", body = Problem, content_type = "application/problem+json"),
        (status = 413, description = "The file is longer than 2 MiB: `body_too_large`", body = Problem, content_type = "application/problem+json"),
        (status = 415, description = "The body is not `text/csv`: `unsupported_media_type`", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "The first line does not name the columns, or rows are invalid, which `errors` names, the row that passes the groups of a file among them: `invalid_request`; or the file holds more than 10,000 rows: `too_many_rows`", body = Problem, content_type = "application/problem+json"),
        ServiceProblems,
    ),
    security(("staff_session" = ["candidates:write"]), ("platform_credential" = ["candidates:write"])),
)]
pub(crate) async fn import(
    State(database): State<Database>,
    authenticated: Authenticated,
    headers: HeaderMap,
    body: Body,
) -> Result<Json<ImportedCandidateRecords>, ApiError> {
    let organization = authenticated.organization();
    let actor = authenticated.actor();
    authorize(database.pool(), organization, actor, Scope::CandidatesWrite).await?;
    let rows = imports::receive(&headers, body, read).await?;
    change(
        &database,
        organization,
        actor,
        Access::Scope(Scope::CandidatesWrite),
        async |transaction| apply(transaction, (organization, actor), &rows).await,
    )
    .await
}

/// Makes the candidate records of the organisation `organization`, which
/// `transaction` acts for, what `rows` give, each belonging to the groups
/// its row names and no other; refuses `actor` a record it changes that
/// their assignments do not cover.
async fn apply(
    transaction: &mut PgConnection,
    (organization, actor): (OrganizationId, Actor),
    rows: &[ImportRow],
) -> Result<Changed<Json<ImportedCandidateRecords>>, ApiError> {
    let (groups, created_groups) = named_groups(transaction, organization, rows).await?;
    let references: Vec<&str> = rows.iter().map(|row| row.reference.as_str()).collect();
    let mut records = HashMap::new();
    let mut names = HashMap::new();
    for record in super::lock_by_references(transaction, &references).await? {
        names.insert(record.id, record.name);
        records.insert(record.reference, record.id);
    }
    let held: Vec<CandidateRecordId> = records.values().copied().collect();

    let new: Vec<_> = rows
        .iter()
        .filter(|row| !records.contains_key(row.reference.as_str()))
        .map(|row| NewCandidateRecord {
            name: &row.name,
            reference: &row.reference,
            pnp_document: None,
        })
        .collect();
    let created = super::insert_each(transaction, organization, &new).await?;
    records.extend(
        created
            .iter()
            .map(|record| (record.reference.clone(), record.id)),
    );

    let renamed: Vec<_> = rows
        .iter()
        .filter_map(|row| {
            let record = records[row.reference.as_str()];
            (names.get(&record)? != row.name.as_str()).then_some((record, &row.name))
        })
        .collect();
    super::update_names(transaction, &renamed).await?;
    let records_renamed: Vec<CandidateRecordId> =
        renamed.iter().map(|(record, _)| *record).collect();
    score_reports::queue_records(transaction, &records_renamed).await?;

    let wanted: HashSet<Member> = rows
        .iter()
        .flat_map(|row| {
            let record = records[row.reference.as_str()];
            row.groups.iter().map(move |name| (record, name))
        })
        .map(|(record, name)| Member {
            group: groups[name.as_str()],
            record,
        })
        .collect();
    let current: HashSet<Member> = groups::list_memberships(transaction, &held)
        .await?
        .into_iter()
        .collect();
    let missing: Vec<Member> = wanted.difference(&current).copied().collect();
    let surplus: Vec<Member> = current.difference(&wanted).copied().collect();
    let joined = groups::insert_members(transaction, organization, &missing).await?;
    let left = groups::delete_members(transaction, &surplus).await?;

    let changed: HashSet<CandidateRecordId> = renamed
        .iter()
        .map(|(record, _)| *record)
        .chain(joined.iter().chain(&left).map(|member| member.record))
        .filter(|record| names.contains_key(record))
        .collect();
    let changed_records: Vec<CandidateRecordId> = changed.iter().copied().collect();
    require_records(transaction, actor, &changed_records).await?;
    let imported = ImportedCandidateRecords {
        created: created.len(),
        changed: changed.len(),
        unchanged: held.len() - changed.len(),
    };
    let created: Vec<CandidateRecordId> = created.iter().map(|record| record.id).collect();
    let trail = records_of("group.create", &created_groups)
        .chain(records_of("candidate.create", &created))
        .chain(records_of("candidate.update", &records_renamed))
        .chain(records_of("group.add_members", &groups_of(&joined)))
        .chain(records_of("group.remove_members", &groups_of(&left)))
        .collect();
    let events = events_of(EventType::CandidateCreated, &created)
        .chain(events_of(EventType::CandidateChanged, &records_renamed))
        .collect();
    Ok(Changed::of_each(Json(imported), trail, events))
}

/// The groups `members` belong to, each once.
fn groups_of(members: &[Member]) -> BTreeSet<GroupId> {
    members.iter().map(|member| member.group).collect()
}

/// The audit record of `action` on each of `resources`.
fn records_of<'a, T: fmt::Display + 'a>(
    action: &'static str,
    resources: impl IntoIterator<Item = &'a T>,
) -> impl Iterator<Item = AuditRecord> {
    resources
        .into_iter()
        .map(move |resource| AuditRecord::new(action, resource))
}

/// The event of `kind` of each of `records`.
fn events_of(kind: EventType, records: &[CandidateRecordId]) -> impl Iterator<Item = Event> {
    records.iter().map(move |record| Event {
        kind,
        resource: record.to_string(),
        state: json!({}),
    })
}

/// The group of each name `rows` hold, of the organisation `organization`,
/// which `transaction` acts for, and those among them created because the
/// organisation did not hold them.
async fn named_groups(
    transaction: &mut PgConnection,
    organization: OrganizationId,
    rows: &[ImportRow],
) -> Result<(HashMap<String, GroupId>, Vec<GroupId>), ApiError> {
    let names: BTreeSet<&GroupName> = rows.iter().flat_map(|row| &row.groups).collect();
    let names: Vec<&GroupName> = names.into_iter().collect();
    let mut groups: HashMap<String, GroupId> = groups::load_by_names(transaction, &names)
        .await?
        .into_iter()
        .map(|group| (group.name, group.id))
        .collect();
    let missing: Vec<&GroupName> = names
        .into_iter()
        .filter(|name| !groups.contains_key(name.as_str()))
        .collect();
    let created = groups::insert_each(transaction, organization, &missing).await?;
    let identifiers = created.iter().map(|group| group.id).collect();
    groups.extend(created.into_iter().map(|group| (group.name, group.id)));
    Ok((groups, identifiers))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The row and the column of each fault `text` is refused for.
    fn faults(text: &str) -> Vec<(usize, Option<&'static str>)> {
        match read(text).expect_err("the file is refused") {
            ImportError::Rows(faults) => faults
                .into_iter()
                .map(|fault| (fault.row, fault.column))
                .collect(),
            failure => panic!("the rows are refused: {failure:?}"),
        }
    }

    #[test]
    fn a_row_names_its_groups_between_semicolons() {
        let rows = read("\u{FEFF}reference,name,groups\r\n2027-0042,\"Santoso, Budi\",Year 12; Resit;\r\n2027-0043,Citra Dewi,\r\n")
            .expect("the file is read");
        assert_eq!(rows[0].name, "Santoso, Budi".parse().expect("a name"));
        assert_eq!(
            rows[0].groups,
            ["Year 12", "Resit"]
                .map(|group| group.parse().expect("a group's name"))
                .into()
        );
        assert_eq!(rows[1].groups, BTreeSet::new());
    }

    #[test]
    fn every_fault_of_every_row_is_named() {
        assert_eq!(
            faults("reference,name,groups\n2027-1,,\n=1,-2,\n2027-3,Ani\n2027-1,Budi,\n"),
            [
                (1, Some("name")),
                (2, Some("reference")),
                (2, Some("name")),
                (3, None),
                (4, Some("reference")),
            ]
        );
    }

    /// platform/candidates#Groups beyond the bounds of a file
    #[test]
    fn the_row_whose_groups_pass_the_bounds_of_a_file_is_named() {
        let names = |count: usize| {
            (0..count)
                .map(|place| format!("G{place}"))
                .collect::<Vec<_>>()
                .join(";")
        };
        let file = |rows: &[String]| {
            rows.iter().zip(1..).fold(
                "reference,name,groups\n".to_owned(),
                |file, (groups, row)| file + &format!("{row},Ani,{groups}\n"),
            )
        };
        let at_bound = read(&file(&[names(MAX_GROUPS), names(1)]));
        assert_eq!(at_bound.map(|rows| rows[0].groups.len()), Ok(MAX_GROUPS));
        assert_eq!(
            faults(&file(&[names(1), names(MAX_GROUPS + 1), names(2)])),
            [(2, Some("groups"))]
        );
        let tens = vec![names(10); MAX_ROWS];
        assert_eq!(read(&file(&tens)).map(|rows| rows.len()), Ok(MAX_ROWS));
        let mut past = tens;
        past[0] = names(11);
        assert_eq!(faults(&file(&past)), [(MAX_ROWS, Some("groups"))]);
    }
}
