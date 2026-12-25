//! Access codes: 12 symbols of an alphabet of 32, chosen at random, which
//! a candidate types to enter their examination; their disclosure, which an
//! invigilator prints for the examination room, and the replacement of one.

use std::collections::HashMap;
use std::fmt;
use std::slice;

use axum::Json;
use axum::extract::rejection::QueryRejection;
use axum::extract::{FromRef, Query, State};
use axum::http::header::CONTENT_TYPE;
use axum::response::{IntoResponse, Response};
use provatia_api::{InvalidField, Page, PageQuery, RequestError, fingerprint};
use provatia_service::log;
use provatia_service::sealing::{OpenError, SealingKey, SealingKeys};
use serde::{Deserialize, Serialize};
use serde_json::json;
use utoipa::ToSchema;

use super::endpoints::{not_published, published, unknown};
use super::entries::endpoints::lock_entry;
use super::{ExaminationState, entries};
use crate::access::Scope;
use crate::api::authenticated::Authenticated;
use crate::api::change::{Access, Changed, act_once, change, held_scopes};
use crate::api::idempotency::IdempotencyKey;
use crate::api::path_id::{PathId, PathIds};
use crate::api::problem::{
    ApiError, ExaminationsWriteAssignedChangeProblems, ExaminationsWriteProblems, Problem,
    ServiceProblems,
};
use crate::candidates::{self, CandidateQuery};
use crate::csv;
use crate::id::{EntryId, ExaminationId, OrganizationId};
use crate::records::AuditRecord;
use crate::staff::assignments;
use crate::state::{ApiState, PublicUrl};

/// The symbols of an access code: the digits and the capital letters
/// without `I`, `L`, `O`, and `U`.
pub(crate) const ALPHABET: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";
/// The symbols of an access code: 60 bits.
pub const SYMBOLS: usize = 12;

/// An entry's access code, with what storage holds of it: the code sealed,
/// and its digest.
pub struct IssuedCode {
    /// The entry the code admits.
    pub entry: EntryId,
    /// The code, as a candidate types it.
    pub access_code: String,
    /// The code sealed under the key, for the entry alone.
    pub sealed: Vec<u8>,
    /// The digest, keyed by the key, by which the entry page finds the
    /// entry.
    pub digest: [u8; 32],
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
/// case, spaces, or hyphens, with `I` and `L` as `1` and `O` as `0`; `None`
/// when that is no access code.
///
/// # Examples
///
/// ```
/// use provatia_platform::examinations::access_codes::read;
///
/// assert_eq!(read("7k3m-9qx2-t4hw").as_deref(), Some("7K3M9QX2T4HW"));
/// assert_eq!(read("OAIB 2C3D 4E5F").as_deref(), Some("0A1B2C3D4E5F"));
/// assert_eq!(read("7K3M9QX2T4H"), None);
/// ```
#[must_use]
pub fn read(typed: &str) -> Option<String> {
    read_symbols(typed, SYMBOLS)
}

/// `symbols` symbols of the alphabet of access codes, drawn at random, as a
/// score report's number is too.
///
/// # Panics
///
/// Panics if the operating system cannot supply random bytes.
#[must_use]
pub(crate) fn draw(symbols: usize) -> String {
    let mut random = vec![0; symbols];
    getrandom::fill(&mut random).expect("the operating system supplies random bytes");
    symbols_of(&random)
}

/// The symbols of the alphabet of access codes that `bytes` give, one for
/// each byte taken modulo 32, which leaves each symbol of uniform bytes
/// uniform, since 256 is a multiple of 32.
#[must_use]
pub(crate) fn symbols_of(bytes: &[u8]) -> String {
    bytes
        .iter()
        .map(|byte| char::from(ALPHABET[usize::from(byte % 32)]))
        .collect()
}

/// The `symbols` symbols of the alphabet of access codes `typed` holds,
/// read as [`read`] reads an access code; `None` when it holds no such
/// symbols.
#[must_use]
pub(crate) fn read_symbols(typed: &str, symbols: usize) -> Option<String> {
    let code: String = typed
        .chars()
        .filter(|character| !character.is_whitespace() && *character != '-')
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
#[must_use]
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
/// interface under `public_url`: the code is its fragment, which reaches no
/// server.
fn entry_url(public_url: &PublicUrl, access_code: &str) -> String {
    let mut url = public_url.candidate_interface();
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
    /// The access code, 12 symbols of the digits and the capital letters
    /// other than `I`, `L`, `O`, and `U`.
    access_code: String,
    /// The link that enters with the code by itself, whose fragment, the
    /// code, reaches no server; a printed slip holds it as a QR code.
    entry_url: String,
}

/// The access codes of an examination's entries, as a file gives them.
struct AccessCodes {
    /// Each entry's access code, in order of the candidates' references
    /// where they are given, and of the entry numbers otherwise.
    access_codes: Vec<DisclosedAccessCode>,
    /// Whether the codes are given with the candidates' names.
    named: bool,
}

impl AccessCodes {
    /// The access codes as comma-separated values, with a first line that
    /// names the columns: the candidates' references and names only where
    /// they are given.
    fn to_csv(&self) -> String {
        let number = |code: &DisclosedAccessCode| {
            code.entry_number
                .map_or_else(String::new, |number| number.to_string())
        };
        if self.named {
            let columns = [
                "entry_number",
                "reference",
                "name",
                "access_code",
                "entry_url",
            ]
            .map(str::to_owned);
            let rows = self.access_codes.iter().map(|code| {
                [
                    number(code),
                    code.reference.clone().unwrap_or_default(),
                    code.name.clone().unwrap_or_default(),
                    code.access_code.clone(),
                    code.entry_url.clone(),
                ]
            });
            csv::write(std::iter::once(columns).chain(rows))
        } else {
            let columns = ["entry_number", "access_code", "entry_url"].map(str::to_owned);
            let rows = self.access_codes.iter().map(|code| {
                [
                    number(code),
                    code.access_code.clone(),
                    code.entry_url.clone(),
                ]
            });
            csv::write(std::iter::once(columns).chain(rows))
        }
    }
}

provatia_api::named_values! {
    /// What the access codes are written in.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub(crate) enum Format(
        "a format of access codes",
        "What access codes are written in: JSON or comma-separated values."
    ) {
        /// JSON.
        Json = "json",
        /// Comma-separated values.
        Csv = "csv",
    }
}

/// How a disclosure is asked for.
#[derive(Debug, Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub(crate) struct DisclosureQuery {
    /// `json`, the format when omitted, or `csv` for comma-separated values.
    #[param(inline, value_type = Option<Format>, nullable = false)]
    format: Option<String>,
}

impl DisclosureQuery {
    /// The format asked for.
    fn validate(self) -> Result<Format, ApiError> {
        self.format.map_or(Ok(Format::Json), |format| {
            format.parse::<Format>().map_err(|error| {
                RequestError::Invalid(vec![InvalidField::new("format", error.to_string())]).into()
            })
        })
    }
}

#[utoipa::path(
    get,
    path = "/examinations/{examination}/access-codes",
    operation_id = "disclose_access_codes",
    tag = "examinations",
    summary = "Disclose the access codes of an examination",
    description = "The access code of each entry of a published or closed examination that is not withdrawn, with the entry's \
                   number and the link that enters with the code by itself, and to a request with `candidates:read` \
                   with its candidate's name and reference: as JSON, \
                   a page at a time in the order of the entries' identifiers; or as comma-separated values, every \
                   code in one file, which takes no `limit` or `cursor`, to a request with `candidates:read` in \
                   order of reference with the first line `entry_number,reference,name,access_code,entry_url`, and to \
                   one without in order of entry number with the first line `entry_number,access_code,entry_url`. In an \
                   examination with rooms, an invigilator or a coordinator who is not an administrator receives the \
                   codes of the entries their assignments cover alone. Each disclosure is recorded in the audit \
                   trail.",
    params(("examination" = ExaminationId, Path, description = "The examination"), DisclosureQuery, PageQuery),
    responses(
        (status = 200, description = "The access codes", content((Page<DisclosedAccessCode> = "application/json"), (String = "text/csv"))),
        (status = 400, description = "The path or the query cannot be decoded: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        ExaminationsWriteProblems,
        (status = 404, description = "No examination of the organisation has the identifier, or it names another type: `not_found`", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "The examination is a draft, whose entries have no access code: `examination_not_published`", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "The format is none of those named, or the limit or the cursor is invalid: `invalid_request`", body = Problem, content_type = "application/problem+json"),
        ServiceProblems,
    ),
    security(("staff_session" = ["examinations:write"]), ("platform_credential" = ["examinations:write"])),
)]
pub(crate) async fn disclose(
    State(state): State<ApiState>,
    authenticated: Authenticated,
    PathId(examination): PathId<ExaminationId>,
    query: Result<Query<DisclosureQuery>, QueryRejection>,
    page: Result<Query<PageQuery>, QueryRejection>,
) -> Result<Response, ApiError> {
    let format = query?.0.validate()?;
    let page = page?.0.validate()?;
    // A file holds every code; a page of JSON, those of its page.
    let paged = (format == Format::Json).then_some(page);
    let organization = authenticated.organization();
    let actor = authenticated.actor();
    let disclosed = change(
        &state.database,
        organization,
        actor,
        Access::Scope(Scope::ExaminationsWrite),
        async |transaction| {
            let examination = super::load(transaction, examination)
                .await?
                .ok_or_else(|| unknown(examination))?;
            if examination.state == ExaminationState::Draft {
                return Err(not_published(examination.id));
            }
            let covered = assignments::coverage(transaction, actor, examination.id).await?;
            let sealed =
                entries::list_access_codes(transaction, examination.id, covered.rooms(), paged)
                    .await?;
            let sealed = match paged {
                Some(page) => page.page(sealed, |code| code.entry.uuid().as_u128()),
                None => Page {
                    data: sealed,
                    next_cursor: None,
                },
            };
            // Names follow `candidates:read`, as in a list of entries.
            let named = held_scopes(transaction, actor)
                .await?
                .contains(&Scope::CandidatesRead);
            let records: HashMap<_, _> = if named {
                let entered: Vec<_> = sealed
                    .data
                    .iter()
                    .map(|code| code.candidate_record)
                    .collect();
                candidates::list(transaction, &CandidateQuery::of(&entered))
                    .await?
                    .into_iter()
                    .map(|record| (record.id, record))
                    .collect()
            } else {
                HashMap::new()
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
                    entry_url: entry_url(&PublicUrl::from_ref(&state), &access_code),
                    access_code,
                });
            }
            if paged.is_none() {
                if named {
                    disclosed.sort_by(|a, b| a.reference.cmp(&b.reference));
                } else {
                    disclosed.sort_by_key(|code| code.entry_number);
                }
            }
            Ok(Changed::recorded(
                (
                    AccessCodes {
                        access_codes: disclosed,
                        named,
                    },
                    sealed.next_cursor,
                ),
                AuditRecord::new("examination.disclose_access_codes", &examination.id),
            ))
        },
    )
    .await?;
    let (codes, next_cursor) = disclosed;
    Ok(match format {
        Format::Json => Json(Page {
            data: codes.access_codes,
            next_cursor,
        })
        .into_response(),
        Format::Csv => ([(CONTENT_TYPE, csv::MEDIA_TYPE)], codes.to_csv()).into_response(),
    })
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
}

#[utoipa::path(
    post,
    path = "/examinations/{examination}/entries/{entry}/access-code",
    operation_id = "replace_access_code",
    tag = "examinations",
    summary = "Replace an access code",
    description = "Gives an entry of a published examination a new access code, which the answer discloses, and \
                   from then on refuses the earlier one. An entry token issued for the earlier code stays valid: a \
                   candidate who waits with one is refused or admitted as any other.",
    params(
        ("examination" = ExaminationId, Path, description = "The examination"),
        ("entry" = EntryId, Path, description = "The entry"),
        IdempotencyKey,
    ),
    responses(
        (status = 200, description = "The entry, with its new access code", body = ReplacedAccessCode),
        (status = 400, description = "The path cannot be decoded: `malformed_request`", body = Problem, content_type = "application/problem+json"),
        ExaminationsWriteAssignedChangeProblems,
        (status = 404, description = "No entry of an examination of the organisation has the identifiers: `not_found`", body = Problem, content_type = "application/problem+json"),
        (status = 409, description = "The examination is a draft, whose entries have no access code: `examination_not_published`; or it is closed: `examination_closed`", body = Problem, content_type = "application/problem+json"),
        (status = 422, description = "The `Idempotency-Key` header is invalid: `invalid_request`, or names another request: `idempotency_key_reused`", body = Problem, content_type = "application/problem+json"),
        ServiceProblems,
    ),
    security(("staff_session" = ["examinations:write"]), ("platform_credential" = ["examinations:write"])),
)]
pub(crate) async fn replace(
    State(state): State<ApiState>,
    authenticated: Authenticated,
    key: IdempotencyKey,
    PathIds(examination, entry): PathIds<ExaminationId, EntryId>,
) -> Result<Json<ReplacedAccessCode>, ApiError> {
    let organization = authenticated.organization();
    let once = key.of(fingerprint(
        "replace access code",
        &[examination.uuid().as_bytes(), entry.uuid().as_bytes()],
    ));
    let actor = authenticated.actor();
    act_once(
        &state.database,
        organization,
        actor,
        Access::Scope(Scope::ExaminationsWrite),
        &once,
        entry.to_string(),
        async |transaction| {
            published(transaction, examination).await?;
            lock_entry(transaction, actor, examination, entry).await?;
            let issued = issue(&state.secret_keys, organization, entry);
            entries::update_access_code(transaction, slice::from_ref(&issued)).await?;
            Ok(Changed::recorded(
                Json(ReplacedAccessCode {
                    entry,
                    access_code: Some(issued.access_code),
                }),
                AuditRecord::new("entry.replace_access_code", &entry),
            ))
        },
        async |_| {
            Ok(Json(ReplacedAccessCode {
                entry,
                access_code: None,
            }))
        },
    )
    .await
}

#[cfg(test)]
mod tests {
    use provatia_service::sealing::KEY_BYTES;

    use super::*;

    /// platform/examinations#Code typed in lower case with hyphens
    /// platform/examinations#Letter O typed for zero
    #[test]
    fn a_typed_code_is_read_whatever_its_case_its_spaces_and_the_letters_like_digits() {
        assert_eq!(read("7k3m-9qx2-t4hw").as_deref(), Some("7K3M9QX2T4HW"));
        assert_eq!(read("OAIB2C3D4E5F").as_deref(), Some("0A1B2C3D4E5F"));
        assert_eq!(
            read(" oal b2c\u{a0}3d4e5f\t").as_deref(),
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
