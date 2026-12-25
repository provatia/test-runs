//! The access codes of an examination: typed by a candidate, disclosed as
//! comma-separated values, and replaced.

use provatia_platform::access::Role;
use provatia_platform::csv::Records;
use provatia_platform::id::{EntryId, ExaminationId};
use reqwest::header::CONTENT_TYPE;
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};
use uuid::Uuid;

use crate::examinations::{draft, send};
use crate::instance::{Answer, Instance, PUBLIC_URL, SendChecked};
use crate::support::{KERNEL, audit_trail, published_entries, signed_in};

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
        self.instance
            .request(Method::POST, "/v1/entry")
            .json(&json!({ "access_code": code }))
            .send_checked()
            .await
    }
}

/// platform/examinations#List without candidate records
#[tokio::test]
async fn access_codes_are_disclosed_by_entry_number_to_a_credential_that_reads_no_candidates() {
    let (instance, organization, examination, entries) = published_entries(KERNEL, 30).await;
    let administrator = instance
        .staff_session(organization, "dewi@example.org", &[Role::Administrator])
        .await;
    let issued = instance
        .platform_credential(&administrator, &["examinations:write"])
        .await;
    let disclosed = async |query: &str| {
        let answer = instance
            .request(
                Method::GET,
                &format!("/v1/examinations/{examination}/access-codes{query}"),
            )
            .bearer_auth(issued["secret"].as_str().expect("a secret"))
            .send_checked()
            .await;
        assert_eq!(answer.status(), StatusCode::OK);
        answer
    };

    let downloaded = disclosed("?format=csv").await;
    let listed: Value = disclosed("").await.json();

    let records: Vec<_> = Records::new(downloaded.text(), 3)
        .map(|record| record.expect("comma-separated values").fields)
        .collect();
    let (columns, rows) = records.split_first().expect("the columns");
    assert_eq!(columns, &["entry_number", "access_code", "entry_url"]);
    assert_eq!(rows.len(), 30);
    let numbers: Vec<i64> = rows
        .iter()
        .map(|row| row[0].parse().expect("an entry number"))
        .collect();
    assert_eq!(numbers, (1..=30).collect::<Vec<_>>());
    let codes: Vec<&str> = rows.iter().map(|row| row[1].as_str()).collect();
    for (_, code) in &entries {
        assert!(codes.contains(&code.as_str()), "{code}");
    }
    for row in rows {
        assert_eq!(row[2], format!("{PUBLIC_URL}candidate/#{}", row[1]));
    }
    for code in listed["data"].as_array().expect("the codes") {
        assert!(
            code.get("name").is_none() && code.get("reference").is_none(),
            "{code}"
        );
        assert!(code["entry_number"].is_i64(), "{code}");
    }
}

/// platform/examinations#Access codes a page at a time
#[tokio::test]
async fn the_access_codes_are_read_a_page_at_a_time_and_downloaded_whole() {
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
    let downloaded = room
        .send(Method::GET, "access-codes?format=csv&limit=2", None)
        .await;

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
    assert_eq!(
        Records::new(downloaded.text(), 5).count(),
        6,
        "a file holds every code"
    );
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

/// platform/examinations#List for the examination room
/// platform/audit#Access codes disclosed
#[tokio::test]
async fn the_access_codes_are_downloaded_as_a_row_for_each_entry_and_the_download_recorded() {
    let room = Room::with(30).await;

    let downloaded = room
        .send(Method::GET, "access-codes?format=csv", None)
        .await;

    assert_eq!(downloaded.status(), StatusCode::OK);
    assert_eq!(
        downloaded.headers()[CONTENT_TYPE],
        "text/csv; charset=utf-8; header=present"
    );
    let records: Vec<_> = Records::new(downloaded.text(), 5)
        .map(|record| record.expect("comma-separated values").fields)
        .collect();
    let (columns, rows) = records.split_first().expect("the columns");
    assert_eq!(
        columns,
        &[
            "entry_number",
            "reference",
            "name",
            "access_code",
            "entry_url"
        ]
    );
    assert_eq!(rows[0][1..3], ["2027-0042", "Budi Santoso"]);
    assert_eq!(rows.len(), 30);
    let listed: Value = room.send(Method::GET, "access-codes", None).await.json();
    let listed: Vec<[String; 6]> = listed["data"]
        .as_array()
        .expect("the codes")
        .iter()
        .map(|code| {
            [
                "entry",
                "entry_number",
                "reference",
                "name",
                "access_code",
                "entry_url",
            ]
            .map(|member| match &code[member] {
                Value::String(text) => text.clone(),
                value => value.to_string(),
            })
        })
        .collect();
    for (entry, code) in &room.entries {
        let entry = entry.to_string();
        assert!(
            listed.iter().any(|[of, .., listed, url]| *of == entry
                && listed == code
                && *url == format!("{PUBLIC_URL}candidate/#{code}")),
            "{entry} has the code {code}: {listed:?}"
        );
    }
    let listed: Vec<&[String]> = listed.iter().map(|code| &code[1..]).collect();
    assert_eq!(listed, rows.iter().map(Vec::as_slice).collect::<Vec<_>>());
    let me: Value = room
        .instance
        .with_session(Method::GET, "/v1/me", &room.session)
        .send_checked()
        .await
        .json();
    let recorded: Vec<(Uuid, String)> = sqlx::query_as(
        "SELECT actor_id, resource FROM audit_records
         WHERE action = 'examination.disclose_access_codes'",
    )
    .fetch_all(&room.instance.database.pool)
    .await
    .expect("the audit records");
    assert_eq!(recorded.len(), 2, "the download and the list");
    assert_eq!(
        provatia_platform::id::StaffMemberId::from(recorded[0].0).to_string(),
        me["id"]
    );
    assert_eq!(recorded[0].1, room.examination.to_string());

    let refused = room
        .send(Method::GET, "access-codes?format=pdf", None)
        .await;
    assert_eq!(refused.status(), StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(refused.json::<Value>()["errors"][0]["field"], "format");
}

/// platform/examinations#Code seen by another candidate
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

#[tokio::test]
async fn the_access_codes_of_a_draft_are_refused() {
    let (instance, session) = signed_in(&[Role::Invigilator]).await;
    let draft = draft(&instance, &session).await;

    let path = format!("/v1/examinations/{draft}/access-codes");
    let refused = send(&instance, &session, Method::GET, &path, None).await;

    assert_eq!(refused.status(), StatusCode::CONFLICT);
    assert_eq!(refused.json::<Value>()["code"], "examination_not_published");
}

#[tokio::test]
async fn the_code_of_a_closed_examination_or_of_an_unknown_entry_is_not_replaced() {
    let room = Room::with(1).await;
    let (entry, code) = &room.entries[0];
    let unknown = format!("entries/{}/access-code", EntryId::generate());
    assert_eq!(
        room.send(Method::POST, &unknown, None).await.status(),
        StatusCode::NOT_FOUND
    );
    // A close asks a kernel, which this suite runs without.
    sqlx::query("UPDATE examinations SET state = 'closed'")
        .execute(&room.instance.database.pool)
        .await
        .expect("the examination closed");

    let refused = room
        .send(Method::POST, &format!("entries/{entry}/access-code"), None)
        .await;

    assert_eq!(refused.status(), StatusCode::CONFLICT);
    assert_eq!(refused.json::<Value>()["code"], "examination_closed");
    assert_eq!(room.enter(code).await.status(), StatusCode::CREATED);
}
