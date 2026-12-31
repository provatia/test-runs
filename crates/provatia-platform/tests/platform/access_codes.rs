//! The access codes of an examination: typed by a candidate, disclosed, and
//! replaced.

use provatia_platform::access::Role;
use provatia_platform::id::{EntryId, ExaminationId, StaffMemberId};
use reqwest::header::AUTHORIZATION;
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};
use uuid::Uuid;

use crate::instance::{Answer, Instance, PUBLIC_URL, SendChecked};
use crate::support::{KERNEL, audit_trail, published_entries};

/// A published examination with its entries, each with its access code, and
/// an invigilator's staff session.
struct Room {
    instance: Instance,
    entries: Vec<(EntryId, String)>,
    examination: ExaminationId,
    session: String,
}

impl Room {
    /// An examination of `entries` entries.
    async fn with(entries: usize) -> Self {
        let (instance, organization, examination, entries) =
            published_entries(KERNEL, entries).await;
        let session = instance
            .staff_session(organization, "rina@example.org", &[Role::Invigilator])
            .await;
        Self {
            instance,
            entries,
            examination,
            session,
        }
    }

    /// The answer to the invigilator's request to `path` of the examination.
    async fn send(&self, method: Method, path: &str, key: Option<&str>) -> Answer {
        let request = self.instance.with_session(
            method,
            &format!("/v1/examinations/{}/{path}", self.examination),
            &self.session,
        );
        match key {
            Some(key) => request.header("Idempotency-Key", key),
            None => request,
        }
        .send_checked()
        .await
    }

    /// The answer to entering `code`.
    async fn enter(&self, code: &str) -> Answer {
        self.instance.enter(&code).await
    }

    /// The answer to a request to `path` of the entry of `entry_token`.
    async fn as_candidate(&self, method: Method, path: &str, entry_token: &str) -> Answer {
        (self.instance)
            .request(method, &format!("/v1/entry{path}"))
            .header(AUTHORIZATION, format!("Bearer {entry_token}"))
            .send_checked()
            .await
    }
}

/// The entry token that `entered`, the answer to an access code, holds.
fn entry_token(entered: &Answer) -> String {
    let entered = entered.json_with(StatusCode::CREATED);
    let token = entered["entry_token"].as_str().expect("an entry token");
    token.to_owned()
}

/// platform/entries#List without candidate records
#[tokio::test]
async fn access_codes_are_disclosed_by_entry_number_to_a_credential_that_reads_no_candidates() {
    let (instance, organization, examination, entries) = published_entries(KERNEL, 30).await;
    let administrator = instance
        .staff_session(organization, "dewi@example.org", &[Role::Administrator])
        .await;
    let issued = instance
        .platform_credential(&administrator, &["entries:write"])
        .await;
    let answer = instance
        .request(
            Method::GET,
            &format!("/v1/examinations/{examination}/access-codes"),
        )
        .bearer_auth(issued["secret"].as_str().expect("a secret"))
        .send_checked()
        .await;

    let disclosed = answer.json_with(StatusCode::OK);

    let codes = disclosed["data"].as_array().expect("the codes");
    let mut numbers: Vec<_> = (codes.iter())
        .map(|code| code["entry_number"].as_i64().expect("an entry number"))
        .collect();
    numbers.sort_unstable();
    assert_eq!(numbers, (1..=30).collect::<Vec<_>>());
    for (_, code) in &entries {
        let url = format!("{PUBLIC_URL}candidate/#{code}");
        let is_listed = (codes.iter())
            .any(|listed| listed["access_code"] == **code && listed["entry_url"] == *url);
        assert!(is_listed, "{code}");
    }
    for code in codes {
        assert!(
            (["name", "reference", "groups"].iter()).all(|member| code.get(member).is_none()),
            "{code}"
        );
    }
}

/// The path of a shop, which enters each buyer by their number there, and keeps
/// neither the entry nor the code.
///
/// platform/entries#Link of one buyer
/// platform/entries#Entry of one buyer whose money was returned
/// platform/entries#Reference without candidate records
/// platform/entries#Somebody withdrawn in the list
/// platform/access#Credential of a shop
#[tokio::test]
async fn a_shop_finds_the_link_and_the_entry_of_a_buyer_by_their_number() {
    let (instance, organization, examination, _) = published_entries(KERNEL, 1).await;
    let administrator = instance
        .staff_session(organization, "dewi@example.org", &[Role::Administrator])
        .await;
    let credential = async |scopes: &[&str]| {
        let issued = instance.platform_credential(&administrator, scopes).await;
        issued["secret"].as_str().expect("a secret").to_owned()
    };
    let entries = ["examinations:read", "entries:write"];
    let candidates = ["candidates:read", "candidates:write"];
    let shop = credential(&[entries, candidates].concat()).await;
    let without_candidates = credential(&entries).await;
    let send = async |method: Method, path: &str, secret: &str, body: Value| {
        let request = instance
            .request(method, &format!("/v1/examinations/{examination}/{path}"))
            .bearer_auth(secret);
        request.json(&body).send_checked().await
    };
    let sell = async |references: &[&str]| {
        let buyer = |reference| json!({ "reference": reference, "name": "Sari" });
        let buyers: Vec<_> = references.iter().map(buyer).collect();
        let list = json!({ "candidates": buyers });
        let taken = send(Method::POST, "entries/import", &shop, list).await;
        taken.json_with(StatusCode::OK)
    };
    let read = async |list: &str| {
        let path = format!("{list}?reference=customer-1");
        let read = send(Method::GET, &path, &shop, Value::Null).await;
        read.json_with(StatusCode::OK)["data"].clone()
    };

    sell(&["customer-1", "Customer-1", "customer-10"]).await;
    let sold = read("access-codes").await;
    let entry = sold[0]["entry"].as_str().expect("the entry").to_owned();
    let withdrawal = format!("entries/{entry}/withdrawal");
    send(Method::POST, &withdrawal, &shop, json!({}))
        .await
        .json_with(StatusCode::OK);
    let codes = read("access-codes").await;
    let entries = read("entries").await;
    let sold_again = sell(&["customer-1", "customer-4"]).await;

    assert_eq!(sold.as_array().map(Vec::len), Some(1), "{sold}");
    assert_eq!(sold[0]["reference"], "customer-1");
    let code = sold[0]["access_code"].as_str().expect("the code");
    assert_eq!(
        sold[0]["entry_url"],
        format!("{PUBLIC_URL}candidate/#{code}")
    );
    assert_eq!(codes, json!([]));
    assert_eq!(entries.as_array().map(Vec::len), Some(1), "{entries}");
    assert_eq!(entries[0]["id"], entry);
    assert_eq!(entries[0]["state"], "withdrawn");
    assert_eq!(
        sold_again,
        json!({
            "entered": 1, "registered": 1, "unchanged": 1, "withdrawn": 1, "released": 0,
            "changes": [],
        })
    );
    assert_eq!(read("entries").await[0]["state"], "withdrawn");
    for (method, path, secret, lacking) in [
        (
            Method::GET,
            "access-codes?reference=customer-1",
            &without_candidates,
            "candidates:read",
        ),
        (
            Method::GET,
            "entries?reference=customer-1",
            &without_candidates,
            "candidates:read",
        ),
        (Method::POST, "close", &shop, "examinations:write"),
    ] {
        let refused = send(method, path, secret, Value::Null)
            .await
            .json_with(StatusCode::FORBIDDEN);
        assert_eq!(refused["code"], "missing_scope");
        assert!(refused.to_string().contains(lacking), "{refused}");
    }
}

/// platform/entries#Access codes a page at a time
#[tokio::test]
async fn the_access_codes_are_read_a_page_at_a_time() {
    let room = Room::with(5).await;

    let mut pages = Vec::new();
    let mut path = "access-codes?limit=2".to_owned();
    loop {
        let page: Value = room.send(Method::GET, &path, None).await.json();
        pages.push(page["data"].as_array().expect("a page").clone());
        let Some(cursor) = page["next_cursor"].as_str() else {
            break;
        };
        path = format!("access-codes?limit=2&cursor={cursor}");
    }

    assert_eq!(pages.iter().map(Vec::len).collect::<Vec<_>>(), [2, 2, 1]);
    let listed: Vec<String> = pages
        .iter()
        .flatten()
        .map(|code| code["entry"].as_str().expect("an entry").to_owned())
        .collect();
    let mut entries: Vec<String> = room
        .entries
        .iter()
        .map(|(entry, _)| entry.to_string())
        .collect();
    entries.sort();
    assert_eq!(listed, entries, "each entry once, in order of identifier");
}

#[tokio::test]
async fn a_candidate_enters_with_a_code_typed_in_lower_case_with_hyphens() {
    let room = Room::with(1).await;
    let (_, code) = &room.entries[0];
    let typed = format!("{}-{} {}", &code[..4], &code[4..8], &code[8..])
        .to_lowercase()
        .replace('1', "l")
        .replace('0', "o");

    let entered = room.enter(&typed).await;

    assert_eq!(entered.status(), StatusCode::CREATED, "{typed} for {code}");
}

/// platform/entries#List for the examination room
/// platform/audit#Access codes disclosed
#[tokio::test]
async fn the_access_codes_are_read_with_the_candidate_of_each_and_the_reading_recorded() {
    let room = Room::with(30).await;

    let disclosed = room.send(Method::GET, "access-codes", None).await;

    let disclosed = disclosed.json_with(StatusCode::OK);
    let codes = disclosed["data"].as_array().expect("the codes");
    assert_eq!(codes.len(), 30);
    for (entry, code) in &room.entries {
        let listed = (codes.iter())
            .find(|listed| listed["entry"] == entry.to_string())
            .expect("the entry's code");
        assert_eq!(listed["access_code"], **code);
        assert_eq!(
            listed["entry_url"],
            format!("{PUBLIC_URL}candidate/#{code}")
        );
        for member in ["entry_number", "reference", "name"] {
            assert!(!listed[member].is_null(), "{member} of {listed}");
        }
    }
    let budi = (codes.iter()).find(|listed| listed["reference"] == "2027-0042");
    assert_eq!(budi.expect("Budi's code")["name"], "Budi Santoso");
    let me: Value = room.instance.get("/v1/me", &room.session).await.json();
    let recorded: Vec<(Uuid, String)> = sqlx::query_as(
        "SELECT actor_id, resource FROM audit_records
         WHERE action = 'examination.disclose_access_codes'",
    )
    .fetch_all(&room.instance.database.pool)
    .await
    .expect("the audit records");
    let [(actor, resource)] = &recorded[..] else {
        panic!("one record of one reading: {recorded:?}")
    };
    assert_eq!(StaffMemberId::from(*actor).to_string(), me["id"]);
    assert_eq!(*resource, room.examination.to_string());
}

/// platform/entries#Codes of the classes of a school
#[tokio::test]
async fn each_access_code_names_the_groups_of_its_candidate() {
    let (instance, organization, examination, _) = published_entries(KERNEL, 2).await;
    let administrator = instance
        .staff_session(organization, "dewi@example.org", &[Role::Administrator])
        .await;
    let listed = async |path: &str| {
        let answer = instance.get(path, &administrator).await;
        let page = answer.json_with(StatusCode::OK);
        page["data"].as_array().expect("a page").clone()
    };
    let records = listed("/v1/candidate-records").await;
    let budi = (records.iter()).find(|record| record["reference"] == "2027-0042");
    let members = json!({ "candidate_records": [budi.expect("Budi's record")["id"]] });
    for name in ["XI IPA 2", "Olimpiade"] {
        let made = json!({ "name": name });
        let made = instance.post("/v1/groups", &administrator, &made).await;
        let group = made.json_with(StatusCode::CREATED)["id"].clone();
        let path = format!("/v1/groups/{}/members", group.as_str().expect("a group"));
        let added = instance.post(&path, &administrator, &members).await;
        assert!(added.status().is_success(), "{}", added.text());
    }

    let codes = listed(&format!("/v1/examinations/{examination}/access-codes")).await;

    assert_eq!(codes.len(), 2);
    for code in codes {
        let groups = if code["reference"] == "2027-0042" {
            json!(["Olimpiade", "XI IPA 2"])
        } else {
            json!([])
        };
        assert_eq!(code["groups"], groups, "{code}");
    }
}

/// platform/entries#Code seen by another candidate
/// platform/entries#Link of a new code
/// platform/admission#Replaced code
#[tokio::test]
async fn a_replaced_code_is_refused_as_unknown_and_the_new_one_accepted() {
    let room = Room::with(2).await;
    let (entry, earlier) = &room.entries[0];
    let replace = format!("entries/{entry}/access-code");

    let replaced = room.send(Method::POST, &replace, Some("replace-1")).await;
    let repeated = room.send(Method::POST, &replace, Some("replace-1")).await;

    assert_eq!(replaced.status(), StatusCode::OK);
    let replaced: Value = replaced.json();
    assert_eq!(replaced["entry"], entry.to_string());
    let code = replaced["access_code"].as_str().expect("the new code");
    assert_ne!(code, earlier);
    assert_eq!(
        replaced["entry_url"],
        format!("{PUBLIC_URL}candidate/#{code}")
    );
    assert_eq!(
        repeated.json::<Value>(),
        json!({ "entry": entry.to_string() })
    );
    let refused = room.enter(earlier).await;
    assert_eq!(refused.status(), StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(refused.json::<Value>()["code"], "unknown_access_code");
    assert_eq!(room.enter(code).await.status(), StatusCode::CREATED);
    assert_eq!(
        room.enter(&room.entries[1].1).await.status(),
        StatusCode::CREATED,
        "another entry keeps its code"
    );
    let recorded: Vec<_> = audit_trail(&room.instance)
        .await
        .into_iter()
        .filter(|(_, action, _)| action == "entry.replace_access_code")
        .collect();
    assert_eq!(recorded.len(), 1);
    assert_eq!(recorded[0].2, entry.to_string());
}

/// A candidate who has entered the code of another, waits with it or was
/// admitted, and has not started.
///
/// platform/entries#Another candidate who is in with the code
#[tokio::test]
async fn a_replaced_code_ends_what_the_browser_that_entered_it_may_do() {
    for is_admitted in [false, true] {
        let room = Room::with(1).await;
        let (entry, earlier) = &room.entries[0];
        let other = entry_token(&room.enter(earlier).await);
        if is_admitted {
            let admission = format!("entries/{entry}/admission");
            let admitted = room.send(Method::POST, &admission, None).await;
            assert_eq!(admitted.status(), StatusCode::OK, "{}", admitted.text());
        }

        let replace = format!("entries/{entry}/access-code");
        let replaced = room.send(Method::POST, &replace, Some("replace-1")).await;

        let code = replaced.json_with(StatusCode::OK)["access_code"].clone();
        let told = room.as_candidate(Method::GET, "", &other).await;
        assert_eq!(told.json_with(StatusCode::OK)["ended"], "replaced");
        let started = room.as_candidate(Method::POST, "/attempts", &other).await;
        assert_eq!(started.status(), StatusCode::UNAUTHORIZED);
        let entries = room.send(Method::GET, "entries", None).await;
        assert_eq!(entries.json::<Value>()["data"][0]["state"], "absent");
        let left: Vec<Value> =
            sqlx::query_scalar("SELECT state FROM events WHERE type = 'entry.refused'")
                .fetch_all(&room.instance.database.pool)
                .await
                .expect("the events");
        let state = json!({ "examination": room.examination, "state": "absent" });
        assert_eq!(left, [state], "admitted: {is_admitted}");
        let entered = room.enter(code.as_str().expect("the new code")).await;
        let entered = entered.json_with(StatusCode::CREATED);
        assert_eq!(entered["candidate_entry"]["state"], "waiting", "{entered}");
    }
}

/// A result read with the code of another, once the examination is closed.
///
/// platform/entries#Code replaced after the close
#[tokio::test]
async fn a_code_replaced_after_the_close_reads_the_entry_alone() {
    let room = Room::with(1).await;
    let (entry, earlier) = &room.entries[0];
    sqlx::query("UPDATE examinations SET state = 'closed', closed_at = now()")
        .execute(&room.instance.database.pool)
        .await
        .expect("the examination is closed");
    let other = entry_token(&room.enter(earlier).await);

    let replace = format!("entries/{entry}/access-code");
    let replaced = room.send(Method::POST, &replace, Some("replace-1")).await;

    let code = replaced.json_with(StatusCode::OK)["access_code"].clone();
    let told = room.as_candidate(Method::GET, "", &other).await;
    assert_eq!(told.json_with(StatusCode::OK)["ended"], "replaced");
    let results = room.as_candidate(Method::GET, "/results", &other).await;
    assert_eq!(results.status(), StatusCode::UNAUTHORIZED);
    let own = entry_token(&room.enter(code.as_str().expect("the new code")).await);
    let read = room.as_candidate(Method::GET, "", &own).await;
    assert_eq!(read.json_with(StatusCode::OK)["state"], "absent");
}
