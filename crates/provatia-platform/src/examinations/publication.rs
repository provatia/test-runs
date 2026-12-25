//! The publication of an examination, which has the kernel create its
//! delivery and gives each entry an access code. Each request for a delivery
//! is stored from before it is made until the examination names the delivery.
//! One whose answer was lost, or whose draft was changed meanwhile, leaves a
//! delivery no examination names, which has no attempt; it bears the
//! examination's identifier as its title, by which the queue's worker, as
//! work of the kind [`Kind::Publications`], finds and deletes it. The module
//! owns the table `publications`.

use std::collections::{BTreeSet, HashMap};

use axum::Json;
use axum::extract::State;
use provatia_api::{Members, RequestError, fingerprint};
use provatia_kernel_client::{
    CatEngineCredentials, Client, ContentDescription, CreateDelivery, DeliveryId, ProblemCode,
    ReviewPolicy, SafeExamBrowserKeys, ScheduledPart as Delivered,
};
use provatia_service::sealing::SealingKeys;
use serde_json::json;
use sqlx::{PgConnection, PgPool};
use time::OffsetDateTime;
use utoipa::ToSchema;
use uuid::Uuid;

use super::endpoints::{ExaminationView, current, found, refuse_closed, unknown};
use super::entries::{self, EntryQuery, EntrySettings};
use super::part_schedule::{self, ScheduledPart};
use super::{Examination, ExaminationState, access_codes, entry_numbers, held, linking};
use crate::access::Scope;
use crate::api::authenticated::Authenticated;
use crate::api::change::{Access, Changed, act_once};
use crate::api::idempotency::IdempotencyKey;
use crate::api::kernel;
use crate::api::path_id::PathId;
use crate::api::problem::{
    ApiError, Code, ExaminationsWriteWholeChangeProblems, KernelProblems, Problem,
};
use crate::cohort_scoring::settings as cohort_settings;
use crate::content::cat_engines::EngineCredentials;
use crate::database::organization_transaction;
use crate::examinations::offered_test::tested;
use crate::id::{EntryId, ExaminationId, OrganizationId, PublicationId, TestId};
use crate::kernel::{Kernel, TenantError, deliveries_titled, unless_refused};
use crate::queue::{self, Kind};
use crate::records::AuditRecord;
use crate::records::event_type::EventType;
use crate::safe_exam_browser::{self, configuration::Configuration, quit_passwords};
use crate::staff::assignments;
use crate::state::ApiState;

/// How long after a publication was asked of the kernel a delivery no
/// examination names is deleted: an hour more than the 24 hours for which a
/// repeat of the request, under its idempotency key, is answered with that
/// delivery. Chosen, not measured.
pub const REPEATABLE: time::Duration = time::Duration::hours(25);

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
    let asked_at = OffsetDateTime::now_utc();
    sqlx::query(
        "INSERT INTO publications
           (organization_id, publication_id, examination_id, test_id, asked_at)
         VALUES ($1, $2, $3, $4, $5)",
    )
    .bind(organization.uuid())
    .bind(id.uuid())
    .bind(examination.uuid())
    .bind(test.to_string())
    .bind(asked_at)
    .execute(&mut *transaction)
    .await?;
    queue::insert(transaction, Kind::Publications, asked_at + REPEATABLE).await?;
    Ok(id)
}

/// When the first of the publications of the organisation `transaction` acts
/// for is to be settled, or `None` when it has none.
///
/// # Errors
///
/// Returns the database's error.
pub async fn load_due(
    transaction: &mut PgConnection,
) -> Result<Option<OffsetDateTime>, sqlx::Error> {
    sqlx::query_scalar("SELECT min(asked_at) + make_interval(secs => $1) FROM publications")
        .bind(REPEATABLE.as_seconds_f64())
        .fetch_one(transaction)
        .await
}

/// Deletes the publication `publication`, for which the kernel holds no
/// delivery that is not the examination's.
///
/// # Errors
///
/// Returns the database's error.
pub async fn delete(
    transaction: &mut PgConnection,
    publication: PublicationId,
) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM publications WHERE publication_id = $1")
        .bind(publication.uuid())
        .execute(transaction)
        .await?;
    Ok(())
}

/// A publication the organisation asked for.
#[derive(Debug)]
struct Publication {
    /// Its identifier.
    id: PublicationId,
    /// The examination, which may be deleted since.
    examination: ExaminationId,
    /// The test its delivery was asked for.
    test: TestId,
    /// When it was asked for.
    asked_at: OffsetDateTime,
}

/// The publications of the organisation `transaction` acts for, in the
/// order they were asked for.
async fn list(transaction: &mut PgConnection) -> Result<Vec<Publication>, sqlx::Error> {
    let rows: Vec<(Uuid, Uuid, String, OffsetDateTime)> = sqlx::query_as(
        "SELECT publication_id, examination_id, test_id, asked_at FROM publications
         ORDER BY publication_id",
    )
    .fetch_all(transaction)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(id, examination, test, asked_at)| Publication {
            id: PublicationId::from(id),
            examination: ExaminationId::from(examination),
            test: test
                .parse()
                .expect("the database holds a test's identifier"),
            asked_at,
        })
        .collect())
}

/// Deletes what each publication of `organization` asked for [`REPEATABLE`]
/// ago or earlier left in the kernel, as `remove` does, with a client of
/// its tenant from `kernel`, whose API credential opens with `key`. A
/// deletion the kernel refuses is logged, and tried again by the next run.
///
/// # Errors
///
/// Returns the failure of the database, of the credential, or of the
/// kernel itself, which would fail every deletion.
pub async fn remove_due(
    pool: &PgPool,
    kernel: &Kernel,
    key: &SealingKeys,
    organization: OrganizationId,
) -> Result<(), TenantError> {
    let due_by = OffsetDateTime::now_utc() - REPEATABLE;
    let mut transaction = organization_transaction(pool, organization).await?;
    let due: BTreeSet<(ExaminationId, TestId)> = list(&mut transaction)
        .await?
        .into_iter()
        .filter(|publication| publication.asked_at <= due_by)
        .map(|publication| (publication.examination, publication.test))
        .collect();
    transaction.commit().await?;
    if due.is_empty() {
        return Ok(());
    }
    let client = kernel.client(pool, key, organization).await?;
    for (examination, test) in due {
        let done = remove(pool, &client, organization, (examination, test), due_by).await;
        unless_refused(
            done,
            "the kernel refused to delete a delivery no examination names, which the next run tries again",
            ("examination", json!(examination.to_string())),
        )?;
    }
    Ok(())
}

/// Deletes with `client` the deliveries of `test` created for `examination`
/// that it does not name, and its publications asked for at or before
/// `due_by`, unless one was asked for since, whose delivery may be among
/// them. The deliveries are listed before the publications are read: the
/// publication of each is recorded before the kernel creates it, and goes
/// only once the examination names it.
async fn remove(
    pool: &PgPool,
    client: &Client,
    organization: OrganizationId,
    (examination, test): (ExaminationId, TestId),
    due_by: OffsetDateTime,
) -> Result<(), TenantError> {
    let of_test = provatia_kernel_client::TestId::from(test.to_string());
    let deliveries = deliveries_titled(client, &of_test, &examination.to_string()).await?;
    let mut transaction = organization_transaction(pool, organization).await?;
    let (due, asked_since): (Vec<_>, Vec<_>) = list(&mut transaction)
        .await?
        .into_iter()
        .filter(|publication| (publication.examination, publication.test) == (examination, test))
        .partition(|publication| publication.asked_at <= due_by);
    let named = super::load(&mut transaction, examination)
        .await?
        .and_then(|examination| examination.delivery);
    transaction.commit().await?;
    if !asked_since.is_empty() {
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
    let mut transaction = organization_transaction(pool, organization).await?;
    for publication in due {
        delete(&mut transaction, publication.id).await?;
    }
    transaction.commit().await?;
    Ok(())
}

/// A request to publish an examination.
#[derive(Debug, Default, ToSchema)]
pub(crate) struct PublishExamination {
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

/// What the request that creates an examination's delivery holds besides
/// the examination's own values, as the kernel names them.
struct DeliveryParts {
    test: provatia_kernel_client::TestId,
    title: String,
    part_schedule: Vec<Delivered>,
    keys: Option<SafeExamBrowserKeys>,
}

impl Examination {
    /// The parts of the request that creates this examination's delivery,
    /// with the keys of `configuration`, its configuration of Safe Exam
    /// Browser.
    fn delivery_parts(&self, configuration: Option<&Configuration>) -> DeliveryParts {
        DeliveryParts {
            test: provatia_kernel_client::TestId::from(self.test.to_string()),
            title: self.id.to_string(),
            part_schedule: self
                .part_schedule
                .iter()
                .map(ScheduledPart::delivered)
                .collect(),
            keys: configuration.map(|configuration| SafeExamBrowserKeys {
                config_key: configuration.config_key(),
                browser_exam_keys: self.browser_exam_keys.clone(),
            }),
        }
    }

    /// The request that creates this examination's delivery, with `parts`
    /// and the credentials of its CAT engines, titled with its identifier.
    fn delivery_request<'a>(
        &self,
        parts: &'a DeliveryParts,
        credentials: &'a [CatEngineCredentials],
    ) -> CreateDelivery<'a> {
        CreateDelivery {
            test: &parts.test,
            test_version: u32::try_from(self.test_version).expect("a test version is positive"),
            title: Some(&parts.title),
            review_policy: ReviewPolicy::None,
            ends_at: self.window.ends_at(),
            end_waits_for_answers: self.end_waits_for_answers,
            answers_final_when_chosen: self.answers_final_when_chosen,
            time_warning_minutes: Some(self.time_warning_minutes),
            exposure_limit_percent: self.exposure_limit_percent,
            break_seconds: self.break_minutes.map(|minutes| 60 * minutes),
            safe_exam_browser: parts.keys.as_ref(),
            part_schedule: &parts.part_schedule,
            cat_engine_credentials: credentials,
        }
    }
}

/// The idempotency key of `request`, the creation of the delivery of
/// `examination`: its identifier and a digest of the request, keyed by
/// `key`, since it may hold a CAT engine's secret. A publication repeated
/// after a failure creates the delivery once, and one repeated after the
/// draft or the credentials changed creates another.
fn delivery_key(
    key: &SealingKeys,
    examination: ExaminationId,
    request: &CreateDelivery<'_>,
) -> String {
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
    if !draft.safe_exam_browser {
        return Ok(None);
    }
    let of = (organization, draft.id);
    quit_passwords::held(transaction, &state.secret_keys, of)
        .await
        .map(Some)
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
                   delivery once. In an examination with rooms, an invigilator or a coordinator who is not an \
                   administrator publishes it only with an assignment to the whole of it.",
    params(("examination" = ExaminationId, Path, description = "The examination"), IdempotencyKey),
    request_body(content = Option<PublishExamination>, content_type = "application/json"),
    responses(
        (status = 200, description = "The examination, published", body = ExaminationView),
        (status = 400, description = "The path or the body cannot be decoded: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        ExaminationsWriteWholeChangeProblems,
        (status = 404, description = "No examination of the organisation has the identifier, or it names another type: `not_found`", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "The examination is closed: `examination_closed`; its `closes_at` has passed: `admission_closed`; or it was changed while the kernel was asked for its delivery: `examination_changed`", body = Problem, content_type = "application/problem+json"),
        (status = 413, description = "The body is longer than the endpoint accepts: `body_too_large`", body = Problem, content_type = "application/problem+json"),
        (status = 415, description = "A body is sent and is not `application/json`: `unsupported_media_type`", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "The examination has more than 999,999 entries: `too_many_entries`; it is taken in Safe Exam Browser and lists no Browser Exam Key, named as `/browser_exam_keys`: `invalid_request`; its test uses a feature the kernel does not deliver: `content_not_deliverable`; the item bank lacks its test version, the body is invalid or lacks the credentials of a CAT engine, or the examination's context values or an entry's context values or additional seconds name what its test does not hold, as `/entries/{entry}/additional_seconds/P3`: `invalid_request`; a CAT engine is at an address the kernel does not call: `cat_engine_refused`; its item pool differs from the section's: `item_pool_mismatch`; or the `Idempotency-Key` header is invalid: `invalid_request`, or names another request: `idempotency_key_reused`", body = Problem, content_type = "application/problem+json"),
        (status = 502, description = "A CAT engine could not be reached, or did not accept a call; the request may be repeated: `cat_engine_failed`", body = Problem, content_type = "application/problem+json"),
        KernelProblems,
    ),
    security(("staff_session" = ["examinations:write"]), ("platform_credential" = ["examinations:write"])),
)]
pub(crate) async fn publish(
    State(state): State<ApiState>,
    authenticated: Authenticated,
    key: IdempotencyKey,
    named: Result<PathId<ExaminationId>, ApiError>,
    members: Option<Members<ApiError>>,
) -> Result<Json<ExaminationView>, ApiError> {
    let PathId(examination) = named?;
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
    if draft.state == ExaminationState::Published {
        return Ok(Json(draft.into()));
    }
    refuse_unpublishable(&draft)?;
    let settings = entries::list_settings(&mut transaction, examination).await?;
    let client = kernel::client_in(&state, &mut transaction, organization).await?;
    let password = quit_password(&mut transaction, &state, organization, &draft).await?;
    transaction.commit().await?;
    let described = refuse_unfit(&client, &draft, &settings).await?;
    let configuration = password
        .as_deref()
        .map(|password| safe_exam_browser::configuration_of(&state, &draft, &described, password));
    let mut transaction = organization_transaction(state.pool(), organization).await?;
    let publication = insert(&mut transaction, organization, examination, draft.test).await?;
    transaction.commit().await?;
    let parts = draft.delivery_parts(configuration.as_ref());
    let request = draft.delivery_request(&parts, &credentials);
    let key_asked = delivery_key(&state.secret_keys, examination, &request);
    let created = (&client, organization, publication);
    let delivery = create_delivery(&state, created, &request, &key_asked).await?;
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
            if examination.state == ExaminationState::Published {
                return Ok(Changed::unchanged(Json(examination.into())));
            }
            refuse_unpublishable(&examination)?;
            let password = quit_password(transaction, &state, organization, &examination).await?;
            let configuration = password.as_deref().map(|password| {
                safe_exam_browser::configuration_of(&state, &examination, &described, password)
            });
            let parts = examination.delivery_parts(configuration.as_ref());
            let request = examination.delivery_request(&parts, &credentials);
            if delivery_key(&state.secret_keys, examination.id, &request) != key_asked {
                return Err(changed_meanwhile(examination.id));
            }
            let entered: Vec<_> = entries::list(transaction, &EntryQuery::of(examination.id))
                .await?
                .into_iter()
                .map(|entry| entry.id)
                .collect();
            issue_codes(transaction, &state, organization, examination.id, &entered).await?;
            // The test version is the one described, which the delivery key
            // that held above covers, and which a published examination
            // keeps.
            linking::insert(transaction, organization, examination.id, &described).await?;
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
            Ok(Changed::new(Json(published.into()), record, vec![event]))
        },
        async |transaction| Ok(Json(found(transaction, examination).await?.into())),
    )
    .await
}

/// Refuses to publish `draft`, whose tenant `client` asks, while its test
/// declares a test outcome scored outside the kernel that none of its cohort
/// scores targets, since nothing else would score it; or while its context
/// values, its schedule of test parts, or the additional seconds or context
/// values `settings` of one of its entries, name what its test does not
/// hold, as when its test changed after they were given, each named as
/// `/entries/{entry}/context_values/X`. A change of the settings or of the
/// test meanwhile is checked as it is made. Returns the description of the
/// test version.
async fn refuse_unfit(
    client: &Client,
    draft: &Examination,
    settings: &[EntrySettings],
) -> Result<ContentDescription, ApiError> {
    let (test, version) = tested(draft);
    // Read apart from the descriptions the instance keeps, which those that
    // read results fill.
    let described = client
        .describe_test_version(&test, version)
        .await
        .map_err(|error| kernel::failure(&error))?;
    let mut faults = cohort_settings::untargeted(&described, &draft.cohort_scores);
    faults.extend(held::undeclared(&described, &draft.context_values, &[]));
    faults.extend(part_schedule::unscheduled(&described, &draft.part_schedule));
    for settings in settings {
        let at = ["entries", &settings.entry.to_string()];
        faults.extend(held::unheld(&described, &settings.additional_seconds, &at));
        faults.extend(held::undeclared(&described, &settings.context_values, &at));
    }
    if faults.is_empty() {
        Ok(described)
    } else {
        Err(RequestError::Invalid(faults).into())
    }
}

/// Refuses to publish `examination`, a draft or a closed one, when it is
/// closed, its end of admission has passed, or it is taken in Safe Exam
/// Browser and lists no Browser Exam Key.
fn refuse_unpublishable(examination: &Examination) -> Result<(), ApiError> {
    refuse_closed(examination)?;
    if examination.safe_exam_browser && examination.browser_exam_keys.is_empty() {
        // `specs/platform/safe-exam-browser` "Browser Exam Keys of an
        // examination".
        return Err(RequestError::Invalid(vec![provatia_api::InvalidField::new(
            "/browser_exam_keys",
            "must list at least one key before the publication of an examination taken in \
             Safe Exam Browser",
        )])
        .into());
    }
    if examination.window.closes_at() <= OffsetDateTime::now_utc() {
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
/// whose identifier is its title. When the kernel refuses it, `publication` has left nothing in the
/// kernel.
async fn create_delivery(
    state: &ApiState,
    (client, organization, publication): (&Client, OrganizationId, PublicationId),
    request: &CreateDelivery<'_>,
    key: &str,
) -> Result<DeliveryId, ApiError> {
    let created = client.create_delivery(request, key).await;
    let error = match created {
        Ok(delivery) => return Ok(delivery.id),
        Err(error) => error,
    };
    if error.is_refusal() {
        let mut transaction = organization_transaction(state.pool(), organization).await?;
        delete(&mut transaction, publication).await?;
        transaction.commit().await?;
    }
    Err(kernel::refusal(&error))
}

/// What an entry of a published examination is given: its access code
/// and its number.
pub(crate) struct Issued {
    /// The access code.
    pub(crate) access_code: String,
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
                    access_code: code.access_code,
                    number,
                },
            )
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use provatia_service::sealing::{KEY_BYTES, SealingKey};
    use time::macros::datetime;

    use super::*;
    use crate::examinations::context::ContextValues;
    use crate::examinations::linking::LinkingItems;
    use crate::examinations::window::Window;
    use crate::examinations::{Admission, CandidatesRead, DeviceCheck, ResultsReleased};
    use crate::marking::settings::MarkingSettings;

    const OPENS_AT: OffsetDateTime = datetime!(2027-01-11 08:00 UTC);
    const CLOSES_AT: OffsetDateTime = datetime!(2027-01-11 12:00 UTC);

    fn examination(ends_at: Option<OffsetDateTime>, test_version: i32) -> Examination {
        Examination {
            id: ExaminationId::from(Uuid::from_u128(7)),
            title: "Algebra 1, January".to_owned(),
            test: TestId::from(Uuid::from_u128(2)),
            test_version,
            window: Window::new(OPENS_AT, CLOSES_AT, ends_at).expect("a window"),
            attempt_limit: 1,
            marking: MarkingSettings::OneMarker,
            candidates_read: CandidatesRead::Nothing,
            admission: Admission::Invigilator,
            device_check: DeviceCheck::None,
            end_waits_for_answers: false,
            answers_final_when_chosen: false,
            exposure_limit_percent: None,
            break_minutes: None,
            start_code_minutes: None,
            part_schedule: Vec::new(),
            linking_items: LinkingItems::new(),
            time_warning_minutes: 5,
            offered_supports: None,
            results_released: ResultsReleased::ByStaff,
            solutions_shown: None,
            candidates_may_cancel: false,
            state: ExaminationState::Draft,
            delivery: None,
            end_changes: 0,
            rescored: false,
            suspended: false,
            context_values: ContextValues::default(),
            cohort_scores: Vec::new(),
            rank: None,
            score_board: false,
            score_reports: false,
            marker_comments_shown: false,
            safe_exam_browser: false,
            browser_exam_keys: Vec::new(),
            config_key: None,
            created_at: OPENS_AT,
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
        let parts = examination.delivery_parts(configuration);
        let request = examination.delivery_request(&parts, credentials);
        delivery_key(key, examination.id, &request)
    }

    #[test]
    fn the_delivery_key_changes_with_what_the_delivery_is_created_from() {
        let key = SealingKeys::from(SealingKey::new([0x0f; KEY_BYTES]));
        let draft = examination(None, 2);
        let engine = |secret: &str| CatEngineCredentials {
            engine: "https://engine.example/".to_owned(),
            client_id: "provatia-kernel".to_owned(),
            client_secret: secret.to_owned(),
            token_endpoint: "https://engine.example/token".to_owned(),
        };
        let url = |url: &str| reqwest::Url::parse(url).expect("a URL");
        let (candidate, kernel) = (
            url("https://platform.example/candidate/"),
            url("https://kernel.example/"),
        );
        let configuration =
            |microphone| Configuration::new(draft.id, (&candidate, &kernel), "abc", microphone);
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
