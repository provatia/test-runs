//! The files of questions: stored once in a root, read in their media type,
//! and refused by their bytes.

use provatia_kernel_testing::IssuedCredential;
use provatia_kernel_testing::recording::RecordingProxy;
use provatia_platform::access::Role;
use provatia_platform::content::questions::files::png_copy;
use reqwest::header::CONTENT_TYPE;
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};

use crate::instance::{Answer, Instance, SendChecked};
use crate::questions::{created, red_planet};
use crate::support::{SCOPES, Unserved, signed_in, signed_in_to};

/// The content security policy of every answer of the API.
const ANSWER_POLICY: &str = "default-src 'none'; base-uri 'none'; frame-ancestors 'none'; sandbox";

/// A picture.
pub(crate) const MARS: &[u8] = include_bytes!("../../../../content/planets/images/mars.png");

/// The start of a WAV sound, which the platform stores as it is.
const WAV: &[u8] = b"RIFF\x24\0\0\0WAVEfmt \x10\0\0\0\x01\0\x01\0\x40\x1f\0\0";

/// The answer to storing `file` with `session` under the idempotency key
/// `key`, in the root of `query`, if it names one.
pub(crate) async fn store(
    instance: &Instance,
    session: &str,
    query: &str,
    file: &[u8],
    key: &str,
) -> Answer {
    instance
        .with_session(Method::POST, &format!("/v1/question-files{query}"), session)
        .header(CONTENT_TYPE, "application/octet-stream")
        .header("idempotency-key", key)
        .body(file.to_vec())
        .send_checked()
        .await
}

/// Where the file that `answer` says is stored is: its root, and its path.
pub(crate) fn place(answer: &Answer) -> (String, String) {
    assert_eq!(answer.status(), StatusCode::CREATED, "{}", answer.text());
    let stored: Value = answer.json();
    let text = |name: &str| stored[name].as_str().expect("a text").to_owned();
    (text("root"), text("path"))
}

/// The answer to reading the file at `path` of `root` with `session`.
async fn file(instance: &Instance, session: &str, root: &str, path: &str) -> Answer {
    instance
        .get(&format!("/v1/question-files/{root}/{path}"), session)
        .await
}

#[tokio::test]
async fn files_stored_in_one_root_are_read_as_what_they_are_and_by_no_other_organization() {
    let (instance, session, _) = signed_in(&[Role::Author]).await;
    let (root, picture) = place(&store(&instance, &session, "", MARS, "picture").await);
    let query = format!("?root={root}");
    let (same, sound) = place(&store(&instance, &session, &query, WAV, "sound").await);
    assert_eq!(same, root);
    let extension = |path: &str| path.rsplit_once('.').map(|(_, end)| end.to_owned());
    assert_eq!(extension(&picture).as_deref(), Some("png"));
    assert_eq!(extension(&sound).as_deref(), Some("wav"));

    let copied = png_copy(MARS).expect("a picture");
    for (path, media_type, bytes) in [
        (&picture, "image/png", copied.as_slice()),
        (&sound, "audio/wav", WAV),
    ] {
        let read = file(&instance, &session, &root, path).await;
        assert_eq!(read.status(), StatusCode::OK);
        assert_eq!(read.headers()[CONTENT_TYPE], media_type);
        assert_eq!(read.headers()["x-content-type-options"], "nosniff");
        assert_eq!(read.headers()["content-security-policy"], ANSWER_POLICY);
        assert_eq!(read.body(), bytes);
    }
    let records: i64 =
        sqlx::query_scalar("SELECT count(*) FROM audit_records WHERE action LIKE 'content.%'")
            .fetch_one(&instance.database.pool)
            .await
            .expect("the audit records");
    assert_eq!(records, 0, "a file leaves no record");

    let credential = IssuedCredential::for_new_tenant("Southfield", &SCOPES).await;
    let other = instance
        .database
        .bind_organization("Southfield Examinations Board", &credential.secret)
        .await;
    let other = instance
        .staff_session(other, "wayan@example.org", &[Role::Author])
        .await;
    let hidden = file(&instance, &other, &root, &picture).await;
    assert_eq!(hidden.status(), StatusCode::NOT_FOUND);
    let refused = store(&instance, &other, &query, MARS, "picture").await;
    assert_eq!(refused.status(), StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(refused.json::<Value>()["errors"][0]["field"], "/root");
}

/// platform/audit#Document of a question asked for as a file
#[tokio::test]
async fn the_document_of_a_question_is_no_file() {
    let (instance, session, _) = signed_in(&[Role::Author]).await;
    let question = created(&instance, &session, &red_planet()).await;
    let member = |name: &str| question[name].as_str().expect("a text").to_owned();

    let document = file(&instance, &session, &member("root"), &member("path")).await;

    assert_eq!(document.status(), StatusCode::NOT_FOUND);
    assert_eq!(document.json::<Value>()["code"], "not_found");
}

/// An imported package may hold a drawing with a script, or a page: a browser
/// that opens one is told to run nothing of it.
#[tokio::test]
async fn a_drawing_that_an_import_brought_runs_no_script() {
    let (instance, session, credential) = signed_in(&[Role::Author]).await;
    let client = crate::support::kernel(&credential);
    let root = client
        .create_root(&[], &[], "root")
        .await
        .expect("a root")
        .id;
    let drawing = br#"<svg xmlns="http://www.w3.org/2000/svg"><script>alert(1)</script></svg>"#;
    client
        .create_asset(&root, "mars.svg", "image/svg+xml", &drawing[..], "drawing")
        .await
        .expect("an asset");

    let read = file(&instance, &session, root.as_str(), "mars.svg").await;

    assert_eq!(read.status(), StatusCode::OK);
    assert_eq!(read.headers()["content-security-policy"], ANSWER_POLICY);
    assert_eq!(read.headers()["x-content-type-options"], "nosniff");
}

#[tokio::test]
async fn a_file_repeated_with_its_key_is_stored_once_also_when_its_kernel_went() {
    let proxy = RecordingProxy::start().await;
    let instance = Unserved::new(proxy.url().as_str()).await;
    let (instance, session, _) = signed_in_to(instance, &[Role::Author]).await;
    proxy.stop_after("/roots", 1);
    let failed = store(&instance, &session, "", WAV, "sound").await;
    assert_eq!(failed.status(), StatusCode::SERVICE_UNAVAILABLE);
    proxy.restart();

    instance
        .database
        .fail_commits_writing("idempotency_keys")
        .await;
    let failed = store(&instance, &session, "", WAV, "sound").await;
    assert_eq!(failed.status(), StatusCode::INTERNAL_SERVER_ERROR);
    instance
        .database
        .allow_commits_writing("idempotency_keys")
        .await;
    let stored = place(&store(&instance, &session, "", WAV, "sound").await);
    assert_eq!(
        place(&store(&instance, &session, "", WAV, "sound").await),
        stored
    );
    let keys: Vec<_> = proxy
        .recorded()
        .into_iter()
        .filter(|request| request.path.ends_with("/assets"))
        .map(|request| request.query)
        .collect();
    assert_eq!(keys.len(), 2, "the last repeat asks nothing of the kernel");
    assert_eq!(keys[0], keys[1], "a repeat names the same place");

    let other = store(&instance, &session, "", MARS, "sound").await;
    assert_eq!(other.status(), StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(other.json::<Value>()["code"], "idempotency_key_reused");
}

/// platform/questions#Drawing that can run a script
#[tokio::test]
async fn a_file_of_no_format_taken_is_refused_and_nothing_is_stored() {
    let proxy = RecordingProxy::start().await;
    let instance = Unserved::new(proxy.url().as_str()).await;
    let (instance, session, _) = signed_in_to(instance, &[Role::Author]).await;
    let drawing = br#"<svg xmlns="http://www.w3.org/2000/svg"><script>alert(1)</script></svg>"#;
    let filled = |start: &[u8], most: usize| [start, &vec![0; most * 1024 * 1024]].concat();
    let large = filled(&MARS[..8], 10);
    let captions = filled(b"WEBVTT\n", 1);
    let sound = filled(WAV, 50);
    for (name, bytes) in [
        ("drawing", drawing.as_slice()),
        ("large", &large),
        ("captions", &captions),
        ("sound", &sound),
        ("cut", &MARS[..100]),
        ("empty", b""),
    ] {
        let refused = store(&instance, &session, "", bytes, name).await;
        assert_eq!(refused.status(), StatusCode::UNPROCESSABLE_ENTITY, "{name}");
        assert_eq!(
            refused.json::<Value>()["errors"][0]["field"],
            json!("/file")
        );
    }
    let video = filled(b"\0\0\0\x18ftypmp42", 95);
    let refused = store(&instance, &session, "", &video, "video").await;
    assert_eq!(refused.status(), StatusCode::PAYLOAD_TOO_LARGE);
    let asked = proxy.recorded();
    assert!(asked.iter().all(|request| request.method == Method::GET));

    let missing = file(
        &instance,
        &session,
        "rot_01m92px12qfcma3avvey6jgs5a",
        "images/mars.png",
    )
    .await;
    assert_eq!(missing.status(), StatusCode::NOT_FOUND);
}
