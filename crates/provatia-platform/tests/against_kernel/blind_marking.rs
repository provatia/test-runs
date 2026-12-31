//! What a marker is shown: the files of the response they took, and
//! nothing, in any answer they receive, that names the candidate, the
//! entry, the attempt, or the result.

use std::time::Duration;

use provatia_api::base32_decode;
use provatia_platform::access::Role;
use provatia_platform::id::FileId;
use reqwest::header::{CONTENT_DISPOSITION, CONTENT_TYPE};
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};
use time::OffsetDateTime;

use crate::instance::{Answer, SendChecked};
use crate::support::{
    Published, drawing_bytes, end, marked_by_one, names_any, package_of, taken_attempt,
    the_attempt, within, written_and_drawn,
};

/// The answer to a request of `marker` to `path`, with `body` if any, made on
/// whatever it changes.
async fn ask(
    published: &Published,
    marker: &str,
    (method, path): (Method, &str),
    body: Option<&Value>,
) -> Answer {
    let request = published.instance.with_session(method, path, marker);
    let request = request.header("If-Match", "*");
    match body {
        Some(body) => request.json(body),
        None => request,
    }
    .send_checked()
    .await
}

/// The identifier `value` holds.
fn identifier(value: &Value) -> String {
    value.as_str().expect("an identifier").to_owned()
}

/// Whether `identifier`, written with its prefix, is random, and so tells
/// nothing of when it was given.
fn is_random(identifier: &str) -> bool {
    let (_, written) = identifier.split_once('_').expect("a prefix");
    let uuid = base32_decode(written).expect("a UUID");
    uuid.get_version_num() == 4
}

/// Fails when one of `answers`, its headers included, names the candidate of
/// `published`, their entry, their attempt, or its result.
async fn assert_name_nobody(published: &Published, answers: &[Answer]) {
    let attempt = the_attempt(published).await;
    let candidate: String = sqlx::query_scalar("SELECT candidate FROM candidate_records")
        .fetch_one(&published.instance.database.pool)
        .await
        .expect("the candidate identifier");
    for answer in answers {
        let received = format!(
            "{:?} {}",
            answer.headers(),
            String::from_utf8_lossy(answer.body())
        );
        for named in [
            attempt.as_str(),
            candidate.as_str(),
            &published.entry().to_string(),
            "Candidate 1",
            "2027-0001",
            // The name the candidate gave the file they uploaded.
            "orbits.png",
        ] {
            assert!(!received.contains(named), "an answer names {named}");
        }
        for prefix in ["cnd_", "ent_", "att_", "rsl_"] {
            assert!(!names_any(&received, prefix), "an answer names {prefix}");
        }
    }
}

/// platform/marking#Marker who saw a candidate leave
#[tokio::test]
async fn no_answer_to_a_marker_names_the_candidate_the_entry_the_attempt_or_the_result() {
    let published = written_and_drawn().await;
    let marker = published
        .staff_session("ani@example.org", &[Role::Marker])
        .await;
    let examination = &published.examination;
    let drawing = published.take_item(&marker, "DRAWING").await;
    let drawn: Value = drawing.json();
    let file = identifier(&drawn["responses"]["RESPONSE"]["base"]["file"]["id"]);
    let drawn = identifier(&drawn["id"]);
    let essay = published.take(&marker).await;
    let written = identifier(&essay.json::<Value>()["id"]);
    for shown in [&drawn, &file, &written] {
        assert!(is_random(shown), "{shown} tells when it was given");
    }
    let mark = json!({ "values": { "SCORE": 4 }, "comment": "Names the oxide." });
    let mut answers = vec![drawing, essay];
    for (method, path, body, status) in [
        (
            Method::GET,
            "/v1/examinations-to-mark".to_owned(),
            None,
            200,
        ),
        (
            Method::GET,
            format!("/v1/examinations/{examination}/marking-progress"),
            None,
            200,
        ),
        (Method::GET, format!("/v1/responses/{drawn}"), None, 200),
        (
            Method::GET,
            format!("/v1/responses/{drawn}/files/{file}"),
            None,
            200,
        ),
        (
            Method::GET,
            format!("/v1/responses/{written}/files/{file}"),
            None,
            404,
        ),
        (
            Method::POST,
            format!("/v1/responses/{written}/marks"),
            Some(json!({ "values": { "SCORE": 7 } })),
            422,
        ),
        (
            Method::POST,
            format!("/v1/responses/{written}/marks"),
            Some(mark.clone()),
            201,
        ),
        (
            Method::POST,
            format!("/v1/examinations/{examination}/items/ESSAY/next-response"),
            None,
            409,
        ),
        (Method::GET, format!("/v1/responses/{written}"), None, 200),
        (Method::GET, "/v1/examinations-marked".to_owned(), None, 200),
        (
            Method::GET,
            format!("/v1/examinations/{examination}/own-marks"),
            None,
            200,
        ),
        (
            Method::PUT,
            format!("/v1/responses/{written}/own-mark"),
            Some(json!({ "values": { "SCORE": 3 } })),
            200,
        ),
        (
            Method::GET,
            format!("/v1/examinations/{examination}/marking-progress"),
            None,
            200,
        ),
        (
            Method::DELETE,
            format!("/v1/responses/{drawn}/reservation"),
            None,
            204,
        ),
        (
            Method::POST,
            format!("/v1/responses/{drawn}/marks"),
            Some(mark.clone()),
            409,
        ),
    ] {
        let answer = ask(&published, &marker, (method, &path), body.as_ref()).await;
        assert_eq!(answer.status().as_u16(), status, "{path}");
        answers.push(answer);
    }

    assert_name_nobody(&published, &answers).await;
}

#[tokio::test]
async fn a_file_of_a_taken_response_is_downloaded_by_its_marker_alone() {
    let published = written_and_drawn().await;
    let first = published
        .staff_session("ani@example.org", &[Role::Marker])
        .await;
    let second = published
        .staff_session("budi@example.org", &[Role::Marker])
        .await;
    let taken: Value = published.take_item(&first, "DRAWING").await.json();
    let file = &taken["responses"]["RESPONSE"]["base"]["file"];
    let path = format!(
        "/v1/responses/{}/files/{}",
        identifier(&taken["id"]),
        identifier(&file["id"])
    );
    let absent = format!(
        "/v1/responses/{}/files/{}",
        identifier(&taken["id"]),
        FileId::generate()
    );

    let downloaded = ask(&published, &first, (Method::GET, &path), None).await;
    let marks = format!("/v1/responses/{}/marks", identifier(&taken["id"]));
    let values = json!({ "values": { "SCORE": 4 } });
    let marked = ask(&published, &first, (Method::POST, &marks), Some(&values)).await;
    // To change their mark, they see again what they marked.
    let again = ask(&published, &first, (Method::GET, &path), None).await;

    assert_eq!(marked.status(), StatusCode::CREATED, "{}", marked.text());
    assert_eq!(again.body(), downloaded.body());
    assert_eq!(file["mime"], "image/png");
    assert_eq!(file["extension"], "png");
    assert_eq!(downloaded.status(), StatusCode::OK);
    assert_eq!(downloaded.headers()[CONTENT_TYPE], "image/png");
    assert_eq!(downloaded.headers()[CONTENT_DISPOSITION], "attachment");
    assert_eq!(downloaded.body().to_vec(), drawing_bytes());
    for (marker, path) in [(&second, &path), (&first, &absent)] {
        let refused = ask(&published, marker, (Method::GET, path), None).await;
        assert_eq!(refused.status(), StatusCode::NOT_FOUND, "{path}");
    }
}

/// The files of a package whose one item, `I1`, is a spoken answer the
/// recording interaction records, which a marker scores.
pub(crate) fn spoken_package() -> Vec<(String, Vec<u8>)> {
    const MODULE: &str = "modules/recording.js";
    let item = r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="spoken" title="Describe Mars" adaptive="false" time-dependent="false">
  <qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="file"/>
  <qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float" external-scored="human" normal-minimum="0" normal-maximum="5"/>
  <qti-item-body>
    <qti-portable-custom-interaction response-identifier="RESPONSE" module="recording"
        custom-interaction-type-identifier="urn:provatia:interaction:recording"
        data-preparation-seconds="15" data-response-seconds="45">
      <qti-interaction-modules><qti-interaction-module id="recording" primary-path="modules/recording"/></qti-interaction-modules>
      <qti-interaction-markup/>
    </qti-portable-custom-interaction>
  </qti-item-body>
</qti-assessment-item>"#
        .to_owned();
    let mut files = package_of("spoken", &[("items/spoken.xml".to_owned(), item)]);
    for (path, bytes) in &mut files {
        if path == "imsmanifest.xml" {
            let manifest = String::from_utf8(bytes.clone()).expect("the manifest is UTF-8");
            *bytes = manifest
                .replace(
                    "</resources>",
                    &format!(
                        r#"<resource identifier="recording" type="webcontent" href="{MODULE}"><file href="{MODULE}"/></resource></resources>"#
                    ),
                )
                .into_bytes();
        }
    }
    files.push((
        MODULE.to_owned(),
        b"define([], function () { return {}; });".to_vec(),
    ));
    files
}

/// platform/access#Marker reading a recorded answer
#[tokio::test]
async fn a_marker_with_the_marker_role_alone_plays_the_recording_of_a_response_they_took() {
    let published = Published::of_package(&spoken_package(), 1).await;
    let entry_token = published.enter(published.entry()).await;
    assert_eq!(
        published.admit(published.entry()).await.status(),
        StatusCode::OK
    );
    let (token, attempt) = taken_attempt(&published, &entry_token).await;
    let item = provatia_kernel_testing::move_to_item(&token, &attempt, "I1").await;
    let recorded = vec![0x1a; 4_000];
    provatia_kernel_testing::upload_as_candidate(
        &token,
        &attempt,
        ("I1", &item["revision"], "RESPONSE"),
        ("recording.webm", "audio/webm", recorded.clone()),
    )
    .await;
    end(&token, &attempt).await;
    within(Duration::from_secs(30), || async {
        published.responses().await == 1
    })
    .await;
    let marker = published
        .staff_session("ani@example.org", &[Role::Marker])
        .await;

    let response: Value = published.take_item(&marker, "I1").await.json();
    let file = &response["responses"]["RESPONSE"]["base"]["file"];
    let played = ask(
        &published,
        &marker,
        (
            Method::GET,
            &format!(
                "/v1/responses/{}/files/{}",
                identifier(&response["id"]),
                identifier(&file["id"])
            ),
        ),
        None,
    )
    .await;
    let of_the_result = ask(
        &published,
        &marker,
        (
            Method::GET,
            &format!("/v1/attempts/{attempt}/files/{}", identifier(&file["id"])),
        ),
        None,
    )
    .await;

    assert_eq!(file["mime"], "audio/webm");
    assert_eq!(played.status(), StatusCode::OK);
    assert_eq!(played.headers()[CONTENT_TYPE], "audio/webm");
    assert_eq!(played.body().to_vec(), recorded);
    assert_eq!(of_the_result.status(), StatusCode::FORBIDDEN);
    assert_eq!(of_the_result.json::<Value>()["code"], "missing_scope");
}

/// platform/marking#Mark above the maximum
#[tokio::test]
async fn a_mark_is_refused_naming_each_value_at_fault_and_leaves_the_response_reserved() {
    let (published, marker) = marked_by_one(1).await;
    let taken: Value = published.take(&marker).await.json();
    let response = identifier(&taken["id"]);
    let reserved_at = async || -> OffsetDateTime {
        sqlx::query_scalar("SELECT reserved_at FROM responses")
            .fetch_one(&published.instance.database.pool)
            .await
            .expect("the reservation")
    };
    let taken_at = reserved_at().await;
    for (values, fields) in [
        (json!({}), vec!["/values/SCORE"]),
        (json!({ "SCORE": "4" }), vec!["/values/SCORE"]),
        (json!({ "SCORE": null }), vec!["/values/SCORE"]),
        (json!({ "SCORE": -1 }), vec!["/values/SCORE"]),
        (json!({ "SCORE": 7 }), vec!["/values/SCORE"]),
        (json!({ "SCORE": 4, "BONUS": 1 }), vec!["/values/BONUS"]),
        (json!(4), vec!["/values"]),
    ] {
        let refused = published.mark(&marker, &response, &values).await;

        assert_eq!(refused.status(), StatusCode::UNPROCESSABLE_ENTITY);
        let problem: Value = refused.json();
        let named: Vec<&Value> = problem["errors"]
            .as_array()
            .expect("the errors")
            .iter()
            .map(|error| &error["field"])
            .collect();
        assert_eq!(named, fields, "{values}");
    }
    let path = format!("/v1/responses/{response}/marks");
    let long = json!({ "values": { "SCORE": 4 }, "comment": "c".repeat(2_001) });
    let refused = published.instance.post(&path, &marker, &long).await;
    assert_eq!(refused.status(), StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(refused.json::<Value>()["errors"][0]["field"], "/comment");
    let marks: i64 = sqlx::query_scalar("SELECT count(*) FROM marks")
        .fetch_one(&published.instance.database.pool)
        .await
        .expect("the marks");
    assert_eq!(marks, 0);
    assert_eq!(
        reserved_at().await,
        taken_at,
        "a refusal renews no reservation"
    );
    let accepted = published
        .mark(&marker, &response, &json!({ "SCORE": 5 }))
        .await;
    assert_eq!(accepted.status(), StatusCode::CREATED);
}
