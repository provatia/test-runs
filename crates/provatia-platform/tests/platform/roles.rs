//! The scopes of each request: the description names for every staff
//! operation the scope of the specification's row, every operation is
//! refused to a platform credential with every other scope and to a staff
//! session of a role that does not give it, and asks for no scope beyond the
//! row, an administrator's operation is refused to every other role and to
//! every platform credential, and a staff member's own operations, the one
//! exception besides, are refused to no role.

use provatia_platform::access::{Role, Scope};
use provatia_platform::id::OrganizationId;
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};

use crate::instance::staff_operations::{filled, identifier_of_none};
use crate::instance::{Answer, Instance, SendChecked};
use crate::operations::{
    Calling, Needs, Operation, answer, answer_at, body_of, departures, staff_operations, takes_json,
};
use crate::support::{KERNEL, description, published_entries};

/// An instance with an organisation, which has an administrator.
struct Office {
    instance: Instance,
    organization: OrganizationId,
    administrator: String,
}

impl Office {
    async fn open() -> Self {
        let instance = Instance::start(KERNEL).await;
        let organization = instance.database.store_organization("Northfield").await;
        Self::of(instance, organization).await
    }

    /// The office of `organization` on `instance`.
    async fn of(instance: Instance, organization: OrganizationId) -> Self {
        let administrator = instance
            .staff_session(organization, "dewi@example.org", &[Role::Administrator])
            .await;
        Self {
            instance,
            organization,
            administrator,
        }
    }

    /// The secret of a platform credential with `scopes`.
    async fn credential(&self, scopes: &[Scope]) -> String {
        let scopes: Vec<&str> = scopes.iter().map(|scope| scope.name()).collect();
        let issued: Value = self
            .instance
            .platform_credential(&self.administrator, &scopes)
            .await;
        issued["secret"].as_str().expect("a secret").to_owned()
    }
}

/// Fails unless `answer`, to `what`, is refused for lacking `scope`, which
/// it names.
fn assert_missing(answer: &Answer, scope: Scope, what: &str) {
    assert_eq!(answer.status(), StatusCode::FORBIDDEN, "{what}");
    let problem: Value = answer.json();
    assert_eq!(problem["code"], "missing_scope", "{what}");
    let named: Vec<&str> = problem["detail"]
        .as_str()
        .expect("a detail")
        .split(|character: char| !character.is_ascii_lowercase() && character != ':')
        .filter(|word| Scope::ALL.iter().any(|scope| scope.name() == *word))
        .collect();
    assert_eq!(named, [scope.name()], "{what}: {problem}");
}

#[test]
fn the_description_names_the_scope_of_each_operations_row() {
    assert_eq!(departures(&description()), Vec::<String>::new());
}

/// An operation added without a row, one taken from the API, one whose 403
/// response names another scope, and one whose security requirements name
/// no scope are each found.
#[test]
fn a_description_that_departs_from_the_rows_is_found() {
    let mut departed = description();
    let paths = departed["paths"].as_object_mut().expect("the paths");
    let events = paths.remove("/v1/events").expect("the event log");
    paths.insert("/v1/telephones".to_owned(), events);
    paths["/v1/groups"]["get"]["responses"]["403"]["description"] =
        json!("The request lacks `content:read`: `missing_scope`");
    paths["/v1/staff-members"]["get"]["responses"]["403"]["description"] =
        json!("The request lacks `candidates:read`: `missing_scope`");
    paths["/v1/audit-records"]["get"]["security"] =
        json!([{ "staff_session": [] }, { "platform_credential": [] }]);

    assert_eq!(
        departures(&departed),
        [
            r#"GET /v1/audit-records needs [{"staff_session":["audit:read"]},{"platform_credential":["audit:read"]}], and its security requirements are [{"staff_session":[]},{"platform_credential":[]}]"#,
            r#"GET /v1/groups needs {"candidates:read"}, and its 403 response names {"content:read"}"#,
            r#"GET /v1/staff-members needs {}, and its 403 response names {"candidates:read"}"#,
            "GET /v1/staff-members and its 403 response differ on the administrator role",
            "GET /v1/telephones is in no row",
            "the API has no GET /v1/events",
        ]
    );
}

/// A handler reads its body before it checks the scope, so an operation
/// sent no body it takes would be refused for that.
#[test]
fn each_operation_that_takes_a_json_body_is_sent_one() {
    let description = description();
    let without: Vec<Operation> = staff_operations()
        .into_iter()
        .filter(|operation| takes_json(&description, operation) && body_of(operation).is_none())
        .collect();
    assert!(without.is_empty(), "{without:?}");
}

/// platform/access#Releasing with a read scope
/// platform/access#Marking with the invigilation scope
/// platform/access#Audit trail with the events scope
/// platform/access#Record of an entry
/// platform/access#Missing scope
/// platform/access#Score changed with the scope that releases
/// platform/access#Question written with a read scope
#[tokio::test]
async fn each_operation_is_refused_a_credential_with_every_scope_but_its_own() {
    let office = Office::open().await;
    let operations = staff_operations();
    for lacking in Scope::ALL {
        let held: Vec<Scope> = Scope::ALL
            .into_iter()
            .filter(|scope| *scope != lacking)
            .collect();
        let secret = office.credential(&held).await;
        for operation in &operations {
            let what = format!(
                "{} {} without {lacking}",
                operation.method, operation.template
            );
            let calling = Calling::Credential(&secret);
            if let Some(named) = operation.needs.refused(&held) {
                let refused = answer(&office.instance, calling, operation).await;
                assert_missing(&refused, named, &what);
            }
        }
    }
}

/// A scope that an operation asks for and its row leaves out is found.
#[tokio::test]
async fn each_operation_is_open_to_a_credential_with_the_scopes_of_its_row_alone() {
    let office = Office::open().await;
    for operation in &staff_operations() {
        for scopes in operation.needs.sufficing() {
            let secret = office.credential(&scopes).await;
            let calling = Calling::Credential(&secret);
            let answered = answer(&office.instance, calling, operation).await;
            assert_ne!(
                answered.status(),
                StatusCode::FORBIDDEN,
                "{} {} with {scopes:?}: {}",
                operation.method,
                operation.template,
                answered.text()
            );
        }
    }
}

/// What a closed examination asks for in place of the scope before, as
/// `records:delete` for its deletion, no other scope stands for.
#[tokio::test]
async fn each_operation_by_state_is_refused_on_a_closed_examination_without_its_scope() {
    let (instance, organization, examination, entries) = published_entries(KERNEL, 1).await;
    // A close asks a kernel, which this suite runs without.
    sqlx::query("UPDATE examinations SET state = 'closed'")
        .execute(&instance.database.pool)
        .await
        .expect("the examination closed");
    let office = Office::of(instance, organization).await;
    let mut by_state = 0;
    for operation in &staff_operations() {
        let Needs::ByState([_, needed]) = operation.needs else {
            continue;
        };
        by_state += 1;
        let held: Vec<Scope> = Scope::ALL
            .into_iter()
            .filter(|scope| *scope != needed)
            .collect();
        let secret = office.credential(&held).await;
        let path = filled(&operation.template, |name| match name {
            "examination" => examination.to_string(),
            "entry" => entries[0].0.to_string(),
            _ => identifier_of_none(name),
        });

        let calling = Calling::Credential(&secret);
        let refused = answer_at(&office.instance, calling, operation, &path).await;

        let what = format!("{} {}", operation.method, operation.template);
        assert_missing(&refused, needed, &what);
    }
    assert_eq!(by_state, 3);
}

/// platform/access#Examination that is gone or published, asked to be deleted
#[tokio::test]
async fn a_credential_that_deletes_closed_examinations_alone_learns_that_one_is_published() {
    let (instance, organization, examination, _) = published_entries(KERNEL, 1).await;
    let office = Office::of(instance, organization).await;
    let secret = office.credential(&[Scope::RecordsDelete]).await;
    let delete = async |examination: String| {
        let path = format!("/v1/examinations/{examination}");
        let request = office.instance.request(Method::DELETE, &path);
        request.bearer_auth(&secret).send_checked().await
    };

    let published = delete(examination.to_string()).await;
    let gone = delete(identifier_of_none("examination")).await;

    let refused = published.json_with(StatusCode::CONFLICT);
    assert_eq!(refused["code"], "examination_published");
    assert_eq!(gone.status(), StatusCode::NOT_FOUND, "{}", gone.text());
}

/// platform/access#Erasure by an invigilator
/// platform/access#Author and the results
/// platform/access#Invigilator and the content
/// platform/access#Invigilator lists staff members
/// platform/marking#Chosen by an invigilator
#[tokio::test]
async fn each_role_is_refused_exactly_the_operations_whose_scope_it_lacks() {
    let operations = staff_operations();
    let office = Office::open().await;
    for (number, role) in Role::ALL.into_iter().enumerate() {
        let session = office
            .instance
            .staff_session(
                office.organization,
                &format!("staff-{number}@example.org"),
                &[role],
            )
            .await;
        for operation in &operations {
            let what = format!("{} {} as {role}", operation.method, operation.template);
            let answer = answer(&office.instance, Calling::Session(&session), operation).await;
            if let Some(lacking) = operation.needs.refused(role.scopes()) {
                assert_missing(&answer, lacking, &what);
            } else if operation.needs == Needs::Administrator && role != Role::Administrator {
                assert_eq!(answer.status(), StatusCode::FORBIDDEN, "{what}");
                let problem: Value = answer.json();
                assert_eq!(problem["code"], "administrator_required", "{what}");
            } else if answer.status() == StatusCode::FORBIDDEN {
                // Such as a change of the password given a wrong one.
                let problem: Value = answer.json();
                assert!(
                    !["missing_scope", "administrator_required"]
                        .contains(&problem["code"].as_str().expect("a code")),
                    "{what}: {problem}"
                );
            }
        }
    }
}

/// platform/access#Platform credential creating a staff member
/// platform/candidates#Photos turned on by a platform credential
/// platform/examinations#Retention given by a platform credential
#[tokio::test]
async fn a_credential_with_every_scope_is_refused_what_is_a_staff_members_alone() {
    let office = Office::open().await;
    let secret = office.credential(&Scope::ALL).await;

    for operation in &staff_operations() {
        let what = format!("{} {}", operation.method, operation.template);
        let calling = Calling::Credential(&secret);
        let as_credential = answer(&office.instance, calling, operation).await;
        match operation.needs {
            Needs::Administrator => {
                assert_eq!(as_credential.status(), StatusCode::FORBIDDEN, "{what}");
                let problem: Value = as_credential.json();
                assert_eq!(problem["code"], "administrator_required", "{what}");
            }
            Needs::Own => {
                assert_eq!(
                    as_credential.status(),
                    StatusCode::UNAUTHORIZED,
                    "{what} takes a staff session alone"
                );
            }
            Needs::StaffMember(_) => {
                assert_eq!(as_credential.status(), StatusCode::FORBIDDEN, "{what}");
                let problem: Value = as_credential.json();
                assert_eq!(problem["code"], "staff_member_required", "{what}");
            }
            Needs::Scope(_)
            | Needs::AndEither(..)
            | Needs::Each(_)
            | Needs::Either(_)
            | Needs::ByState(_)
            | Needs::ByRequest(..) => {
                assert!(
                    !matches!(
                        as_credential.status(),
                        StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN
                    ),
                    "{what} is refused a credential with every scope"
                );
            }
        }
    }
}
