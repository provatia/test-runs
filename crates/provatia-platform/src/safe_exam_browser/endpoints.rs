//! The endpoints that serve an examination's configuration of Safe Exam
//! Browser: to staff, before and during its window, and to its candidates,
//! at an address the refusal of an access code gives
//! (`specs/platform/safe-exam-browser` "Configuration served to staff" and
//! "Configuration served to the examination's candidates").

use axum::extract::rejection::PathRejection;
use axum::extract::{FromRef, Path, State};
use axum::http::header;
use axum::response::{IntoResponse, Response};
use provatia_service::sealing::SealingKeys;
use time::{Duration, OffsetDateTime};

use super::configuration::MEDIA_TYPE;
use super::quit_passwords;
use crate::access::Scope;
use crate::api::authenticated::Authenticated;
use crate::api::change::authorized_transaction;
use crate::api::kernel;
use crate::api::path_id::PathId;
use crate::api::problem::{ApiError, Code, KernelProblems};
use crate::database::{organization_transaction, read_time};
use crate::examinations::endpoints::found;
use crate::examinations::offered_test::described;
use crate::examinations::{self, Examination, ExaminationState};
use crate::id::{ExaminationId, OrganizationId};
use crate::state::{ApiState, PublicUrl};

/// How long before the opening staff are served the configuration, to open
/// the browser with it on each computer before candidates come.
const SERVED_TO_STAFF_BEFORE: Duration = Duration::minutes(30);

/// How long the address a refusal gives serves the configuration.
const ADDRESS_LIFETIME: Duration = Duration::minutes(10);

#[utoipa::path(
    get,
    path = "/examinations/{examination}/safe-exam-browser-configuration",
    operation_id = "get_safe_exam_browser_configuration",
    tag = "examinations",
    summary = "Download the configuration of Safe Exam Browser",
    description = "The configuration file of the examination, taken in Safe Exam Browser: a file of the media type \
                   `application/seb`, whose Config Key the examination gives once published. A request with \
                   `examinations:write` is served it from the draft until the close, to compute the Browser Exam \
                   Keys on a reference computer of each version of the browser before the publication; one with \
                   `examinations:read` alone from 30 minutes before `opens_at` until `closes_at`, to open the \
                   browser with it on each computer of the room. A draft's is written as its publication writes \
                   it, from the test version it offers, and the Browser Exam Keys that are listed next count as \
                   those computed from it.",
    params(("examination" = ExaminationId, Path, description = "The examination")),
    responses(
        (status = 200, description = "The configuration file", content_type = "application/seb", body = Vec<u8>, headers(
            ("Content-Disposition" = String, description = "`attachment`, with the file's name"),
        )),
        (status = 409, description = "The examination is not taken in Safe Exam Browser, it is closed, or its `closes_at` has passed; or, to a request without `examinations:write`, it is a draft, or it opens more than 30 minutes later: `configuration_not_served`"),
        KernelProblems,
    ),
    security(("staff_session" = ["examinations:read"]), ("platform_credential" = ["examinations:read"])),
)]
pub(crate) async fn download(
    State(state): State<ApiState>,
    authenticated: Authenticated,
    PathId(examination): PathId<ExaminationId>,
) -> Result<Response, ApiError> {
    let organization = authenticated.organization();
    let (mut transaction, held) = authorized_transaction(
        state.pool(),
        organization,
        authenticated.actor(),
        Scope::ExaminationsRead,
    )
    .await?;
    let read = found(&mut transaction, examination).await?;
    // `not_found` would say that the examination is another organisation's.
    if !read.settings.safe_exam_browser {
        return Err(ApiError::new(
            Code::ConfigurationNotServed,
            format!("the examination {examination} is not taken in Safe Exam Browser"),
        ));
    }
    let now = read.read_at;
    let in_room = (read.settings.window.opens_at() - SERVED_TO_STAFF_BEFORE
        ..read.settings.window.closes_at())
        .contains(&now);
    let served = match read.state {
        ExaminationState::Closed => false,
        _ if held.contains(&Scope::ExaminationsWrite) => now < read.settings.window.closes_at(),
        ExaminationState::Draft => false,
        ExaminationState::Published => in_room,
    };
    if !served {
        return Err(ApiError::new(
            Code::ConfigurationNotServed,
            format!(
                "the configuration of the examination {examination} is served to staff who change \
                 it until it closes, and to others from 30 minutes before it opens, once it is \
                 published, until it closes"
            ),
        ));
    }
    let stored =
        examinations::load_safe_exam_browser_configuration(&mut transaction, examination).await?;
    if let Some(file) = stored {
        transaction.commit().await?;
        return Ok(served_file(file));
    }
    // A draft's, written as its publication will write it.
    let password = quit_passwords::held(
        &mut transaction,
        &state.secret_keys,
        (organization, examination),
    )
    .await?;
    let client = kernel::client_in(&state, &mut transaction, organization).await?;
    transaction.commit().await?;
    let described = described(&state, &client, organization, &read)
        .await
        .map_err(|error| kernel::failure(&error))?;
    let configuration = super::configuration_of(&state, &read, &described, &password);
    // The keys listed from now on are those computed from this one.
    let mut transaction = organization_transaction(state.pool(), organization).await?;
    let config_key = configuration.config_key();
    examinations::update_downloaded_config_key(&mut transaction, examination, &config_key).await?;
    transaction.commit().await?;
    Ok(served_file(configuration.file()))
}

#[utoipa::path(
    get,
    path = "/safe-exam-browser-configurations/{address}",
    operation_id = "read_safe_exam_browser_configuration",
    tag = "candidate",
    summary = "Read the configuration of Safe Exam Browser",
    description = "The configuration file of an examination taken in Safe Exam Browser, read without a sign-in or a \
                   token, at the address the refusal of an access code from outside the browser gives, for 10 \
                   minutes from the refusal. It holds nothing of a candidate, an entry, or an access code.",
    params(("address" = String, Path, description = "The part of the address the refusal gives")),
    responses(
        (status = 200, description = "The configuration file", content_type = "application/seb", body = Vec<u8>, headers(
            ("Content-Disposition" = String, description = "`attachment`, with the file's name"),
        )),
        // An address that cannot be decoded is one that no refusal gave.
        (status = 400, description = ""),
        (status = 404, description = "No refusal gave the address, or gave it more than 10 minutes ago: `not_found`"),
    ),
)]
pub(crate) async fn read(
    State(state): State<ApiState>,
    address: Result<Path<String>, PathRejection>,
) -> Result<Response, ApiError> {
    let unknown = || ApiError::not_found("no configuration is served at the address");
    let address = address.map_err(|_| unknown())?.0;
    let now = read_time(state.pool()).await?;
    let (organization, examination) =
        given(&state.secret_keys, &address, now).ok_or_else(unknown)?;
    let mut transaction = organization_transaction(state.pool(), organization).await?;
    let file =
        examinations::load_safe_exam_browser_configuration(&mut transaction, examination).await?;
    transaction.commit().await?;
    Ok(served_file(file.ok_or_else(unknown)?))
}

/// The absolute address at which the candidates of `examination`, of
/// `organization`, read its configuration for 10 minutes from when it was
/// read, under the public URL of `state`.
///
/// # Panics
///
/// Panics if the path does not join the public URL, which it does.
pub(crate) fn address(
    state: &ApiState,
    (organization, examination): (OrganizationId, &Examination),
) -> String {
    let PublicUrl(public_url) = PublicUrl::from_ref(state);
    public_url
        .join(&format!(
            "v1/safe-exam-browser-configurations/{}",
            signed(
                &state.secret_keys,
                (organization, examination.id),
                examination.read_at
            )
        ))
        .expect("a relative path joins a base URL")
        .to_string()
}

/// The last part of the address of [`address`], signed with `key`: the
/// organisation, the examination, and the time it serves until, followed
/// by their digest.
fn signed(
    key: &SealingKeys,
    (organization, examination): (OrganizationId, ExaminationId),
    now: OffsetDateTime,
) -> String {
    let expires = (now + ADDRESS_LIFETIME).unix_timestamp();
    let signed = format!("{organization}.{examination}.{expires}");
    let tag = base16ct::lower::encode_string(&key.digest(signed.as_bytes()));
    format!("{signed}.{tag}")
}

/// The organisation and the examination of `address`, the part of an
/// address [`address`] gave, signed with one of `key`, if it gave it and
/// it serves at `now`.
fn given(
    key: &SealingKeys,
    address: &str,
    now: OffsetDateTime,
) -> Option<(OrganizationId, ExaminationId)> {
    let (signed, tag) = address.rsplit_once('.')?;
    let is_signed = key.digests(signed.as_bytes()).iter().any(|digest| {
        let expected = base16ct::lower::encode_string(digest);
        aws_lc_rs::constant_time::verify_slices_are_equal(expected.as_bytes(), tag.as_bytes())
            .is_ok()
    });
    if !is_signed {
        return None;
    }
    let mut parts = signed.split('.');
    let organization: OrganizationId = parts.next()?.parse().ok()?;
    let examination: ExaminationId = parts.next()?.parse().ok()?;
    let expires = OffsetDateTime::from_unix_timestamp(parts.next()?.parse().ok()?).ok()?;
    (parts.next().is_none() && (expires - ADDRESS_LIFETIME..expires).contains(&now))
        .then_some((organization, examination))
}

/// The answer that serves the configuration file `file`.
fn served_file(file: Vec<u8>) -> Response {
    (
        [
            (header::CONTENT_TYPE, MEDIA_TYPE),
            (
                header::CONTENT_DISPOSITION,
                "attachment; filename=\"examination.seb\"",
            ),
        ],
        file,
    )
        .into_response()
}

#[cfg(test)]
mod tests {
    use super::*;

    use provatia_service::sealing::SealingKey;

    /// platform/safe-exam-browser#Configuration served within its time
    /// platform/safe-exam-browser#Address guessed
    #[test]
    fn an_address_serves_for_10_minutes_from_the_refusal_that_gave_it() {
        let key = SealingKeys::from(SealingKey::new([7; 32]));
        let at = |minute: u8| {
            time::Date::from_calendar_date(2027, time::Month::January, 11)
                .and_then(|date| date.with_hms(if minute < 60 { 7 } else { 8 }, minute % 60, 0))
                .expect("a time")
                .assume_utc()
        };
        let named = (OrganizationId::generate(), ExaminationId::generate());
        let address = signed(&key, named, at(58));
        assert_eq!(given(&key, &address, at(61)), Some(named));
        for refused_at in [at(57), at(69)] {
            assert_eq!(given(&key, &address, refused_at), None, "{refused_at}");
        }
        let (part, tag) = address.rsplit_once('.').expect("a signed address");
        let later = part.replace('.', "x");
        assert_eq!(given(&key, &format!("{later}.{tag}"), at(61)), None);
        let new = SealingKeys::from(SealingKey::new([8; 32]));
        assert_eq!(given(&new, &address, at(61)), None);
        let beside = SealingKeys::new(SealingKey::new([8; 32]), Some(SealingKey::new([7; 32])))
            .expect("two keys");
        assert_eq!(given(&beside, &address, at(61)), Some(named));
    }
}
