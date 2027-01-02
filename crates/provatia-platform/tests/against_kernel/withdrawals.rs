//! Results withdrawn after the close against a kernel, and given back: the
//! ranks, the score reports, and what the candidate reads, and what staff
//! read of a withdrawn entry's results, its record, and the examination's
//! report.

use reqwest::{Method, StatusCode};
use serde_json::{Value, json};

use provatia_platform::access::Role;
use provatia_platform::id::EntryId;

use crate::examination_reports::sign;
use crate::instance::Answer;
use crate::release_at_completion::answer;
use crate::score_reports::{issued, look_up, reports_once, with_reports};
use crate::support::{Published, end, open_window, taken_attempt};

/// Why an entry is withdrawn here.
pub(crate) const REASON: &str = "Another person in the recording of 09:14";

/// Why it is reinstated.
pub(crate) const REFUTED: &str = "Identity confirmed on 14 May";

/// The closed examination whose creation gives it `members`, each of whose
/// 3 entries has taken their attempt, with 2, 1, and no correct answers, and
/// the staff session of a member who reads and releases its results.
async fn closed(members: &Value) -> (Published, String) {
    let files = provatia_service_testing::content::files();
    let published = Published::by_administrator((&files, 3), members).await;
    for ((entry, _), correct) in published.codes.iter().zip([2, 1, 0]) {
        let entry_token = published.enter(*entry).await;
        published.admit(*entry).await;
        let (token, attempt) = taken_attempt(&published, &entry_token).await;
        for (key, choice) in &[("I1", "ChoiceB"), ("I2", "ChoiceC")][..correct] {
            answer(&token, &attempt, key, choice).await;
        }
        end(&token, &attempt).await;
    }
    published.final_results(3).await;
    assert_eq!(published.close().await.status(), StatusCode::OK);
    let session = published
        .staff_session("tuti@example.org", &[Role::Results])
        .await;
    (published, session)
}

/// Does `action` on `entry` of `published` with `session`, for `reason`.
pub(crate) async fn act(
    published: &Published,
    session: &str,
    entry: EntryId,
    action: &str,
    reason: &str,
) {
    let path = format!(
        "/v1/examinations/{}/entries/{entry}/{action}",
        published.examination
    );
    let made = published
        .instance
        .post(&path, session, &json!({ "reason": reason }))
        .await;
    assert_eq!(made.status(), StatusCode::OK, "{}", made.text());
}

/// Each `member` of the results of the entries of `published`, in the order
/// of its entries.
pub(crate) async fn listed(published: &Published, session: &str, member: &str) -> Vec<Value> {
    let path = format!("/v1/examinations/{}/results", published.examination);
    let results = published.instance.read(&path, session).await;
    published
        .codes
        .iter()
        .map(|(entry, _)| {
            results["data"]
                .as_array()
                .expect("the results")
                .iter()
                .find(|results| results["entry"] == entry.to_string())
                .map_or(Value::Null, |results| results[member].clone())
        })
        .collect()
}

/// The answer to entering the access code of the first entry.
async fn enter_first(published: &Published) -> Answer {
    published.instance.enter(&published.codes[0].1).await
}

/// platform/entries#Cheating found in a recording
/// platform/entries#Suspicion refuted
/// platform/ranks#Entry withdrawn and reinstated
/// platform/admission#Result withdrawn after the candidate read it
/// platform/results#Export after two reports were withdrawn
#[tokio::test]
async fn a_result_withdrawn_after_its_release_has_no_rank_or_report_until_it_is_given_back() {
    let mut members = with_reports();
    members["rank"] = json!({ "outcomes": ["SCORE"], "shown_to_candidates": false });
    let (published, session) = closed(&members).await;
    let (first, _) = published.codes[0];
    let number = issued(&published, &session, first).await;
    let ranks = async || {
        published.compute_ranks().await;
        let ranks = listed(&published, &session, "rank").await;
        ranks
            .iter()
            .map(|rank| {
                (
                    rank["rank"].as_u64(),
                    rank["ranked"].as_u64(),
                    rank.get("changed_at").is_some(),
                )
            })
            .collect::<Vec<_>>()
    };
    let every = |changed: [bool; 3]| {
        let ranks = (1..).zip(changed);
        ranks
            .map(|(rank, changed)| (Some(rank), Some(3), changed))
            .collect::<Vec<_>>()
    };
    assert_eq!(ranks().await, every([false; 3]));

    act(&published, &session, first, "withdrawal", REASON).await;

    let others = [
        (None, None, false),
        (Some(1), Some(2), true),
        (Some(2), Some(2), true),
    ];
    assert_eq!(ranks().await, others);
    let all_withdrawn = async || {
        reports_once(&published, &session, first, |reports| {
            reports.iter().all(|report| report["state"] == "withdrawn")
        })
        .await;
    };
    all_withdrawn().await;
    let (_, looked_up) = look_up(&published, &number).await;
    assert_eq!(looked_up["state"], "withdrawn");
    for untold in ["name", "outcomes"] {
        assert!(looked_up.get(untold).is_none(), "{looked_up}");
    }
    let refused = enter_first(&published).await;
    assert_eq!(refused.status(), StatusCode::CONFLICT, "{}", refused.text());
    assert_eq!(refused.json::<Value>()["code"], "entry_withdrawn");
    assert!(!refused.text().contains(REASON), "{}", refused.text());

    act(&published, &session, first, "reinstatement", REFUTED).await;

    assert_eq!(ranks().await, every([false, true, true]));
    let again = issued(&published, &session, first).await;
    assert_ne!(again, number);
    let entry_token = published.enter(first).await;
    let results: Value = published
        .as_candidate(Method::GET, "/v1/entry/results", &entry_token)
        .await
        .json();
    assert_eq!(results["results"][0]["report_number"], again, "{results}");

    act(&published, &session, first, "withdrawal", REASON).await;
    all_withdrawn().await;
    act(&published, &session, first, "reinstatement", REFUTED).await;

    let last = issued(&published, &session, first).await;
    let path = format!("/v1/examinations/{}/results/export", published.examination);
    let export = published.instance.get(&path, &session).await;
    let numbers = export.columns(["report_number", "withdrawn_report_numbers"]);
    assert_eq!(numbers[0], [last, format!("{number} {again}")]);
    assert!(numbers[1..].iter().all(|of_it| of_it[1].is_empty()));
}

/// platform/results#Withdrawn entry among the results
/// platform/results#Export with a withdrawn entry
/// platform/entries#Report signed before the withdrawal
#[tokio::test]
async fn the_results_of_a_withdrawn_entry_say_so_and_the_signed_report_names_the_withdrawal() {
    let (published, session) = closed(&open_window()).await;
    let (first, _) = published.codes[0];
    let signed = sign(&published, &published.session).await;
    assert_eq!(signed.status(), StatusCode::OK, "{}", signed.text());
    let outcomes = listed(&published, &session, "attempts").await;

    act(&published, &session, first, "withdrawal", REASON).await;

    let withdrawn = listed(&published, &session, "withdrawn").await;
    assert_eq!(withdrawn, [json!(true), json!(false), json!(false)]);
    assert_eq!(listed(&published, &session, "attempts").await, outcomes);
    let path = format!("/v1/examinations/{}", published.examination);
    let export = published
        .instance
        .get(&format!("{path}/results/export"), &session)
        .await;
    let rows = export.columns(["reference", "status", "withdrawn"]);
    assert_eq!(
        rows,
        [
            ["2027-0001", "final", "true"],
            ["2027-0002", "final", "false"],
            ["2027-0003", "final", "false"],
        ]
    );
    let counted = published
        .instance
        .read(&format!("{path}/release"), &session)
        .await;
    assert_eq!(counted["results"], 2);
    let answers = published
        .instance
        .get(&format!("{path}/results/answers"), &session)
        .await;
    let mut references = answers.columns(["reference"]);
    references.dedup();
    assert_eq!(references, [["2027-0002"], ["2027-0003"]]);
    let report = published
        .instance
        .read(&format!("{path}/report"), &published.session)
        .await;
    assert_eq!(report["signatures"][0]["current"], false);
    let named = report["happenings"]
        .as_array()
        .expect("the happenings")
        .iter()
        .find(|happening| happening["type"] == "entry.withdrawn")
        .expect("the withdrawal");
    assert_eq!(named["entry"], first.to_string());
    assert_eq!(named["stated_reason"], REASON);
}

/// platform/entries#Who took a result away
#[tokio::test]
async fn a_result_and_the_record_of_its_entry_name_who_withdrew_and_reinstated_it_and_why() {
    let (published, session) = closed(&open_window()).await;
    let (first, _) = published.codes[0];
    let own = published.instance.read("/v1/me", &session).await;
    let colleague = own["id"].clone();
    assert!(colleague.is_string(), "{own}");
    let attempts = listed(&published, &session, "attempts").await;
    let attempt = attempts[0][0]["attempt"].as_str().expect("an attempt");
    let result = format!("/v1/attempts/{attempt}/result");
    act(&published, &session, first, "withdrawal", REASON).await;
    let withdrawn = published.instance.read(&result, &published.session).await;

    act(&published, &session, first, "reinstatement", REFUTED).await;

    let reinstated = published.instance.read(&result, &published.session).await;
    assert_eq!(
        (&withdrawn["withdrawn"], &reinstated["withdrawn"]),
        (&json!(true), &json!(false))
    );
    let told = |listed: &Value, reason: &str| -> Vec<Value> {
        listed
            .as_array()
            .expect("a list")
            .iter()
            .filter(|made| made["type"] == "entry.withdrawn" || made["type"] == "entry.reinstated")
            .map(|made| {
                assert!(made["occurred_at"].is_string(), "{made}");
                json!([made["type"], made["actor"], made[reason]])
            })
            .collect()
    };
    let both = [
        json!(["entry.withdrawn", colleague, REASON]),
        json!(["entry.reinstated", colleague, REFUTED]),
    ];
    assert_eq!(told(&withdrawn["withdrawals"], "reason"), both[..1]);
    assert_eq!(told(&reinstated["withdrawals"], "reason"), both);
    let record = published
        .instance
        .read(
            &format!(
                "/v1/examinations/{}/entries/{first}/record",
                published.examination
            ),
            &published.session,
        )
        .await;
    assert_eq!(told(&record["happenings"], "stated_reason"), both);
}
