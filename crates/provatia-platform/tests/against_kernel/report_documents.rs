//! The PDF documents of score reports, which their candidates and staff
//! download in the strings of their pages.

use std::time::Duration;

use provatia_platform::access::Role;
use reqwest::header::{AUTHORIZATION, CONTENT_DISPOSITION, CONTENT_TYPE};
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};

use crate::instance::{Answer, SendChecked};
use crate::support::{Published, end, open_window, taken_attempt};

/// How soon a report is issued: the 60 seconds of
/// `specs/platform/score-reports` "Issuing a report".
const ISSUED_WITHIN: Duration = Duration::from_secs(60);

/// What English candidate pages in London ask of the document of a report.
fn english() -> Value {
    json!({ "language": "en", "time_zone": "Europe/London" })
}

/// The number of the report of the entry of `entry_token`, whose candidate
/// reads its released result, once it is issued.
async fn issued(published: &Published, entry_token: &str) -> String {
    let deadline = tokio::time::Instant::now() + ISSUED_WITHIN;
    loop {
        let results: Value = published
            .as_candidate(Method::GET, "/v1/entry/results", entry_token)
            .await
            .json();
        if let Some(number) = results["results"][0]["report_number"].as_str() {
            return number.to_owned();
        }
        assert!(
            tokio::time::Instant::now() < deadline,
            "no report is issued: {results}"
        );
        tokio::time::sleep(Duration::from_millis(250)).await;
    }
}

/// The answer to the request, with `entry_token`, of the document of the
/// report `number`, with `body`.
async fn document(published: &Published, entry_token: &str, number: &str, body: Vec<u8>) -> Answer {
    published
        .instance
        .request(
            Method::POST,
            &format!("/v1/entry/reports/{number}/document"),
        )
        .header(AUTHORIZATION, format!("Bearer {entry_token}"))
        .header(CONTENT_TYPE, "application/json")
        .body(body)
        .send_checked()
        .await
}

/// An examination whose first entry's attempt is completed, with its entry
/// token and the number of its report.
async fn reported() -> (Published, String, String) {
    let mut members = open_window();
    members["results_released"] = json!("at_completion");
    members["candidates_read"] = json!("score");
    members["admitted_by"] = json!("automatic");
    members["score_reports"] = json!(true);
    let published =
        Published::by_administrator((&provatia_service_testing::content::files(), 2), &members)
            .await;
    let entry_token = published.enter(published.codes[0].0).await;
    let (token, attempt) = taken_attempt(&published, &entry_token).await;
    end(&token, &attempt).await;
    let number = issued(&published, &entry_token).await;
    (published, entry_token, number)
}

/// platform/score-reports#Report downloaded
/// platform/score-reports#Report of another entry
#[tokio::test]
async fn a_candidate_downloads_the_document_of_their_report_and_another_entry_does_not() {
    let (published, entry_token, number) = reported().await;
    let other_token = published.enter(published.codes[1].0).await;
    let body = serde_json::to_vec(&english()).expect("JSON");

    let downloaded = document(&published, &entry_token, &number, body.clone()).await;

    assert_eq!(downloaded.status(), StatusCode::OK);
    assert_eq!(downloaded.content_type(), "application/pdf");
    assert_eq!(
        downloaded.headers()[CONTENT_DISPOSITION],
        format!("attachment; filename=\"{number}.pdf\"").as_str()
    );
    assert!(downloaded.body().starts_with(b"%PDF-"));

    for (token, number) in [
        (&other_token, number.as_str()),
        (&entry_token, "AAAAAAAAAAAAAAAA"),
    ] {
        let refused = document(&published, token, number, body.clone()).await;
        assert_eq!(refused.status(), StatusCode::NOT_FOUND, "{number}");
        assert_eq!(refused.json::<Value>()["code"], "not_found");
    }
}

/// platform/score-reports#Report printed for its candidate
/// platform/score-reports#Report no longer issued
#[tokio::test]
async fn staff_download_the_document_that_the_candidate_does_while_it_is_issued() {
    let (published, entry_token, number) = reported().await;
    let instance = &published.instance;
    let elsewhere = instance.database.store_organization("Southfield").await;
    let elsewhere = instance
        .staff_session(elsewhere, "wayan@example.org", &[Role::Administrator])
        .await;
    let body = json!({ "language": "id", "time_zone": "Asia/Jakarta" });
    let of_the_candidate = serde_json::to_vec(&body).expect("JSON");
    let of_the_candidate = document(&published, &entry_token, &number, of_the_candidate).await;
    let of_staff = async |session: &str, number: &str| {
        let path = format!("/v1/reports/{number}/document");
        instance.post(&path, session, &body).await
    };

    let downloaded = of_staff(&published.session, &number).await;

    assert_eq!(downloaded.status(), StatusCode::OK);
    assert_eq!(
        downloaded.headers()[CONTENT_DISPOSITION],
        of_the_candidate.headers()[CONTENT_DISPOSITION]
    );
    assert!(downloaded.body() == of_the_candidate.body());

    let mut refused = vec![
        of_staff(&elsewhere, &number).await,
        of_staff(&published.session, "AAAAAAAAAAAAAAAA").await,
    ];
    sqlx::query(
        "UPDATE score_reports SET held = NULL, statement = NULL, report_key_id = NULL,
                                  withdrawn_at = now()",
    )
    .execute(&instance.database.pool)
    .await
    .expect("the report is withdrawn");
    refused.push(of_staff(&published.session, &number).await);
    for refused in refused {
        assert_eq!(refused.status(), StatusCode::NOT_FOUND);
        assert_eq!(
            refused.json::<Value>()["detail"],
            "no report has this number"
        );
    }
}

/// The platform prints the document in its own words: a request names
/// the language and the time zone, and nothing else.
#[tokio::test]
async fn a_request_that_carries_words_or_names_no_known_language_or_zone_is_refused() {
    let published = Published::by_administrator(
        (&provatia_service_testing::content::files(), 1),
        &open_window(),
    )
    .await;
    let entry_token = published.enter(published.codes[0].0).await;
    // A number of no report: a refusal of the body comes before the 404.
    let number = "AAAAAAAAAAAAAAAA";
    let refused = async |body: &Value| {
        document(
            &published,
            &entry_token,
            number,
            serde_json::to_vec(body).expect("JSON"),
        )
        .await
    };

    let mut long = english();
    long["time_zone"] = json!("Europe/London".repeat(1_300));
    let too_long = refused(&long).await;
    assert_eq!(too_long.status(), StatusCode::PAYLOAD_TOO_LARGE);
    assert_eq!(too_long.json::<Value>()["code"], "body_too_large");

    let mut worded = english();
    worded["strings"] = json!({ "title": "Certificate of excellence" });
    worded["completed_on"] = json!("1 January 2020");
    let fields = |answer: Answer| -> Vec<String> {
        assert_eq!(answer.status(), StatusCode::UNPROCESSABLE_ENTITY);
        answer.json::<Value>()["errors"]
            .as_array()
            .expect("the errors")
            .iter()
            .map(|error| error["field"].as_str().expect("a field").to_owned())
            .collect()
    };
    assert_eq!(
        fields(refused(&worded).await),
        ["/completed_on", "/strings"]
    );

    let unknown = json!({ "language": "fr", "time_zone": "Mars/Olympus_Mons" });
    assert_eq!(fields(refused(&unknown).await), ["/language", "/time_zone"]);
}
