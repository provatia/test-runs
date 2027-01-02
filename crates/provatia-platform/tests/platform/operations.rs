//! The staff operations of the published description, each with what it
//! needs of a request: the rows of the five requirements of
//! `specs/platform/access` that give each scope its operations, the
//! administrator's operations, and a staff member's own. The tables are
//! written here, and the description is held to them.

use std::collections::{BTreeMap, BTreeSet};

use provatia_platform::access::Scope;
use reqwest::Method;
use reqwest::header::{AUTHORIZATION, IF_MATCH};
use serde_json::{Value, json};

use crate::instance::staff_operations::{self, body, filled, identifier_of_none, with_body};
use crate::instance::{Answer, Instance, SendChecked};

/// An operation, as its method and its path's template.
type Named = (&'static str, &'static str);

/// The operations of each scope, but for those of the constants below.
const OF_SCOPES: [(Scope, &[Named]); 19] = [
    (
        Scope::ContentRead,
        &[
            ("GET", "/v1/content"),
            ("GET", "/v1/content/{content}"),
            ("GET", "/v1/content/{content}/versions/{version}"),
            (
                "GET",
                "/v1/content/{content}/versions/{version}/description",
            ),
            ("GET", "/v1/content/{content}/references"),
            ("GET", "/v1/content/{content}/examinations"),
            ("GET", "/v1/question-files/{root}/{path}"),
            ("GET", "/v1/passages/{stimulus}"),
            ("GET", "/v1/question-sets/{section}"),
            ("GET", "/v1/questions/{item}"),
            ("GET", "/v1/test-templates"),
            ("GET", "/v1/test-templates/{template}"),
            ("GET", "/v1/topics"),
            ("GET", "/v1/tests/{test}/assembly"),
            ("GET", "/v1/tests/{test}/questions"),
            ("POST", "/v1/exports"),
            ("POST", "/v1/previews/{preview}/end"),
        ],
    ),
    (
        Scope::CandidatesRead,
        &[
            ("GET", "/v1/candidate-records/{record}"),
            ("GET", "/v1/groups"),
            ("GET", "/v1/groups/{group}"),
        ],
    ),
    (
        Scope::ExaminationsRead,
        &[
            ("GET", "/v1/examinations"),
            ("GET", "/v1/examinations/{examination}"),
            ("GET", "/v1/examinations/{examination}/entries/{entry}"),
            ("GET", "/v1/candidate-records/{record}/additional-times"),
            (
                "GET",
                "/v1/examinations/{examination}/safe-exam-browser-configuration",
            ),
        ],
    ),
    (
        Scope::InvigilationRead,
        &[
            ("GET", "/v1/examinations/{examination}/observation"),
            ("GET", "/v1/examinations/{examination}/observation/counts"),
            ("GET", "/v1/examinations/{examination}/incidents"),
            (
                "GET",
                "/v1/examinations/{examination}/entries/{entry}/observation",
            ),
            (
                "GET",
                "/v1/examinations/{examination}/entries/{entry}/record",
            ),
            ("GET", "/v1/examinations/{examination}/start-code"),
            ("GET", "/v1/examinations/{examination}/report"),
        ],
    ),
    (
        Scope::CoordinationWrite,
        &[("POST", "/v1/examinations/{examination}/start-code")],
    ),
    (
        Scope::MarksRead,
        &[
            ("GET", "/v1/examinations/{examination}/markers/comparison"),
            ("GET", "/v1/responses/{response}/marks"),
        ],
    ),
    (
        Scope::ResultsRead,
        &[
            ("GET", "/v1/attempts/{attempt}/result"),
            ("GET", "/v1/candidate-records/{record}/results"),
            ("GET", "/v1/examinations/{examination}/results"),
            ("GET", "/v1/examinations/{examination}/results/answers"),
            ("GET", "/v1/examinations/{examination}/results/export"),
            ("POST", "/v1/examinations/{examination}/results/reports"),
            ("POST", "/v1/reports/{report_number}/document"),
            ("GET", "/v1/examinations/{examination}/release"),
            ("GET", "/v1/examinations/{examination}/rescoring/changes"),
        ],
    ),
    (Scope::EventsRead, &[("GET", "/v1/events")]),
    (Scope::AuditRead, &[("GET", "/v1/audit-records")]),
    (
        Scope::ContentWrite,
        &[
            ("POST", "/v1/packages"),
            ("PATCH", "/v1/content/{content}"),
            ("POST", "/v1/passages"),
            ("POST", "/v1/passages/{stimulus}/versions"),
            ("POST", "/v1/question-files"),
            ("POST", "/v1/question-sets"),
            ("POST", "/v1/question-sets/{section}/versions"),
            ("POST", "/v1/questions"),
            ("POST", "/v1/questions/{item}/versions"),
            ("POST", "/v1/test-templates/{template}/tests"),
            ("POST", "/v1/tests"),
            ("POST", "/v1/tests/{test}/versions"),
            ("POST", "/v1/tests/{test}/question-exchanges"),
            ("DELETE", "/v1/content/{content}"),
        ],
    ),
    (
        Scope::CandidatesWrite,
        &[
            ("POST", "/v1/candidate-records"),
            ("POST", "/v1/candidate-records/import"),
            ("PATCH", "/v1/candidate-records/{record}"),
            ("PUT", "/v1/candidate-records/{record}/photo"),
            ("DELETE", "/v1/candidate-records/{record}/photo"),
            ("POST", "/v1/groups"),
            ("PATCH", "/v1/groups/{group}"),
            ("DELETE", "/v1/groups/{group}"),
            ("POST", "/v1/groups/{group}/members"),
            ("DELETE", "/v1/groups/{group}/members/{record}"),
        ],
    ),
    (
        Scope::ExaminationsWrite,
        &[
            ("POST", "/v1/examinations/{examination}/publication"),
            ("POST", "/v1/examinations/{examination}/close"),
        ],
    ),
    (
        Scope::EntriesWrite,
        &[
            ("POST", "/v1/examinations/{examination}/room-change"),
            ("POST", "/v1/examinations/{examination}/entries"),
            ("DELETE", "/v1/examinations/{examination}/entries/{entry}"),
            ("PATCH", "/v1/examinations/{examination}/entries/{entry}"),
            (
                "POST",
                "/v1/examinations/{examination}/entries/{entry}/access-code",
            ),
        ],
    ),
    (
        Scope::AdmissionWrite,
        &[
            ("POST", "/v1/examinations/{examination}/admission"),
            (
                "POST",
                "/v1/examinations/{examination}/entries/{entry}/admission",
            ),
            (
                "POST",
                "/v1/examinations/{examination}/entries/{entry}/refusal",
            ),
            (
                "GET",
                "/v1/examinations/{examination}/entries/{entry}/photo",
            ),
        ],
    ),
    (
        Scope::InvigilationWrite,
        &[
            (
                "GET",
                "/v1/examinations/{examination}/safe-exam-browser-quit-password",
            ),
            ("POST", "/v1/examinations/{examination}/suspension"),
            ("POST", "/v1/examinations/{examination}/incidents"),
            ("POST", "/v1/examinations/{examination}/resumption"),
            ("POST", "/v1/examinations/{examination}/time"),
            (
                "POST",
                "/v1/examinations/{examination}/entries/{entry}/suspension",
            ),
            (
                "POST",
                "/v1/examinations/{examination}/entries/{entry}/resumption",
            ),
            (
                "POST",
                "/v1/examinations/{examination}/entries/{entry}/time",
            ),
            (
                "POST",
                "/v1/examinations/{examination}/entries/{entry}/termination",
            ),
            (
                "POST",
                "/v1/examinations/{examination}/entries/{entry}/incidents",
            ),
        ],
    ),
    (
        Scope::MarksWrite,
        &[
            ("GET", "/v1/examinations-to-mark"),
            ("GET", "/v1/examinations-marked"),
            ("GET", "/v1/examinations/{examination}/own-marks"),
            ("GET", "/v1/examinations/{examination}/marking-progress"),
            (
                "POST",
                "/v1/examinations/{examination}/items/{item_key}/next-response",
            ),
            (
                "POST",
                "/v1/examinations/{examination}/items/{item_key}/next-adjudication",
            ),
            ("GET", "/v1/responses/{response}"),
            ("GET", "/v1/responses/{response}/files/{file}"),
            ("DELETE", "/v1/responses/{response}/reservation"),
            ("POST", "/v1/responses/{response}/marks"),
            ("PUT", "/v1/responses/{response}/own-mark"),
        ],
    ),
    (
        Scope::ResultsRelease,
        &[
            ("POST", "/v1/examinations/{examination}/hold"),
            ("POST", "/v1/examinations/{examination}/release"),
            (
                "POST",
                "/v1/examinations/{examination}/entries/{entry}/termination-lifting",
            ),
        ],
    ),
    (
        Scope::ResultsWrite,
        &[
            ("GET", "/v1/examinations/{examination}/corrected-content"),
            ("GET", "/v1/examinations/{examination}/annulments/{item}"),
            ("POST", "/v1/examinations/{examination}/rescoring"),
            ("POST", "/v1/examinations/{examination}/key-confirmation"),
            ("POST", "/v1/examinations/{examination}/cohort-scoring"),
            ("POST", "/v1/responses/{response}/corrections"),
            ("PUT", "/v1/attempts/{attempt}/result/outcomes/{outcome}"),
            (
                "PUT",
                "/v1/examinations/{examination}/entries/{entry}/outcomes/{outcome}",
            ),
        ],
    ),
    (
        Scope::RecordsDelete,
        &[("DELETE", "/v1/candidate-records/{record}")],
    ),
];

/// The deletion of an examination, which needs `records:delete` when it is
/// closed and `examinations:write` otherwise.
const DELETE_EXAMINATION: Named = ("DELETE", "/v1/examinations/{examination}");

/// The withdrawal of an entry and its reinstatement, which need
/// `results:release` when the examination is closed and `entries:write`
/// otherwise.
const OF_WITHDRAWALS: [Named; 2] = [
    (
        "POST",
        "/v1/examinations/{examination}/entries/{entry}/withdrawal",
    ),
    (
        "POST",
        "/v1/examinations/{examination}/entries/{entry}/reinstatement",
    ),
];

/// The reading of an item as a candidate answered it, and of a file they
/// uploaded, which needs besides `results:read` either `content:read` or, once
/// the examination is closed, `results:release`.
const OF_WHAT_WAS_ANSWERED: [Named; 2] = [
    ("GET", "/v1/attempts/{attempt}/result/items/{item_key}"),
    ("GET", "/v1/attempts/{attempt}/files/{file}"),
];

/// The copy of what is held about a candidate, which needs the scope of each
/// part of it.
const EXPORT_CANDIDATE: Named = ("GET", "/v1/candidate-records/{record}/export");

/// The creation and the change of an examination, which need
/// `examinations:write`, and besides `results:release` to release results
/// at completion or to offer to cancel them, and `content:read` to state
/// cohort scores.
const STATING_EXAMINATIONS: [Named; 2] = [
    ("POST", "/v1/examinations"),
    ("PATCH", "/v1/examinations/{examination}"),
];

/// The candidate records, which need `candidates:read`, and besides
/// `examinations:read` to be limited to those that lack a photo for an
/// examination.
const LIST_CANDIDATE_RECORDS: Named = ("GET", "/v1/candidate-records");

/// The entries of an examination, which need `examinations:read`, and besides
/// `candidates:read` to be limited to a reference.
const LIST_ENTRIES: Named = ("GET", "/v1/examinations/{examination}/entries");

/// The access codes of an examination, which need `entries:write`, and
/// besides `candidates:read` to be limited to a reference.
const LIST_ACCESS_CODES: Named = ("GET", "/v1/examinations/{examination}/access-codes");

/// The list of candidates of an examination, which needs `candidates:write`
/// and `entries:write`, and besides `results:write` to give a score.
const IMPORT_ENTRIES: Named = ("POST", "/v1/examinations/{examination}/entries/import");

/// The move of an entry, which needs `entries:write`, and besides
/// `invigilation:write` where its attempt is open.
const MOVE_ENTRY: Named = (
    "POST",
    "/v1/examinations/{examination}/entries/{entry}/move",
);

/// The start of a preview, which needs `content:read`, and besides
/// `content:write` for a question the request states.
const START_PREVIEW: Named = ("POST", "/v1/previews");

/// The reading of the tests, which `examinations:write` or `content:read`
/// allows.
const TESTS: [Named; 2] = [("GET", "/v1/tests"), ("GET", "/v1/tests/{test}")];

/// The administrator's operations ("Administration of staff and platform
/// credentials", `specs/platform/candidates` "Photos held by choice", and
/// `specs/platform/marking` "Markers of an examination").
const ADMINISTRATION: [Named; 17] = [
    ("GET", "/v1/organization"),
    ("PATCH", "/v1/organization"),
    ("GET", "/v1/examinations/{examination}/markers"),
    ("PUT", "/v1/examinations/{examination}/markers"),
    ("GET", "/v1/staff-members"),
    ("POST", "/v1/staff-members"),
    ("POST", "/v1/staff-members/import"),
    ("GET", "/v1/staff-members/{staff_member}"),
    ("PATCH", "/v1/staff-members/{staff_member}"),
    ("POST", "/v1/staff-members/{staff_member}/activation"),
    ("POST", "/v1/staff-members/{staff_member}/deactivation"),
    ("DELETE", "/v1/staff-members/{staff_member}/name"),
    ("POST", "/v1/staff-members/{staff_member}/reset"),
    ("GET", "/v1/platform-credentials"),
    ("POST", "/v1/platform-credentials"),
    ("GET", "/v1/platform-credentials/{credential}"),
    ("POST", "/v1/platform-credentials/{credential}/revocation"),
];

/// The signature of a report, which is a staff member's alone.
const SIGN_REPORT: Named = ("POST", "/v1/examinations/{examination}/report/signatures");

/// The operations a staff session performs whatever its roles ("A staff
/// member's own operations").
const OWN: [Named; 8] = [
    ("GET", "/v1/me"),
    ("PATCH", "/v1/me"),
    ("POST", "/v1/me/confirmation"),
    ("POST", "/v1/me/password"),
    ("GET", "/v1/me/staff-sessions"),
    ("DELETE", "/v1/me/staff-sessions/{staff_session}"),
    ("POST", "/v1/me/staff-sessions/end-others"),
    ("POST", "/v1/sign-out"),
];

/// What an operation needs of a request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Needs {
    /// The scope.
    Scope(Scope),
    /// The first scope, and either of the two others, of which a refusal names
    /// the first.
    AndEither(Scope, [Scope; 2]),
    /// Each of the scopes, the first asked for first.
    Each(&'static [Scope]),
    /// Either of the scopes; a refusal names the first.
    Either([Scope; 2]),
    /// The second scope for a closed examination, the first for any other, and
    /// either to learn that there is none.
    ByState([Scope; 2]),
    /// Each of the first scopes, and each of the others for what the request
    /// states.
    ByRequest(&'static [Scope], &'static [Scope]),
    /// The scope, in a staff session.
    StaffMember(Scope),
    /// The administrator role.
    Administrator,
    /// Nothing: the operation is the staff member's own.
    Own,
}

impl Needs {
    /// The scopes the description of the 403 response names.
    fn described(self) -> BTreeSet<&'static str> {
        match self {
            Self::Scope(scope) | Self::StaffMember(scope) => BTreeSet::from([scope.name()]),
            Self::Either(scopes) | Self::ByState(scopes) => {
                scopes.iter().map(|scope| scope.name()).collect()
            }
            Self::Each(scopes) => scopes.iter().map(|scope| scope.name()).collect(),
            Self::ByRequest(scopes, stated) => {
                let named = scopes.iter().chain(stated);
                named.map(|scope| scope.name()).collect()
            }
            Self::AndEither(first, [second, third]) => {
                [first, second, third].map(Scope::name).into()
            }
            Self::Administrator | Self::Own => BTreeSet::new(),
        }
    }

    /// The scopes a request that names no resource needs, in the order they
    /// are asked for, each of which it is refused without; none for one
    /// that either of two scopes allows.
    pub(crate) fn scopes(&self) -> &[Scope] {
        match self {
            Self::Scope(scope) | Self::StaffMember(scope) => std::slice::from_ref(scope),
            Self::AndEither(first, _) => std::slice::from_ref(first),
            Self::Each(scopes) | Self::ByRequest(scopes, _) => scopes,
            Self::Either(_) | Self::ByState(_) | Self::Administrator | Self::Own => &[],
        }
    }

    /// Each choice of scopes that opens the operation to a credential whose
    /// request names no resource and states nothing that needs another.
    pub(crate) fn sufficing(self) -> Vec<Vec<Scope>> {
        match self {
            Self::Either(scopes) | Self::ByState(scopes) => scopes.map(|scope| vec![scope]).into(),
            Self::AndEither(first, scopes) => scopes.map(|scope| vec![first, scope]).into(),
            Self::StaffMember(_) | Self::Administrator | Self::Own => Vec::new(),
            _ => vec![self.scopes().to_vec()],
        }
    }

    /// The scope a refusal of `held` names, if it is refused for its
    /// scopes.
    pub(crate) fn refused(self, held: &[Scope]) -> Option<Scope> {
        let lacking = |scopes: &[Scope]| {
            let mut asked = scopes.iter();
            asked.find(|scope| !held.contains(scope)).copied()
        };
        match self {
            Self::Either(scopes) | Self::ByState(scopes) | Self::AndEither(_, scopes) => {
                let either = scopes.iter().any(|scope| held.contains(scope));
                lacking(self.scopes()).or((!either).then_some(scopes[0]))
            }
            _ => lacking(self.scopes()),
        }
    }

    /// The security requirements of the description: the secrets that may
    /// make the request, each with the scopes every such request needs.
    fn security(self) -> Value {
        let each = |scopes: &[Scope]| {
            let names: Vec<&str> = scopes.iter().map(|scope| scope.name()).collect();
            [
                json!({ "staff_session": names }),
                json!({ "platform_credential": names }),
            ]
        };
        match self {
            Self::Scope(scope) => json!(each(&[scope])),
            Self::Each(scopes) | Self::ByRequest(scopes, _) => json!(each(scopes)),
            Self::ByState([first, second]) | Self::Either([first, second]) => {
                json!([each(&[first]), each(&[second])].concat())
            }
            Self::AndEither(first, [second, third]) => {
                json!([each(&[first, second]), each(&[first, third])].concat())
            }
            Self::StaffMember(scope) => json!([{ "staff_session": [scope.name()] }]),
            Self::Administrator | Self::Own => json!([{ "staff_session": [] }]),
        }
    }
}

/// A staff operation of the description.
#[derive(Debug)]
pub(crate) struct Operation {
    pub(crate) method: Method,
    pub(crate) template: String,
    pub(crate) needs: Needs,
}

/// What the tables say each operation needs, by its method and its path.
fn table() -> BTreeMap<Named, Needs> {
    let of_scopes = OF_SCOPES
        .into_iter()
        .flat_map(|(scope, named)| named.iter().map(move |named| (*named, Needs::Scope(scope))));
    let deletion = Needs::ByState([Scope::ExaminationsWrite, Scope::RecordsDelete]);
    let withdrawing = Needs::ByState([Scope::EntriesWrite, Scope::ResultsRelease]);
    let answered = Needs::AndEither(
        Scope::ResultsRead,
        [Scope::ContentRead, Scope::ResultsRelease],
    );
    let copying = Needs::Each(&[
        Scope::CandidatesRead,
        Scope::AuditRead,
        Scope::ExaminationsRead,
        Scope::InvigilationRead,
        Scope::ResultsRead,
        Scope::ContentRead,
        Scope::MarksRead,
        Scope::AdmissionWrite,
    ]);
    let stating = Needs::ByRequest(
        &[Scope::ExaminationsWrite],
        &[Scope::ResultsRelease, Scope::ContentRead],
    );
    let listing_records = Needs::ByRequest(&[Scope::CandidatesRead], &[Scope::ExaminationsRead]);
    let listing_entries = Needs::ByRequest(&[Scope::ExaminationsRead], &[Scope::CandidatesRead]);
    let listing_codes = Needs::ByRequest(&[Scope::EntriesWrite], &[Scope::CandidatesRead]);
    let importing = Needs::ByRequest(
        &[Scope::CandidatesWrite, Scope::EntriesWrite],
        &[Scope::ResultsWrite],
    );
    let moving = Needs::ByRequest(&[Scope::EntriesWrite], &[Scope::InvigilationWrite]);
    let previewing = Needs::ByRequest(&[Scope::ContentRead], &[Scope::ContentWrite]);
    let signing = Needs::StaffMember(Scope::InvigilationWrite);
    let others = [
        (DELETE_EXAMINATION, deletion),
        (LIST_CANDIDATE_RECORDS, listing_records),
        (LIST_ENTRIES, listing_entries),
        (LIST_ACCESS_CODES, listing_codes),
        (IMPORT_ENTRIES, importing),
        (MOVE_ENTRY, moving),
        (START_PREVIEW, previewing),
        (SIGN_REPORT, signing),
        (EXPORT_CANDIDATE, copying),
    ]
    .into_iter()
    .chain(OF_WITHDRAWALS.map(|named| (named, withdrawing)))
    .chain(OF_WHAT_WAS_ANSWERED.map(|named| (named, answered)))
    .chain(STATING_EXAMINATIONS.map(|named| (named, stating)))
    .chain(TESTS.map(|named| {
        (
            named,
            Needs::Either([Scope::ExaminationsWrite, Scope::ContentRead]),
        )
    }))
    .chain(ADMINISTRATION.map(|named| (named, Needs::Administrator)))
    .chain(OWN.map(|named| (named, Needs::Own)));
    let mut table = BTreeMap::new();
    for (named, needs) in of_scopes.chain(others) {
        let earlier = table.insert(named, needs);
        assert_eq!(earlier, None, "{named:?} is in two rows");
    }
    table
}

/// Each way `description` departs from the tables: a staff operation in none
/// of them, an operation of a table it does not have, a 403 response that
/// names other scopes, or no administrator role, than the table does, and
/// security requirements with other secrets or scopes.
pub(crate) fn departures(description: &Value) -> Vec<String> {
    let table = table();
    let described: BTreeMap<(String, String), String> =
        staff_operations::staff_operations(description)
            .into_iter()
            .map(|operation| {
                let named = (operation.method.to_string(), operation.template);
                (named, operation.refusal)
            })
            .collect();
    let mut departures = Vec::new();
    for ((method, template), refusal) in &described {
        let Some(needs) = table.get(&(method.as_str(), template.as_str())) else {
            departures.push(format!("{method} {template} is in no row"));
            continue;
        };
        let named: BTreeSet<&str> = Scope::ALL
            .iter()
            .map(|scope| scope.name())
            .filter(|scope| refusal.contains(&format!("`{scope}`")))
            .collect();
        if named != needs.described() {
            departures.push(format!(
                "{method} {template} needs {:?}, and its 403 response names {named:?}",
                needs.described()
            ));
        }
        if refusal.contains("`administrator_required`") != (*needs == Needs::Administrator) {
            departures.push(format!(
                "{method} {template} and its 403 response differ on the administrator role"
            ));
        }
        let security = &description["paths"][template][method.to_lowercase()]["security"];
        if *security != needs.security() {
            departures.push(format!(
                "{method} {template} needs {}, and its security requirements are {security}",
                needs.security()
            ));
        }
    }
    departures.extend(
        table
            .keys()
            .filter(|(method, template)| {
                !described.contains_key(&((*method).to_owned(), (*template).to_owned()))
            })
            .map(|(method, template)| format!("the API has no {method} {template}")),
    );
    departures
}

/// Every staff operation, signing out last, since it ends the session the
/// others use.
pub(crate) fn staff_operations() -> Vec<Operation> {
    let mut operations: Vec<Operation> = table()
        .into_iter()
        .map(|((method, template), needs)| Operation {
            method: Method::from_bytes(method.as_bytes()).expect("a method"),
            template: template.to_owned(),
            needs,
        })
        .collect();
    operations.sort_by_key(|operation| operation.template == "/v1/sign-out");
    operations
}

/// The JSON body `operation` is sent with, if any, naming no candidate
/// record there is.
pub(crate) fn body_of(operation: &Operation) -> Option<Value> {
    body(
        &operation.method,
        &operation.template,
        &identifier_of_none("record"),
    )
}

/// Whether the operation reads a JSON body, as `description` says.
pub(crate) fn takes_json(description: &Value, operation: &Operation) -> bool {
    let method = operation.method.as_str().to_lowercase();
    let content =
        &description["paths"][&operation.template][method.as_str()]["requestBody"]["content"];
    content.get("application/json").is_some()
        || content.get("application/merge-patch+json").is_some()
}

/// What a request is sent with.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Calling<'a> {
    /// The staff session of this secret.
    Session(&'a str),
    /// The platform credential of this secret.
    Credential(&'a str),
}

/// The answer to `operation` sent with `calling`, its path naming no
/// resource.
pub(crate) async fn answer(
    instance: &Instance,
    calling: Calling<'_>,
    operation: &Operation,
) -> Answer {
    answer_at(
        instance,
        calling,
        operation,
        &filled(&operation.template, identifier_of_none),
    )
    .await
}

/// The answer to `operation` sent with `calling` to `path`.
pub(crate) async fn answer_at(
    instance: &Instance,
    calling: Calling<'_>,
    operation: &Operation,
    path: &str,
) -> Answer {
    let request = match calling {
        Calling::Session(session) => instance.with_session(operation.method.clone(), path, session),
        Calling::Credential(secret) => instance
            .request(operation.method.clone(), path)
            .header(AUTHORIZATION, format!("Bearer {secret}")),
    };
    // A change, or a signature, asks whom the operation is open to, made on
    // the resource whatever it is.
    let request = request.header(IF_MATCH, "*");
    with_body(request, &operation.method, body_of(operation).as_ref())
        .send_checked()
        .await
}
