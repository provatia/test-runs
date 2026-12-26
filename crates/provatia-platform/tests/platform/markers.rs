//! Who marks an examination: the choice an administrator makes, reads, and
//! takes back, who may be chosen, and what a marker who is not chosen, or who
//! marks beside others, is told of the examination. That responses are given
//! to whom it names is tested against a kernel.

use provatia_platform::access::Role;
use provatia_platform::id::{
    EntryId, ExaminationId, OrganizationId, PlatformCredentialId, StaffMemberId,
};
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};

use crate::instance::staff_operations::identifier_of_none;
use crate::instance::{Answer, Instance, SendChecked};
use crate::marking::{counts, essays, give_marks};
use crate::support::{KERNEL, audit_trail, published_entries, staff_member_id};

/// A published examination of an organisation, with an administrator of it.
struct Marked {
    instance: Instance,
    organization: OrganizationId,
    administrator: String,
    path: String,
}

impl Marked {
    async fn open() -> (Self, ExaminationId, EntryId) {
        let (instance, organization, examination, entered) = published_entries(KERNEL, 1).await;
        let administrator = instance
            .staff_session(organization, "lestari@example.org", &[Role::Administrator])
            .await;
        let path = format!("/v1/examinations/{examination}/markers");
        let marked = Self {
            instance,
            organization,
            administrator,
            path,
        };
        (marked, examination, entered[0].0)
    }

    /// The staff session and the identifier of the staff member of
    /// `email_address`, who holds `roles`.
    async fn staff(&self, email_address: &str, roles: &[Role]) -> (String, String) {
        let session = self
            .instance
            .staff_session(self.organization, email_address, roles)
            .await;
        (
            session,
            staff_member_id(&self.instance, email_address).await,
        )
    }

    /// The answer to the choice of `markers`, made on the one there is.
    async fn choose(&self, markers: &Value) -> Answer {
        let tag = self.instance.tag_of(&self.path, &self.administrator).await;
        self.choose_tagged(tag.as_deref(), markers).await
    }

    /// The answer to the choice of `markers` with `If-Match: tag`, when `tag`
    /// is given.
    async fn choose_tagged(&self, tag: Option<&str>, markers: &Value) -> Answer {
        let body = json!({ "markers": markers });
        self.instance
            .replace((Method::PUT, &self.path), &self.administrator, tag, &body)
            .await
    }

    /// Deactivates `staff_member`.
    async fn deactivate(&self, staff_member: &str) {
        let path = format!("/v1/staff-members/{staff_member}/deactivation");
        let gone = self.instance.post(&path, &self.administrator, None).await;
        assert_eq!(gone.status(), StatusCode::OK, "{}", gone.text());
    }

    /// Gives `staff_member` the roles `roles` in place of theirs.
    async fn becomes(&self, staff_member: &str, roles: &[Role]) {
        let path = format!("/v1/staff-members/{staff_member}");
        let changed = (self.instance)
            .patch(&path, &self.administrator, &json!({ "roles": roles }))
            .await;
        assert_eq!(changed.status(), StatusCode::OK, "{}", changed.text());
    }

    /// Each response to mark that `session` is told the examination awaits: by
    /// the list of the examinations to mark, by that of those that await
    /// something and of those that await nothing, and by the examination.
    async fn told(&self, session: &str, examination: ExaminationId) -> [Option<Value>; 4] {
        let instance = &self.instance;
        let listed = async |path: &str| {
            let page = instance.read(path, session).await;
            let mut listed = page["data"].as_array().expect("a page").iter();
            let id = json!(examination);
            listed.find(|listed| listed["id"] == id).cloned()
        };
        let awaited = |listed: Value| listed["responses_to_mark"].clone();
        let alone = format!("/v1/examinations/{examination}");
        [
            (listed("/v1/examinations-to-mark").await).map(|listed| listed["responses"].clone()),
            (listed("/v1/examinations?awaiting=true").await).map(awaited),
            (listed("/v1/examinations?awaiting=false").await).map(awaited),
            Some(awaited(instance.read(&alone, session).await)),
        ]
    }

    /// The markers chosen.
    async fn chosen(&self) -> Value {
        self.instance.read(&self.path, &self.administrator).await["markers"].clone()
    }

    /// The audit records of choices.
    async fn records(&self) -> usize {
        let trail = audit_trail(&self.instance).await;
        let choices = trail
            .iter()
            .filter(|(_, action, _)| action == "examination.choose_markers");
        choices.count()
    }
}

/// The members that `answer` refuses.
fn refused_members(answer: &Answer) -> Vec<String> {
    let problem = answer.json_with(StatusCode::UNPROCESSABLE_ENTITY);
    let errors = problem["errors"].as_array().expect("the members at fault");
    errors
        .iter()
        .map(|error| error["field"].as_str().expect("a member").to_owned())
        .collect()
}

#[tokio::test]
async fn a_choice_is_made_on_the_one_read_and_replaces_it() {
    let (marked, _, _) = Marked::open().await;
    let (_, ani) = marked.staff("ani@example.org", &[Role::Marker]).await;
    let (_, budi) = marked.staff("budi@example.org", &[Role::Marker]).await;
    let program = marked
        .instance
        .platform_credential(&marked.administrator, &["marks:write"])
        .await["platform_credential"]["id"]
        .clone();
    let before = marked
        .instance
        .tag_of(&marked.path, &marked.administrator)
        .await;
    assert_eq!(marked.chosen().await, json!([]));

    // One named twice is chosen once.
    let first = marked.choose(&json!([budi, program, ani, budi])).await;
    assert_eq!(first.status(), StatusCode::OK, "{}", first.text());
    let everyone = json!([ani, budi, program]);
    assert_eq!(first.json::<Value>(), json!({ "markers": everyone }));
    assert_eq!(marked.chosen().await, everyone);

    let repeated = marked
        .choose_tagged(before.as_deref(), &json!([ani, budi, program]))
        .await;
    assert_eq!(repeated.status(), StatusCode::OK, "{}", repeated.text());
    assert_eq!(marked.records().await, 1, "the repeat changed nothing");

    let late = marked.choose_tagged(before.as_deref(), &json!([ani])).await;
    assert_eq!(late.status(), StatusCode::PRECONDITION_FAILED);
    let unread = marked.choose_tagged(None, &json!([ani])).await;
    assert_eq!(unread.status(), StatusCode::PRECONDITION_REQUIRED);
    assert_eq!(marked.chosen().await, everyone);

    let nobody = marked.choose(&json!([])).await;
    assert_eq!(nobody.json::<Value>(), json!({ "markers": [] }));
    assert_eq!(marked.chosen().await, json!([]));
    assert_eq!(marked.records().await, 2);
}

/// platform/marking#Chosen by an invigilator
#[tokio::test]
async fn only_an_administrator_reads_and_chooses_who_marks() {
    let (marked, _, _) = Marked::open().await;
    let instance = &marked.instance;
    let (_, ani) = marked.staff("ani@example.org", &[Role::Marker]).await;
    let (rina, _) = marked
        .staff("rina@example.org", &[Role::Invigilator, Role::Marker])
        .await;
    let body = json!({ "markers": [ani] });

    let read = instance.get(&marked.path, &rina).await;
    let chosen = instance
        .replace((Method::PUT, &marked.path), &rina, Some("\"none\""), &body)
        .await;
    let elsewhere = format!(
        "/v1/examinations/{}/markers",
        identifier_of_none("examination")
    );
    let unknown = instance.get(&elsewhere, &marked.administrator).await;
    let chosen_elsewhere = instance
        .replace(
            (Method::PUT, &elsewhere),
            &marked.administrator,
            Some("\"none\""),
            &body,
        )
        .await;

    for refused in [read, chosen] {
        let problem = refused.json_with(StatusCode::FORBIDDEN);
        assert_eq!(problem["code"], "administrator_required");
    }
    assert_eq!(unknown.status(), StatusCode::NOT_FOUND);
    assert_eq!(chosen_elsewhere.status(), StatusCode::NOT_FOUND);
    assert_eq!(marked.chosen().await, json!([]));
}

/// platform/marking#Staff member who does not mark
#[tokio::test]
async fn whoever_cannot_mark_is_refused_by_their_position() {
    let (marked, examination, _) = Marked::open().await;
    let instance = &marked.instance;
    let (_, dewi) = marked.staff("ani@example.org", &[Role::Marker]).await;
    let (_, sari) = marked.staff("sari@example.org", &[Role::Invigilator]).await;
    let (_, former) = marked.staff("budi@example.org", &[Role::Marker]).await;
    let credential = async |scopes: &[&str]| {
        let issued = instance.platform_credential(&marked.administrator, scopes);
        issued.await["platform_credential"]["id"].clone()
    };
    let reads = credential(&["marks:read"]).await;
    let revoked = credential(&["marks:write"]).await;
    let revocation = format!(
        "/v1/platform-credentials/{}/revocation",
        revoked.as_str().expect("an identifier")
    );
    let gone = instance
        .post(&revocation, &marked.administrator, None)
        .await;
    assert_eq!(gone.status(), StatusCode::OK, "{}", gone.text());
    let expired = credential(&["marks:write"]).await;
    // Time passes for a credential that is issued to expire.
    sqlx::query(
        "UPDATE platform_credentials SET expires_at = now() - interval '1 second'
         WHERE platform_credential_id = (SELECT max(platform_credential_id::text)::uuid
                                         FROM platform_credentials)",
    )
    .execute(&instance.database.pool)
    .await
    .expect("the credential expired");
    marked.deactivate(&former).await;
    let first = marked.choose(&json!([dewi])).await;
    assert_eq!(first.status(), StatusCode::OK, "{}", first.text());

    let one = marked.choose(&json!([dewi, sari])).await;
    let nobody = [
        StaffMemberId::generate().to_string(),
        PlatformCredentialId::generate().to_string(),
    ];
    let each = marked
        .choose(&json!([
            sari, former, reads, revoked, expired, dewi, nobody[0], nobody[1]
        ]))
        .await;
    let nameless = marked.choose(&json!([dewi, examination, 7])).await;
    let many: Vec<String> = (0..1_001)
        .map(|_| StaffMemberId::generate().to_string())
        .collect();
    let many = marked.choose(&json!(many)).await;

    assert_eq!(refused_members(&one), ["/markers/1"]);
    let positions = [0, 1, 2, 3, 4, 6, 7].map(|position| format!("/markers/{position}"));
    assert_eq!(refused_members(&each), positions);
    assert_eq!(refused_members(&nameless), ["/markers/1", "/markers/2"]);
    assert_eq!(refused_members(&many), ["/markers"]);
    assert_eq!(marked.chosen().await, json!([dewi]));
}

/// platform/marking#Another chosen beside a marker who has left
#[tokio::test]
async fn one_chosen_before_stays_beside_another_though_they_mark_no_more() {
    let (marked, _, _) = Marked::open().await;
    let mut markers = Vec::new();
    for email_address in ["dewi@example.org", "ani@example.org", "budi@example.org"] {
        markers.push(marked.staff(email_address, &[Role::Marker]).await.1);
    }
    let [dewi, ani, budi] = markers.as_slice() else {
        unreachable!("three markers");
    };
    let two = marked.choose(&json!([dewi, ani])).await;
    assert_eq!(two.status(), StatusCode::OK, "{}", two.text());
    marked.deactivate(dewi).await;
    marked.becomes(ani, &[Role::Invigilator]).await;

    let all = marked.choose(&json!([dewi, ani, budi])).await;
    let left = marked.choose(&json!([ani, budi])).await;
    let again = marked.choose(&json!([dewi, ani, budi])).await;

    assert_eq!(all.json::<Value>(), json!({ "markers": [dewi, ani, budi] }));
    assert_eq!(left.json::<Value>(), json!({ "markers": [ani, budi] }));
    assert_eq!(refused_members(&again), ["/markers/0"]);
    assert_eq!(marked.chosen().await, json!([ani, budi]));
}

#[tokio::test]
async fn an_examination_awaits_nothing_of_a_marker_who_is_not_chosen() {
    let (marked, examination, entry) = Marked::open().await;
    let teacher = [Role::Invigilator, Role::Marker];
    let (ani, chosen) = marked.staff("ani@example.org", &teacher).await;
    let (rudi, _) = marked.staff("rudi@example.org", &teacher).await;
    let responses = essays(&marked.instance, entry, 14, &[]).await;
    let awaited = Some(counts([14, 0, 0, 0, 0]));
    let all = [awaited, Some(json!(14)), None, Some(json!(14))];
    let nothing = [None, None, Some(json!(0)), Some(json!(0))];
    assert_eq!(marked.told(&rudi, examination).await, all);

    let answer = marked.choose(&json!([chosen])).await;
    assert_eq!(answer.status(), StatusCode::OK, "{}", answer.text());

    assert_eq!(marked.told(&rudi, examination).await, nothing);
    assert_eq!(marked.told(&ani, examination).await, all);
    assert_eq!(marked.told(&marked.administrator, examination).await, all);
    let progress = format!("/v1/examinations/{examination}/marking-progress");
    let next = format!("/v1/examinations/{examination}/items/ESSAY/next-response");
    let adjudication = format!("/v1/examinations/{examination}/items/ESSAY/next-adjudication");
    for (method, path) in [
        (Method::GET, progress),
        (Method::POST, next),
        (Method::POST, adjudication),
    ] {
        let request = marked.instance.with_session(method, &path, &rudi);
        let refused = request.send_checked().await;
        let problem = refused.json_with(StatusCode::FORBIDDEN);
        assert_eq!(problem["code"], "not_assigned", "{path}");
    }
    // Whether a response is there is not said of one they never held.
    let other = format!("/v1/responses/{}", responses[0]);
    let unheld = marked.instance.get(&other, &rudi).await;
    assert_eq!(unheld.status(), StatusCode::NOT_FOUND);
}

/// platform/examinations#What an invigilator who marks is told
#[tokio::test]
async fn an_examination_awaits_nothing_of_a_marker_that_would_say_how_another_marked() {
    let (marked, examination, entry) = Marked::open().await;
    let teacher = [Role::Invigilator, Role::Marker];
    let mut staff = Vec::new();
    for email_address in ["ani@example.org", "budi@example.org", "citra@example.org"] {
        staff.push(marked.staff(email_address, &teacher).await);
    }
    let settled = essays(&marked.instance, entry, 1, &["settled"]).await;
    for (_, marker) in &staff[..2] {
        give_marks(&marked.instance, marker, &settled).await;
    }
    let [(_, _), (budi, _), (citra, _)] = staff.as_slice() else {
        unreachable!("three teachers");
    };
    let agreed = marked.told(budi, examination).await;

    sqlx::query("UPDATE responses SET state = 'awaiting_adjudication', scored = true")
        .execute(&marked.instance.database.pool)
        .await
        .expect("the two marks differ");

    assert_eq!(marked.told(budi, examination).await, agreed);
    assert_eq!(agreed, [None, None, Some(json!(0)), Some(json!(0))]);
    let awaited = [
        Some(counts([0, 0, 1, 0, 0])),
        Some(json!(1)),
        None,
        Some(json!(1)),
    ];
    assert_eq!(marked.told(citra, examination).await, awaited);
    assert_eq!(
        marked.told(&marked.administrator, examination).await,
        awaited
    );
}
