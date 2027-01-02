//! The results of an examination exported as comma-separated values.

use provatia_kernel_testing::recording::RecordingProxy;
use provatia_platform::access::Role;
use provatia_platform::csv::{Record, Records};
use reqwest::header::CONTENT_TYPE;
use reqwest::{Method, StatusCode};
use serde_json::json;

use crate::instance::SendChecked;
use crate::support::{Published, end, examination_package, taken_attempt};

/// The declaration of the outcome `PASSED`, which is true.
const PASSED: &str = r#" normal-maximum="12"/>
  <qti-outcome-declaration identifier="PASSED" cardinality="single" base-type="boolean" interpretation="Lulus">
    <qti-default-value><qti-value>true</qti-value></qti-default-value>
  </qti-outcome-declaration>"#;

/// The email address of who exported results, and the examination, of each
/// export the audit trail holds.
async fn exports_recorded(published: &Published) -> Vec<(String, String)> {
    sqlx::query_as(
        "SELECT email_address, resource FROM audit_records
         JOIN staff_members ON staff_member_id = actor_id
         WHERE action = 'examination.export_results'",
    )
    .fetch_all(&published.instance.database.pool)
    .await
    .expect("the audit trail")
}

/// platform/results#Export of thirty attempts
/// platform/results#Name that holds a comma
/// platform/results#Room and groups of a candidate
/// platform/results#Export for people to read
/// platform/audit#Results exported
/// platform/access#Invigilator and the results
#[tokio::test]
async fn an_export_has_a_row_for_each_attempt_and_a_column_for_each_outcome() {
    let package = examination_package(&[(r#" normal-maximum="12"/>"#, PASSED)]);
    let published = Published::of_package(&package, 4).await;
    let renamed = published
        .instance
        .with_session(
            Method::POST,
            "/v1/candidate-records/import?replace_names=true",
            &published.session,
        )
        .header(CONTENT_TYPE, "text/csv")
        .body("reference,name,groups\n2027-0002,\"Santoso, Budi\",Year 12;Resit\n")
        .send_checked()
        .await;
    assert_eq!(renamed.status(), StatusCode::OK, "{}", renamed.text());
    for (entry, _) in &published.codes[..3] {
        published.started(*entry).await;
    }
    let administrator = published
        .staff_session("ani@example.org", &[Role::Administrator])
        .await;
    let examination = format!("/v1/examinations/{}", published.examination);
    let entry = format!("{examination}/entries/{}", published.codes[1].0);
    let placed = published
        .instance
        .patch(&entry, &administrator, &json!({ "room": "Lab 1" }))
        .await;
    assert_eq!(placed.status(), StatusCode::OK, "{}", placed.text());
    let path = format!("{examination}/results/export");
    let export = async |session: &str| published.instance.get(&path, session).await;
    let refused = export(&published.session).await;
    assert_eq!(refused.status(), StatusCode::FORBIDDEN);
    let said = refused.text();
    assert!(said.contains("results:read"), "{said}");
    let in_progress = export(&administrator).await;
    let rows = in_progress.columns(["status", "completed_at", "released_at", "SCORE", "PASSED"]);
    assert_eq!(rows, [["in_progress", "", "", "", ""]; 3]);
    let close = format!("{examination}/close");
    let closed = published.instance.post(&close, &administrator, None).await;
    assert_eq!(closed.status(), StatusCode::OK, "{}", closed.text());

    let exported = export(&administrator).await;

    assert_eq!(exported.status(), StatusCode::OK);
    assert_eq!(
        exported.headers()[CONTENT_TYPE],
        "text/csv; charset=utf-8; header=present"
    );
    let rows: Vec<Record> = Records::new(exported.text(), usize::MAX)
        .collect::<Result<_, _>>()
        .expect("comma-separated values");
    assert_eq!(
        rows[0].fields,
        [
            "reference",
            "name",
            "room",
            "groups",
            "attempt",
            "attempt_id",
            "status",
            "started_at",
            "completed_at",
            "released_at",
            "withdrawn",
            "terminated",
            "SCORE",
            "PASSED"
        ]
    );
    let times = exported.columns(["started_at", "completed_at"]);
    assert!(
        times.iter().flatten().all(|time| !time.is_empty()),
        "{times:?}"
    );
    let columns = |reference, name| [reference, name, "1", "", "0.0", "true"];
    assert_eq!(
        exported.columns([
            "reference",
            "name",
            "attempt",
            "released_at",
            "SCORE",
            "PASSED"
        ]),
        [
            columns("2027-0001", "Candidate 1"),
            columns("2027-0002", "Santoso, Budi"),
            columns("2027-0003", "Candidate 3"),
        ],
        "the entry without an attempt has no row"
    );
    let row = "2027-0002,\"Santoso, Budi\",Lab 1,Resit;Year 12,1,";
    assert!(exported.text().contains(row), "{}", exported.text());
    let to_read = published
        .instance
        .get(&format!("{path}?labels=true"), &administrator)
        .await;
    assert_eq!(to_read.columns(["SCORE", "Lulus"]), [["0.0", "true"]; 3]);
    let recorded = ("ani@example.org".to_owned(), published.examination.clone());
    assert_eq!(exports_recorded(&published).await, vec![recorded; 3]);
}

/// What an administrator's GET of `path` below an examination of two
/// completed attempts answers, when one candidate is erased once the entries
/// are read, while the proxy holds the request to the kernel for the results:
/// the references of the erased and of the other candidate, and the answer.
async fn read_during_an_erasure(path: &str) -> ([String; 2], String) {
    let proxy = RecordingProxy::start().await;
    let files = provatia_service_testing::content::files();
    let published = Published::through(proxy.url().as_str(), &files, 2).await;
    for (entry, _) in &published.codes {
        let entry_token = published.started(*entry).await;
        let (token, attempt) = taken_attempt(&published, &entry_token).await;
        end(&token, &attempt).await;
    }
    published.completed(2).await;
    let administrator = published
        .staff_session("ani@example.org", &[Role::Administrator])
        .await;
    let entries = published.entries().await;
    let request = |method: Method, path: &str| {
        published
            .instance
            .with_session(method, path, &administrator)
            .send_checked()
    };

    let held = proxy.hold("/results");
    let read = tokio::spawn(request(
        Method::GET,
        &format!("/v1/examinations/{}/{path}", published.examination),
    ));
    held.arrived().await;
    let record = entries[0]["candidate_record"].as_str().expect("a record");
    let erasure = request(Method::DELETE, &format!("/v1/candidate-records/{record}")).await;
    held.release();
    let read = read.await.expect("the request is answered");

    assert_eq!(erasure.status(), StatusCode::ACCEPTED);
    assert_eq!(read.status(), StatusCode::OK, "{}", read.text());
    let reference = |index: usize| {
        let reference = entries[index]["reference"].as_str();
        reference.expect("a reference").to_owned()
    };
    ([reference(0), reference(1)], read.text().to_owned())
}

#[tokio::test]
async fn an_export_goes_on_without_a_candidate_erased_while_it_is_read() {
    let ([erased, other], text) = read_during_an_erasure("results/export").await;
    assert!(!text.contains(&erased), "{text}");
    assert!(text.contains(&other), "{text}");
    assert_eq!(text.lines().count(), 2, "{text}");
}

#[tokio::test]
async fn a_page_of_results_shows_no_attempt_of_a_candidate_erased_while_it_is_read() {
    let (_, text) = read_during_an_erasure("results").await;
    let page: serde_json::Value = serde_json::from_str(&text).expect("a page");
    let attempts = |index: usize| page["data"][index]["attempts"].as_array().map(Vec::len);
    assert_eq!([attempts(0), attempts(1)], [Some(0), Some(1)], "{text}");
}
