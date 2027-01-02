//! The publication of an examination, which has the kernel create its delivery
//! and gives each entry an access code and a number. Each request for a
//! delivery is stored from before it is made until the examination names the
//! delivery. One whose answer was lost, or whose draft was changed meanwhile,
//! leaves a delivery no examination names, which has no attempt; it bears the
//! examination's identifier as its title, by which the queue's worker, as work
//! of the kind [`Kind::Publications`], finds and deletes it. The module owns
//! the table `publications`.

use std::collections::HashMap;

use axum::Json;
use axum::extract::State;
use provatia_api::{IfMatch, InvalidField, Members, RequestError, fingerprint};
use provatia_kernel_client::{
    CatEngineCredentials, Client, ContentDescription, CreateDelivery, DeliveryId, DescribedItem,
    ProblemCode, ReviewPolicy, SafeExamBrowser,
};
use provatia_service::sealing::SealingKeys;
use serde::Serialize;
use sqlx::PgConnection;
use time::OffsetDateTime;
use utoipa::ToSchema;

use super::changes::entity_tag;
use super::endpoints::{ExaminationView, closed, current, current_in, found, unknown, viewed};
use super::entries::{self, EntryQuery, EntrySettings};
use super::offered_test::{soon, unread_version};
use super::part_schedule::ScheduledPart;
use super::{
    Examination, ExaminationState, access_codes, entry_numbers, held, needs, shared_items,
};
use crate::access::Scope;
use crate::api::authenticated::Authenticated;
use crate::api::change::{Access, Changed, act_once, authorized};
use crate::api::idempotency::IdempotencyKey;
use crate::api::kernel;
use crate::api::path_id::PathId;
use crate::api::problem::{ApiError, Code, KernelProblems, ROOMS_NOT_ASSIGNED};
use crate::cohort_scoring::ability_items::list_unfit;
use crate::cohort_scoring::settings as cohort_settings;
use crate::content::cat_engines::EngineCredentials;
use crate::database::organization_transaction;
use crate::id::{EntryId, ExaminationId, OrganizationId, PublicationId, TestId};
use crate::kernel::{Tenant, TenantError, deliveries_titled, unless_empty};
use crate::marking::outcome_values::is_markable;
use crate::queue::{self, Kind};
use crate::records::AuditRecord;
use crate::records::event_type::EventType;
use crate::results::corrected_content::{NotTakenOver, list_not_taken_over};
use crate::safe_exam_browser::{self, configuration::Configuration, quit_passwords};
use crate::staff::assignments;
use crate::state::ApiState;

/// How long after a publication was asked of the kernel a delivery no
/// examination names is deleted: an hour more than the 24 hours for which a
/// repeat of the request, under its idempotency key, is answered with that
/// delivery. Chosen, not measured.
pub(crate) const REPEATABLE: time::Duration = time::Duration::hours(25);

/// Records that the kernel is asked for the delivery of `test` for
/// `examination`, of the organisation `organization`, which `transaction`
/// acts for.
///
/// # Errors
///
/// Returns the database's error.
pub async fn insert(
    transaction: &mut PgConnection,
    organization: OrganizationId,
    examination: ExaminationId,
    test: TestId,
) -> Result<PublicationId, sqlx::Error> {
    let id = PublicationId::generate();
    let due_at = sqlx::query_scalar(
        "INSERT INTO publications
           (organization_id, publication_id, examination_id, test_id, due_at)
         VALUES ($1, $2, $3, $4, now() + make_interval(secs => $5))
         RETURNING due_at",
    )
    .bind(organization)
    .bind(id)
    .bind(examination)
    .bind(test.to_string())
    .bind(REPEATABLE.as_seconds_f64())
    .fetch_one(&mut *transaction)
    .await?;
    queue::insert(transaction, Kind::Publications, due_at).await?;
    Ok(id)
}

/// When the first of the publications of the organisation `transaction` acts
/// for is to be settled, or `None` when it has none.
pub(crate) async fn load_due(
    transaction: &mut PgConnection,
) -> Result<Option<OffsetDateTime>, sqlx::Error> {
    sqlx::query_scalar("SELECT min(due_at) FROM publications")
        .fetch_one(transaction)
        .await
}

/// Deletes the publication `publication`, for which the kernel holds no
/// delivery that is not the examination's.
pub(crate) async fn delete(
    transaction: &mut PgConnection,
    publication: PublicationId,
) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM publications WHERE publication_id = $1")
        .bind(publication)
        .execute(transaction)
        .await?;
    Ok(())
}

/// Deletes what each publication of `tenant` asked for [`REPEATABLE`] ago or
/// earlier left in the kernel.
///
/// # Errors
///
/// As [`Tenant::each`].
pub async fn remove_due(tenant: &Tenant) -> Result<(), TenantError> {
    let due: Vec<(ExaminationId, TestId)> = tenant
        .read(async |transaction| {
            sqlx::query_as(
                "SELECT DISTINCT examination_id, test_id FROM publications WHERE due_at <= now()",
            )
            .fetch_all(transaction)
            .await
        })
        .await?;
    let named = |(examination, _): &(ExaminationId, TestId)| examination.to_string();
    tenant.each(Kind::Publications, due, named, remove).await
}

/// Deletes the deliveries of `test` created for `examination` that it does not
/// name, and its publications asked for [`REPEATABLE`] ago or earlier, unless
/// one was asked for since, whose delivery may be among them. The deliveries
/// are listed before the publications are read: the publication of each is
/// recorded before the kernel creates it, and goes only once the examination
/// names it.
async fn remove(
    tenant: &Tenant,
    &(examination, test): &(ExaminationId, TestId),
) -> Result<(), TenantError> {
    let client = tenant.client().await?;
    let of_test = provatia_kernel_client::TestId::from(test.to_string());
    let deliveries = deliveries_titled(client, &of_test, &examination.to_string()).await?;
    let mut transaction = tenant.begin().await?;
    let asked_since: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT FROM publications
                        WHERE examination_id = $1 AND test_id = $2 AND due_at > now())",
    )
    .bind(examination)
    .bind(test.to_string())
    .fetch_one(&mut *transaction)
    .await?;
    let named = super::load(&mut transaction, examination)
        .await?
        .and_then(|examination| examination.delivery);
    transaction.commit().await?;
    if asked_since {
        return Ok(());
    }
    for delivery in deliveries {
        if named.as_ref() == Some(&delivery.id) {
            continue;
        }
        match client.delete_delivery(&delivery.id).await {
            Ok(()) => {}
            Err(error) if error.is_refused_with(&ProblemCode::NotFound) => {}
            Err(error) => return Err(error.into()),
        }
    }
    let mut transaction = tenant.begin().await?;
    sqlx::query(
        "DELETE FROM publications
         WHERE examination_id = $1 AND test_id = $2 AND due_at <= now()",
    )
    .bind(examination)
    .bind(test.to_string())
    .execute(&mut *transaction)
    .await?;
    transaction.commit().await?;
    Ok(())
}

/// A request to publish an examination.
#[derive(Debug, Default, ToSchema)]
struct PublishExamination {
    /// The credentials of each CAT engine the test's adaptive sections
    /// reference, which are passed to the kernel and kept nowhere else;
    /// none for a test without adaptive sections.
    #[schema(required = false, max_items = 16)]
    cat_engine_credentials: Vec<EngineCredentials>,
}

impl PublishExamination {
    /// The request `members` hold, or one without a body.
    fn read(members: Option<Members<ApiError>>) -> Result<Self, ApiError> {
        let Some(mut members) = members else {
            return Ok(Self::default());
        };
        let cat_engine_credentials = EngineCredentials::read(&mut members);
        members.finish(Some(Self {
            cat_engine_credentials,
        }))
    }
}

impl Examination {
    /// The request that creates this examination's delivery, titled with its
    /// identifier, with the keys of `configuration`, its configuration of Safe
    /// Exam Browser, and the `credentials` of its CAT engines.
    fn delivery_request(
        &self,
        configuration: Option<&Configuration>,
        credentials: &[CatEngineCredentials],
    ) -> CreateDelivery {
        let settings = &self.settings;
        let test_version =
            u32::try_from(settings.test_version).expect("a test version is positive");
        CreateDelivery {
            title: Some(self.id.to_string()),
            review_policy: Some(ReviewPolicy::None),
            ends_at: settings.window.ends_at(),
            end_waits_for_answers: Some(settings.end_waits_for_answers),
            time_warning_minutes: Some(settings.time_warning_minutes.unsigned_abs()),
            break_seconds: settings
                .break_minutes
                .map(|minutes| 60 * minutes.unsigned_abs()),
            safe_exam_browser: configuration.map(|configuration| SafeExamBrowser {
                config_key: configuration.config_key(),
                browser_exam_keys: settings.browser_exam_keys.clone(),
            }),
            part_schedule: unless_empty(
                settings.part_schedule.iter().map(ScheduledPart::delivered),
            ),
            cat_engine_credentials: unless_empty(credentials.iter().cloned()),
            ..CreateDelivery::of(&settings.test.to_string().into(), test_version)
        }
    }
}

/// The idempotency key of `request`, the creation of the delivery of
/// `examination`: its identifier and a digest of the request, keyed by
/// `key`, since it may hold a CAT engine's secret. A publication repeated
/// after a failure creates the delivery once, and one repeated after the
/// draft or the credentials changed creates another.
fn delivery_key(key: &SealingKeys, examination: ExaminationId, request: &CreateDelivery) -> String {
    let body = serde_json::to_vec(request).expect("a request to the kernel is written as JSON");
    let digest = key.digest(&[b"delivery".as_slice(), &body].concat());
    format!("{examination}-{}", base16ct::lower::encode_string(&digest))
}

/// The quit password of `draft`, of `organization`, which `transaction`
/// acts for, where it is taken in Safe Exam Browser.
async fn quit_password(
    transaction: &mut PgConnection,
    state: &ApiState,
    organization: OrganizationId,
    draft: &Examination,
) -> Result<Option<String>, ApiError> {
    if !draft.settings.safe_exam_browser {
        return Ok(None);
    }
    let of = (organization, draft.id);
    quit_passwords::held(transaction, &state.secret_keys, of)
        .await
        .map(Some)
}

/// The configuration of `draft`, whose test `described` describes, where it
/// is taken in Safe Exam Browser and so has a quit `password`. Refuses to
/// publish it with another than the one its Browser Exam Keys were computed
/// from, with which every browser would compute others
/// (`specs/platform/safe-exam-browser` "Configuration of the keys").
fn configuration_of_keys(
    state: &ApiState,
    draft: &Examination,
    described: &ContentDescription,
    password: Option<&str>,
) -> Result<Option<Configuration>, ApiError> {
    let Some(password) = password else {
        return Ok(None);
    };
    let configuration = safe_exam_browser::configuration_of(state, draft, described, password);
    if draft.keys_config_key.as_ref() == Some(&configuration.config_key()) {
        return Ok(Some(configuration));
    }
    Err(RequestError::Invalid(vec![InvalidField::new(
        "/browser_exam_keys",
        "were not computed from the configuration the examination has: download it again, and \
         list the keys that the browsers compute from it",
    )])
    .into())
}

/// The refusal of a publication of `examination` whose delivery is not the
/// one the draft now asks for.
fn changed_meanwhile(examination: ExaminationId) -> ApiError {
    ApiError::new(
        Code::ExaminationChanged,
        format!(
            "the examination {examination} was changed while its publication waited for the \
             kernel, so it is still a draft"
        ),
    )
}

/// A published examination, and what it does not present as it was corrected.
#[derive(Debug, Serialize, ToSchema)]
pub(crate) struct PublishedExamination {
    /// The examination.
    #[serde(flatten)]
    examination: ExaminationView,
    /// What was corrected, or annulled in another examination, and is not in
    /// force in this one, as `GET /v1/examinations/{examination}/release` names
    /// it before a release: its candidates are presented and scored by the
    /// version before. Absent where the kernel does not say so within 1 second.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    corrected_content: Option<Vec<NotTakenOver>>,
}

#[utoipa::path(
    post,
    path = "/examinations/{examination}/publication",
    operation_id = "publish_examination",
    tag = "examinations",
    summary = "Publish an examination",
    description = "Creates the examination's delivery in the kernel, with the review policy `none` and the \
                   examination's `ends_at`, and gives each entry an access code. For a test with adaptive sections, \
                   the request carries the credentials of its CAT engines; for any other it may send no body. A \
                   published examination is answered as it is; a request repeated after a failure creates the \
                   delivery once. It is published also where a question of it was corrected, or annulled in \
                   another examination, which the answer then names. With `If-Match`, it is published only as its \
                   client read it. In an examination with rooms, an \
                   invigilator or a coordinator who is not an administrator publishes it only with an \
                   assignment to the whole of it.",
    params(
        ("examination" = ExaminationId, Path, description = "The examination"),
        IdempotencyKey,
        ("If-Match" = Option<String>, Header, nullable = false, description = "The `ETag` of the examination as the client read it; without it, the examination is published as it is"),
    ),
    request_body(content = Option<PublishExamination>, content_type = "application/json"),
    responses(
        (status = 200, description = "The examination, published", body = PublishedExamination),
        (status = 403, description = ROOMS_NOT_ASSIGNED),
        (status = 409, description = "The examination is closed: `examination_closed`; its `closes_at` has passed: `admission_closed`; or it was changed while the kernel was asked for its delivery: `examination_changed`"),
        (status = 422, description = "The examination has more than 999,999 entries: `too_many_entries`; it is taken in Safe Exam Browser and lists no Browser Exam Key, or lists those of another configuration than its own, named as `/browser_exam_keys`: `invalid_request`; its test uses a feature the kernel does not deliver: `content_not_deliverable`; the item bank lacks its test version, named as `/test_version`, an item of it declares an outcome that no mark can score, named as `/test`, an outcome of the test is scored outside it and by no cohort score, named as `/cohort_scores`, a question does not fit an ability the examination states, named as `/cohort_scores/0`, the body is invalid or lacks the credentials of a CAT engine, or the examination's context values or an entry's context values or additional seconds name what its test does not hold, as `/entries/{entry}/additional_seconds/P3`: `invalid_request`; a CAT engine is at an address the kernel does not call: `cat_engine_refused`; its item pool differs from the section's: `item_pool_mismatch`"),
        (status = 502, description = "A CAT engine could not be reached, or did not accept a call; the request may be repeated: `cat_engine_failed`"),
        KernelProblems,
    ),
    security(("staff_session" = ["examinations:write"]), ("platform_credential" = ["examinations:write"])),
)]
pub(crate) async fn publish(
    State(state): State<ApiState>,
    authenticated: Authenticated,
    key: IdempotencyKey,
    named: Result<PathId<ExaminationId>, ApiError>,
    if_match: IfMatch,
    members: Option<Members<ApiError>>,
) -> Result<Json<PublishedExamination>, ApiError> {
    let of = (named?.0, if_match.given());
    let examination = of.0;
    let organization = authenticated.organization();
    let actor = authenticated.actor();
    let Json(published) = carry_out(&state, &authenticated, key, of, members).await?;
    let scope = Scope::ExaminationsWrite;
    let (mut transaction, held) = authorized(state.pool(), organization, actor, scope).await?;
    let found = found(&mut transaction, examination).await?;
    transaction.commit().await?;
    let reading = state.clone();
    let read = Box::pin(async move { list_not_taken_over(&reading, organization, &found).await });
    let mut corrected_content = soon(&state, read).await;
    if !held.contains(&Scope::ContentRead) {
        corrected_content = corrected_content.map(|listed| {
            let untitled = listed.into_iter().map(|one| one.without_content(false));
            untitled.collect()
        });
    }
    Ok(Json(PublishedExamination {
        examination: published,
        corrected_content,
    }))
}

/// Refuses `examination` where it is not, or was not as a draft, as the `read`
/// of its client names it.
fn refuse_changed(examination: &Examination, read: Option<&IfMatch>) -> Result<(), RequestError> {
    let mut draft = examination.clone();
    draft.state = ExaminationState::Draft;
    read.map_or(Ok(()), |read| read.check(&entity_tag(&draft)))
}

/// Publishes `examination`, as `read` names it if given, as `authenticated`
/// asks with `key` and `members`, and returns it as it is then.
async fn carry_out(
    state: &ApiState,
    authenticated: &Authenticated,
    key: IdempotencyKey,
    (examination, read): (ExaminationId, Option<IfMatch>),
    members: Option<Members<ApiError>>,
) -> Result<Json<ExaminationView>, ApiError> {
    let organization = authenticated.organization();
    let actor = authenticated.actor();
    let named = examination.uuid();
    let request_digest = match &members {
        Some(members) => members.fingerprint("publish examination", &[named.as_bytes()]),
        None => fingerprint("publish examination", &[named.as_bytes()]),
    };
    // The digest is keyed, since the body may hold a CAT engine's secret.
    let once = key.of_either(state.secret_keys.digests(&request_digest));
    let credentials: Vec<CatEngineCredentials> = PublishExamination::read(members)?
        .cat_engine_credentials
        .into_iter()
        .map(Into::into)
        .collect();
    assignments::authorize_whole(
        state.pool(),
        organization,
        actor,
        Scope::ExaminationsWrite,
        examination,
    )
    .await?;
    if once.earlier(state.pool(), organization).await?.is_some() {
        return current(state.pool(), organization, examination).await;
    }
    let mut transaction = organization_transaction(state.pool(), organization).await?;
    let draft = found(&mut transaction, examination).await?;
    refuse_changed(&draft, read.as_ref())?;
    if draft.state == ExaminationState::Published {
        return Ok(Json(viewed(&mut transaction, draft).await?));
    }
    refuse_unpublishable(&draft)?;
    let settings = entries::list_settings(&mut transaction, examination).await?;
    let client = kernel::client_in(state, &mut transaction, organization).await?;
    let password = quit_password(&mut transaction, state, organization, &draft).await?;
    transaction.commit().await?;
    let described = refuse_unfit(&client, &draft, &settings).await?;
    let configuration = configuration_of_keys(state, &draft, &described, password.as_deref())?;
    let mut transaction = organization_transaction(state.pool(), organization).await?;
    let test = draft.settings.test;
    let publication = insert(&mut transaction, organization, examination, test).await?;
    transaction.commit().await?;
    let request = draft.delivery_request(configuration.as_ref(), &credentials);
    let key_asked = delivery_key(&state.secret_keys, examination, &request);
    let created = (&client, organization, publication);
    let delivery = create_delivery(state, created, &request, &key_asked).await?;
    act_once(
        &state.database,
        organization,
        actor,
        Access::Scope(Scope::ExaminationsWrite),
        &once,
        examination.to_string(),
        async |transaction| {
            let examination = super::lock(transaction, examination)
                .await?
                .ok_or_else(|| unknown(examination))?;
            refuse_changed(&examination, read.as_ref())?;
            if examination.state == ExaminationState::Published {
                let published = viewed(transaction, examination).await?;
                return Ok(Changed::unchanged(Json(published)));
            }
            refuse_unpublishable(&examination)?;
            let password = quit_password(transaction, state, organization, &examination).await?;
            let configuration =
                configuration_of_keys(state, &examination, &described, password.as_deref())?;
            let request = examination.delivery_request(configuration.as_ref(), &credentials);
            if delivery_key(&state.secret_keys, examination.id, &request) != key_asked {
                return Err(changed_meanwhile(examination.id));
            }
            let entered: Vec<_> = entries::list(transaction, &EntryQuery::of(examination.id))
                .await?
                .into_iter()
                .map(|entry| entry.id)
                .collect();
            issue_codes(transaction, state, organization, examination.id, &entered).await?;
            // The test version is the one described, which the delivery key
            // that held above covers, and which a published examination
            // keeps.
            shared_items::insert(transaction, organization, examination.id, &described).await?;
            let published = super::update_delivery(
                transaction,
                examination.id,
                &delivery,
                configuration.as_ref(),
            )
            .await?;
            delete(transaction, publication).await?;
            let record = AuditRecord::new("examination.publish", &published.id);
            let event = published.event(EventType::ExaminationPublished);
            let published = viewed(transaction, published).await?;
            Ok(Changed::new(Json(published), record, vec![event]))
        },
        async |transaction| Ok(Json(current_in(transaction, examination).await?)),
    )
    .await
}

/// Refuses to publish `draft`, whose organisation's tenant `client` asks, while
/// the item bank lacks the version of its test, as [`unread_version`] says;
/// while an outcome of the test, or of an item of it, is scored outside the
/// kernel and nothing would score it; while an item does not fit an ability
/// among its cohort scores; or while its settings, or the additional seconds,
/// context values, or scores `settings` of one of its entries, name what its
/// test does not hold, as when its test changed after they were given, each
/// named as `/entries/{entry}/context_values/X`. A change of the settings or of
/// the test meanwhile is checked as it is made. Returns the description of the
/// test version.
async fn refuse_unfit(
    client: &Client,
    draft: &Examination,
    settings: &[EntrySettings],
) -> Result<ContentDescription, ApiError> {
    let (test, version) = draft.settings.tested();
    // Read apart from the descriptions the instance keeps, which those that
    // read results fill.
    let described = client
        .describe_content_version(&test, version)
        .await
        .map_err(|error| unread_version((&test, version), &error))?;
    let mut faults: Vec<InvalidField> = described.items.iter().flat_map(unmarkable).collect();
    faults.extend(cohort_settings::untargeted(
        &described,
        &draft.settings.cohort_scores,
    ));
    faults.extend(held::unfit(&described, &draft.settings));
    let unfit = list_unfit(client, &draft.settings.cohort_scores, (&test, version), &[]).await;
    faults.extend(cohort_settings::faults(
        unfit.map_err(|error| unread_version((&test, version), &error))?,
    ));
    for settings in settings {
        let at = ["entries", &settings.entry.to_string()];
        faults.extend(held::untimed(&described, &settings.additional_seconds, &at));
        faults.extend(held::undeclared(&described, &settings.context_values, &at));
        faults.extend(needs::unneeded(
            &described,
            &settings.outcomes,
            &draft.settings.cohort_scores,
            &at,
        ));
    }
    if faults.is_empty() {
        Ok(described)
    } else {
        Err(RequestError::Invalid(faults).into())
    }
}

/// The fault of each outcome of `item` that is scored outside the kernel and
/// that no mark can give a value, so that no result with the item would ever be
/// final.
fn unmarkable(item: &DescribedItem) -> impl Iterator<Item = InvalidField> {
    let outside = item.externally_scored.iter().flatten();
    outside
        .filter(|outcome| !is_markable(outcome))
        .map(|outcome| {
            InvalidField::new(
                "/test",
                format!(
                    "holds the item {}, which declares {} scored outside it, and no single float \
                     or integer, so no mark could score it",
                    item.qti_identifier, outcome.identifier
                ),
            )
        })
}

/// Refuses to publish `examination`, a draft or a closed one, when it is
/// closed, its end of admission has passed, or it is taken in Safe Exam
/// Browser and lists no Browser Exam Key.
fn refuse_unpublishable(examination: &Examination) -> Result<(), ApiError> {
    if examination.state == ExaminationState::Closed {
        return Err(closed(examination.id));
    }
    if examination.settings.safe_exam_browser && examination.settings.browser_exam_keys.is_empty() {
        // `specs/platform/safe-exam-browser` "Browser Exam Keys of an
        // examination".
        return Err(RequestError::Invalid(vec![InvalidField::new(
            "/browser_exam_keys",
            "must list at least one key before the publication of an examination taken in \
             Safe Exam Browser",
        )])
        .into());
    }
    if examination.settings.window.closes_at() <= examination.read_at {
        return Err(ApiError::new(
            Code::AdmissionClosed,
            format!(
                "the closes_at of the examination {} has passed",
                examination.id
            ),
        ));
    }
    Ok(())
}

/// The delivery the kernel, asked with `client`, creates at `request`,
/// under the idempotency key `key`, for the examination of `organization`
/// whose identifier is its title. When the kernel does not carry it out,
/// `publication` has left nothing there.
async fn create_delivery(
    state: &ApiState,
    (client, organization, publication): (&Client, OrganizationId, PublicationId),
    request: &CreateDelivery,
    key: &str,
) -> Result<DeliveryId, ApiError> {
    let created = client.create_delivery(request, key).await;
    let error = match created {
        Ok(delivery) => return Ok(delivery.id),
        Err(error) => error,
    };
    if error.is_not_carried_out() {
        let mut transaction = organization_transaction(state.pool(), organization).await?;
        delete(&mut transaction, publication).await?;
        transaction.commit().await?;
    }
    Err(kernel::refusal(&error))
}

/// What an entry of a published examination is given: its access code, the
/// link that enters with it, and its number.
pub(crate) struct Issued {
    /// The access code.
    pub(crate) access_code: String,
    /// The link that enters with the code by itself.
    pub(crate) entry_url: String,
    /// The number, which no other entry of the examination has.
    pub(crate) number: i32,
}

/// Gives each of `issued`, entries of the published examination
/// `examination` without either, an access code, and a number drawn at
/// random that no other entry of the examination has; refuses more entries
/// than there are numbers.
pub(crate) async fn issue_codes(
    transaction: &mut PgConnection,
    state: &ApiState,
    organization: OrganizationId,
    examination: ExaminationId,
    issued: &[EntryId],
) -> Result<HashMap<EntryId, Issued>, ApiError> {
    let codes: Vec<_> = issued
        .iter()
        .map(|entry| access_codes::issue(&state.secret_keys, organization, *entry))
        .collect();
    let drawn = entry_numbers::draw(transaction, examination, issued.len()).await?;
    let numbers: Vec<_> = issued.iter().copied().zip(drawn).collect();
    entries::update_access_code(transaction, &codes).await?;
    entries::update_numbers(transaction, &numbers).await?;
    Ok(codes
        .into_iter()
        .zip(numbers)
        .map(|(code, (entry, number))| {
            (
                entry,
                Issued {
                    entry_url: access_codes::entry_url(state, &code.access_code),
                    access_code: code.access_code,
                    number,
                },
            )
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use provatia_kernel_client::Secret;
    use provatia_service::sealing::{KEY_BYTES, SealingKey};
    use time::macros::datetime;
    use uuid::Uuid;

    use super::*;
    use crate::examinations::ExaminationSettings;
    use crate::examinations::window::Window;
    use crate::safe_exam_browser::configuration::Needs;

    const OPENS_AT: OffsetDateTime = datetime!(2027-01-11 08:00 UTC);
    const CLOSES_AT: OffsetDateTime = datetime!(2027-01-11 12:00 UTC);

    fn examination(ends_at: Option<OffsetDateTime>, test_version: i32) -> Examination {
        let title = "Algebra 1, January".parse().expect("a title");
        let test = (TestId::from(Uuid::from_u128(2)), test_version);
        let window = Window::new(OPENS_AT, CLOSES_AT, ends_at).expect("a window");
        Examination {
            id: ExaminationId::from(Uuid::from_u128(7)),
            settings: ExaminationSettings::new(title, test, window),
            state: ExaminationState::Draft,
            delivery: None,
            end_changes: 0,
            rescorings_ended: None,
            scored_test_version: None,
            held_back: None,
            suspended_at: None,
            config_key: None,
            downloaded_config_key: None,
            keys_config_key: None,
            created_at: OPENS_AT,
            closed_at: None,
            last_released_at: None,
            read_at: OPENS_AT,
            outages: Vec::new(),
        }
    }

    /// The delivery key of `examination` under `key`, with its
    /// configuration of Safe Exam Browser `configuration` and the
    /// credentials `credentials`.
    fn key_of(
        examination: &Examination,
        key: &SealingKeys,
        configuration: Option<&Configuration>,
        credentials: &[CatEngineCredentials],
    ) -> String {
        let request = examination.delivery_request(configuration, credentials);
        delivery_key(key, examination.id, &request)
    }

    #[test]
    fn the_delivery_key_changes_with_what_the_delivery_is_created_from() {
        let key = SealingKeys::from(SealingKey::new([0x0f; KEY_BYTES]));
        let draft = examination(None, 2);
        let engine = |secret: &str| CatEngineCredentials {
            engine: "https://engine.example/".to_owned(),
            client_id: "provatia-kernel".to_owned(),
            client_secret: Secret(secret.to_owned()),
            token_endpoint: "https://engine.example/token".to_owned(),
        };
        let url = |url: &str| reqwest::Url::parse(url).expect("a URL");
        let (candidate, kernel) = (
            url("https://platform.example/candidate/"),
            url("https://kernel.example/"),
        );
        let configuration = |microphone| {
            let needs = Needs {
                microphone,
                files: false,
            };
            Configuration::new(draft.id, (&candidate, &kernel), "abc", needs)
        };
        let first = key_of(&draft, &key, None, &[]);
        assert_eq!(first, key_of(&examination(None, 2), &key, None, &[]));
        assert!(first.starts_with(&draft.id.to_string()));
        for other in [
            key_of(&examination(None, 3), &key, None, &[]),
            key_of(&examination(Some(CLOSES_AT), 2), &key, None, &[]),
            key_of(
                &draft,
                &SealingKey::new([0xa0; KEY_BYTES]).into(),
                None,
                &[],
            ),
            key_of(&draft, &key, None, &[engine("first")]),
            key_of(&draft, &key, Some(&configuration(false)), &[]),
        ] {
            assert_ne!(first, other);
        }
        assert_ne!(
            key_of(&draft, &key, None, &[engine("first")]),
            key_of(&draft, &key, None, &[engine("second")])
        );
        assert_ne!(
            key_of(&draft, &key, Some(&configuration(false)), &[]),
            key_of(&draft, &key, Some(&configuration(true)), &[]),
            "the microphone a device check asks for is in the configuration's Config Key"
        );
    }
}
