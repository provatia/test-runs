//! Access codes: 12 symbols of an alphabet of 32, chosen at random, which
//! a candidate types to enter their examination; their disclosure, which an
//! invigilator prints for the examination room, and the replacement of one.

use std::collections::HashMap;
use std::fmt;
use std::slice;

use axum::Json;
use axum::extract::rejection::QueryRejection;
use axum::extract::{FromRef, Query, State};
use provatia_api::{Members, Page, PageQuery, fingerprint, member};
use provatia_kernel_client::ProblemCode;
use provatia_service::log;
use provatia_service::sealing::{OpenError, SealingKey, SealingKeys};
use serde::{Deserialize, Serialize};
use serde_json::json;
use utoipa::ToSchema;

use super::endpoints::{found, not_published};
use super::entries::endpoints::lock_entry;
use super::{Examination, ExaminationState, entries};
use crate::access::Scope;
use crate::admission;
use crate::api::authenticated::Authenticated;
use crate::api::change::{Access, Changed, act_once, authorize, change, held_scopes};
use crate::api::filter_text;
use crate::api::idempotency::IdempotencyKey;
use crate::api::kernel;
use crate::api::path_id::{PathId, PathIds};
use crate::api::problem::{ApiError, ENTRY_NOT_ASSIGNED, KernelProblems};
use crate::candidates::{self, CandidateQuery, groups, photos};
use crate::id::{EntryId, ExaminationId, OrganizationId};
use crate::kernel::Tenant;
use crate::notifications::Subject;
use crate::records::AuditRecord;
use crate::staff::assignments;
use crate::state::{ApiState, PublicUrl};
use crate::text::{deserialize_plain, is_ignorable};

/// The symbols of an access code: the digits and the capital letters
/// without `I`, `L`, `O`, and `U`.
pub(crate) const ALPHABET: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";
/// The symbols of an access code: 60 bits.
pub(crate) const SYMBOLS: usize = 12;

/// An entry's access code, with what storage holds of it: the code sealed,
/// and its digest.
pub struct IssuedCode {
    /// The entry the code admits.
    pub(crate) entry: EntryId,
    /// The code, as a candidate types it.
    pub access_code: String,
    /// The code sealed under the key, for the entry alone.
    pub sealed: Vec<u8>,
    /// The digest, keyed by the key, by which the entry page finds the
    /// entry.
    pub(crate) digest: [u8; 32],
}

impl fmt::Debug for IssuedCode {
    /// Writes the entry, and nothing of the code.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("IssuedCode")
            .field("entry", &self.entry)
            .finish_non_exhaustive()
    }
}

/// A new access code of `entry`, of the organisation `organization`,
/// sealed and digested under `key`.
///
/// # Panics
///
/// Panics if the operating system cannot supply random bytes.
#[must_use]
pub fn issue(key: &SealingKeys, organization: OrganizationId, entry: EntryId) -> IssuedCode {
    let access_code = draw(SYMBOLS);
    IssuedCode {
        entry,
        sealed: key.seal(
            access_code.as_bytes(),
            &sealing_context(organization, entry),
        ),
        digest: digest(key.first(), access_code.as_bytes()),
        access_code,
    }
}

/// The access code a candidate typed as `typed`, read without regard to
/// case, spaces, hyphens, or characters that show nothing, with `I` and `L`
/// as `1` and `O` as `0`; `None` when that is no access code.
pub(crate) fn read(typed: &str) -> Option<String> {
    read_symbols(typed, SYMBOLS)
}

/// `symbols` symbols of the alphabet of access codes, drawn at random, as a
/// score report's number is too.
///
/// # Panics
///
/// Panics if the operating system cannot supply random bytes.
pub(crate) fn draw(symbols: usize) -> String {
    let mut random = vec![0; symbols];
    getrandom::fill(&mut random).expect("the operating system supplies random bytes");
    symbols_of(&random)
}

/// The symbols of the alphabet of access codes that `bytes` give, one for
/// each byte taken modulo 32, which leaves each symbol of uniform bytes
/// uniform, since 256 is a multiple of 32.
pub(crate) fn symbols_of(bytes: &[u8]) -> String {
    bytes
        .iter()
        .map(|byte| char::from(ALPHABET[usize::from(byte % 32)]))
        .collect()
}

/// The `symbols` symbols of the alphabet of access codes `typed` holds,
/// read as [`read`] reads an access code; `None` when it holds no such
/// symbols.
pub(crate) fn read_symbols(typed: &str, symbols: usize) -> Option<String> {
    let code: String = typed
        .chars()
        .filter(|&character| {
            !character.is_whitespace() && !is_ignorable(character) && character != '-'
        })
        .map(|character| match character.to_ascii_uppercase() {
            'I' | 'L' => '1',
            'O' => '0',
            character => character,
        })
        .collect();
    let of_symbols = code.bytes().all(|symbol| ALPHABET.contains(&symbol));
    (code.len() == symbols && of_symbols).then_some(code)
}

/// The access code `sealed` holds, of `entry` of the organisation
/// `organization`, opened with `key`.
///
/// # Errors
///
/// Returns why it does not open: it was sealed under another key, or for
/// another entry.
///
/// # Panics
///
/// Never: the key authenticates what it opens, so the code is one that
/// [`issue`] sealed, of the symbols of the alphabet.
pub(crate) fn open(
    key: &SealingKeys,
    organization: OrganizationId,
    entry: EntryId,
    sealed: &[u8],
) -> Result<String, OpenError> {
    let code = key.open(sealed, &sealing_context(organization, entry))?;
    Ok(String::from_utf8(code).expect("an access code is of ASCII symbols"))
}

/// The digest of the access code `code`, keyed by `key`.
pub(crate) fn digest(key: &SealingKey, code: &[u8]) -> [u8; 32] {
    key.digest(&[b"access_code".as_slice(), code].concat())
}

/// The context an access code is sealed for, so that it opens for its
/// entry alone.
#[must_use]
pub fn sealing_context(organization: OrganizationId, entry: EntryId) -> Vec<u8> {
    [
        b"access_code".as_slice(),
        organization.uuid().as_bytes(),
        entry.uuid().as_bytes(),
    ]
    .concat()
}

/// The link by which a candidate enters with `access_code`, on the candidate
/// interface: the code is its fragment, which reaches no server.
pub(crate) fn entry_url(state: &ApiState, access_code: &str) -> String {
    let mut url = PublicUrl::from_ref(state).candidate_interface();
    url.set_fragment(Some(access_code));
    url.into()
}

/// An entry's access code, with the candidate it admits.
#[derive(Serialize, ToSchema)]
pub(crate) struct DisclosedAccessCode {
    /// The entry the code admits.
    entry: EntryId,
    /// The entry's number, by which a list for a request without
    /// `candidates:read` names the candidate.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false, minimum = 1, maximum = 999_999)]
    entry_number: Option<i32>,
    /// The room its candidate sits in, or `null` for none.
    #[schema(required = true)]
    room: Option<String>,
    /// The candidate's name, for a request with `candidates:read`.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    name: Option<String>,
    /// The candidate's reference, for a request with `candidates:read`.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    reference: Option<String>,
    /// The names of the groups the candidate is in, in order, for a request
    /// with `candidates:read`.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    groups: Option<Vec<String>>,
    /// The access code, 12 symbols of the digits and the capital letters
    /// other than `I`, `L`, `O`, and `U`.
    access_code: String,
    /// The link that enters with the code by itself, whose fragment, the
    /// code, reaches no server; a printed slip holds it as a QR code.
    entry_url: String,
    /// Whether the candidate's record holds a photo, for a request with
    /// `admission:write`, which reads the photo.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    has_photo: Option<bool>,
    /// Whether an attempt of the entry is open, which whoever entered with
    /// the code writes.
    attempt_open: bool,
}

/// The access codes a disclosure is limited to.
#[derive(Debug, Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub(crate) struct DisclosureFilter {
    /// Only the access code of the candidate with this reference, whose case
    /// counts, for a request with `candidates:read`.
    #[serde(default, deserialize_with = "deserialize_plain")]
    #[param(nullable = false)]
    reference: Option<String>,
}

#[utoipa::path(
    get,
    path = "/examinations/{examination}/access-codes",
    operation_id = "disclose_access_codes",
    tag = "examinations",
    summary = "Disclose the access codes of an examination",
    description = "The access code of each entry of a published or closed examination that is not withdrawn, with the entry's \
                   number and the link that enters with the code by itself, and to a request with `candidates:read` \
                   with its candidate's name, reference, and groups, and to one with `admission:write` with whether the \
                   candidate's record holds a photo, \
                   a page at a time in the order of the entries' identifiers, limited to the candidate of a \
                   reference, when given, which needs `candidates:read`. In an \
                   examination with rooms, an invigilator or a coordinator who is not an administrator receives the \
                   codes of the entries their assignments cover alone. Each disclosure is recorded in the audit \
                   trail.",
    params(("examination" = ExaminationId, Path, description = "The examination"), DisclosureFilter, PageQuery),
    responses(
        (status = 200, description = "A page of access codes", body = Page<DisclosedAccessCode>),
        (status = 403, description = "the staff session or the platform credential lacks `entries:write`, or, to limit the codes to a reference, `candidates:read`: `missing_scope`"),
        (status = 409, description = "The examination is a draft, whose entries have no access code: `examination_not_published`"),
    ),
    security(("staff_session" = ["entries:write"]), ("platform_credential" = ["entries:write"])),
)]
pub(crate) async fn disclose(
    State(state): State<ApiState>,
    authenticated: Authenticated,
    PathId(examination): PathId<ExaminationId>,
    page: Result<Query<PageQuery>, QueryRejection>,
    filter: Result<Query<DisclosureFilter>, QueryRejection>,
) -> Result<Json<Page<DisclosedAccessCode>>, ApiError> {
    let Query(DisclosureFilter { reference }) = filter?;
    let named = filter_text("reference", reference.as_deref()).map_err(|field| vec![field]);
    let (page, ()) = page?.0.validate_with(named)?;
    let organization = authenticated.organization();
    let actor = authenticated.actor();
    if reference.is_some() {
        authorize(state.pool(), organization, actor, Scope::CandidatesRead).await?;
    }
    change(
        &state.database,
        organization,
        actor,
        Access::Scope(Scope::EntriesWrite),
        async |transaction| {
            let examination = found(transaction, examination).await?;
            refuse_draft(&examination)?;
            let covered = assignments::coverage(transaction, actor, examination.id).await?;
            let sealed = entries::list_access_codes(
                transaction,
                examination.id,
                reference.as_deref(),
                covered.rooms(),
                page,
            )
            .await?;
            let sealed = page.page(sealed, |code| code.entry.uuid().as_u128());
            let scopes = held_scopes(transaction, actor).await?;
            let entered: Vec<_> = sealed
                .data
                .iter()
                .map(|code| code.candidate_record)
                .collect();
            let photos = photos::list_readable(transaction, &scopes, &entered).await?;
            // Names follow `candidates:read`, as in a list of entries.
            let (records, mut groups) = if scopes.contains(&Scope::CandidatesRead) {
                let records = candidates::list(transaction, &CandidateQuery::of(&entered)).await?;
                let records = records.into_iter().map(|record| (record.id, record));
                let groups = groups::list_names(transaction, &entered).await?;
                (records.collect(), groups)
            } else {
                (HashMap::new(), HashMap::new())
            };
            let mut disclosed = Vec::with_capacity(sealed.data.len());
            for code in sealed.data {
                let access_code = opened(&state, organization, code.entry, &code.sealed)?;
                let record = records.get(&code.candidate_record);
                disclosed.push(DisclosedAccessCode {
                    entry: code.entry,
                    entry_number: code.number,
                    room: code.room,
                    name: record.map(|record| record.name.clone()),
                    reference: record.map(|record| record.reference.clone()),
                    groups: record.map(|record| groups.remove(&record.id).unwrap_or_default()),
                    entry_url: entry_url(&state, &access_code),
                    access_code,
                    has_photo: photos
                        .as_ref()
                        .map(|photos| photos.contains(&code.candidate_record)),
                    attempt_open: code.attempt_open,
                });
            }
            Ok(Changed::recorded(
                Json(Page {
                    data: disclosed,
                    next_cursor: sealed.next_cursor,
                }),
                AuditRecord::new("examination.disclose_access_codes", &examination.id),
            ))
        },
    )
    .await
}

/// Refuses `examination` while it is a draft, whose entries have no access
/// code.
fn refuse_draft(examination: &Examination) -> Result<(), ApiError> {
    if examination.state == ExaminationState::Draft {
        return Err(not_published(examination.id));
    }
    Ok(())
}

/// The access code `sealed` holds, of `entry` of `organization`.
fn opened(
    state: &ApiState,
    organization: OrganizationId,
    entry: EntryId,
    sealed: &[u8],
) -> Result<String, ApiError> {
    open(&state.secret_keys, organization, entry, sealed).map_err(|error| {
        ApiError::internal(
            "an access code does not open",
            [
                ("entry", json!(entry)),
                ("error", json!(log::chain(&error))),
            ],
        )
    })
}

/// An entry whose access code was replaced.
#[derive(Serialize, ToSchema)]
pub(crate) struct ReplacedAccessCode {
    /// The entry.
    entry: EntryId,
    /// Its new access code; absent from the answer to a repeat with the
    /// idempotency key of a request that completed, since the code is
    /// disclosed here once.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    access_code: Option<String>,
    /// The link that enters with the new code by itself; beside the code
    /// alone.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(required = false, nullable = false)]
    entry_url: Option<String>,
}

/// A request to replace an access code.
#[derive(Debug, Default, ToSchema)]
pub(crate) struct ReplaceAccessCode {
    /// Whether the browser that has the open attempt is put out as well, since
    /// somebody else than the candidate writes there. The attempt stays open,
    /// with its answers and its time, and whoever enters with the new code goes
    /// on in it.
    #[schema(required = false, nullable = false)]
    include_open_attempt: Option<bool>,
}

impl ReplaceAccessCode {
    /// The request `members` hold, if the request has a body.
    fn read(members: Option<Members<ApiError>>) -> Result<Self, ApiError> {
        let Some(mut members) = members else {
            return Ok(Self::default());
        };
        let include_open_attempt = members.optional("include_open_attempt", member::boolean);
        members.finish(Some(Self {
            include_open_attempt,
        }))
    }
}

#[utoipa::path(
    post,
    path = "/examinations/{examination}/entries/{entry}/access-code",
    operation_id = "replace_access_code",
    tag = "examinations",
    summary = "Replace an access code",
    description = "Gives an entry of a published or closed examination a new access code, which the answer \
                   discloses, and from then on refuses the earlier one. Every entry token of the entry ends too, \
                   `replaced`, but that of the browser that has an open attempt, unless `include_open_attempt` asks \
                   for it. An entry that waited is `admitted` \
                   with an open attempt; otherwise it is `absent`, or `completed` when it has completed an attempt, \
                   as is one admitted with none open.",
    params(
        ("examination" = ExaminationId, Path, description = "The examination"),
        ("entry" = EntryId, Path, description = "The entry"),
        IdempotencyKey,
    ),
    request_body = Option<ReplaceAccessCode>,
    responses(
        (status = 200, description = "The entry, with its new access code", body = ReplacedAccessCode),
        (status = 403, description = ENTRY_NOT_ASSIGNED),
        (status = 409, description = "The examination is a draft, whose entries have no access code: `examination_not_published`"),
        KernelProblems,
    ),
    security(("staff_session" = ["entries:write"]), ("platform_credential" = ["entries:write"])),
)]
pub(crate) async fn replace(
    State(state): State<ApiState>,
    authenticated: Authenticated,
    key: IdempotencyKey,
    PathIds(examination, entry): PathIds<ExaminationId, EntryId>,
    members: Result<Option<Members<ApiError>>, ApiError>,
) -> Result<Json<ReplacedAccessCode>, ApiError> {
    let puts_out = ReplaceAccessCode::read(members?)?.include_open_attempt == Some(true);
    let organization = authenticated.organization();
    let once = key.of(fingerprint(
        "replace access code",
        &[
            examination.uuid().as_bytes(),
            entry.uuid().as_bytes(),
            &[u8::from(puts_out)],
        ],
    ));
    let actor = authenticated.actor();
    let replaced = act_once(
        &state.database,
        organization,
        actor,
        Access::Scope(Scope::EntriesWrite),
        &once,
        entry.to_string(),
        async |transaction| {
            refuse_draft(&found(transaction, examination).await?)?;
            let held = lock_entry(transaction, actor, examination, entry).await?;
            let issued = issue(&state.secret_keys, organization, entry);
            entries::update_access_code(transaction, slice::from_ref(&issued)).await?;
            let left = admission::replace_entry_tokens(transaction, &held, puts_out).await?;
            let event = left.map(|state| admission::refused_event(examination, entry, state));
            Ok(Changed::new(
                Json(ReplacedAccessCode {
                    entry,
                    entry_url: Some(entry_url(&state, &issued.access_code)),
                    access_code: Some(issued.access_code),
                }),
                AuditRecord::new("entry.replace_access_code", &entry),
                event.into_iter().collect(),
            )
            .notifying([Subject::Entry(entry)]))
        },
        async |_| {
            Ok(Json(ReplacedAccessCode {
                entry,
                access_code: None,
                entry_url: None,
            }))
        },
    )
    .await?;
    if puts_out {
        revoke_open_attempt(&state.tenant(organization), entry).await?;
    }
    Ok(replaced)
}

/// Has the kernel refuse every candidate session token of the open attempt of
/// `entry`, if it has one. A browser whose entry token has not ended takes the
/// attempt again with it.
async fn revoke_open_attempt(tenant: &Tenant, entry: EntryId) -> Result<(), ApiError> {
    let mut transaction = tenant.begin().await?;
    let held = entries::load(&mut transaction, entry).await?;
    transaction.commit().await?;
    let open = held.filter(|held| held.open_attempt);
    let Some(attempt) = open.and_then(|held| held.attempt) else {
        return Ok(());
    };
    let client = tenant.client().await?;
    match client.revoke_candidate_session_tokens(&attempt).await {
        Err(error) if !error.is_refused_with(&ProblemCode::NotFound) => {
            Err(kernel::failure(&error))
        }
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use provatia_service::sealing::KEY_BYTES;

    use super::*;

    /// platform/entries#Code typed in lower case with hyphens
    /// platform/entries#Letter O typed for zero
    #[test]
    fn a_typed_code_is_read_whatever_its_case_its_spaces_and_the_letters_like_digits() {
        assert_eq!(read("7k3m-9qx2-t4hw").as_deref(), Some("7K3M9QX2T4HW"));
        assert_eq!(read("OAIB2C3D4E5F").as_deref(), Some("0A1B2C3D4E5F"));
        assert_eq!(
            read(" oal b2c\u{a0}3d4\u{200b}e5f\u{202c}\t").as_deref(),
            Some("0A1B2C3D4E5F")
        );
        for typed in [
            "",
            "7K3M9QX2T4H",
            "7K3M9QX2T4HWX",
            "7K3M9QX2T4HU",
            "7K3M9QX2T4É",
        ] {
            assert_eq!(read(typed), None, "{typed}");
        }
    }

    #[test]
    fn a_code_is_12_symbols_of_the_alphabet_sealed_for_its_entry() {
        let key = SealingKeys::from(SealingKey::new([0x0f; KEY_BYTES]));
        let organization = OrganizationId::generate();
        let entry = EntryId::generate();

        let issued = issue(&key, organization, entry);

        let code = key
            .open(&issued.sealed, &sealing_context(organization, entry))
            .expect("the code opens for its entry");
        assert_eq!(code.len(), SYMBOLS);
        assert!(code.iter().all(|symbol| ALPHABET.contains(symbol)));
        assert_eq!(issued.digest, digest(key.first(), &code));
        assert!(
            key.open(
                &issued.sealed,
                &sealing_context(organization, EntryId::generate())
            )
            .is_err()
        );
    }
}
