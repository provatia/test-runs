//! Candidate files: uploaded as responses within the limits, kept under the
//! attempt, and downloaded only by its candidate and by clients holding
//! `results:read`.

use std::pin::pin;
use std::time::Duration;

use futures_util::future::join_all;
use provatia_api::base32_decode;
use reqwest::StatusCode;
use serde_json::{Value, json};
use tokio::time::timeout;

use crate::breaks::pnp_document;
use crate::delivery_ends::hold_ends;
use crate::support::documents::{
    IMAGE, ITEM_TYPE, PDF, TEST_TYPE, item_of, item_package, item_ref, package, test,
};
use crate::support::operations::EVERY_SCOPE;
use crate::support::{
    BACKENDS, Backend, CANDIDATE, CandidateAttempt, Checked, SCOPES, Tenant, end_now, intervene,
    pass_time,
};

/// The declaration of the response of a file interaction.
const FILE_RESPONSE: &str =
    r#"<qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="file"/>"#;

/// A test of one upload interaction that accepts `accepted`, a media type,
/// or any file when it is `None`.
pub(crate) fn upload_package(accepted: Option<&str>) -> Vec<(String, Vec<u8>)> {
    let accepts = accepted.map_or_else(String::new, |accepted| format!(r#" type="{accepted}""#));
    item_package(
        FILE_RESPONSE,
        &format!(
            r#"<qti-upload-interaction response-identifier="RESPONSE"{accepts}>
                 <qti-prompt>Upload your report on Mars.</qti-prompt>
               </qti-upload-interaction>"#
        ),
    )
}

/// An attempt of [`upload_package`], its item presented.
async fn uploading(accepted: Option<&str>) -> CandidateAttempt {
    uploading_to(Backend::Filesystem, accepted).await
}

/// [`uploading`], with the files stored on `backend`.
async fn uploading_to(backend: Backend, accepted: Option<&str>) -> CandidateAttempt {
    uploading_as(Tenant::on_backend(backend, &SCOPES).await, accepted).await
}

/// [`uploading`] as `tenant`.
async fn uploading_as(tenant: Tenant, accepted: Option<&str>) -> CandidateAttempt {
    let attempt = CandidateAttempt::start_of(tenant, &upload_package(accepted)).await;
    attempt.view().await;
    attempt
}

/// The candidate file an upload's answer records as the response.
fn uploaded_file(uploaded: &Checked) -> Value {
    assert_eq!(uploaded.status, StatusCode::OK, "{}", uploaded.text());
    uploaded.json()["responses"]["RESPONSE"]["base"]["file"].clone()
}

/// Fails unless the item of `attempt` holds no response at revision 0 and
/// the object store holds no candidate file.
async fn assert_nothing_recorded(attempt: &CandidateAttempt) {
    let view = attempt.item().await.json();
    assert_eq!(
        (&view["responses"]["RESPONSE"], &view["revision"]),
        (&json!({ "base": null }), &json!(0))
    );
    let files: Vec<String> = attempt
        .tenant
        .stored_objects()
        .await
        .into_iter()
        .filter(|object| object.contains("/files/"))
        .collect();
    assert_eq!(files, Vec::<String>::new());
}

/// While the attempt is suspended, its candidate neither uploads a file nor
/// downloads one.
///
/// kernel/attempts#Candidate save while suspended
#[tokio::test]
async fn a_suspended_attempt_refuses_the_candidates_uploads_and_downloads() {
    let attempt = uploading_as(Tenant::with_clock_off(&EVERY_SCOPE, "0 s").await, None).await;
    let uploaded = attempt
        .upload(
            "I1",
            ("upload-1", 0),
            ("report.pdf", "application/pdf"),
            PDF.to_vec(),
        )
        .await;
    let id = uploaded_file(&uploaded)["id"]
        .as_str()
        .expect("the file has an identifier")
        .to_owned();
    let client = &attempt.tenant.client;
    let suspended = intervene(client, &attempt.id, "suspension", None).await;
    assert_eq!(suspended.status, StatusCode::OK);
    attempt.pass(Duration::from_secs(91)).await;
    let downloaded = attempt
        .get(
            &format!("/v1/attempts/{}/files/{id}", attempt.id),
            &attempt.token,
        )
        .await;
    let uploaded = attempt
        .upload(
            "I1",
            ("upload-2", 1),
            ("report.pdf", "application/pdf"),
            PDF.to_vec(),
        )
        .await;
    for refused in [downloaded, uploaded] {
        assert_eq!(
            (refused.status, refused.code()),
            (StatusCode::CONFLICT, json!("attempt_suspended"))
        );
    }
}

/// A recording takes some of the 90 seconds to arrive, whose end counts.
///
/// kernel/attempts#Recording on its way at a pause
#[tokio::test]
async fn a_file_on_its_way_as_the_attempt_is_suspended_is_recorded_within_90_seconds() {
    let file = ("answer.m4a", "audio/mp4");
    for (seconds, answered) in [(80, "HTTP/1.1 200"), (91, "HTTP/1.1 409")] {
        let tenant = Tenant::with_clock_off(&EVERY_SCOPE, "0 s").await;
        let attempt = uploading_as(tenant, None).await;
        let database = attempt.tenant.database();
        let upload = attempt
            .begin_upload(&database, "I1", ("upload-1", 0), file, b"Mars is ")
            .await;
        let client = &attempt.tenant.client;
        let suspended = intervene(client, &attempt.id, "suspension", None).await;
        assert_eq!(suspended.status, StatusCode::OK, "{}", suspended.text());
        attempt.pass(Duration::from_secs(seconds)).await;
        let answer = upload.finish(b"red.").await;
        assert!(answer.starts_with(answered), "{seconds} s: {answer}");
        let resumed = intervene(client, &attempt.id, "resumption", None).await;
        assert_eq!(resumed.status, StatusCode::OK, "{}", resumed.text());
        if seconds > 90 {
            assert_nothing_recorded(&attempt).await;
        }
    }
}

/// kernel/breaks#File read after the limit
#[tokio::test]
async fn a_file_is_downloaded_once_the_break_has_reached_its_limit() {
    let tenant = Tenant::with_clock_off(&EVERY_SCOPE, "0 s").await;
    let (_, delivery) = tenant
        .client
        .deliver_with(&upload_package(None), &json!({ "break_seconds": 600 }))
        .await;
    let start = json!({ "candidate": CANDIDATE, "pnp_document": pnp_document(true) });
    let (id, token) = tenant.client.start_attempt_with(&delivery, &start).await;
    let attempt = CandidateAttempt {
        tenant: &tenant.client,
        delivery,
        id,
        token,
    };
    attempt.view().await;
    let uploaded = attempt
        .upload(
            "I1",
            ("upload-1", 0),
            ("report.pdf", "application/pdf"),
            PDF.to_vec(),
        )
        .await;
    let file = uploaded_file(&uploaded)["id"].clone();
    let on_break = attempt.take_break("break-1").await;
    assert_eq!(on_break.status, StatusCode::OK, "{}", on_break.text());
    // No worker comes to the limit before the candidate's request does.
    sqlx::query("UPDATE attempt_deadlines SET claimed_until = now() + interval '1 hour'")
        .execute(&tenant.database())
        .await
        .expect("the deadline is held");
    pass_time(&tenant.database(), Duration::from_mins(10)).await;
    let downloaded = attempt
        .get(
            &format!(
                "/v1/attempts/{}/files/{}",
                attempt.id,
                file.as_str().expect("the file has an identifier")
            ),
            &attempt.token,
        )
        .await;
    assert_eq!(downloaded.status, StatusCode::OK, "{}", downloaded.text());
}

/// kernel/deliveries#File read after the end
#[tokio::test]
async fn a_file_of_an_attempt_suspended_at_its_delivery_s_end_is_downloaded_after_it() {
    let attempt = uploading(None).await;
    let uploaded = attempt
        .upload(
            "I1",
            ("upload-1", 0),
            ("report.pdf", "application/pdf"),
            PDF.to_vec(),
        )
        .await;
    let file = uploaded_file(&uploaded)["id"].clone();
    let client = &attempt.tenant.client;
    let changed = client
        .merge_patch(
            &format!("/v1/deliveries/{}", attempt.delivery),
            &json!({ "ends_at": "2099-01-01T00:00:00Z" }),
        )
        .await;
    assert_eq!(changed.status, StatusCode::OK, "{}", changed.text());
    let suspended = intervene(client, &attempt.id, "suspension", None).await;
    assert_eq!(suspended.status, StatusCode::OK, "{}", suspended.text());
    let database = attempt.tenant.database();
    hold_ends(&database).await;
    end_now(&database, &attempt.delivery).await;
    let path = format!(
        "/v1/attempts/{}/files/{}",
        attempt.id,
        file.as_str().expect("an identifier")
    );
    let downloaded = attempt.get(&path, &attempt.token).await;
    assert_eq!(downloaded.status, StatusCode::OK, "{}", downloaded.text());
}

/// kernel/candidate-session#Upload within limits
#[tokio::test]
async fn a_pdf_uploaded_to_an_interaction_accepting_pdf_is_recorded_and_retrieved() {
    for backend in BACKENDS {
        let attempt = uploading_to(backend, Some("application/pdf")).await;
        let uploaded = attempt
            .upload(
                "I1",
                ("upload-1", 0),
                ("report.pdf", "application/pdf"),
                PDF.to_vec(),
            )
            .await;
        let file = uploaded_file(&uploaded);
        assert_eq!(
            (&file["mime"], &file["name"]),
            (&json!("application/pdf"), &json!("report.pdf"))
        );
        let id = file["id"].as_str().expect("the file has an identifier");
        assert!(id.starts_with("fil_"), "{id}");
        let view = attempt.item().await.json();
        assert_eq!(view["responses"]["RESPONSE"]["base"]["file"], file);
        let downloaded = attempt
            .get(
                &format!("/v1/attempts/{}/files/{id}", attempt.id),
                &attempt.token,
            )
            .await;
        assert_eq!(
            (
                downloaded.status,
                downloaded.content_type(),
                downloaded.body()
            ),
            (StatusCode::OK, "application/pdf", PDF)
        );

        let repeated = attempt
            .upload(
                "I1",
                ("upload-1", 0),
                ("report.pdf", "application/pdf"),
                PDF.to_vec(),
            )
            .await;
        assert_eq!(
            repeated.json(),
            uploaded.json(),
            "a repeated upload is recorded once"
        );
        let kept = attempt
            .tenant
            .stored_objects()
            .await
            .into_iter()
            .filter(|object| object.contains("/files/"))
            .count();
        assert_eq!(kept, 1, "the repeat's bytes are not kept");
    }
}

/// An attempt at the recording interaction, whose module the content names.
async fn recording() -> CandidateAttempt {
    let item = item_of(
        "item",
        FILE_RESPONSE,
        r#"<qti-portable-custom-interaction response-identifier="RESPONSE" module="recording"
               custom-interaction-type-identifier="urn:provatia:interaction:recording"
               data-preparation-seconds="15" data-response-seconds="45">
             <qti-interaction-modules><qti-interaction-module id="recording" primary-path="modules/recording"/></qti-interaction-modules>
             <qti-interaction-markup/>
           </qti-portable-custom-interaction>"#,
    );
    let attempt = CandidateAttempt::start_of_package(&package(&[
        (
            TEST_TYPE,
            "test.xml".to_owned(),
            test("planets", &item_ref("I1", "items/item.xml")),
        ),
        (ITEM_TYPE, "items/item.xml".to_owned(), item),
        (
            "webcontent",
            "modules/recording.js".to_owned(),
            "define([], function () { return {}; });".to_owned(),
        ),
    ]))
    .await;
    assert_eq!(attempt.item().await.status, StatusCode::OK);
    attempt
}

/// kernel/candidate-session#Recording of a portable custom interaction
#[tokio::test]
async fn a_recording_of_the_recording_interaction_is_recorded_and_retrieved() {
    let attempt = recording().await;
    let recorded = vec![0x1a; 400_000];
    let uploaded = attempt
        .upload(
            "I1",
            ("upload-1", 0),
            ("recording.webm", "audio/webm"),
            recorded.clone(),
        )
        .await;
    let file = uploaded_file(&uploaded);
    assert_eq!(file["mime"], json!("audio/webm"));
    let id = file["id"].as_str().expect("the file has an identifier");
    let downloaded = attempt
        .get(
            &format!("/v1/attempts/{}/files/{id}", attempt.id),
            &attempt.token,
        )
        .await;
    assert_eq!(
        (
            downloaded.status,
            downloaded.content_type(),
            downloaded.body()
        ),
        (StatusCode::OK, "audio/webm", recorded.as_slice())
    );
}

/// kernel/candidate-session#Recording with the state of its interaction
#[tokio::test]
async fn a_recording_carries_the_state_of_its_interaction_and_no_other_file_does() {
    let attempt = recording().await;
    let cut = attempt
        .upload_with_state("I1", ("upload-1", 0), "cut 5.0", vec![0x1a; 400])
        .await;
    uploaded_file(&cut);
    let view = attempt.item().await.json();
    assert_eq!(
        view["portable_custom_interactions"][0]["state"],
        json!("cut 5.0")
    );

    let attempt = uploading(None).await;
    let refused = attempt
        .upload_with_state("I1", ("upload-1", 0), "cut 5.0", vec![0x1a; 400])
        .await;
    assert_eq!(
        (refused.status, refused.code()),
        (StatusCode::UNPROCESSABLE_ENTITY, json!("invalid_request"))
    );
    assert_eq!(refused.json()["errors"][0]["field"], json!("state"));
    assert_nothing_recorded(&attempt).await;
}

/// kernel/candidate-session#File of a portable custom interaction too large
#[tokio::test]
async fn a_recording_of_21_mb_is_refused() {
    let attempt = recording().await;
    let refused = attempt
        .upload(
            "I1",
            ("upload-1", 0),
            ("recording.webm", "audio/webm"),
            vec![0x1a; 21_000_000],
        )
        .await;
    assert_eq!(
        (refused.status, refused.code()),
        (StatusCode::PAYLOAD_TOO_LARGE, json!("body_too_large"))
    );
    assert_nothing_recorded(&attempt).await;
}

/// kernel/candidate-session#File that is not audio
#[tokio::test]
async fn a_file_that_is_not_audio_is_refused_as_a_recording_naming_its_media_type() {
    let attempt = recording().await;
    let refused = attempt
        .upload(
            "I1",
            ("upload-1", 0),
            ("answer.html", "text/html"),
            b"<p>answer</p>".to_vec(),
        )
        .await;
    assert_eq!(
        (refused.status, refused.code()),
        (StatusCode::UNPROCESSABLE_ENTITY, json!("invalid_response"))
    );
    assert!(refused.text().contains("text/html"), "{}", refused.text());
    assert_nothing_recorded(&attempt).await;
}

/// kernel/candidate-session#File replaced
#[tokio::test]
async fn a_file_a_save_replaces_or_clears_is_no_longer_retrievable() {
    let attempt = uploading(None).await;
    let upload = async |save: &str, revision: i64| {
        let named = ("report.pdf", "application/pdf");
        let uploaded = attempt
            .upload("I1", (save, revision), named, PDF.to_vec())
            .await;
        let id = uploaded_file(&uploaded)["id"].clone();
        let id = id.as_str().expect("the file has an identifier").to_owned();
        format!("/v1/attempts/{}/files/{id}", attempt.id)
    };
    let status = async |file: &str| attempt.get(file, &attempt.token).await.status;
    let first = upload("upload-1", 0).await;
    let second = upload("upload-2", 1).await;
    assert_eq!(status(&first).await, StatusCode::NOT_FOUND);
    assert_eq!(status(&second).await, StatusCode::OK);
    let nothing = json!({ "RESPONSE": { "base": null } });
    let cleared = attempt.save_responses("I1", "save-3", 2, &nothing).await;
    assert_eq!(cleared.status, StatusCode::OK, "{}", cleared.text());
    assert_eq!(status(&second).await, StatusCode::NOT_FOUND);
}

/// A file of 21 MB declared by its length is refused before a byte of it
/// is stored, and the client, still sending, reads the refusal.
///
/// kernel/candidate-session#File too large
#[tokio::test]
async fn a_file_of_21_mb_is_refused() {
    let attempt = uploading(None).await;
    let refused = attempt
        .upload(
            "I1",
            ("upload-1", 0),
            ("report.pdf", "application/pdf"),
            vec![b'%'; 21_000_000],
        )
        .await;
    assert_eq!(
        (refused.status, refused.code()),
        (StatusCode::PAYLOAD_TOO_LARGE, json!("body_too_large"))
    );
    assert_nothing_recorded(&attempt).await;
}

/// A file sent with no declared length is refused once the kernel has read
/// past 20 MB, and what it wrote of the file is removed.
///
/// kernel/candidate-session#File too large
#[tokio::test]
async fn a_file_streamed_past_20_mb_is_refused_and_leaves_no_object() {
    let attempt = uploading(None).await;
    let refused = attempt
        .upload_streamed(
            "I1",
            ("upload-1", 0),
            ("report.pdf", "application/pdf"),
            &vec![b'%'; 21_000_000],
        )
        .await;
    assert_eq!(
        (refused.status, refused.code()),
        (StatusCode::PAYLOAD_TOO_LARGE, json!("body_too_large"))
    );
    assert_nothing_recorded(&attempt).await;
}

/// A file of 20 MB, the limit, is recorded whole.
#[tokio::test]
async fn a_file_of_20_mb_is_recorded() {
    let attempt = uploading(None).await;
    let file = vec![b'%'; 20_000_000];
    let uploaded = attempt
        .upload(
            "I1",
            ("upload-1", 0),
            ("report.pdf", "application/pdf"),
            file.clone(),
        )
        .await;
    let id = uploaded_file(&uploaded)["id"]
        .as_str()
        .expect("the file has an identifier")
        .to_owned();
    let downloaded = attempt
        .get(
            &format!("/v1/attempts/{}/files/{id}", attempt.id),
            &attempt.token,
        )
        .await;
    assert_eq!(downloaded.status, StatusCode::OK);
    assert!(downloaded.body() == file, "the file is kept byte for byte");
}

/// An upload the interaction refuses is refused before its body is read: a
/// file of 21 MB of a media type it does not accept is refused for its
/// media type, not its length.
#[tokio::test]
async fn an_upload_the_interaction_refuses_is_refused_before_its_body_is_read() {
    let attempt = uploading(Some("application/pdf")).await;
    let refused = attempt
        .upload_streamed(
            "I1",
            ("upload-1", 0),
            ("mars.png", "image/png"),
            &vec![0; 21_000_000],
        )
        .await;
    assert_eq!(
        (refused.status, refused.code()),
        (StatusCode::UNPROCESSABLE_ENTITY, json!("invalid_response"))
    );
    assert_nothing_recorded(&attempt).await;
}

/// An upload that states no length takes the room of a part, 5 MiB, of which
/// an instance has 51 and 1 MiB.
///
/// kernel/candidate-session#File that waits for room
#[tokio::test]
async fn a_file_waits_until_another_has_arrived_and_left_it_room() {
    let attempt = uploading(None).await;
    let database = attempt.tenant.database();
    let (save, named) = (("upload-1", 0), ("report.pdf", "application/pdf"));
    let others = (0..51).map(async |number| {
        let other = attempt.start_for(&format!("candidate-{number}")).await;
        other.view().await;
        let begun = other.begin_upload(&database, "I1", save, named, b"Mars ");
        begun.await
    });
    let mut arriving = join_all(others).await;

    let mut waiting = pin!(attempt.upload("I1", save, named, vec![0; 2_000_000]));
    let early = timeout(Duration::from_millis(500), &mut waiting).await;
    if let Ok(early) = early {
        panic!("answered without room: {}", early.text());
    }
    let arrived = arriving.pop().expect("an upload").finish(b"is red.").await;
    assert!(arrived.starts_with("HTTP/1.1 200"), "{arrived}");
    let recorded = waiting.await;
    assert_eq!(recorded.status, StatusCode::OK, "{}", recorded.text());
}

/// kernel/candidate-session#Media type not accepted
#[tokio::test]
async fn a_png_uploaded_to_an_interaction_accepting_only_pdf_is_refused() {
    let attempt = uploading(Some("application/pdf")).await;
    let refused = attempt
        .upload(
            "I1",
            ("upload-1", 0),
            ("mars.png", "image/png"),
            provatia_service_testing::content::file(IMAGE),
        )
        .await;
    assert_eq!(
        (refused.status, refused.code()),
        (StatusCode::UNPROCESSABLE_ENTITY, json!("invalid_response"))
    );
    assert_nothing_recorded(&attempt).await;
}

/// kernel/candidate-session#File of another attempt
/// kernel/candidate-session#File retrieved by a reviewer
/// kernel/candidate-session#Identifier of a file
#[tokio::test]
async fn a_file_is_retrieved_by_its_attempts_candidate_and_by_a_reviewer_only() {
    let attempt = uploading(None).await;
    let uploaded = attempt
        .upload(
            "I1",
            ("upload-1", 0),
            ("report.pdf", "application/pdf"),
            PDF.to_vec(),
        )
        .await;
    let file = uploaded_file(&uploaded)["id"]
        .as_str()
        .expect("the file has an identifier")
        .to_owned();
    let written = file.strip_prefix("fil_").and_then(base32_decode);
    let version = written.expect("a UUID").get_version_num();
    assert_eq!(version, 4, "{file} tells when it was uploaded");
    let client = &attempt.tenant.client;
    let (other, other_token) = client
        .start_attempt(&attempt.delivery, &format!("{CANDIDATE}-other"))
        .await;
    for path in [
        format!("/v1/attempts/{other}/files/{file}"),
        format!("/v1/attempts/{}/files/{file}", attempt.id),
    ] {
        let refused = attempt.get(&path, &other_token).await;
        assert_eq!(
            (refused.status, refused.code()),
            (StatusCode::NOT_FOUND, json!("not_found")),
            "{path}"
        );
    }
    let reviewed = client.get(&format!("/v1/files/{file}")).await;
    assert_eq!((reviewed.status, reviewed.body()), (StatusCode::OK, PDF));
    let other_tenant = attempt.tenant.other_tenant(&SCOPES).await;
    let elsewhere = other_tenant.get(&format!("/v1/files/{file}")).await;
    assert_eq!(elsewhere.status, StatusCode::NOT_FOUND);
}

/// kernel/candidate-session#HTML file retrieved
#[tokio::test]
async fn an_html_file_is_downloaded_and_never_sniffed() {
    let attempt = uploading(None).await;
    let page = b"<!DOCTYPE html><title>Answer</title><p>Mars is red.</p>".to_vec();
    let uploaded = attempt
        .upload(
            "I1",
            ("upload-1", 0),
            ("answer.html", "text/html"),
            page.clone(),
        )
        .await;
    let file = uploaded_file(&uploaded)["id"]
        .as_str()
        .expect("the file has an identifier")
        .to_owned();
    for downloaded in [
        attempt
            .get(
                &format!("/v1/attempts/{}/files/{file}", attempt.id),
                &attempt.token,
            )
            .await,
        attempt
            .tenant
            .client
            .get(&format!("/v1/files/{file}"))
            .await,
    ] {
        assert_eq!(
            (
                downloaded.status,
                downloaded.content_type(),
                downloaded.header("content-disposition"),
                downloaded.header("x-content-type-options"),
                downloaded.header("content-security-policy"),
            ),
            (
                StatusCode::OK,
                "text/html",
                "attachment",
                "nosniff",
                "sandbox"
            )
        );
        assert_eq!(downloaded.body(), page);
    }
}

/// A drawing is a file in the format of the image drawn on (QTI 3.0.1
/// information model, section 2.4.4.3).
#[tokio::test]
async fn a_drawing_interaction_records_a_file_of_its_canvas_format() {
    let attempt = CandidateAttempt::presenting(
        FILE_RESPONSE,
        r#"<qti-drawing-interaction response-identifier="RESPONSE">
             <qti-prompt>Mark the largest volcano.</qti-prompt>
             <img src="../images/mars.png" alt="A rust-coloured planet" width="160" height="160"/>
           </qti-drawing-interaction>"#,
    )
    .await;
    let drawn = attempt
        .upload(
            "I1",
            ("drawing-1", 0),
            ("drawing.png", "image/png"),
            provatia_service_testing::content::file(IMAGE),
        )
        .await;
    let drawing = uploaded_file(&drawn);
    assert_eq!(drawing["mime"], "image/png");
    let refused = attempt
        .upload(
            "I1",
            ("drawing-2", 1),
            ("drawing.pdf", "application/pdf"),
            PDF.to_vec(),
        )
        .await;
    assert_eq!(
        (refused.status, refused.code()),
        (StatusCode::UNPROCESSABLE_ENTITY, json!("invalid_response"))
    );
    let view = attempt.item().await.json();
    assert_eq!(
        (
            &view["responses"]["RESPONSE"]["base"]["file"],
            &view["revision"]
        ),
        (&drawing, &json!(1))
    );
}

/// The format of a drawing's canvas is the one its file holds, which the
/// import of its package identifies by the file's content: a PNG image
/// named `mars.gif` refuses a drawing in GIF.
#[tokio::test]
async fn a_drawing_takes_the_format_its_canvas_file_holds_whatever_its_name() {
    let canvas = "images/mars.gif";
    let mut files = package(&[
        (
            TEST_TYPE,
            "test.xml".to_owned(),
            test("planets", &item_ref("I1", "items/item.xml")),
        ),
        (
            ITEM_TYPE,
            "items/item.xml".to_owned(),
            item_of(
                "item",
                FILE_RESPONSE,
                r#"<qti-drawing-interaction response-identifier="RESPONSE">
                     <img src="../images/mars.gif" alt="A rust-coloured planet" width="160" height="160"/>
                   </qti-drawing-interaction>"#,
            ),
        ),
        ("webcontent", canvas.to_owned(), String::new()),
    ]);
    for (path, bytes) in &mut files {
        if path == canvas {
            *bytes = provatia_service_testing::content::file(IMAGE);
        }
    }
    let attempt = CandidateAttempt::start_of_package(&files).await;
    assert_eq!(attempt.item().await.status, StatusCode::OK);
    let drawn = attempt
        .upload(
            "I1",
            ("drawing-1", 0),
            ("drawing.png", "image/png"),
            provatia_service_testing::content::file(IMAGE),
        )
        .await;
    assert_eq!(uploaded_file(&drawn)["mime"], "image/png");
    let refused = attempt
        .upload(
            "I1",
            ("drawing-2", 1),
            ("drawing.gif", "image/gif"),
            b"GIF89a\x01\x00\x01\x00".to_vec(),
        )
        .await;
    assert_eq!(
        (refused.status, refused.code()),
        (StatusCode::UNPROCESSABLE_ENTITY, json!("invalid_response"))
    );
}

/// kernel/candidate-session#Save sent again without its answer
#[tokio::test]
async fn an_upload_named_by_its_save_alone_after_the_end_is_acknowledged_with_its_file() {
    let attempt = uploading(None).await;
    let named = ("report.pdf", "application/pdf");
    let uploaded = attempt
        .upload("I1", ("upload-1", 0), named, PDF.to_vec())
        .await;
    let file = uploaded_file(&uploaded);
    assert_eq!(attempt.end().await.status, StatusCode::OK);
    let nothing = json!({ "RESPONSE": { "base": null } });
    let known = attempt.save_responses("I1", "upload-1", 0, &nothing).await;
    assert_eq!(known.status, StatusCode::OK, "{}", known.text());
    assert_eq!(uploaded_file(&known), file);
    let unknown = attempt.save_responses("I1", "upload-2", 0, &nothing).await;
    assert_eq!(
        (unknown.status, unknown.code()),
        (StatusCode::CONFLICT, json!("attempt_not_in_progress"))
    );
}

/// services/operations#Attempt read in a browser
///
/// The computer may be one that candidates share.
#[tokio::test]
async fn no_answer_of_an_attempt_is_kept_by_the_browser() {
    let attempt = uploading(None).await;
    let item = attempt.item().await;
    let uploaded = attempt
        .upload(
            "I1",
            ("upload-1", 0),
            ("answer.txt", "text/plain"),
            b"Mars is red.".to_vec(),
        )
        .await;
    let file = uploaded_file(&uploaded)["id"]
        .as_str()
        .expect("the file has an identifier")
        .to_owned();
    let read = async |path: &str| {
        attempt
            .get(
                &format!("/v1/attempts/{}/{path}", attempt.id),
                &attempt.token,
            )
            .await
    };
    let downloaded = read(&format!("files/{file}")).await;
    let ended = attempt.end().await;
    let review = read("review").await;
    let result = attempt
        .tenant
        .client
        .get(&format!("/v1/attempts/{}/result", attempt.id))
        .await;
    for (name, answer) in [
        ("item", item),
        ("upload", uploaded),
        ("file", downloaded),
        ("end", ended),
        ("review", review),
        ("result", result),
    ] {
        assert_eq!(answer.status, StatusCode::OK, "{name}: {}", answer.text());
        assert_eq!(answer.header("cache-control"), "no-store", "{name}");
    }
}

#[tokio::test]
async fn an_upload_that_names_no_media_type_is_refused() {
    let attempt = uploading(None).await;
    let fields = format!(
        "Authorization: Bearer {}\r\nContent-Length: {}\r\n",
        attempt.token,
        PDF.len()
    );
    let path = format!(
        "/v1/attempts/{}/items/I1/files?response=RESPONSE&save=upload-1&revision=0&name=report.pdf",
        attempt.id
    );
    let refused = attempt
        .tenant
        .client
        .api
        .send_raw(&reqwest::Method::POST, &path, &fields, PDF.to_vec())
        .await;
    assert_eq!(
        (refused.status, refused.code()),
        (
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
            json!("unsupported_media_type")
        )
    );
    assert_nothing_recorded(&attempt).await;
}
