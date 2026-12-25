//! Groups of candidate records, such as a class, each under a name unique
//! within its organisation, and their members. The module owns the tables
//! `candidate_groups` and `group_members`.

use std::str::FromStr;

use axum::Json;
use axum::extract::rejection::QueryRejection;
use axum::extract::{Query, State};
use axum::http::StatusCode;
use provatia_api::{
    EntityTag, IfMatch, Members, MergePatch, Page, PageQuery, PageRequest, Tagged, member,
};
use serde::Serialize;
use sqlx::{PgConnection, PgPool};
use thiserror::Error;
use time::OffsetDateTime;
use utoipa::ToSchema;
use uuid::Uuid;

use super::endpoints::{refuse_unknown, require_records};
use crate::access::Scope;
use crate::api::authenticated::Authenticated;
use crate::api::change::{Access, Changed, authorized, change, change_once};
use crate::api::idempotency::{IdempotencyKey, recorded};
use crate::api::path_id::{PathId, PathIds};
use crate::api::problem::{
    ApiError, CandidatesReadProblems, CandidatesWriteAssignedChangeProblems,
    CandidatesWriteChangeProblems, Code, JsonProblems, MergePatchProblems, Problem,
    ServiceProblems,
};
use crate::api::{Created, created};
use crate::database::Database;
use crate::id::{CandidateRecordId, GroupId, OrganizationId};
use crate::records::AuditRecord;
use crate::staff::assignments;
use crate::text::{TextError, bounded, composed};

/// The characters a group's name holds at most.
const MAX_NAME_CHARACTERS: usize = 200;

/// A group's name: 1 to 200 characters, none a control character.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct GroupName(String);

impl GroupName {
    /// The name's text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl FromStr for GroupName {
    type Err = TextError;

    fn from_str(name: &str) -> Result<Self, Self::Err> {
        bounded(&composed(name), MAX_NAME_CHARACTERS).map(Self)
    }
}

/// A group of candidate records, as the API writes it.
#[derive(Debug, Serialize, ToSchema)]
pub struct Group {
    /// Its identifier.
    pub id: GroupId,
    /// Its name, unique within the organisation.
    pub name: String,
    /// When it was created.
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
}

/// The columns of a group, as [`Group::from`] reads them.
type Row = (Uuid, String, OffsetDateTime);

/// The columns [`Row`] holds, in its order.
macro_rules! group_columns {
    () => {
        "group_id, name, created_at"
    };
}

impl From<Row> for Group {
    fn from((id, name, created_at): Row) -> Self {
        Self {
            id: GroupId::from(id),
            name,
            created_at,
        }
    }
}

/// The membership of a candidate record in a group.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Member {
    /// The group.
    pub group: GroupId,
    /// The candidate record.
    pub record: CandidateRecordId,
}

impl From<(Uuid, Uuid)> for Member {
    /// The member the columns `group_id` and `candidate_record_id` hold.
    fn from((group, record): (Uuid, Uuid)) -> Self {
        Self {
            group: GroupId::from(group),
            record: CandidateRecordId::from(record),
        }
    }
}

/// Creates the group `name` in the organisation `transaction` acts for.
///
/// # Errors
///
/// Refuses a name another group of the organisation has, and returns the
/// database's error.
pub async fn insert(
    transaction: &mut PgConnection,
    organization: OrganizationId,
    name: &GroupName,
) -> Result<Group, StorageError> {
    let mut created = insert_each(transaction, organization, &[name]).await?;
    created.pop().ok_or_else(|| sqlx::Error::RowNotFound.into())
}

/// Creates a group of each of `names` in the organisation `transaction`
/// acts for, in order of name, for the reason records are created in order
/// of reference ([`insert_each`](crate::candidates::insert_each)).
///
/// # Errors
///
/// As [`insert`], creating none.
pub async fn insert_each(
    transaction: &mut PgConnection,
    organization: OrganizationId,
    names: &[&GroupName],
) -> Result<Vec<Group>, StorageError> {
    let ids: Vec<Uuid> = names.iter().map(|_| GroupId::generate().uuid()).collect();
    let names: Vec<&str> = names.iter().map(|name| name.as_str()).collect();
    let rows: Vec<Row> = sqlx::query_as(concat!(
        "INSERT INTO candidate_groups (organization_id, group_id, name)
         SELECT $1, * FROM unnest($2::uuid[], $3::text[]) AS given (id, name)
         ORDER BY given.name
         RETURNING ",
        group_columns!()
    ))
    .bind(organization.uuid())
    .bind(&ids)
    .bind(&names)
    .fetch_all(transaction)
    .await?;
    Ok(rows.into_iter().map(Group::from).collect())
}

/// The group `group`, of the organisation `transaction` acts for, if it
/// has one.
///
/// # Errors
///
/// Returns the database's error.
pub async fn load(
    transaction: &mut PgConnection,
    group: GroupId,
) -> Result<Option<Group>, sqlx::Error> {
    let row: Option<Row> = sqlx::query_as(concat!(
        "SELECT ",
        group_columns!(),
        " FROM candidate_groups WHERE group_id = $1"
    ))
    .bind(group.uuid())
    .fetch_optional(transaction)
    .await?;
    Ok(row.map(Group::from))
}

/// As [`load`], the group locked until the transaction ends against a
/// change, a deletion, and a new member, which refers to it.
///
/// # Errors
///
/// Returns the database's error.
pub async fn lock(
    transaction: &mut PgConnection,
    group: GroupId,
) -> Result<Option<Group>, sqlx::Error> {
    let row: Option<Row> = sqlx::query_as(concat!(
        "SELECT ",
        group_columns!(),
        " FROM candidate_groups WHERE group_id = $1 FOR UPDATE"
    ))
    .bind(group.uuid())
    .fetch_optional(transaction)
    .await?;
    Ok(row.map(Group::from))
}

/// Whether the organisation `transaction` acts for has the group `group`,
/// which is then not deleted until the transaction ends, so that it may
/// add members.
///
/// # Errors
///
/// Returns the database's error.
pub async fn hold(transaction: &mut PgConnection, group: GroupId) -> Result<bool, sqlx::Error> {
    let held = sqlx::query("SELECT FROM candidate_groups WHERE group_id = $1 FOR KEY SHARE")
        .bind(group.uuid())
        .fetch_optional(transaction)
        .await?;
    Ok(held.is_some())
}

/// The groups of the organisation `transaction` acts for with one of
/// `names`, each kept and named so until the transaction ends, so that it
/// may add members.
///
/// # Errors
///
/// Returns the database's error.
pub async fn load_by_names(
    transaction: &mut PgConnection,
    names: &[&GroupName],
) -> Result<Vec<Group>, sqlx::Error> {
    let names: Vec<&str> = names.iter().map(|name| name.as_str()).collect();
    let rows: Vec<Row> = sqlx::query_as(concat!(
        "SELECT ",
        group_columns!(),
        " FROM candidate_groups WHERE name = ANY($1) ORDER BY group_id FOR KEY SHARE"
    ))
    .bind(&names)
    .fetch_all(transaction)
    .await?;
    Ok(rows.into_iter().map(Group::from).collect())
}

/// The rows of `page` of the groups of the organisation `transaction` acts
/// for, in order of identifier, one more than the page holds when another
/// follows.
///
/// # Errors
///
/// Returns the database's error.
pub async fn list(
    transaction: &mut PgConnection,
    page: PageRequest,
) -> Result<Vec<Group>, sqlx::Error> {
    let rows: Vec<Row> = sqlx::query_as(concat!(
        "SELECT ",
        group_columns!(),
        " FROM candidate_groups
         WHERE group_id > $1
         ORDER BY group_id LIMIT $2"
    ))
    .bind(page.after().unwrap_or_default())
    .bind(page.rows_to_fetch())
    .fetch_all(transaction)
    .await?;
    Ok(rows.into_iter().map(Group::from).collect())
}

/// Gives the group `group`, of the organisation `transaction` acts for,
/// `name`.
///
/// # Errors
///
/// Refuses a name another group of the organisation has, and returns the
/// database's error.
pub async fn update_name(
    transaction: &mut PgConnection,
    group: GroupId,
    name: &GroupName,
) -> Result<(), StorageError> {
    sqlx::query("UPDATE candidate_groups SET name = $2 WHERE group_id = $1")
        .bind(group.uuid())
        .bind(name.as_str())
        .execute(transaction)
        .await?;
    Ok(())
}

/// Deletes the group `group`, of the organisation `transaction` acts for,
/// with its memberships; the candidate records stay.
///
/// # Errors
///
/// Returns the database's error.
pub async fn delete(transaction: &mut PgConnection, group: GroupId) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM candidate_groups WHERE group_id = $1")
        .bind(group.uuid())
        .execute(transaction)
        .await?;
    Ok(())
}

/// Makes each of `members` one, of groups of the organisation
/// `organization`, which `transaction` acts for, and returns each that was
/// not already. They are inserted in one order, for the reason records are
/// ([`insert_each`](crate::candidates::insert_each)).
///
/// # Errors
///
/// Returns the database's error.
pub async fn insert_members(
    transaction: &mut PgConnection,
    organization: OrganizationId,
    members: &[Member],
) -> Result<Vec<Member>, sqlx::Error> {
    let (groups, records) = columns(members);
    let added: Vec<(Uuid, Uuid)> = sqlx::query_as(
        "INSERT INTO group_members (organization_id, group_id, candidate_record_id)
         SELECT $1, * FROM unnest($2::uuid[], $3::uuid[]) AS given (id, record)
         ORDER BY given.id, given.record
         ON CONFLICT DO NOTHING
         RETURNING group_id, candidate_record_id",
    )
    .bind(organization.uuid())
    .bind(&groups)
    .bind(&records)
    .fetch_all(transaction)
    .await?;
    Ok(added.into_iter().map(Member::from).collect())
}

/// The members of `group`, of the organisation `transaction` acts for.
///
/// # Errors
///
/// Returns the database's error.
pub async fn list_members(
    transaction: &mut PgConnection,
    group: GroupId,
) -> Result<Vec<CandidateRecordId>, sqlx::Error> {
    let members: Vec<Uuid> = sqlx::query_scalar(
        "SELECT candidate_record_id FROM group_members WHERE group_id = $1
         ORDER BY candidate_record_id",
    )
    .bind(group.uuid())
    .fetch_all(transaction)
    .await?;
    Ok(members.into_iter().map(CandidateRecordId::from).collect())
}

/// The memberships of `records`, of the organisation `transaction` acts
/// for, in any group.
///
/// # Errors
///
/// Returns the database's error.
pub async fn list_memberships(
    transaction: &mut PgConnection,
    records: &[CandidateRecordId],
) -> Result<Vec<Member>, sqlx::Error> {
    let records: Vec<Uuid> = records.iter().map(|record| record.uuid()).collect();
    let rows: Vec<(Uuid, Uuid)> = sqlx::query_as(
        "SELECT group_id, candidate_record_id FROM group_members
         WHERE candidate_record_id = ANY($1)",
    )
    .bind(&records)
    .fetch_all(transaction)
    .await?;
    Ok(rows.into_iter().map(Member::from).collect())
}

/// Removes each of `members` from its group, of the organisation
/// `transaction` acts for, and returns each that was one.
///
/// # Errors
///
/// Returns the database's error.
pub async fn delete_members(
    transaction: &mut PgConnection,
    members: &[Member],
) -> Result<Vec<Member>, sqlx::Error> {
    let (groups, records) = columns(members);
    let deleted: Vec<(Uuid, Uuid)> = sqlx::query_as(
        "DELETE FROM group_members
         WHERE (group_id, candidate_record_id) IN (SELECT * FROM unnest($1::uuid[], $2::uuid[]))
         RETURNING group_id, candidate_record_id",
    )
    .bind(&groups)
    .bind(&records)
    .fetch_all(transaction)
    .await?;
    Ok(deleted.into_iter().map(Member::from).collect())
}

/// A group that cannot be created or changed.
#[derive(Debug, Error)]
pub enum StorageError {
    /// Another group of the organisation has the name.
    #[error("another group of the organisation has the name")]
    NameInUse,
    /// The database failed.
    #[error("the group cannot be stored")]
    Database(#[source] sqlx::Error),
}

impl From<sqlx::Error> for StorageError {
    fn from(error: sqlx::Error) -> Self {
        match &error {
            sqlx::Error::Database(database)
                if database.constraint() == Some("candidate_groups_name") =>
            {
                StorageError::NameInUse
            }
            _ => StorageError::Database(error),
        }
    }
}

/// The group and the candidate record of each of `members`, each in a list
/// of its own, as a statement takes them.
fn columns(members: &[Member]) -> (Vec<Uuid>, Vec<Uuid>) {
    members
        .iter()
        .map(|member| (member.group.uuid(), member.record.uuid()))
        .unzip()
}

/// The candidate records one request adds to a group at most.
const MAX_MEMBERS_ADDED: usize = 1_000;

/// A request to create a group.
#[derive(Debug, ToSchema)]
pub(crate) struct CreateGroup {
    /// The group's name, of 1 to 200 characters, unique within the
    /// organisation.
    #[schema(value_type = String, min_length = 1, max_length = 200)]
    name: GroupName,
}

impl CreateGroup {
    /// The request `members` hold.
    fn read(mut members: Members<ApiError>) -> Result<Self, ApiError> {
        let name = members.required("name", member::parsed);
        members.finish(name).map(|name| Self { name })
    }
}

/// A change to a group, as a JSON merge patch.
#[derive(Debug, ToSchema)]
pub(crate) struct UpdateGroup {
    /// The group's name, of 1 to 200 characters, unique within the
    /// organisation; kept when omitted.
    #[schema(value_type = Option<String>, nullable = false, required = false, min_length = 1, max_length = 200)]
    name: Option<GroupName>,
}

impl UpdateGroup {
    /// The change `members` hold.
    fn read(MergePatch(mut members): MergePatch<ApiError>) -> Result<Self, ApiError> {
        let name = members.optional("name", member::parsed);
        members.finish(Some(Self { name }))
    }
}

#[utoipa::path(
    post,
    path = "/groups",
    operation_id = "create_group",
    tag = "candidates",
    summary = "Create a group",
    description = "Creates a group of candidate records, with no member.",
    params(IdempotencyKey),
    request_body(content = CreateGroup, content_type = "application/json"),
    responses(
        (status = 201, description = "The group", body = Group, headers(("Location" = String, description = "The path of the group"))),
        (status = 400, description = "The body is not JSON: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        CandidatesWriteChangeProblems,
        (status = 409, description = "Another group of the organisation has the name: `group_name_in_use`", body = Problem, content_type = "application/problem+json"),
        JsonProblems,
        (status = 422, description = "The name is missing, of a length outside its bounds, or holds a control character, or the idempotency key is not one: `invalid_request`; or the idempotency key was used for another request: `idempotency_key_reused`", body = Problem, content_type = "application/problem+json"),
        ServiceProblems,
    ),
    security(("staff_session" = ["candidates:write"]), ("platform_credential" = ["candidates:write"])),
)]
pub(crate) async fn create(
    State(database): State<Database>,
    authenticated: Authenticated,
    key: IdempotencyKey,
    members: Members<ApiError>,
) -> Result<Created<Group>, ApiError> {
    let once = key.of(members.fingerprint("create group", &[]));
    let request = CreateGroup::read(members)?;
    let organization = authenticated.organization();
    change_once(
        &database,
        organization,
        authenticated.actor(),
        Access::Scope(Scope::CandidatesWrite),
        &once,
        async |transaction| {
            let group = insert(transaction, organization, &request.name).await?;
            let record = AuditRecord::new("group.create", &group.id);
            Ok((
                group.id.to_string(),
                Changed::recorded((StatusCode::CREATED, Json(group)), record),
            ))
        },
        async |transaction, group| {
            let group = found(transaction, recorded(&group)?).await?;
            Ok((StatusCode::CREATED, Json(group)))
        },
    )
    .await
    .map(|(_, Json(value))| created(format!("/v1/groups/{}", value.id), value))
}

#[utoipa::path(
    get,
    path = "/groups/{group}",
    operation_id = "get_group",
    tag = "candidates",
    summary = "Retrieve a group",
    params(("group" = GroupId, Path, description = "The group")),
    responses(
        (status = 200, description = "The group", body = Group, headers(
            ("ETag" = String, description = "The entity tag of what a change of the group changes"),
        )),
        (status = 400, description = "The path cannot be decoded: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        CandidatesReadProblems,
        (status = 404, description = "No group of the organisation has the identifier, or it names another type: `not_found`", body = Problem, content_type = "application/problem+json"),
        ServiceProblems,
    ),
    security(("staff_session" = ["candidates:read"]), ("platform_credential" = ["candidates:read"])),
)]
pub(crate) async fn get(
    State(pool): State<PgPool>,
    authenticated: Authenticated,
    PathId(group): PathId<GroupId>,
) -> Result<Tagged<Group>, ApiError> {
    let organization = authenticated.organization();
    let (mut transaction, _) = authorized(
        &pool,
        organization,
        authenticated.actor(),
        Scope::CandidatesRead,
    )
    .await?;
    let group = found(&mut transaction, group).await?;
    transaction.commit().await?;
    Ok(Tagged::of::<UpdateGroup>(group))
}

#[utoipa::path(
    patch,
    path = "/groups/{group}",
    operation_id = "update_group",
    tag = "candidates",
    summary = "Rename a group",
    description = "Gives a group another name. Its members stay; an import that still names the earlier one creates a \
                   group of that name.",
    params(("group" = GroupId, Path, description = "The group"), IfMatch),
    request_body(content = UpdateGroup, content_type = "application/merge-patch+json"),
    responses(
        (status = 200, description = "The group, changed", body = Group, headers(
            ("ETag" = String, description = "The entity tag of what a change of the group changes"),
        )),
        (status = 400, description = "The path or the body cannot be decoded: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        CandidatesWriteChangeProblems,
        (status = 404, description = "No group of the organisation has the identifier, or it names another type: `not_found`", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "Another group of the organisation has the name: `group_name_in_use`", body = Problem, content_type = "application/problem+json"),
        MergePatchProblems,
        (status = 422, description = "A member is unknown, or the name is of a length outside its bounds or holds a control character: `invalid_request`", body = Problem, content_type = "application/problem+json"),
        ServiceProblems,
    ),
    security(("staff_session" = ["candidates:write"]), ("platform_credential" = ["candidates:write"])),
)]
pub(crate) async fn update(
    State(database): State<Database>,
    authenticated: Authenticated,
    named: Result<PathId<GroupId>, ApiError>,
    if_match: IfMatch,
    patch: MergePatch<ApiError>,
) -> Result<Tagged<Group>, ApiError> {
    let PathId(group) = named?;
    let request = UpdateGroup::read(patch)?;
    change(
        &database,
        authenticated.organization(),
        authenticated.actor(),
        Access::Scope(Scope::CandidatesWrite),
        async |transaction| {
            let mut held = lock(transaction, group)
                .await?
                .ok_or_else(|| not_found(group))?;
            if_match.check(&EntityTag::of::<UpdateGroup>(&held))?;
            let renamed = request
                .name
                .as_ref()
                .filter(|name| name.as_str() != held.name);
            if let Some(name) = renamed {
                update_name(transaction, group, name).await?;
                name.as_str().clone_into(&mut held.name);
            }
            Ok(Changed::recorded_if(
                renamed.is_some(),
                Tagged::of::<UpdateGroup>(held),
                AuditRecord::new("group.update", &group),
            ))
        },
    )
    .await
}

#[utoipa::path(
    delete,
    path = "/groups/{group}",
    operation_id = "delete_group",
    tag = "candidates",
    summary = "Delete a group",
    description = "Deletes a group. The candidate records that were its members stay, in their other groups too, and \
                   so does every entry made from the group. In an examination with rooms, an invigilator or a \
                   coordinator who is not an administrator deletes only a group whose every member their assignments \
                   cover.",
    params(("group" = GroupId, Path, description = "The group")),
    responses(
        (status = 204, description = "The group is deleted"),
        (status = 400, description = "The path cannot be decoded: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        CandidatesWriteAssignedChangeProblems,
        (status = 404, description = "No group of the organisation has the identifier, or it names another type: `not_found`", body = Problem, content_type = "application/problem+json"),
        ServiceProblems,
    ),
    security(("staff_session" = ["candidates:write"]), ("platform_credential" = ["candidates:write"])),
)]
pub(crate) async fn delete_group(
    State(database): State<Database>,
    authenticated: Authenticated,
    PathId(group): PathId<GroupId>,
) -> Result<StatusCode, ApiError> {
    let actor = authenticated.actor();
    change(
        &database,
        authenticated.organization(),
        actor,
        Access::Scope(Scope::CandidatesWrite),
        async |transaction| {
            lock(transaction, group)
                .await?
                .ok_or_else(|| not_found(group))?;
            // The members of others are read only for whom they may refuse.
            if assignments::bound_staff_member(transaction, actor)
                .await?
                .is_some()
            {
                let members = list_members(transaction, group).await?;
                require_records(transaction, actor, &members).await?;
            }
            delete(transaction, group).await?;
            Ok(Changed::recorded(
                StatusCode::NO_CONTENT,
                AuditRecord::new("group.delete", &group),
            ))
        },
    )
    .await
}

#[utoipa::path(
    get,
    path = "/groups",
    operation_id = "list_groups",
    tag = "candidates",
    summary = "List groups",
    description = "The organisation's groups, oldest first, a page at a time.",
    params(PageQuery),
    responses(
        (status = 200, description = "A page of groups", body = Page<Group>),
        (status = 400, description = "The query cannot be decoded: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        CandidatesReadProblems,
        (status = 422, description = "The limit or the cursor is invalid: `invalid_request`", body = Problem, content_type = "application/problem+json"),
        ServiceProblems,
    ),
    security(("staff_session" = ["candidates:read"]), ("platform_credential" = ["candidates:read"])),
)]
pub(crate) async fn list_groups(
    State(pool): State<PgPool>,
    authenticated: Authenticated,
    page: Result<Query<PageQuery>, QueryRejection>,
) -> Result<Json<Page<Group>>, ApiError> {
    let page = page?.0.validate()?;
    let organization = authenticated.organization();
    let (mut transaction, _) = authorized(
        &pool,
        organization,
        authenticated.actor(),
        Scope::CandidatesRead,
    )
    .await?;
    let rows = list(&mut transaction, page).await?;
    transaction.commit().await?;
    let page = page.page(rows, |group| group.id.uuid().as_u128());
    Ok(Json(page))
}

/// A request to add candidate records to a group.
#[derive(Debug, ToSchema)]
pub(crate) struct AddMembers {
    /// The candidate records, 1 to 1,000; a member already stays one.
    #[schema(value_type = Vec<CandidateRecordId>, min_items = 1, max_items = 1000)]
    candidate_records: Vec<CandidateRecordId>,
}

impl AddMembers {
    /// The request `members` hold.
    fn read(mut members: Members<ApiError>) -> Result<Self, ApiError> {
        let records = members.required_list(
            "candidate_records",
            1..=MAX_MEMBERS_ADDED,
            member::identifier,
        );
        members
            .finish(records)
            .map(|candidate_records| Self { candidate_records })
    }
}

/// The candidate records one request made members of a group.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct AddedMembers {
    /// Each candidate record that was not a member, which now is; a repeat
    /// of the request adds none.
    added: Vec<CandidateRecordId>,
}

#[utoipa::path(
    post,
    path = "/groups/{group}/members",
    operation_id = "add_group_members",
    tag = "candidates",
    summary = "Add members to a group",
    description = "Makes candidate records members of the group; a record that is a member already stays one, so \
                   that a repeat of the request changes nothing.",
    params(("group" = GroupId, Path, description = "The group")),
    request_body(content = AddMembers, content_type = "application/json"),
    responses(
        (status = 200, description = "The candidate records the request made members", body = AddedMembers),
        (status = 400, description = "The path or the body cannot be decoded: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        CandidatesWriteAssignedChangeProblems,
        (status = 404, description = "No group of the organisation has the identifier, or it names another type: `not_found`", body = Problem, content_type = "application/problem+json"),
        JsonProblems,
        (status = 422, description = "The candidate records are missing, too many, or name a record the organisation does not hold: `invalid_request`", body = Problem, content_type = "application/problem+json"),
        ServiceProblems,
    ),
    security(("staff_session" = ["candidates:write"]), ("platform_credential" = ["candidates:write"])),
)]
pub(crate) async fn add_members(
    State(database): State<Database>,
    authenticated: Authenticated,
    named: Result<PathId<GroupId>, ApiError>,
    members: Members<ApiError>,
) -> Result<Json<AddedMembers>, ApiError> {
    let PathId(group) = named?;
    let records = AddMembers::read(members)?.candidate_records;
    let organization = authenticated.organization();
    let actor = authenticated.actor();
    change(
        &database,
        organization,
        actor,
        Access::Scope(Scope::CandidatesWrite),
        async |transaction| {
            if !hold(transaction, group).await? {
                return Err(not_found(group));
            }
            refuse_unknown(transaction, "candidate_records", &records).await?;
            require_records(transaction, actor, &records).await?;
            let members: Vec<Member> = records
                .iter()
                .map(|&record| Member { group, record })
                .collect();
            let added: Vec<CandidateRecordId> = insert_members(transaction, organization, &members)
                .await?
                .into_iter()
                .map(|member| member.record)
                .collect();
            if added.is_empty() {
                return Ok(Changed::unchanged(Json(AddedMembers { added })));
            }
            Ok(Changed::recorded(
                Json(AddedMembers { added }),
                AuditRecord::new("group.add_members", &group),
            ))
        },
    )
    .await
}

#[utoipa::path(
    delete,
    path = "/groups/{group}/members/{record}",
    operation_id = "remove_group_member",
    tag = "candidates",
    summary = "Remove a member from a group",
    params(
        ("group" = GroupId, Path, description = "The group"),
        ("record" = CandidateRecordId, Path, description = "The candidate record"),
    ),
    responses(
        (status = 204, description = "The candidate record is no member of the group"),
        (status = 400, description = "The path cannot be decoded: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        CandidatesWriteAssignedChangeProblems,
        (status = 404, description = "No group of the organisation has the identifier, the candidate record is no member of it, or an identifier names another type: `not_found`", body = Problem, content_type = "application/problem+json"),
        ServiceProblems,
    ),
    security(("staff_session" = ["candidates:write"]), ("platform_credential" = ["candidates:write"])),
)]
pub(crate) async fn remove_member(
    State(database): State<Database>,
    authenticated: Authenticated,
    PathIds(group, record): PathIds<GroupId, CandidateRecordId>,
) -> Result<StatusCode, ApiError> {
    let actor = authenticated.actor();
    change(
        &database,
        authenticated.organization(),
        actor,
        Access::Scope(Scope::CandidatesWrite),
        async |transaction| {
            found(transaction, group).await?;
            let removed = delete_members(transaction, &[Member { group, record }]).await?;
            if removed.is_empty() {
                return Err(ApiError::not_found(format!(
                    "the candidate record {record} is no member of {group}"
                )));
            }
            require_records(transaction, actor, &[record]).await?;
            Ok(Changed::recorded(
                StatusCode::NO_CONTENT,
                AuditRecord::new("group.remove_members", &group),
            ))
        },
    )
    .await
}

impl From<StorageError> for ApiError {
    fn from(error: StorageError) -> Self {
        match error {
            StorageError::NameInUse => Self::new(Code::GroupNameInUse, error.to_string()),
            StorageError::Database(error) => error.into(),
        }
    }
}

/// The group `group` of the organisation `transaction` acts for; 404 when
/// it has no such group.
async fn found(transaction: &mut PgConnection, group: GroupId) -> Result<Group, ApiError> {
    load(transaction, group)
        .await?
        .ok_or_else(|| not_found(group))
}

/// The answer to a request for `group`, which the organisation has not.
fn not_found(group: GroupId) -> ApiError {
    ApiError::not_found(format!("no group is {group}"))
}
