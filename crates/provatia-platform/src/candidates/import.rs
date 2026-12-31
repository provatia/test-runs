//! The import of candidate records from a file of comma-separated values,
//! whose first record names the columns `reference`, `name`, and, where the
//! file says to which groups the records belong, `groups`, which holds their
//! names separated by `;`: it creates and changes the records, and the groups
//! they name, in one transaction (`specs/platform/candidates` "Import is
//! atomic and bounded"), and gives a record another name only where the
//! request asks for it, all on what a preview found, where it names that.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fmt;

use axum::body::Body;
use axum::extract::rejection::QueryRejection;
use axum::extract::{Query, State};
use axum::http::HeaderMap;
use provatia_api::{EntityTag, IfMatch, Tagged};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::PgConnection;
use utoipa::ToSchema;

use super::endpoints::require_records;
use super::groups::{self, GroupName, Member};
use super::{CandidateName, CandidateReference, NewCandidateRecord};
use crate::access::Scope;
use crate::api::authenticated::Authenticated;
use crate::api::change::{Access, Changed, authorize, change_from_list};
use crate::api::problem::{ApiError, RECORD_NOT_ASSIGNED};
use crate::database::Database;
use crate::id::{CandidateRecordId, GroupId, OrganizationId};
use crate::imports::{self, ImportError, MAX_ROWS, RowFault};
use crate::records::event_type::EventType;
use crate::records::{Actor, AuditRecord, Event};
use crate::score_reports;

/// The groups a file names at most, each counted once.
const MAX_GROUPS: usize = 1_000;

/// The memberships a file gives at most, those of each row counted: 10 for
/// each of [`MAX_ROWS`]. One takes some 350 bytes while the import is made,
/// and the 580,000 that 1.3 MB of `A;B;…` gives took 201 MiB.
const MAX_MEMBERSHIPS: usize = 10 * MAX_ROWS;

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
pub(crate) struct ImportRow {
    /// The candidate's reference, which no other row of the file has.
    pub(crate) reference: CandidateReference,
    pub(crate) name: CandidateName,
    /// The names of the groups the candidate record belongs to, or `None` for
    /// those it belongs to already.
    pub(crate) groups: Option<BTreeSet<GroupName>>,
}

/// The rows of the file `text`, in order.
///
/// # Errors
///
/// As [`imports::read`]; the row whose groups pass [`MAX_GROUPS`] or
/// [`MAX_MEMBERSHIPS`] is invalid, and the groups of no row after it are
/// read.
pub(crate) fn read(text: &str) -> Result<Vec<ImportRow>, ImportError> {
    let mut held: HashMap<String, usize> = HashMap::new();
    let mut named = NamedGroups::default();
    let mut row = |number,
                   [reference, name]: [String; 2],
                   groups: Option<String>,
                   fault: &mut dyn FnMut(&'static str, String)| {
        let reference = reference
            .parse::<CandidateReference>()
            .map_err(|error| fault(REFERENCE, error.to_string()));
        // Compared as it is held, so that a space at its end makes no other.
        if let Ok(reference) = &reference
            && let Some(earlier) = held.insert(reference.as_str().to_owned(), number)
        {
            fault(REFERENCE, format!("is the reference of row {earlier} too"));
        }
        let name = name
            .parse::<CandidateName>()
            .map_err(|error| fault(NAME, error.to_string()));
        let groups = groups.map(|groups| {
            let within = named.add(&groups);
            if let Err((bound, of)) = within {
                fault(
                    GROUPS,
                    format!("passes the {bound} {of} that a file may give"),
                );
            }
            imports::names(&groups)
                .filter(|_| within == Ok(true))
                .map(|name| name.parse::<GroupName>())
                .collect::<Result<BTreeSet<_>, _>>()
                .map_err(|error| fault(GROUPS, format!("names a group that {error}")))
        });
        Some(ImportRow {
            reference: reference.ok()?,
            name: name.ok()?,
            groups: groups.transpose().ok()?,
        })
    };
    match imports::read(text, [REFERENCE, NAME], |number, fields, fault| {
        row(number, fields, None, fault)
    }) {
        Err(ImportError::Columns(_)) => {
            imports::read(text, COLUMNS, |number, [reference, name, groups], fault| {
                row(number, [reference, name], Some(groups), fault)
            })
        }
        read => read,
    }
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
            self.names.insert(name);
            if self.names.len() > MAX_GROUPS {
                self.passed = true;
                return Err((MAX_GROUPS, "groups"));
            }
        }
        Ok(true)
    }
}

/// How an import is asked for.
#[derive(Debug, Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub(crate) struct ImportQuery {
    /// With `true`, the answer says what the import would do, and nothing
    /// changes.
    #[param(value_type = Option<bool>, nullable = false)]
    preview: Option<String>,
    /// With `true`, a candidate record whose row gives another name takes it.
    /// With `false`, or when omitted, such a row is refused, since its
    /// reference may be somebody else's, as where each year's candidates are
    /// numbered from 001.
    #[param(value_type = Option<bool>, nullable = false)]
    replace_names: Option<String>,
}

/// A candidate record that an import gives another name.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct RenamedCandidate {
    /// Its reference.
    reference: String,
    /// The name it had before.
    name: String,
}

/// What an import did with the rows of its file.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct ImportedCandidateRecords {
    /// The rows that created a candidate record.
    created: usize,
    /// The rows that changed the name or the groups of one.
    changed: usize,
    /// Those of them that changed the groups.
    regrouped: usize,
    /// The rows whose candidate record was as they give it.
    unchanged: usize,
    /// The candidate records given another name, in the order of the rows.
    renamed: Vec<RenamedCandidate>,
    /// The issued score reports that show an earlier name, which are withdrawn
    /// and issued again.
    score_reports: usize,
}

#[utoipa::path(
    post,
    path = "/candidate-records/import",
    operation_id = "import_candidate_records",
    tag = "candidates",
    summary = "Import candidate records",
    description = "Creates a candidate record for each row of a file whose reference no record has, and gives the \
                   record of any other row the row's groups, creating each group not held; a file without the \
                   column `groups` leaves each record in its groups. A row that names somebody else than the \
                   record of its reference is invalid, unless `replace_names` asks for the row's name. A row that \
                   is invalid leaves every record as it was. A repeat of the request finds each record as its row \
                   gives it, and changes nothing. A file that was looked at with `preview` is taken as it was looked \
                   at with the `ETag` of that answer as `If-Match`: it is refused whole where the record of a row was \
                   created since, or has another name or, in a file with the column `groups`, other groups.",
    params(
        ImportQuery,
        ("If-Match" = Option<String>, Header, nullable = false, description = "The `ETag` of the answer to the file with `preview`; without it, the file is taken whatever changed since"),
    ),
    request_body(content = String, content_type = "text/csv", description = "Comma-separated values (RFC 4180) in UTF-8, at most 2 MiB and 10,000 rows after the first line, which is `reference,name,groups` or `reference,name`; `groups` holds names of groups separated by `;`, at most 1,000 names in the file, and 100,000 in its rows together"),
    responses(
        (status = 200, description = "What the import did with the rows, or would do", body = ImportedCandidateRecords, headers(
            ("ETag" = String, description = "The entity tag of what the file found of the records of its rows, on which it is taken"),
        )),
        (status = 400, description = "The query cannot be decoded, or the file cannot be received whole or is not UTF-8: `malformed_request`"),
        (status = 403, description = RECORD_NOT_ASSIGNED),
        (status = 413, description = "The file is longer than 2 MiB: `body_too_large`"),
        (status = 415, description = "The body is not `text/csv`: `unsupported_media_type`"),
        (status = 422, description = "`preview` or `replace_names` is neither `true` nor `false`, the first line does not name the columns, or rows are invalid, which `errors` names, the row that passes the groups of a file among them: `invalid_request`; or the file holds more than 10,000 rows: `too_many_rows`"),
    ),
    security(("staff_session" = ["candidates:write"]), ("platform_credential" = ["candidates:write"])),
)]
pub(crate) async fn import(
    State(database): State<Database>,
    authenticated: Authenticated,
    query: Result<Query<ImportQuery>, QueryRejection>,
    if_match: IfMatch,
    headers: HeaderMap,
    body: Body,
) -> Result<Tagged<ImportedCandidateRecords>, ApiError> {
    let query = query?.0;
    let if_match = if_match.given();
    let [is_preview, replaces_names] = imports::flags([
        ("preview", query.preview.as_deref()),
        ("replace_names", query.replace_names.as_deref()),
    ])?;
    let organization = authenticated.organization();
    let actor = authenticated.actor();
    authorize(database.pool(), organization, actor, Scope::CandidatesWrite).await?;
    let rows = imports::receive(&headers, body, read).await?;
    let access = Access::Scope(Scope::CandidatesWrite);
    let apply = async |transaction: &mut PgConnection| {
        let read = if_match.as_ref();
        apply(
            transaction,
            (organization, actor),
            &rows,
            replaces_names,
            read,
        )
        .await
    };
    change_from_list(&database, organization, actor, access, is_preview, apply).await
}

/// Gives the candidate records of the organisation `organization`, which
/// `transaction` acts for, the groups that `rows` name and no other, where
/// these say any, and the names of the rows where `replaces_names`, creating
/// those it does not hold; refuses each row that names somebody else
/// otherwise, and `actor` a record it changes that their assignments do not
/// cover. Rows that would change something are taken on what `read` names, if
/// it is given.
async fn apply(
    transaction: &mut PgConnection,
    (organization, actor): (OrganizationId, Actor),
    rows: &[ImportRow],
    replaces_names: bool,
    read: Option<&IfMatch>,
) -> Result<Changed<Tagged<ImportedCandidateRecords>>, ApiError> {
    let (groups, created_groups) = named_groups(transaction, organization, rows).await?;
    let references: Vec<&str> = rows.iter().map(|row| row.reference.as_str()).collect();
    let mut records = HashMap::new();
    let mut names = HashMap::new();
    for record in super::lock_by_references(transaction, &references).await? {
        names.insert(record.id, record.name);
        records.insert(record.reference, record.id);
    }
    let held = records.len();
    let grouped: Vec<CandidateRecordId> = rows
        .iter()
        .filter(|row| row.groups.is_some())
        .filter_map(|row| records.get(row.reference.as_str()).copied())
        .collect();
    let memberships = groups::list_memberships(transaction, &grouped).await?;
    let tag = entity_tag(rows, &records, &names, &groups, &memberships);
    let other_names: Vec<(usize, &ImportRow, CandidateRecordId)> = (1..)
        .zip(rows)
        .filter_map(|(number, row)| {
            let record = *records.get(row.reference.as_str())?;
            (names[&record] != row.name.as_str()).then_some((number, row, record))
        })
        .collect();
    let records_renamed: Vec<CandidateRecordId> =
        other_names.iter().map(|(_, _, record)| *record).collect();
    // Before a fault or the answer tells of a name.
    require_records(transaction, actor, &records_renamed).await?;
    if !replaces_names && !other_names.is_empty() {
        read.map_or(Ok(()), |read| read.check(&tag))?;
        let faults = other_names.iter().map(|(number, _, _)| RowFault {
            row: *number,
            column: Some(NAME),
            detail: "is not the name of the candidate record with the reference".to_owned(),
        });
        return Err(ImportError::Rows(faults.collect()).into());
    }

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

    let replacements: Vec<_> = other_names
        .iter()
        .map(|(_, row, record)| (*record, &row.name))
        .collect();
    super::update_names(transaction, &replacements).await?;
    let score_reports = score_reports::queue_records(transaction, &records_renamed).await?;

    let wanted = memberships_given(rows, &records, &groups);
    let (joined, left) = change_members(transaction, organization, memberships, &wanted).await?;
    let regrouped: HashSet<CandidateRecordId> = (joined.iter().chain(&left))
        .map(|member| member.record)
        .filter(|record| names.contains_key(record))
        .collect();
    let regrouped: Vec<CandidateRecordId> = regrouped.into_iter().collect();
    require_records(transaction, actor, &regrouped).await?;
    let changed: HashSet<CandidateRecordId> =
        records_renamed.iter().chain(&regrouped).copied().collect();
    let is_held = created.is_empty() && changed.is_empty();
    read.map_or(Ok(()), |read| read.check_put(&tag, is_held))?;
    let imported = ImportedCandidateRecords {
        created: created.len(),
        changed: changed.len(),
        regrouped: regrouped.len(),
        unchanged: held - changed.len(),
        renamed: other_names
            .iter()
            .map(|(_, row, record)| RenamedCandidate {
                reference: row.reference.as_str().to_owned(),
                name: names[record].clone(),
            })
            .collect(),
        score_reports,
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
    let imported = Tagged::new(tag, imported);
    Ok(Changed::of_each(imported, trail, events))
}

/// The tag of what each of `rows` finds: nothing where `records` has not its
/// reference, else the record's name of `names`, and each group it stands in
/// by `memberships`, with the name by which the file gives the group in
/// `groups`, so that one renamed since is another.
fn entity_tag(
    rows: &[ImportRow],
    records: &HashMap<String, CandidateRecordId>,
    names: &HashMap<CandidateRecordId, String>,
    groups: &HashMap<String, GroupId>,
    memberships: &[Member],
) -> EntityTag {
    let given: HashMap<GroupId, &String> =
        groups.iter().map(|(name, group)| (*group, name)).collect();
    let mut held: HashMap<CandidateRecordId, BTreeMap<GroupId, Option<&String>>> = HashMap::new();
    for Member { group, record } in memberships {
        let name = given.get(group).copied();
        held.entry(*record).or_default().insert(*group, name);
    }
    let found: Vec<_> = rows
        .iter()
        .map(|row| {
            let record = records.get(row.reference.as_str())?;
            Some((&names[record], held.get(record)))
        })
        .collect();
    EntityTag::of_value(&found)
}

/// The memberships that `rows` give their candidate records, of `records`, in
/// `groups`.
fn memberships_given(
    rows: &[ImportRow],
    records: &HashMap<String, CandidateRecordId>,
    groups: &HashMap<String, GroupId>,
) -> HashSet<Member> {
    rows.iter()
        .flat_map(|row| {
            let record = records[row.reference.as_str()];
            row.groups.iter().flatten().map(move |name| (record, name))
        })
        .map(|(record, name)| Member {
            group: groups[name.as_str()],
            record,
        })
        .collect()
}

/// Makes `wanted` of `current`, memberships of the organisation
/// `organization`, which `transaction` acts for; returns those added and those
/// ended.
async fn change_members(
    transaction: &mut PgConnection,
    organization: OrganizationId,
    current: Vec<Member>,
    wanted: &HashSet<Member>,
) -> Result<(Vec<Member>, Vec<Member>), sqlx::Error> {
    let current: HashSet<Member> = current.into_iter().collect();
    let missing: Vec<Member> = wanted.difference(&current).copied().collect();
    let surplus: Vec<Member> = current.difference(wanted).copied().collect();
    let joined = groups::insert_members(transaction, organization, &missing).await?;
    let left = groups::delete_members(transaction, &surplus).await?;
    Ok((joined, left))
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
    let names: BTreeSet<&GroupName> = rows
        .iter()
        .flat_map(|row| row.groups.iter().flatten())
        .collect();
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
        let named = |names: &[&str]| {
            let names = names.iter().map(|name| name.parse());
            Some(names.collect::<Result<_, _>>().expect("names of groups"))
        };
        assert_eq!(rows[0].groups, named(&["Year 12", "Resit"]));
        assert_eq!(rows[1].groups, named(&[]));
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

    /// platform/candidates#Reference given twice in two spellings
    #[test]
    fn a_reference_is_compared_with_those_before_it_as_it_is_held() {
        assert_eq!(
            faults(
                "reference,name,groups\n2027-42,Ani,\n2027-42 ,Budi,\nRen\u{e9},Citra,\nRene\u{301},Dewi,\n"
            ),
            [(2, Some("reference")), (4, Some("reference"))]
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
        let at_bound = read(&file(&[names(1_000), names(1)]));
        assert_eq!(
            at_bound.map(|rows| rows[0].groups.as_ref().map(BTreeSet::len)),
            Ok(Some(1_000))
        );
        assert_eq!(
            faults(&file(&[names(1), names(1_001), names(2)])),
            [(2, Some("groups"))]
        );
        let tens = vec![names(10); MAX_ROWS];
        assert_eq!(read(&file(&tens)).map(|rows| rows.len()), Ok(MAX_ROWS));
        let mut past = tens;
        past[0] = names(11);
        assert_eq!(faults(&file(&past)), [(MAX_ROWS, Some("groups"))]);
    }
}
