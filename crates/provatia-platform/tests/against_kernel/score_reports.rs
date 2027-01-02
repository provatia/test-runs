//! Score reports: issued for each final released result of an examination
//! that issues them, signed under the organisation's report key, looked
//! up by anyone with the number, downloaded by the candidate, withdrawn
//! when a value changes, and none for a terminated attempt.

use std::time::Duration;

use aws_lc_rs::signature::{ED25519, UnparsedPublicKey};
use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use provatia_kernel_testing::recording::RecordingProxy;
use provatia_platform::access::Role;
use provatia_platform::configuration;
use provatia_platform::id::EntryId;
use provatia_service_testing::content::{self, edited};
use provatia_service_testing::http_client;
use reqwest::header::CONTENT_TYPE;
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};

use crate::instance::{SendChecked, Served, sealing_key};
use crate::lost_key::run;
use crate::moves::move_entry;
use crate::organizations::{rename, the_organization};
use crate::rescoring::{rescore_essay, rescore_with};
use crate::score_board::{board, ended};
use crate::support::{EXECUTABLE, OTHER_KEY};
use crate::support::{
    Published, SUBJECTS_TAKEN, Unserved, access_codes, chosen_subjects, end, essay_package,
    every_row, examination_members, open_window, publish, section_scores, taken_attempt,
    the_attempt, with_document, within, write_essay_and_end, written,
};

/// How soon a report is issued or withdrawn: the 60 seconds of
/// `specs/platform/score-reports` "Issuing a report".
const ISSUED_WITHIN: Duration = Duration::from_secs(60);

/// The members of an examination open now, released at completion, whose
/// candidates read their score, admitted as they enter, whose results are
/// issued as reports.
pub(crate) fn with_reports() -> Value {
    let mut members = open_window();
    members["results_released"] = json!("at_completion");
    members["candidates_read"] = json!("score");
    members["admitted_by"] = json!("automatic");
    members["score_reports"] = json!(true);
    members
}

#[tokio::test]
async fn a_report_and_a_board_give_each_outcome_the_label_of_the_test() {
    let mut members = with_reports();
    members["score_board"] = json!(true);
    let published = Published::by_administrator((&section_scores(), 1), &members).await;
    let entry_token = published.enter(published.entry()).await;
    write_essay_and_end(&published, &entry_token).await;
    published.mark_essays(1).await;
    let number = issued(&published, &published.session, published.entry()).await;

    let (status, looked_up) = look_up(&published, &number).await;
    let (_, shown) = board(&published.instance, &published.examination, 1).await;

    assert_eq!(status, StatusCode::OK);
    let labelled = [
        ("SCORE", "Total"),
        ("TWK", "Tes Wawasan Kebangsaan"),
        ("TIU", "Tes Intelegensia Umum"),
        ("TKP", "Tes Karakteristik Pribadi"),
    ];
    for read in [&looked_up, &shown] {
        let outcomes: Vec<_> = read["outcomes"]
            .as_array()
            .expect("the outcomes")
            .iter()
            .map(|outcome| (&outcome["identifier"], &outcome["label"]))
            .collect();
        assert_eq!(outcomes.len(), labelled.len(), "{read}");
        for (identifier, label) in &labelled {
            assert!(
                outcomes.contains(&(&json!(identifier), &json!(label))),
                "{read}"
            );
        }
    }
}

/// platform/results#Score named by a whole page of text
#[tokio::test]
async fn a_score_named_by_a_whole_page_of_text_is_read_by_its_beginning() {
    let whole = "a".repeat(5_000);
    let named = edited(
        "test.xml",
        r#"identifier="SCORE" cardinality="single""#,
        &format!(
            r#"identifier="SCORE" view="candidate" interpretation="{whole}" cardinality="single""#
        ),
    );
    let published = Published::by_administrator((&named, 1), &with_reports()).await;
    let entry_token = taken_and_ended(&published, 0).await;
    let number = issued(&published, &published.session, published.entry()).await;
    let attempt = the_attempt(&published).await;

    let result = format!("/v1/attempts/{attempt}/result");
    let staff = published.instance.read(&result, &published.session).await;
    let candidate: Value = published
        .as_candidate(Method::GET, "/v1/entry/results", &entry_token)
        .await
        .json();
    let (_, looked_up) = look_up(&published, &number).await;
    let export = format!(
        "/v1/examinations/{}/results/export?labels=true",
        published.examination
    );
    let exported = published.instance.get(&export, &published.session).await;

    let label = format!("{}…", "a".repeat(199));
    for outcomes in [
        &staff["candidate_outcomes"],
        &candidate["results"][0]["outcomes"],
        &looked_up["outcomes"],
    ] {
        assert_eq!(outcomes[0]["label"], label, "{outcomes}");
    }
    assert_eq!(exported.columns([label.as_str()]).len(), 1);
}

/// platform/score-reports#Report of the subjects a candidate chose
#[tokio::test]
async fn a_report_holds_the_scores_that_hold_a_value_of_more_than_twenty_declared() {
    let published = Published::by_administrator((&chosen_subjects(), 1), &with_reports()).await;
    let entry_token = published.enter(published.entry()).await;
    write_essay_and_end(&published, &entry_token).await;
    published.mark_essays(1).await;

    let number = issued(&published, &published.session, published.entry()).await;

    let (status, looked_up) = look_up(&published, &number).await;
    assert_eq!(status, StatusCode::OK);
    let held: Vec<String> = looked_up["outcomes"]
        .as_array()
        .expect("the outcomes")
        .iter()
        .map(|outcome| text(&outcome["identifier"]))
        .collect();
    assert_eq!(held, SUBJECTS_TAKEN);
}

/// The reports of each entry of `published`, by entry, as an
/// administrator lists its results.
pub(crate) async fn listed(published: &Published, administrator: &str) -> Vec<(String, Value)> {
    let results = published
        .instance
        .read(
            &format!("/v1/examinations/{}/results", published.examination),
            administrator,
        )
        .await;
    results["data"]
        .as_array()
        .expect("the results")
        .iter()
        .map(|entry| (text(&entry["entry"]), entry["reports"].clone()))
        .collect()
}

/// The reports of `entry` once `done` holds of them, listed again for at
/// most [`ISSUED_WITHIN`].
pub(crate) async fn reports_once(
    published: &Published,
    administrator: &str,
    entry: EntryId,
    done: impl Fn(&[Value]) -> bool,
) -> Vec<Value> {
    let entry = entry.to_string();
    let deadline = tokio::time::Instant::now() + ISSUED_WITHIN;
    loop {
        let found = listed(published, administrator)
            .await
            .into_iter()
            .find(|(listed, _)| *listed == entry)
            .and_then(|(_, reports)| reports.as_array().cloned())
            .unwrap_or_default();
        if done(&found) {
            return found;
        }
        assert!(
            tokio::time::Instant::now() < deadline,
            "the reports are {found:?}"
        );
        tokio::time::sleep(Duration::from_millis(250)).await;
    }
}

/// The number of the first report of `entry` issued, once one is.
pub(crate) async fn issued(published: &Published, administrator: &str, entry: EntryId) -> String {
    let reports = reports_once(published, administrator, entry, |reports| {
        reports.iter().any(|report| report["state"] == "issued")
    })
    .await;
    let report = reports
        .iter()
        .find(|report| report["state"] == "issued")
        .expect("an issued report");
    text(&report["number"])
}

/// The answer to a lookup of `number` by anyone.
pub(crate) async fn look_up(published: &Published, number: &str) -> (StatusCode, Value) {
    let answer = published
        .instance
        .request(Method::GET, &format!("/v1/reports/{number}"))
        .send_checked()
        .await;
    let status = answer.status();
    (
        status,
        serde_json::from_str(answer.text()).unwrap_or(Value::Null),
    )
}

/// The report keys of the organisation of `published`, read by anyone.
async fn key_set(published: &Published) -> Value {
    let organization = published.organization().await;
    let answer = published
        .instance
        .request(Method::GET, &format!("/v1/report-keys/{organization}"))
        .send_checked()
        .await;
    assert_eq!(answer.status(), StatusCode::OK);
    answer.json()
}

/// Whether `statement`, a JSON Web Signature in its compact serialisation,
/// verifies under the key of `key_set` that its header names.
fn verifies(statement: &str, key_set: &Value) -> bool {
    let header: Value = serde_json::from_slice(
        &URL_SAFE_NO_PAD
            .decode(statement.split('.').next().expect("a header"))
            .expect("base64url"),
    )
    .expect("JSON");
    let (input, signature) = statement.rsplit_once('.').expect("a signature");
    let signature = URL_SAFE_NO_PAD.decode(signature).expect("base64url");
    key_set["keys"]
        .as_array()
        .expect("the keys")
        .iter()
        .filter(|key| key["kid"] == header["kid"])
        .any(|key| {
            let public = URL_SAFE_NO_PAD
                .decode(key["x"].as_str().expect("a public key"))
                .expect("base64url");
            UnparsedPublicKey::new(&ED25519, public)
                .verify(input.as_bytes(), &signature)
                .is_ok()
        })
}

/// The payload of `statement`.
fn payload(statement: &str) -> Value {
    serde_json::from_slice(
        &URL_SAFE_NO_PAD
            .decode(statement.split('.').nth(1).expect("a payload"))
            .expect("base64url"),
    )
    .expect("JSON")
}

/// The signed statement of the issued report `number`, which its document
/// holds in its QR code
/// (`packages/candidate-interface/test/pages/report.spec.ts` decodes it).
async fn statement_of(database: &sqlx::PgPool, number: &str) -> String {
    sqlx::query_scalar("SELECT statement FROM score_reports WHERE report_number = $1")
        .bind(number)
        .fetch_one(database)
        .await
        .expect("an issued report")
}

/// The text of `value`.
fn text(value: &Value) -> String {
    value.as_str().expect("a string").to_owned()
}

/// The entry token of the entry at `position` of `published`, whose
/// candidate has started their attempt and ended it.
pub(crate) async fn taken_and_ended(published: &Published, position: usize) -> String {
    let entry_token = published.enter(published.codes[position].0).await;
    let (token, attempt) = taken_attempt(published, &entry_token).await;
    end(&token, &attempt).await;
    entry_token
}

/// Asserts that `statement` states what `looked_up` shows, signed by the key
/// of `keys` it names, and that no change of a value keeps it valid.
fn assert_signed(published: &Published, statement: &str, looked_up: &Value, keys: &Value) {
    assert!(verifies(statement, keys));
    let header: Value = serde_json::from_slice(
        &URL_SAFE_NO_PAD
            .decode(statement.split('.').next().expect("a header"))
            .expect("base64url"),
    )
    .expect("JSON");
    assert_eq!(header["kid"], keys["keys"][0]["kid"]);
    let stated = payload(statement);
    for member in [
        "number",
        "examination_title",
        "name",
        "entry_number",
        "outcomes",
    ] {
        assert_eq!(stated[member], looked_up[member], "{member}");
    }
    assert_eq!(stated["examination"], published.examination.as_str());
    assert_eq!(keys["organization_name"], looked_up["organization_name"]);

    let (header, rest) = statement.split_once('.').expect("a header");
    let (_, signature) = rest.split_once('.').expect("a payload");
    for (member, forged) in [
        ("examination_title", json!("SKD CPNS 2027")),
        (
            "outcomes",
            json!([{ "identifier": "SCORE", "value": 99, "maximum": 1 }]),
        ),
    ] {
        let mut changed = stated.clone();
        changed[member] = forged;
        let forged = format!(
            "{header}.{}.{signature}",
            URL_SAFE_NO_PAD.encode(changed.to_string())
        );
        assert!(!verifies(&forged, keys), "{member}");
    }
}

/// Asserts that no row of the database of `published` holds the private
/// part of its report key in the clear.
async fn assert_key_sealed(published: &Published) {
    let (key, sealed): (uuid::Uuid, Vec<u8>) =
        sqlx::query_as("SELECT report_key_id, private_key FROM report_keys")
            .fetch_one(&published.instance.database.pool)
            .await
            .expect("the report key");
    let organization = published.organization().await;
    let private = sealing_key()
        .open(
            &sealed,
            format!("report key {organization} {key}").as_bytes(),
        )
        .expect("the private part opens");
    let rows = every_row(&published.instance).await;
    // The private key, an OCTET STRING of 32 bytes after the tag 0x04 and
    // the length 0x20 (RFC 8410, section 7); the public key, stored in
    // the clear, follows it.
    let at = private
        .windows(2)
        .position(|tag| tag == [0x04, 0x20])
        .expect("the private key")
        + 2;
    let seed = &private[at..at + 32];
    assert!(!rows.contains(&base16ct::lower::encode_string(seed)));
}

/// platform/score-reports#Report of SKD CPNS
/// platform/score-reports#Report looked up by its number
/// platform/score-reports#What the lookup never holds
/// platform/score-reports#Number typed in lower case
/// platform/score-reports#Number of no report
/// platform/score-reports#Key of the first report
/// platform/score-reports#Private part
/// platform/score-reports#Value changed in the statement
/// platform/score-reports#Candidate record erased
/// platform/api-conventions#Report keys read without a token
/// platform/candidates#Erasure of a candidate record
/// services/secrets#Copy of the database
#[tokio::test]
async fn a_final_released_result_is_a_signed_report_anyone_looks_up_by_its_number() {
    let published = Published::by_administrator((&content::files(), 2), &with_reports()).await;
    let administrator = published.session.clone();
    let entry = published.codes[0].0;
    let entry_token = taken_and_ended(&published, 0).await;
    let number = issued(&published, &administrator, entry).await;
    assert_eq!(number.len(), 16);

    let typed = format!(
        "{}-{}-{}-{}",
        &number[..4],
        &number[4..8],
        &number[8..12],
        &number[12..]
    )
    .to_lowercase();
    let (status, looked_up) = look_up(&published, &typed).await;
    assert_eq!(status, StatusCode::OK);
    let entries = published.entries().await;
    let listed = entries
        .iter()
        .find(|listed| listed["id"] == entry.to_string().as_str())
        .expect("the entry");
    let result: Value = published
        .as_candidate(Method::GET, "/v1/entry/results", &entry_token)
        .await
        .json();
    let outcomes = &result["results"][0]["outcomes"];
    assert_eq!(result["results"][0]["report_number"], number.as_str());
    for (member, value) in [
        ("number", json!(number)),
        ("state", json!("issued")),
        ("organization_name", json!("Northfield Examinations Board")),
        ("examination_title", json!("Planets, January")),
        ("name", listed["name"].clone()),
        ("entry_number", listed["entry_number"].clone()),
        ("completed_at", result["results"][0]["completed_at"].clone()),
        ("outcomes", outcomes.clone()),
    ] {
        assert_eq!(looked_up[member], value, "{member}");
    }
    let held: Vec<&str> = looked_up
        .as_object()
        .expect("an object")
        .keys()
        .map(String::as_str)
        .collect();
    assert_eq!(
        held,
        [
            "completed_at",
            "entry_number",
            "examination_title",
            "issued_at",
            "name",
            "number",
            "organization_name",
            "outcomes",
            "state"
        ]
    );
    let reference = listed["reference"].as_str().expect("a reference");
    assert!(!looked_up.to_string().contains(reference));

    let (status, unknown) = look_up(&published, "0000-0000-0000-0000").await;
    assert_eq!(
        (status, &unknown["code"]),
        (StatusCode::NOT_FOUND, &json!("not_found"))
    );

    let keys = key_set(&published).await;
    assert_eq!(keys["keys"].as_array().map(Vec::len), Some(1));
    assert!(keys["keys"][0].get("d").is_none());
    assert_eq!(keys["keys"][0]["crv"], "Ed25519");

    let statement = statement_of(&published.instance.database.pool, &number).await;
    assert_signed(&published, &statement, &looked_up, &keys);
    let organization = published.organization().await.to_string();
    assert_eq!(payload(&statement)["organization"], organization);

    assert_key_sealed(&published).await;

    let record = text(&listed["candidate_record"]);
    let erased = published
        .instance
        .delete(&format!("/v1/candidate-records/{record}"), &administrator)
        .await;
    assert_eq!(erased.status(), StatusCode::ACCEPTED, "{}", erased.text());
    assert_eq!(look_up(&published, &number).await.0, StatusCode::NOT_FOUND);
}

/// platform/score-reports#Result released before its mark
/// As [`essay_package`], whose essay has another outcome, `RAW`, of `raw`, of
/// which no candidate is given anything.
fn essay_with_raw(raw: u32) -> Vec<(String, Vec<u8>)> {
    with_document(&essay_package(), "items/essay.xml", |essay| {
        let body = "<qti-item-body>";
        assert!(essay.contains(body), "the essay has a body");
        let declared = format!(
            r#"<qti-outcome-declaration identifier="RAW" cardinality="single" base-type="float">
                 <qti-default-value><qti-value>{raw}</qti-value></qti-default-value>
               </qti-outcome-declaration>{body}"#
        );
        essay.replace(body, &declared)
    })
}

/// platform/score-reports#Result before its report
/// platform/score-reports#Rescoring that changes no value of the report
/// platform/score-reports#Score corrected after the report
/// platform/score-reports#Report replaced after a correction
/// platform/score-reports#Withdrawn report
/// platform/results#Report replaced after a correction
/// platform/results-release#Mark that comes after the release
#[tokio::test]
async fn a_report_waits_for_the_mark_and_is_replaced_when_a_score_is_corrected() {
    let mut members = with_reports();
    members["marking"] = json!({ "markers": 1 });
    let published = Published::by_administrator((&essay_with_raw(1), 1), &members).await;
    let administrator = published.session.clone();
    let entry = published.entry();
    let entry_token = published.enter(entry).await;
    write_essay_and_end(&published, &entry_token).await;
    within(Duration::from_secs(30), || async {
        published.responses().await == 1
    })
    .await;
    let read = async || -> Value {
        published
            .as_candidate(Method::GET, "/v1/entry/results", &entry_token)
            .await
            .json()
    };
    let result = read().await;
    assert_eq!(result["results"][0]["status"], "awaiting_marking");
    assert_eq!(result["results"][0]["report_absence"], "pending");
    assert!(result["results"][0].get("report_number").is_none());
    crate::support::work_done(&published.instance, "reports").await;
    assert_eq!(listed(&published, &administrator).await[0].1, json!([]));

    published.mark_essays(1).await;
    let first = issued(&published, &administrator, entry).await;

    let files = essay_with_raw(2);
    rescore_with(&published, &administrator, &files, "examination-essay").await;
    all_checked(&published).await;
    let kept = listed(&published, &administrator).await;
    assert_eq!(kept[0].1.as_array().map(Vec::len), Some(1));
    assert_eq!(kept[0].1[0]["number"], first.as_str());
    let result = read().await;
    assert_eq!(result["results"][0]["status"], "final");
    assert_eq!(result["results"][0].get("corrected_at"), None, "{result}");
    let (_, only) = look_up(&published, &first).await;
    assert_eq!(only.get("replaces"), None);
    let results = published
        .instance
        .read(
            &format!("/v1/examinations/{}/results", published.examination),
            &administrator,
        )
        .await;
    let attempt = text(&results["data"][0]["attempts"][0]["attempt"]);
    let result = published
        .instance
        .read(&format!("/v1/attempts/{attempt}/result"), &administrator)
        .await;
    assert_eq!(result["report_number"], first.as_str());
    let essay = result["items"]
        .as_array()
        .expect("the items")
        .iter()
        .find(|item| item["response"].is_string())
        .expect("the response to mark");
    let raw = json!({ "base": { "float": 2.0 } });
    assert_eq!(essay["outcomes"]["RAW"], raw, "{essay}");
    let response = text(&essay["response"]);
    let correction = json!({ "outcome": "SCORE", "value": 3, "reason": "Rubric misread" });
    let corrected = published
        .instance
        .correct(&response, &administrator, &correction)
        .await;
    assert!(corrected.status().is_success(), "{}", corrected.text());

    let reports = reports_once(&published, &administrator, entry, |reports| {
        reports.len() == 2 && reports[0]["state"] == "withdrawn"
    })
    .await;
    assert_eq!(reports[0]["number"], first.as_str());
    assert!(reports[0]["withdrawn_at"].is_string());
    assert_eq!(reports[1]["state"], "issued");
    let second = text(&reports[1]["number"]);
    assert_ne!(second, first);
    let result = published
        .instance
        .read(&format!("/v1/attempts/{attempt}/result"), &administrator)
        .await;
    assert_eq!(result["report_number"], second.as_str());
    let (_, withdrawn) = look_up(&published, &first).await;
    assert_eq!(
        withdrawn,
        json!({
            "number": first, "state": "withdrawn", "withdrawn_at": reports[0]["withdrawn_at"],
            "replaced": true,
        })
    );
    let (_, replaced) = look_up(&published, &second).await;
    assert_eq!(
        replaced["outcomes"][0]["value"],
        json!({ "base": { "float": 3.0 } })
    );
    assert_eq!(
        replaced["replaces"],
        json!({ "number": first, "withdrawn_at": reports[0]["withdrawn_at"] })
    );
    let result = read().await;
    assert!(result["results"][0]["corrected_at"].is_string(), "{result}");
}

/// platform/score-reports#Name corrected after the report
#[tokio::test]
async fn an_import_that_replaces_a_name_withdraws_the_report_and_issues_another() {
    let published = Published::by_administrator((&content::files(), 1), &with_reports()).await;
    let administrator = published.session.clone();
    let entry = published.entry();
    taken_and_ended(&published, 0).await;
    let first = issued(&published, &administrator, entry).await;
    let reference = published.entries().await[0]["reference"].clone();

    let path = "/v1/candidate-records/import?replace_names=true";
    let renamed = published
        .instance
        .with_session(Method::POST, path, &administrator)
        .header(CONTENT_TYPE, "text/csv")
        .body(format!(
            "reference,name,groups\n{},Budi Santoso,\n",
            text(&reference)
        ))
        .send_checked()
        .await;
    assert_eq!(renamed.status(), StatusCode::OK, "{}", renamed.text());
    assert_eq!(renamed.json::<Value>()["score_reports"], 1);

    let reports = reports_once(&published, &administrator, entry, |reports| {
        reports.len() == 2 && reports[1]["state"] == "issued"
    })
    .await;
    assert_eq!(reports[0]["number"], first.as_str());
    assert_eq!(reports[0]["state"], "withdrawn");
    let (_, replaced) = look_up(&published, &text(&reports[1]["number"])).await;
    assert_eq!(replaced["name"], "Budi Santoso");
}

#[tokio::test]
async fn a_reference_corrected_on_the_record_withdraws_the_report_and_issues_another() {
    let published = Published::by_administrator((&content::files(), 1), &with_reports()).await;
    let administrator = published.session.clone();
    let entry = published.entry();
    taken_and_ended(&published, 0).await;
    let first = issued(&published, &administrator, entry).await;
    let listed = published.entries().await;
    let path = format!(
        "/v1/candidate-records/{}",
        text(&listed[0]["candidate_record"])
    );
    let change = json!({ "reference": "2027-0999" });

    let changed = published
        .instance
        .patch(&path, &administrator, &change)
        .await;
    assert_eq!(changed.status(), StatusCode::OK, "{}", changed.text());

    let reports = reports_once(&published, &administrator, entry, |reports| {
        reports.len() == 2 && reports[1]["state"] == "issued"
    })
    .await;
    assert_eq!(reports[0]["number"], first.as_str());
    assert_eq!(reports[0]["state"], "withdrawn");
    let held: Value =
        sqlx::query_scalar("SELECT held FROM score_reports WHERE withdrawn_at IS NULL")
            .fetch_one(&published.instance.database.pool)
            .await
            .expect("the report issued again");
    assert_eq!(held["reference"], "2027-0999");
}

/// Turns the reports of the examination of `published` on or off, which
/// has each entry's reports checked, and returns once they are.
pub(crate) async fn checked_with(published: &Published, score_reports: bool) {
    let changed = published
        .change(&json!({ "score_reports": score_reports }))
        .await;
    assert_eq!(changed.status(), StatusCode::OK, "{}", changed.text());
    all_checked(published).await;
}

/// Waits until no report of `published` is still to be checked, which no
/// endpoint says.
pub(crate) async fn all_checked(published: &Published) {
    within(ISSUED_WITHIN, || async {
        let due: i64 = sqlx::query_scalar("SELECT count(*) FROM due_reports")
            .fetch_one(&published.instance.database.pool)
            .await
            .expect("the reports to check");
        due == 0
    })
    .await;
}

/// platform/score-reports#Organisation renamed after the report
#[tokio::test]
async fn a_report_keeps_the_organization_s_name_until_a_correction_replaces_it() {
    let published = Published::by_administrator((&content::files(), 1), &with_reports()).await;
    let administrator = published.session.clone();
    let entry = published.entry();
    taken_and_ended(&published, 0).await;
    let first = issued(&published, &administrator, entry).await;
    let (_, before) = look_up(&published, &first).await;

    let organization = the_organization(&published).await;
    let renamed = rename(
        &published.instance.database,
        &organization,
        "Northfield Board",
    );
    assert!(renamed.status.success());
    checked_with(&published, false).await;
    checked_with(&published, true).await;

    let (_, after) = look_up(&published, &first).await;
    assert_eq!(after, before);
    assert_ne!(after["organization_name"], "Northfield Board");
    let listed = published.entries().await;
    let path = format!(
        "/v1/candidate-records/{}",
        text(&listed[0]["candidate_record"])
    );
    let change = json!({ "reference": "2027-0999" });
    let changed = published
        .instance
        .patch(&path, &administrator, &change)
        .await;
    assert_eq!(changed.status(), StatusCode::OK, "{}", changed.text());
    let reports = reports_once(&published, &administrator, entry, |reports| {
        reports.len() == 2 && reports[1]["state"] == "issued"
    })
    .await;
    let (_, replaced) = look_up(&published, &text(&reports[1]["number"])).await;
    assert_eq!(replaced["organization_name"], "Northfield Board");
}

/// platform/score-reports#Candidate removed from the room
/// platform/score-reports#Attempt ended by a close on request
/// platform/score-reports#Terminated attempt
#[tokio::test]
async fn a_terminated_attempt_has_no_report_and_one_a_close_ended_has() {
    let mut members = open_window();
    members["candidates_read"] = json!("score");
    members["score_reports"] = json!(true);
    let published = Published::by_administrator((&content::files(), 2), &members).await;
    let administrator = published.session.clone();
    let (removed, closed) = (published.codes[0].0, published.codes[1].0);
    let mut tokens = Vec::new();
    for entry in [removed, closed] {
        let entry_token = published.enter(entry).await;
        assert_eq!(published.admit(entry).await.status(), StatusCode::OK);
        taken_attempt(&published, &entry_token).await;
        tokens.push(entry_token);
    }
    let terminated = published
        .act(&format!("entries/{removed}/termination"))
        .await;
    assert_eq!(terminated.status(), StatusCode::OK, "{}", terminated.text());
    assert_eq!(published.close().await.status(), StatusCode::OK);
    published.completed(2).await;
    let released = published.release(&administrator, None).await;
    assert_eq!(released.status(), StatusCode::OK, "{}", released.text());

    issued(&published, &administrator, closed).await;
    crate::support::work_done(&published.instance, "reports").await;
    let reports = listed(&published, &administrator).await;
    let of_removed = reports
        .iter()
        .find(|(entry, _)| *entry == removed.to_string())
        .map(|(_, reports)| reports.clone());
    assert_eq!(of_removed, Some(json!([])));
    let result: Value = published
        .as_candidate(Method::GET, "/v1/entry/results", &tokens[0])
        .await
        .json();
    assert_eq!(result["results"][0]["report_absence"], "terminated");
    assert!(result["results"][0]["outcomes"].is_array());
}

/// platform/score-reports#Key set after a rotation
/// platform/score-reports#Report issued after a rotation
/// platform/score-reports#Key revoked after a leak
#[tokio::test]
async fn a_rotated_key_signs_after_a_minute_and_a_revoked_one_leaves_its_reports_signed_again() {
    let published = Published::by_administrator((&content::files(), 2), &with_reports()).await;
    let administrator = published.session.clone();
    let (first_entry, second_entry) = (published.codes[0].0, published.codes[1].0);
    let database = &published.instance.database.pool;
    taken_and_ended(&published, 0).await;
    let first = issued(&published, &administrator, first_entry).await;
    let signed_before = statement_of(database, &first).await;
    let earlier = key_set(&published).await["keys"][0]["kid"].clone();

    let organization = published.organization().await.to_string();
    let command = |arguments: &[&str]| {
        published
            .instance
            .database
            .command(
                env!("CARGO_BIN_EXE_provatia-platform"),
                provatia_kernel_testing::kernel_url().as_str(),
            )
            .args(arguments)
            .output()
            .expect("the command runs")
    };
    let rotated = command(&[
        "organization",
        "rotate-report-key",
        "--organization",
        &organization,
    ]);
    assert!(rotated.status.success(), "{:?}", written(&rotated));
    let newer = written(&rotated).0.trim().to_owned();
    let both = key_set(&published).await;
    let kids: Vec<&Value> = both["keys"]
        .as_array()
        .expect("keys")
        .iter()
        .map(|key| &key["kid"])
        .collect();
    assert_eq!(kids, [&json!(newer), &earlier]);
    let refused = command(&[
        "organization",
        "revoke-report-key",
        "--organization",
        &organization,
        "--key",
        &newer,
    ]);
    assert_eq!(refused.status.code(), Some(2), "{:?}", written(&refused));

    // A minute passes on the assessment platform's clock.
    sqlx::query("UPDATE report_keys SET created_at = created_at - interval '2 minutes'")
        .execute(&published.instance.database.pool)
        .await
        .expect("the keys are older");
    taken_and_ended(&published, 1).await;
    let second = issued(&published, &administrator, second_entry).await;
    let signed_after = statement_of(database, &second).await;
    let header: Value = serde_json::from_slice(
        &URL_SAFE_NO_PAD
            .decode(signed_after.split('.').next().expect("a header"))
            .expect("base64url"),
    )
    .expect("JSON");
    assert_eq!(header["kid"], newer.as_str());
    assert!(verifies(&signed_before, &key_set(&published).await));

    let revoked = command(&[
        "organization",
        "revoke-report-key",
        "--organization",
        &organization,
        "--key",
        earlier.as_str().expect("a key"),
    ]);
    assert!(revoked.status.success(), "{:?}", written(&revoked));
    let remaining = key_set(&published).await;
    assert_eq!(remaining["keys"].as_array().map(Vec::len), Some(1));
    assert_eq!(remaining["keys"][0]["kid"], newer.as_str());
    assert!(!verifies(&signed_before, &remaining));
    let signed_again = statement_of(database, &first).await;
    assert!(verifies(&signed_again, &remaining));
    assert_eq!(payload(&signed_again), payload(&signed_before));
    let (_, looked_up) = look_up(&published, &first).await;
    assert!(looked_up["signed_again_at"].is_string());
}

/// platform/operations#Reports after the loss of the key
#[tokio::test]
async fn reports_still_verify_and_the_next_is_signed_by_a_new_key_after_the_key_is_lost() {
    let published = Published::by_administrator((&content::files(), 2), &with_reports()).await;
    let administrator = published.session.clone();
    taken_and_ended(&published, 0).await;
    let first = issued(&published, &administrator, published.codes[0].0).await;
    let signed_before = statement_of(&published.instance.database.pool, &first).await;
    let second_token = published.enter(published.codes[1].0).await;
    let (token, attempt) = taken_attempt(&published, &second_token).await;
    let organization = published.organization().await.to_string();
    let Published {
        instance,
        api_credential,
        ..
    } = published;
    let database = instance.into_database();

    run(&database, &["replace-lost-key"], "");
    run(
        &database,
        &[
            "organization",
            "replace-credential",
            "--organization",
            &organization,
        ],
        &api_credential,
    );
    let newer = run(
        &database,
        &[
            "organization",
            "rotate-report-key",
            "--organization",
            &organization,
        ],
        "",
    );
    let served = Served::start(
        &database,
        EXECUTABLE,
        provatia_kernel_testing::kernel_url().as_str(),
        &[(configuration::SECRET_KEY, OTHER_KEY)],
    )
    .await;
    end(&token, &attempt).await;

    // Read from the database: after the loss, no staff member signs in
    // until a reset, and the entry token of the second candidate was
    // digested under the lost key.
    let deadline = tokio::time::Instant::now() + ISSUED_WITHIN;
    let signed_after = loop {
        let statement: Option<String> =
            sqlx::query_scalar("SELECT statement FROM score_reports WHERE report_number <> $1")
                .bind(&first)
                .fetch_optional(&database.pool)
                .await
                .expect("the reports");
        if let Some(statement) = statement {
            break statement;
        }
        assert!(tokio::time::Instant::now() < deadline, "no second report");
        tokio::time::sleep(Duration::from_millis(250)).await;
    };
    let keys: Value = http_client()
        .get(
            served
                .url()
                .join(&format!("/v1/report-keys/{organization}"))
                .expect("a path"),
        )
        .send_checked()
        .await
        .json();
    assert_eq!(keys["keys"].as_array().map(Vec::len), Some(2));
    assert!(verifies(&signed_before, &keys));
    let header: Value = serde_json::from_slice(
        &URL_SAFE_NO_PAD
            .decode(signed_after.split('.').next().expect("a header"))
            .expect("base64url"),
    )
    .expect("JSON");
    assert_eq!(header["kid"], newer.as_str());
    assert!(verifies(&signed_after, &keys));
    // Signed by the new key before a minute has passed since it was stored,
    // since the earlier key no longer opens.
    let waited: f64 = sqlx::query_scalar(
        "SELECT extract(epoch FROM report.issued_at - key.created_at)::float8
         FROM score_reports AS report JOIN report_keys AS key USING (organization_id, report_key_id)
         WHERE report.report_number <> $1",
    )
    .bind(&first)
    .fetch_one(&database.pool)
    .await
    .expect("the second report");
    assert!(waited < 60.0, "issued {waited} s after the rotation");
}

/// The make-up examination of `published`, of its test and of `members`,
/// published with an entry of the candidate record of the entry at
/// `position`.
async fn make_up(published: &Published, members: &Value, position: usize) -> String {
    let (instance, session) = (&published.instance, &published.session);
    let this = instance
        .read(
            &format!("/v1/examinations/{}", published.examination),
            session,
        )
        .await;
    let test = json!({ "id": this["test"], "version": this["test_version"] });
    let mut members_given = examination_members(&test, &open_window());
    for (name, value) in members.as_object().expect("members") {
        members_given[name] = value.clone();
    }
    let mut members = members_given;
    members["title"] = json!("TKA susulan");
    let created = instance
        .post("/v1/examinations", session, &members)
        .await
        .json_with(StatusCode::CREATED);
    let id = text(&created["id"]);
    let entries = published.entries().await;
    let record = &entries
        .iter()
        .find(|entry| entry["id"] == published.codes[position].0.to_string())
        .expect("the entry")["candidate_record"];
    let path = format!("/v1/examinations/{id}");
    instance
        .post(
            &format!("{path}/entries"),
            session,
            &json!({ "candidate_records": [record] }),
        )
        .await
        .json_with(StatusCode::OK);
    assert_eq!(
        publish(instance, session, &id).await.status(),
        StatusCode::OK
    );
    id
}

/// The answer to the move of the entry at `position` of `published` to
/// `to` for `reason`.
async fn moved(published: &Published, position: usize, to: &str, reason: &str) -> Value {
    let entry = published.codes[position].0.to_string();
    move_entry(published, &published.session, (&entry, to), reason)
        .await
        .json_with(StatusCode::OK)
}

/// platform/score-reports#Entry moved after its report
/// platform/score-reports#Reports of a withdrawn entry
/// platform/score-reports#First report withdrawn without another
#[tokio::test]
async fn a_report_is_withdrawn_once_its_entry_is_moved() {
    let published = Published::by_administrator((&content::files(), 2), &with_reports()).await;
    let administrator = published.session.clone();
    taken_and_ended(&published, 0).await;
    let number = issued(&published, &administrator, published.codes[0].0).await;
    let make_up = make_up(&published, &with_reports(), 1).await;

    moved(
        &published,
        0,
        &make_up,
        "Power cut in Lab 2, 09:10 to 10:00",
    )
    .await;

    let reports = reports_once(
        &published,
        &administrator,
        published.codes[0].0,
        |reports| reports.iter().all(|report| report["state"] == "withdrawn"),
    )
    .await;
    assert_eq!(reports.len(), 1);
    let (_, looked_up) = look_up(&published, &number).await;
    assert_eq!(looked_up["state"], "withdrawn");
    assert_eq!(looked_up["replaced"], false);
}

/// Waits until the report `number` of the first entry of `published` is
/// withdrawn, and returns when it was.
async fn withdrawn(published: &Published, number: &str) -> Value {
    let entry = published.entry();
    let reports = reports_once(published, &published.session, entry, |reports| {
        reports
            .iter()
            .any(|report| report["number"] == number && report["state"] == "withdrawn")
    })
    .await;
    assert_eq!(reports.len(), 1, "{reports:?}");
    let (_, looked_up) = look_up(published, number).await;
    looked_up["withdrawn_at"].clone()
}

/// The only result that the candidate of `entry_token` reads.
async fn read_by_candidate(published: &Published, entry_token: &str) -> Value {
    let read: Value = published
        .as_candidate(Method::GET, "/v1/entry/results", entry_token)
        .await
        .json();
    read["results"][0].clone()
}

/// platform/score-reports#Mark given again alike
#[tokio::test]
async fn a_report_issued_again_as_a_mark_counts_again_alike_names_the_first_to_its_candidate() {
    let published = Published::by_administrator((&essay_package(), 1), &with_reports()).await;
    let administrator = published.session.clone();
    let entry_token = published.enter(published.entry()).await;
    write_essay_and_end(&published, &entry_token).await;
    published.mark_essays(1).await;
    let first = issued(&published, &administrator, published.entry()).await;
    let before = read_by_candidate(&published, &entry_token).await;

    rescore_essay(&published, &administrator, 3).await;
    let withdrawn_at = withdrawn(&published, &first).await;
    rescore_essay(&published, &administrator, 5).await;

    let second = issued(&published, &administrator, published.entry()).await;
    let after = read_by_candidate(&published, &entry_token).await;
    assert_eq!(before["report_number"], json!(first));
    assert!(before.get("report_replaces").is_none(), "{before}");
    assert_eq!(after["outcomes"], before["outcomes"]);
    assert!(after.get("corrected_at").is_none(), "{after}");
    assert_eq!(after["report_number"], json!(second));
    let replaced = json!({ "number": first, "withdrawn_at": withdrawn_at });
    assert_eq!(after["report_replaces"], replaced);
}

/// platform/score-reports#Reinstated after its report
#[tokio::test]
async fn a_report_issued_again_after_a_reinstatement_names_the_first_to_its_candidate() {
    let published = Published::by_administrator((&content::files(), 1), &with_reports()).await;
    let administrator = published.session.clone();
    let entry = published.entry();
    taken_and_ended(&published, 0).await;
    let first = issued(&published, &administrator, entry).await;

    let act = async |action: &str| {
        let made = published.act(&format!("entries/{entry}/{action}")).await;
        assert_eq!(made.status(), StatusCode::OK, "{}", made.text());
    };
    act("withdrawal").await;
    let withdrawn_at = withdrawn(&published, &first).await;
    act("reinstatement").await;

    let second = issued(&published, &administrator, entry).await;
    let entry_token = published.enter(entry).await;
    let read = read_by_candidate(&published, &entry_token).await;
    assert_eq!(read["report_number"], json!(second));
    let replaced = json!({ "number": first, "withdrawn_at": withdrawn_at });
    assert_eq!(read["report_replaces"], replaced);
}

/// platform/score-reports#Candidate taken ill
/// platform/score-reports#No report of a terminated attempt
#[tokio::test]
async fn a_candidate_moved_while_ill_has_a_report_of_the_make_up_attempt_alone() {
    let published = Published::by_administrator((&content::files(), 2), &with_reports()).await;
    let administrator = published.session.clone();
    let entry_token = published.enter(published.codes[0].0).await;
    taken_attempt(&published, &entry_token).await;
    let make_up = make_up(&published, &with_reports(), 1).await;

    let moved = moved(&published, 0, &make_up, "Taken ill, 09:20").await;
    let added: EntryId = text(&moved["added"]["id"]).parse().expect("an entry");
    let codes = access_codes(&published.instance, &published.session, &make_up).await;
    let (_, code) = codes
        .iter()
        .find(|(entry, _)| *entry == added)
        .expect("the code of the entry added");
    let entered: Value = published.instance.enter(&code).await.json();
    let token = text(&entered["entry_token"]);
    let (session, attempt) = taken_attempt(&published, &token).await;
    end(&session, &attempt).await;

    within(ISSUED_WITHIN, || async {
        let results = published
            .instance
            .read(
                &format!("/v1/examinations/{make_up}/results"),
                &administrator,
            )
            .await;
        results["data"]
            .as_array()
            .into_iter()
            .flatten()
            .any(|entry| {
                entry["entry"] == added.to_string()
                    && entry["reports"].as_array().is_some_and(|reports| {
                        reports.iter().any(|report| report["state"] == "issued")
                    })
            })
    })
    .await;
    crate::support::work_done(&published.instance, "reports").await;
    let first = listed(&published, &administrator).await;
    let of_moved = first
        .iter()
        .find(|(entry, _)| *entry == published.codes[0].0.to_string())
        .map(|(_, reports)| reports.clone());
    assert_eq!(of_moved, Some(json!([])));
}

/// platform/score-reports#Reports turned off
/// platform/results#Export once score reports are turned off
#[tokio::test]
async fn a_report_stays_once_reports_are_turned_off_until_its_values_change() {
    let published = Published::by_administrator((&content::files(), 1), &with_reports()).await;
    let administrator = published.session.clone();
    let record = text(&published.entries().await[0]["candidate_record"]);
    taken_and_ended(&published, 0).await;
    let number = issued(&published, &administrator, published.entry()).await;

    let turned_off = published.change(&json!({ "score_reports": false })).await;
    assert_eq!(turned_off.status(), StatusCode::OK, "{}", turned_off.text());
    crate::support::work_done(&published.instance, "reports").await;

    assert_eq!(look_up(&published, &number).await.1["state"], "issued");
    let changed = published
        .instance
        .patch(
            &format!("/v1/candidate-records/{record}"),
            &administrator,
            &json!({ "name": "Budi Santosa" }),
        )
        .await;
    assert_eq!(changed.status(), StatusCode::OK, "{}", changed.text());
    within(ISSUED_WITHIN, || async {
        look_up(&published, &number).await.1["state"] == "withdrawn"
    })
    .await;
    let issued: i64 = sqlx::query_scalar("SELECT count(*) FROM score_reports")
        .fetch_one(&published.instance.database.pool)
        .await
        .expect("the reports");
    assert_eq!(issued, 1);
    let path = format!("/v1/examinations/{}/results/export", published.examination);
    let export = published.instance.get(&path, &administrator).await;
    let numbers = export.columns(["report_number", "withdrawn_report_numbers"]);
    assert_eq!(numbers, [[String::new(), number]]);
}

/// platform/score-reports#Second attempt before its choice
#[tokio::test]
async fn a_second_result_is_no_report_until_its_candidate_keeps_it() {
    let mut members = with_reports();
    members["candidates_may_cancel"] = json!(true);
    members["attempt_limit"] = json!(2);
    let published = Published::by_administrator((&content::files(), 1), &members).await;
    let administrator = published.session.clone();
    let entry = published.entry();
    let (entry_token, first) = ended(&published, 0, true).await;
    published
        .choose(&entry_token, &first, "kept")
        .await
        .json_with(StatusCode::OK);
    let number = issued(&published, &administrator, entry).await;

    let (entry_token, second) = ended(&published, 0, false).await;
    crate::support::work_done(&published.instance, "reports").await;

    let before = reports_once(&published, &administrator, entry, |_| true).await;
    let numbers: Vec<&Value> = before.iter().map(|report| &report["number"]).collect();
    assert_eq!(numbers, [number.as_str()], "before the choice");
    published
        .choose(&entry_token, &second, "kept")
        .await
        .json_with(StatusCode::OK);
    let kept = reports_once(&published, &administrator, entry, |reports| {
        reports.len() == 2
    })
    .await;
    assert!(kept.iter().all(|report| report["state"] == "issued"));
}

/// A second attempt whose candidate chooses nothing is kept at the close.
///
/// platform/score-reports#Second attempt not chosen by the close
#[tokio::test]
async fn a_second_result_not_chosen_by_the_close_is_a_report_from_it() {
    let mut members = with_reports();
    members["candidates_may_cancel"] = json!(true);
    members["attempt_limit"] = json!(2);
    let published = Published::by_administrator((&content::files(), 1), &members).await;
    let administrator = published.session.clone();
    let entry = published.entry();
    let (entry_token, first) = ended(&published, 0, true).await;
    published
        .choose(&entry_token, &first, "kept")
        .await
        .json_with(StatusCode::OK);
    issued(&published, &administrator, entry).await;
    ended(&published, 0, false).await;
    crate::support::work_done(&published.instance, "reports").await;

    assert_eq!(published.close().await.status(), StatusCode::OK);

    let reports = reports_once(&published, &administrator, entry, |reports| {
        reports.len() == 2
    })
    .await;
    assert!(reports.iter().all(|report| report["state"] == "issued"));
}

/// The kernel holds back the result that the first check asks for until the
/// name of the candidate record is corrected.
///
/// platform/score-reports#Name corrected while its report is made
#[tokio::test]
async fn a_name_corrected_while_its_first_report_is_made_is_the_one_it_holds() {
    let proxy = RecordingProxy::start().await;
    let published = Published::as_staff(
        Unserved::new(proxy.url().as_str()).await,
        (&content::files(), 1),
        &with_reports(),
        &[Role::Administrator],
    )
    .await;
    let administrator = published.session.clone();
    let record = text(&published.entries().await[0]["candidate_record"]);
    let asked = proxy.hold("/results");
    taken_and_ended(&published, 0).await;
    asked.arrived().await;
    let changed = published
        .instance
        .patch(
            &format!("/v1/candidate-records/{record}"),
            &administrator,
            &json!({ "name": "Budi Santosa" }),
        )
        .await;
    assert_eq!(changed.status(), StatusCode::OK, "{}", changed.text());
    asked.release();

    issued(&published, &administrator, published.entry()).await;
    crate::support::work_done(&published.instance, "reports").await;

    let number = issued(&published, &administrator, published.entry()).await;
    let (_, looked_up) = look_up(&published, &number).await;
    assert_eq!(looked_up["name"], "Budi Santosa");
}
