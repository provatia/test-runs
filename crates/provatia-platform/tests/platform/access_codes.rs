//! The access codes of an examination: typed by a candidate, disclosed, and
//! replaced.

use provatia_platform::access::Role;
use provatia_platform::id::{EntryId, ExaminationId, StaffMemberId};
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
}

/// platform/entries#List without candidate records
#[tokio::test]
async fn access_codes_are_disclosed_by_entry_number_to_a_credential_that_reads_no_candidates() {
    let (instance, organization, examination, entries) = published_entries(KERNEL, 30).await;
    let administrator = instance
        .staff_session(organization, "dewi@example.org", &[Role::Administrator])
        .await;
    let issued = instance
        .platform_credential(&administrator, &["examinations:write"])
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
            code.get("name").is_none() && code.get("reference").is_none(),
            "{code}"
        );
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

/// platform/entries#Code seen by another candidate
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
