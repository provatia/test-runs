//! The import of staff members from a file of comma-separated values, whose
//! first record names the columns `name`, `email_address`, `roles`,
//! `examination`, and `room`: it creates the staff members and gives them
//! their assignments in one transaction, and answers with whoever has not
//! enrolled and the invitation links it issued (`specs/platform/staff` "Import
//! of staff members"). It changes no name and no role of a staff member, so
//! that an address that was given to someone else hands them nobody's access.

use std::collections::{HashMap, HashSet};
use std::iter;

use axum::body::Body;
use axum::extract::rejection::QueryRejection;
use axum::extract::{Query, State};
use axum::http::HeaderMap;
use axum::http::header::CONTENT_TYPE;
use axum::response::IntoResponse;
use provatia_api::text::as_seen;
use provatia_service::log;
use reqwest::Url;
use serde::Deserialize;
use serde_json::json;
use sqlx::PgConnection;
use time::OffsetDateTime;

use super::assignments::{self, MAX_ASSIGNMENTS, Room};
use super::{DisplayName, EmailAddress, MAX_DISPLAY_NAME_CHARACTERS, NewStaffMember, links};
use crate::access::Role;
use crate::api::authenticated::Authenticated;
use crate::api::change::{Access, Changed, authorized_administrator, change};
use crate::api::problem::{ApiError, NO_CONFIRMED_ADMINISTRATOR};
use crate::csv;
use crate::database::Database;
use crate::examinations::MAX_TITLE_CHARACTERS;
use crate::id::{ExaminationId, OrganizationId, StaffMemberId};
use crate::imports::{self, ImportError, RowFault};
use crate::records::field_change::FieldChange;
use crate::records::{Actor, AuditRecord};
use crate::state::PublicUrl;
use crate::text::{CellError, cell, composed, starts_as_formula, time};

/// The column of names.
const NAME: &str = "name";
/// The column of email addresses.
const EMAIL_ADDRESS: &str = "email_address";
/// The column of roles.
const ROLES: &str = "roles";
/// The column of examinations.
const EXAMINATION: &str = "examination";
/// The column of rooms.
const ROOM: &str = "room";
/// The columns that the answer alone has: the link that the import gave, and
/// when that of the staff member expires.
const LINK_COLUMNS: [&str; 2] = ["invitation_link", "expires_at"];
/// The columns, as the first record names them.
const COLUMNS: [&str; 5] = [NAME, EMAIL_ADDRESS, ROLES, EXAMINATION, ROOM];

/// A staff member, with an assignment, as a row of a file gives them.
#[derive(Debug, PartialEq, Eq)]
struct ImportRow {
    name: DisplayName,
    /// The email address they sign in with.
    email_address: EmailAddress,
    /// Their roles, one or more, each once, in the order of [`Role::ALL`].
    roles: Vec<Role>,
    /// The title or the identifier of the examination they are assigned to.
    examination: Option<String>,
    /// The room of it, or `None` for every room.
    room: Option<Room>,
}

/// The rows of the file `text`, in order.
///
/// # Errors
///
/// As [`imports::read`].
fn read(text: &str) -> Result<Vec<ImportRow>, ImportError> {
    imports::read(
        text,
        COLUMNS,
        |_, [name, email_address, roles, examination, room], fault| {
            let name = cell(&name, MAX_DISPLAY_NAME_CHARACTERS)
                .map(DisplayName)
                .map_err(|error| fault(NAME, error.to_string()));
            let email_address = email_address
                .parse::<EmailAddress>()
                .map_err(|error| fault(EMAIL_ADDRESS, error.to_string()));
            if email_address
                .as_ref()
                .is_ok_and(|address| starts_as_formula(address.as_str()))
            {
                fault(EMAIL_ADDRESS, CellError::Formula.to_string());
            }
            let mut named = imports::names(&roles);
            let roles: Vec<Role> = Role::ALL
                .into_iter()
                .filter(|role| imports::names(&roles).any(|name| name == role.name()))
                .collect();
            let of_none = |name| roles.iter().all(|role| role.name() != name);
            if roles.is_empty() || named.any(of_none) {
                let all = Role::ALL.map(Role::name).join(", ");
                fault(
                    ROLES,
                    format!("must name one or more of {all}, separated by ;"),
                );
            }
            let examination = given(&examination)
                .map(|title| cell(&title, MAX_TITLE_CHARACTERS))
                .transpose()
                .map_err(|error| fault(EXAMINATION, error.to_string()));
            let room = given(&room)
                .map(|room| room.parse::<Room>())
                .transpose()
                .map_err(|error| fault(ROOM, error.to_string()));
            if matches!(room, Ok(Some(_))) && examination == Ok(None) {
                fault(ROOM, "is a room of no examination".to_owned());
            }
            Some(ImportRow {
                name: name.ok()?,
                email_address: email_address.ok()?,
                roles,
                examination: examination.ok()?,
                room: room.ok()?,
            })
        },
    )
}

/// The text of `field`, unless it shows nothing.
fn given(field: &str) -> Option<String> {
    Some(as_seen(field)).filter(|text| !text.is_empty())
}

/// How an import is asked for.
#[derive(Debug, Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub(crate) struct ImportQuery {
    /// With `true`, each staff member of the file who has not enrolled
    /// receives an invitation link, in place of any sign-in link of theirs
    /// and of a password set through it. With `false`, or when omitted, only
    /// one the import creates does.
    #[param(value_type = Option<bool>, nullable = false)]
    new_links: Option<String>,
}

#[utoipa::path(
    post,
    path = "/staff-members/import",
    operation_id = "import_staff_members",
    tag = "staff-members",
    summary = "Import staff members",
    description = "Creates a staff member for each email address of a file that no staff member has, and adds the \
                   assignment of each row to those its staff member holds: rows with one address, compared without \
                   regard to case, are one staff member. A row that is invalid leaves everything as it was, as \
                   does one whose name or roles are not those its staff member has, since an import changes \
                   neither, and one whose address a deactivated staff member has, or another organisation's. \
                   Returns who of them has not enrolled, with the invitation links it issued, which no other \
                   response discloses. A repeat creates nobody and changes nothing more, but for the links that \
                   `new_links` asks for.",
    params(ImportQuery),
    request_body(content = String, content_type = "text/csv", description = "Comma-separated values in UTF-8, at most 2 MiB and 10,000 rows after the first line, which is `name,email_address,roles,examination,room`; `roles` holds one or more roles separated by `;`; `examination` holds the title of an examination that is not closed, or its identifier where several have the title, and `room` a room of it, each of which may be empty"),
    responses(
        (status = 200, description = "The rows whose staff member has not enrolled, with two columns more: `invitation_link`, usable once, or nothing for one who received none, since they were given theirs before; and `expires_at`, when the link of theirs expires, or nothing for one who has none that works", body = String, content_type = "text/csv"),
        (status = 400, description = "The query cannot be decoded, or the file cannot be received whole or is not UTF-8: `malformed_request`"),
        (status = 403, description = NO_CONFIRMED_ADMINISTRATOR),
        (status = 413, description = "The file is longer than 2 MiB: `body_too_large`"),
        (status = 415, description = "The body is not `text/csv`: `unsupported_media_type`"),
        (status = 422, description = "`new_links` is neither `true` nor `false`, the first line does not name the columns, or rows are invalid, which `errors` names: `invalid_request`; or the file holds more than 10,000 rows: `too_many_rows`"),
    ),
    security(("staff_session" = [])),
)]
pub(crate) async fn import(
    State(database): State<Database>,
    State(PublicUrl(public_url)): State<PublicUrl>,
    authenticated: Authenticated,
    query: Result<Query<ImportQuery>, QueryRejection>,
    headers: HeaderMap,
    body: Body,
) -> Result<impl IntoResponse, ApiError> {
    let [new_links] = imports::flags([("new_links", query?.0.new_links.as_deref())])?;
    let organization = authenticated.organization();
    let actor = authenticated.actor();
    authorized_administrator(database.pool(), organization, actor)
        .await?
        .commit()
        .await?;
    let rows = imports::receive(&headers, body, read).await?;
    let links = change(
        &database,
        organization,
        actor,
        Access::Administration,
        async |transaction| {
            authenticated.require_confirmation(transaction).await?;
            apply(
                transaction,
                organization,
                actor,
                &rows,
                new_links,
                &public_url,
            )
            .await
        },
    )
    .await?;
    Ok(([(CONTENT_TYPE, csv::MEDIA_TYPE)], links))
}

/// Creates for `actor` in the organisation `organization`, which
/// `transaction` acts for, the staff members of `rows` it does not hold, adds
/// the assignment of each row, and issues the invitations, to those not
/// enrolled again when `new_links`; returns the file of those not enrolled,
/// with the links on the staff interface at `public_url`.
async fn apply(
    transaction: &mut PgConnection,
    organization: OrganizationId,
    actor: Actor,
    rows: &[ImportRow],
    new_links: bool,
    public_url: &Url,
) -> Result<Changed<String>, ApiError> {
    super::lock_administration(transaction, organization).await?;
    let found = load_each(transaction, rows).await?;
    let examinations = load_examinations(transaction, rows).await?;
    let (new, examinations) = compare(rows, &found, &examinations)?;

    let members: Vec<_> = new
        .iter()
        .map(|&place| NewStaffMember {
            email_address: &rows[place].email_address,
            display_name: &rows[place].name,
            roles: &rows[place].roles,
        })
        .collect();
    let created = super::insert_each(transaction, organization, &members).await?;
    let created: HashMap<&str, StaffMemberId> = new
        .iter()
        .zip(created)
        .filter_map(|(&place, member)| Some((found[place].address.as_str(), member?)))
        .collect();
    let staff = found.iter().map(|found| match &found.held {
        Some(held) => Some(held.id),
        None => created.get(found.address.as_str()).copied(),
    });
    let staff = refusing_none(
        staff,
        EMAIL_ADDRESS,
        "is the address of another staff member of the installation",
    )
    .inspect_err(|refused| {
        // Nothing else tells an operator that someone sounds out addresses.
        if let ImportError::Rows(faults) = refused {
            log::info(
                "an import named addresses of other organisations",
                [("actor", json!(actor)), ("rows", json!(faults.len()))],
            );
        }
    })?;
    let created: HashSet<StaffMemberId> = created.into_values().collect();

    let assignments: Vec<_> = staff
        .iter()
        .zip(&examinations)
        .zip(rows)
        .filter_map(|((member, examination), row)| {
            Some((*member, (*examination)?, row.room.as_ref()))
        })
        .collect();
    let assigned: HashSet<StaffMemberId> = assignments::insert_each(transaction, &assignments)
        .await?
        .into_iter()
        .collect();
    let beyond = assignments::list_beyond_bound(transaction, &assigned).await?;
    refusing_none(
        staff
            .iter()
            .map(|member| (!beyond.contains(member)).then_some(())),
        EXAMINATION,
        &format!("gives the staff member more than {MAX_ASSIGNMENTS} assignments"),
    )?;

    let mut invited: Vec<StaffMemberId> = created.iter().copied().collect();
    if new_links {
        let known: Vec<StaffMemberId> = found
            .iter()
            .filter_map(|found| Some(found.held.as_ref()?.id))
            .collect();
        invited.extend(links::take_back(transaction, &known).await?);
    }
    let issued: HashMap<StaffMemberId, String> =
        links::issue_invitations(transaction, organization, &invited)
            .await?
            .into_iter()
            .map(|(member, secret)| (member, links::invitation_url(public_url, &secret).into()))
            .collect();
    let expiries: HashMap<StaffMemberId, Option<OffsetDateTime>> =
        links::list_not_enrolled(transaction, &staff)
            .await?
            .into_iter()
            .collect();

    let mut trail = Vec::new();
    let mut recorded = HashSet::new();
    for member in staff.iter().filter(|member| recorded.insert(**member)) {
        if created.contains(member) {
            trail.push(AuditRecord::new("staff.create", member));
            continue;
        }
        if assigned.contains(member) {
            let update = AuditRecord::new("staff.update", member);
            trail.push(update.naming(vec![FieldChange::alone("/assignments".to_owned())]));
        }
        if issued.contains_key(member) {
            trail.push(AuditRecord::new("staff.reset", member));
        }
    }
    Ok(Changed::of_each(
        file_of_links(rows, &staff, &issued, &expiries),
        trail,
        Vec::new(),
    ))
}

/// What the organisation holds of the staff member of a row.
#[derive(Debug, PartialEq, Eq)]
struct Found {
    /// The row's email address in small letters, which the rows of one staff
    /// member share.
    address: String,
    /// The staff member of the organisation with it, if one has it.
    held: Option<Held>,
}

/// A staff member the organisation holds.
#[derive(Debug, PartialEq, Eq)]
struct Held {
    /// Their identifier.
    id: StaffMemberId,
    /// Their display name.
    name: String,
    /// Their roles, in the order of [`Role::ALL`].
    roles: Vec<Role>,
    /// Whether they are deactivated.
    deactivated: bool,
}

/// What `rows` make of `found`, one for each of them, and of
/// `examinations`, which holds those a row may name by their titles and
/// their identifiers: the places, counted from 0, of the rows that are the
/// first with an address no staff member has, and the examination each row
/// assigns.
///
/// # Errors
///
/// Refuses each row that differs from its staff member, or from an earlier
/// row with its address, whose staff member is deactivated, or that names
/// no examination, or several.
fn compare(
    rows: &[ImportRow],
    found: &[Found],
    examinations: &HashMap<String, Vec<ExaminationId>>,
) -> Result<(Vec<usize>, Vec<Option<ExaminationId>>), ImportError> {
    let mut first: HashMap<&str, &ImportRow> = HashMap::new();
    let mut new = Vec::new();
    let mut named = Vec::new();
    let mut faults = Vec::new();
    for (place, (row, found)) in rows.iter().zip(found).enumerate() {
        let mut fault = |column, detail: &str| faults.push(fault_at(place, column, detail));
        let (name, roles) = if let Some(held) = &found.held {
            if held.deactivated {
                fault(
                    EMAIL_ADDRESS,
                    "is the address of a deactivated staff member, who is activated first",
                );
            }
            (held.name.as_str(), &held.roles)
        } else {
            let first = first.entry(&found.address).or_insert_with(|| {
                new.push(place);
                row
            });
            (first.name.as_str(), &first.roles)
        };
        if composed(name) != row.name.as_str() {
            fault(
                NAME,
                "is not the name of the staff member with the address, or of an earlier row with it",
            );
        }
        if *roles != row.roles {
            fault(
                ROLES,
                "are not the roles of the staff member with the address, or of an earlier row with it",
            );
        }
        let titled = row
            .examination
            .as_ref()
            .map(|title| examinations.get(title));
        named.push(match titled {
            None => None,
            Some(Some(held)) if held.len() == 1 => Some(held[0]),
            Some(held) => {
                fault(
                    EXAMINATION,
                    if held.is_some() {
                        "is the title of several examinations that are not closed: give the identifier of one"
                    } else {
                        "names no examination of the organisation that is not closed"
                    },
                );
                None
            }
        });
    }
    if faults.is_empty() {
        Ok((new, named))
    } else {
        Err(ImportError::Rows(faults))
    }
}

/// The value of each row, in order, unless one has none: each such row is
/// refused for `detail` in `column`.
fn refusing_none<T>(
    values: impl Iterator<Item = Option<T>>,
    column: &'static str,
    detail: &str,
) -> Result<Vec<T>, ImportError> {
    let mut held = Vec::new();
    let mut faults = Vec::new();
    for (place, value) in values.enumerate() {
        match value {
            Some(value) => held.push(value),
            None => faults.push(fault_at(place, column, detail)),
        }
    }
    if faults.is_empty() {
        Ok(held)
    } else {
        Err(ImportError::Rows(faults))
    }
}

/// The fault `detail` in `column` of the row at `place`, counted from 0.
fn fault_at(place: usize, column: &'static str, detail: &str) -> RowFault {
    RowFault {
        row: place + 1,
        column: Some(column),
        detail: detail.to_owned(),
    }
}

/// The columns of [`Found`], as [`load_each`] reads them.
type FoundRow = (
    String,
    Option<StaffMemberId>,
    Option<String>,
    Option<Vec<Role>>,
    bool,
);

/// What the organisation `transaction` acts for holds of the staff member of
/// each of `rows`, in order.
async fn load_each(
    transaction: &mut PgConnection,
    rows: &[ImportRow],
) -> Result<Vec<Found>, sqlx::Error> {
    let addresses: Vec<&str> = rows.iter().map(|row| row.email_address.as_str()).collect();
    let found: Vec<FoundRow> = sqlx::query_as(
        "SELECT given.address, member.staff_member_id, member.display_name, member.roles,
                member.deactivated_at IS NOT NULL
         FROM (SELECT lower(address COLLATE pg_c_utf8) AS address, place
               FROM unnest($1::text[]) WITH ORDINALITY AS named (address, place)) AS given
         LEFT JOIN staff_members AS member ON member.email_address_searched = given.address
         ORDER BY given.place",
    )
    .bind(&addresses)
    .fetch_all(transaction)
    .await?;
    let found = found
        .into_iter()
        .map(|(address, id, name, roles, deactivated)| {
            let held = id.zip(name).zip(roles).map(|((id, name), roles)| Held {
                id,
                name,
                roles: Role::ALL
                    .into_iter()
                    .filter(|role| roles.contains(role))
                    .collect(),
                deactivated,
            });
            Found { address, held }
        });
    Ok(found.collect())
}

/// The examinations of the organisation `transaction` acts for that are not
/// closed and that `rows` name, by title and by identifier, kept from being
/// deleted until the transaction ends.
async fn load_examinations(
    transaction: &mut PgConnection,
    rows: &[ImportRow],
) -> Result<HashMap<String, Vec<ExaminationId>>, sqlx::Error> {
    let named: HashSet<&str> = rows
        .iter()
        .filter_map(|row| row.examination.as_deref())
        .collect();
    let named: Vec<&str> = named.into_iter().collect();
    let identifiers: Vec<ExaminationId> =
        named.iter().filter_map(|name| name.parse().ok()).collect();
    let held: Vec<(ExaminationId, String)> = sqlx::query_as(
        "SELECT examination_id, normalize(title) FROM examinations
         WHERE state IN ('draft', 'published')
           AND (examination_id = ANY($1) OR normalize(title) = ANY($2))
         ORDER BY examination_id FOR KEY SHARE",
    )
    .bind(&identifiers)
    .bind(&named)
    .fetch_all(transaction)
    .await?;
    let mut examinations: HashMap<String, Vec<ExaminationId>> = HashMap::new();
    for (examination, title) in held {
        for name in [title, examination.to_string()] {
            examinations.entry(name).or_default().push(examination);
        }
    }
    Ok(examinations)
}

/// Each of `rows` whose staff member, of `staff`, is one of `expiries`, with
/// their link of `issued`, if they have one, and when their link expires, as
/// comma-separated values.
fn file_of_links(
    rows: &[ImportRow],
    staff: &[StaffMemberId],
    issued: &HashMap<StaffMemberId, String>,
    expiries: &HashMap<StaffMemberId, Option<OffsetDateTime>>,
) -> String {
    let [link, expires_at] = LINK_COLUMNS;
    let columns = [
        NAME,
        EMAIL_ADDRESS,
        ROLES,
        EXAMINATION,
        ROOM,
        link,
        expires_at,
    ];
    let waiting = rows.iter().zip(staff).filter_map(|(row, member)| {
        let expires_at = expiries.get(member)?;
        Some([
            row.name.as_str().to_owned(),
            row.email_address.as_str().to_owned(),
            row.roles
                .iter()
                .map(|role| role.name())
                .collect::<Vec<_>>()
                .join(";"),
            row.examination.clone().unwrap_or_default(),
            row.room.as_ref().map_or("", Room::as_str).to_owned(),
            issued.get(member).cloned().unwrap_or_default(),
            expires_at.map_or_default(time),
        ])
    });
    csv::write(iter::once(columns.map(str::to_owned)).chain(waiting))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The file whose rows after the first record are `rows`.
    fn file(rows: &[&str]) -> String {
        format!("{}\n{}\n", COLUMNS.join(","), rows.join("\n"))
    }

    /// The row and the column of each fault of `refused`.
    fn places<T: std::fmt::Debug>(refused: Result<T, ImportError>) -> Vec<(usize, &'static str)> {
        match refused {
            Err(ImportError::Rows(faults)) => faults
                .into_iter()
                .map(|fault| (fault.row, fault.column.expect("a column")))
                .collect(),
            other => panic!("the rows are refused: {other:?}"),
        }
    }

    /// What `rows`, none of whose addresses the organisation holds but for
    /// `held`, are compared with.
    fn found(rows: &[ImportRow], held: impl Fn(&str) -> Option<Held>) -> Vec<Found> {
        rows.iter()
            .map(|row| {
                let address = row.email_address.as_str().to_lowercase();
                Found {
                    held: held(&address),
                    address,
                }
            })
            .collect()
    }

    #[test]
    fn a_row_gives_roles_between_semicolons_and_an_assignment_or_none() {
        let rows = read(&file(&[
            "Budi Santoso,budi@example.org, marker ;author;marker;,,",
            "Rene\u{301},rene@example.org,invigilator,Final 2027,Lab 2",
        ]))
        .expect("the file is read");
        assert_eq!(rows[0].roles, [Role::Author, Role::Marker]);
        assert_eq!((&rows[0].examination, &rows[0].room), (&None, &None));
        assert_eq!(rows[1].name.as_str(), "Ren\u{e9}");
        assert_eq!(rows[1].examination.as_deref(), Some("Final 2027"));
        assert_eq!(rows[1].room, Some("Lab 2".parse().expect("a room")));
    }

    /// platform/staff#Unknown role in one row
    /// platform/staff#Name that is a formula
    #[test]
    fn every_fault_of_every_row_is_named_with_its_column() {
        let refused = read(&file(&[
            ",budi,,,Lab 2",
            "\"=HYPERLINK(\"\"https://elsewhere.example\"\")\",=budi@example.org,proctor,-1,+1",
            "Budi,budi@example.org,marker;Author,,",
        ]));
        assert_eq!(
            places(refused),
            [
                (1, NAME),
                (1, EMAIL_ADDRESS),
                (1, ROLES),
                (1, ROOM),
                (2, NAME),
                (2, EMAIL_ADDRESS),
                (2, ROLES),
                (2, EXAMINATION),
                (2, ROOM),
                (3, ROLES),
            ]
        );
    }

    /// platform/staff#Another name and another role
    #[test]
    fn a_row_that_differs_from_the_staff_member_or_an_earlier_row_is_refused() {
        let rows = read(&file(&[
            "Sari Lestari,sari@example.org,invigilator,,",
            "Budi Santoso,Budi@example.org,administrator;marker,,",
            "Citra,citra@example.org,author,,",
            "Citra Dewi,CITRA@example.org,author;marker,,",
            "Dian,dian@example.org,marker,,",
        ]))
        .expect("the file is read");
        let held = |address: &str| {
            let (name, role) = match address {
                "sari@example.org" => ("Sari Dewi", Role::Invigilator),
                "budi@example.org" => ("Budi Santoso", Role::Marker),
                "dian@example.org" => ("Dian", Role::Marker),
                _ => return None,
            };
            Some(Held {
                id: StaffMemberId::generate(),
                name: name.to_owned(),
                roles: vec![role],
                deactivated: address == "dian@example.org",
            })
        };
        assert_eq!(
            places(compare(&rows, &found(&rows, held), &HashMap::new())),
            [
                (1, NAME),
                (2, ROLES),
                (4, NAME),
                (4, ROLES),
                (5, EMAIL_ADDRESS)
            ]
        );
    }

    /// platform/staff#Two examinations of one title
    #[test]
    fn a_row_names_one_examination_by_its_title_or_its_identifier() {
        let [first, second, third] = [(); 3].map(|()| ExaminationId::generate());
        let examinations = HashMap::from([
            ("Final 2027".to_owned(), vec![first, second]),
            (second.to_string(), vec![second]),
            ("Resit 2027".to_owned(), vec![third]),
        ]);
        let compared = |examinations_named: &[&str]| {
            let rows: Vec<String> = examinations_named
                .iter()
                .map(|named| format!("Sari Dewi,sari@example.org,invigilator,{named},"))
                .collect();
            let rows: Vec<&str> = rows.iter().map(String::as_str).collect();
            let rows = read(&file(&rows)).expect("the file is read");
            compare(&rows, &found(&rows, |_| None), &examinations)
        };
        assert_eq!(
            compared(&["", "Resit 2027", &second.to_string()]),
            Ok((vec![0], vec![None, Some(third), Some(second)]))
        );
        assert_eq!(
            places(compared(&["Final 2027", "Resit 2027", "Midterm"])),
            [(1, EXAMINATION), (3, EXAMINATION)]
        );
    }
}
