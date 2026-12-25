//! What a candidate record gives every attempt of its candidate in the
//! kernel: its candidate identifier, and its PNP document.

use provatia_kernel_client::{AttemptQuery, CandidateId, DeliveryId, StartAttempt};
use provatia_platform::id::EntryId;
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};

use crate::instance::SendChecked;
use crate::support::{Published, access_codes, end, open_window, publish, send, taken_attempt};

/// The answer to the admission of `entry` of `examination`, with the
/// session of `published`.
async fn admit(
    published: &Published,
    examination: &str,
    entry: EntryId,
) -> crate::instance::Answer {
    published
        .instance
        .with_session(
            Method::POST,
            &format!("/v1/examinations/{examination}/entries/{entry}/admission"),
            &published.session,
        )
        .send_checked()
        .await
}

/// Gives the candidate record of the first entry of `published` the PNP
/// document `document`.
async fn give_pnp_document(published: &Published, document: &str) {
    let record = published.entries().await[0]["candidate_record"]
        .as_str()
        .expect("a candidate record")
        .to_owned();
    let changed = published
        .instance
        .patch(
            &format!("/v1/candidate-records/{record}"),
            &published.session,
            &json!({ "pnp_document": document }),
        )
        .await;
    assert_eq!(changed.status(), StatusCode::OK, "{}", changed.text());
}

/// The kernel's candidate session of the admitted first entry of
/// `published`, whose entry token is `entry_token`.
async fn candidate_session(published: &Published, entry_token: &str) -> Value {
    let access: Value = published
        .as_candidate(Method::POST, "/v1/entry/attempts", entry_token)
        .await
        .json();
    let token = access["candidate_session_token"]
        .as_str()
        .expect("a candidate session token");
    provatia_kernel_testing::send_as_candidate(
        token,
        Method::GET,
        &["v1", "candidate-session"],
        None,
    )
    .await
}

/// platform/candidates#Additional testing time
#[tokio::test]
async fn an_attempt_starts_with_the_additional_time_of_its_records_pnp_document() {
    let files: Vec<(String, Vec<u8>)> = provatia_service_testing::content::edited(
        "test.xml",
        r#"  <qti-test-part identifier="P1""#,
        r#"  <qti-time-limits max-time="1800"/>
  <qti-test-part identifier="P1""#,
    );
    let published = Published::of_package(&files, 1).await;
    give_pnp_document(
        &published,
        r#"<access-for-all-pnp xmlns="http://www.imsglobal.org/xsd/qti/qtiv3p0/imsafa3p0pnp_v1p0"><additional-testing-time><fixed-minutes>15</fixed-minutes></additional-testing-time></access-for-all-pnp>"#,
    )
    .await;

    let entry_token = published.enter(published.entry()).await;
    assert_eq!(
        published.admit(published.entry()).await.status(),
        StatusCode::OK
    );
    let session = candidate_session(&published, &entry_token).await;

    let seconds = session["remaining_times"][0]["seconds"]
        .as_f64()
        .expect("the test's remaining time");
    assert!(
        (2_640.0..=2_700.0).contains(&seconds),
        "45 minutes remain at the start: {session}"
    );
}

/// platform/candidates#Document changed during an attempt
#[tokio::test]
async fn an_open_attempt_keeps_the_pnp_document_it_started_with_and_the_next_takes_the_new() {
    let published = Published::with_two_attempts().await;
    let entry_token = published.started(published.entry()).await;

    give_pnp_document(
        &published,
        r#"<access-for-all-pnp xmlns="http://www.imsglobal.org/xsd/qti/qtiv3p0/imsafa3p0pnp_v1p0"><magnification><all-content zoom-amount="2.0"/></magnification><activate-at-initialization-set><magnification/></activate-at-initialization-set></access-for-all-pnp>"#,
    )
    .await;
    let session = candidate_session(&published, &entry_token).await;

    assert_eq!(
        session["supports"],
        json!({ "active": [], "offered": [], "prohibited": [] })
    );

    let (token, attempt) = taken_attempt(&published, &entry_token).await;
    end(&token, &attempt).await;
    published.completed(1).await;
    let entry_token = published.enter(published.entry()).await;
    assert_eq!(
        published.admit(published.entry()).await.status(),
        StatusCode::OK
    );
    let next = candidate_session(&published, &entry_token).await;
    assert_eq!(next["supports"]["active"], json!(["magnification"]));
}

/// platform/candidates#Two examinations
#[tokio::test]
async fn a_candidate_takes_two_examinations_under_the_candidate_identifier_of_their_record() {
    let first = Published::with_entries(1).await;
    let (instance, session) = (&first.instance, &first.session);
    let record = first.entries().await[0]["candidate_record"].clone();
    let second = first
        .another_examination("Planets, resit", &[&record])
        .await;
    let published: Value = publish(instance, session, &second).await.json();
    let second_delivery = DeliveryId::from(
        published["delivery"]
            .as_str()
            .expect("a delivery")
            .to_owned(),
    );
    let (second_entry, second_code) = access_codes(instance, session, &second)
        .await
        .pop()
        .expect("the entry of the second examination");

    first.started(first.entry()).await;
    let entered = instance
        .request(Method::POST, "/v1/entry")
        .json(&json!({ "access_code": second_code }))
        .send_checked()
        .await;
    assert_eq!(entered.status(), StatusCode::CREATED);
    let admitted = admit(&first, &second, second_entry).await;
    assert_eq!(admitted.status(), StatusCode::OK);
    let second_token = entered.json::<Value>()["entry_token"]
        .as_str()
        .expect("an entry token")
        .to_owned();
    assert_eq!(first.start(&second_token).await.status(), StatusCode::OK);

    let read = send(
        instance,
        session,
        (
            Method::GET,
            &format!(
                "/v1/candidate-records/{}",
                record.as_str().expect("a record")
            ),
        ),
        None,
        StatusCode::OK,
    )
    .await;
    let candidate = CandidateId::from(
        read["candidate"]
            .as_str()
            .expect("a candidate identifier")
            .to_owned(),
    );
    for delivery in [&first.delivery, &second_delivery] {
        let attempts = first
            .kernel
            .list_attempts(
                delivery,
                &AttemptQuery {
                    candidate: Some(&candidate),
                    state: None,
                    cursor: None,
                },
            )
            .await
            .expect("the delivery's attempts");
        assert_eq!(attempts.data.len(), 1, "{delivery}");
    }
}

/// The supports of contrast and of text at 18 points, offered as options.
const CONTRAST_AND_TEXT: &str = r#"<access-for-all-pnp xmlns="http://www.imsglobal.org/xsd/qti/qtiv3p0/imsafa3p0pnp_v1p0"><high-contrast/><text-appearance><font-size>18</font-size></text-appearance><activate-as-option-set><high-contrast/><text-appearance/></activate-as-option-set></access-for-all-pnp>"#;

/// An examination of the planets test with `entries` entries, which offers
/// every candidate `offered`, published.
async fn offering(offered: &str, entries: usize) -> Published {
    let mut members = open_window();
    members["offered_supports"] = json!(offered);
    Published::of_members(
        (&provatia_service_testing::content::files(), entries),
        &members,
    )
    .await
}

/// platform/examinations#Contrast and text size for every candidate
#[tokio::test]
async fn a_candidate_without_a_document_is_offered_the_supports_the_examination_offers() {
    let published = offering(CONTRAST_AND_TEXT, 1).await;
    assert_eq!(
        published.read().await["offered_supports"],
        json!(CONTRAST_AND_TEXT)
    );
    let entry_token = published.started(published.entry()).await;

    let session = candidate_session(&published, &entry_token).await;

    assert_eq!(
        session["supports"],
        json!({ "active": [], "offered": ["high-contrast", "text-appearance"], "prohibited": [] })
    );
    let document = session["pnp_document"].as_str().expect("a PNP document");
    assert!(document.contains("<font-size>18</font-size>"), "{document}");
}

/// platform/examinations#Candidate's own document kept
#[tokio::test]
async fn a_support_the_candidates_own_document_names_is_kept_as_it_states_it() {
    let published = offering(CONTRAST_AND_TEXT, 1).await;
    give_pnp_document(
        &published,
        r#"<access-for-all-pnp xmlns="http://www.imsglobal.org/xsd/qti/qtiv3p0/imsafa3p0pnp_v1p0"><text-appearance><font-size>24</font-size></text-appearance><activate-at-initialization-set><text-appearance/></activate-at-initialization-set><prohibit-set><high-contrast/></prohibit-set></access-for-all-pnp>"#,
    )
    .await;
    let entry_token = published.started(published.entry()).await;

    let session = candidate_session(&published, &entry_token).await;

    assert_eq!(
        session["supports"],
        json!({ "active": ["text-appearance"], "offered": [], "prohibited": ["high-contrast"] })
    );
}

/// platform/examinations#Supports changed during the window
#[tokio::test]
async fn supports_offered_during_the_window_reach_the_attempts_started_after() {
    let published = Published::of_members(
        (&provatia_service_testing::content::files(), 2),
        &open_window(),
    )
    .await;
    let entries: Vec<EntryId> = published.codes.iter().map(|(entry, _)| *entry).collect();
    let first = published.started(entries[0]).await;
    let changed = published
        .change(&json!({ "offered_supports": CONTRAST_AND_TEXT }))
        .await;
    assert_eq!(changed.status(), StatusCode::OK, "{}", changed.text());
    let second = published.started(entries[1]).await;

    let offered = async |entry_token: &str| {
        candidate_session(&published, entry_token).await["supports"]["offered"].clone()
    };
    assert_eq!(
        (offered(&first).await, offered(&second).await),
        (json!([]), json!(["high-contrast", "text-appearance"]))
    );
}

/// What a candidate record refuses of a PNP document, and what is left out
/// of a start, since the kernel starts no attempt with it: additional testing
/// time that adds none, and a document of more than 65,536 bytes.
#[tokio::test]
async fn the_kernel_starts_no_attempt_with_a_document_the_platform_holds_back() {
    let published = Published::with_entries(1).await;
    let candidate = CandidateId::from("candidate-of-no-entry".to_owned());
    let profile = |needs: &str| {
        format!(
            r#"<access-for-all-pnp xmlns="http://www.imsglobal.org/xsd/qti/qtiv3p0/imsafa3p0pnp_v1p0">{needs}</access-for-all-pnp>"#
        )
    };
    let time = |multiplier: &str| {
        profile(&format!(
            "<additional-testing-time><time-multiplier>{multiplier}</time-multiplier></additional-testing-time>"
        ))
    };
    let long = |bytes: usize| {
        let document = time("1.5");
        let padding = " ".repeat(bytes - document.len());
        format!("{document}{padding}")
    };
    for (document, taken) in [
        (time("1.5"), true),
        (time("0.5"), false),
        (long(65_536), true),
        (long(65_537), false),
    ] {
        let start = StartAttempt {
            pnp_document: Some(&document),
            ..StartAttempt::of(&candidate)
        };

        let started = published
            .kernel
            .start_attempt(&published.delivery, &start)
            .await;

        assert_eq!(
            started.is_ok(),
            taken,
            "{} bytes: {started:?}",
            document.len()
        );
        if let Err(error) = started {
            println!("{} bytes: {error}", document.len());
        }
    }
}
