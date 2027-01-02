//! How often each question of an examination was answered right,
//! counted from the results of a stand-in kernel.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex};

use axum::extract::{Path, RawQuery};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use provatia_kernel_testing::answer;
use provatia_platform::access::Role;
use provatia_platform::database::organization_transaction;
use provatia_platform::examinations::closing;
use provatia_platform::id::{ExaminationId, OrganizationId};
use provatia_platform::results::right_answers;
use provatia_service_testing::LocalServer;
use reqwest::{StatusCode, Url};
use serde_json::{Value, json};

use crate::audit::records_of;
use crate::instance::{Instance, PlatformDatabase};
use crate::kernel::refusal;
use crate::support::{published_on, rank_by_scores};

/// The version of the test the examination offers.
const TEST: &str = "tst_00000000000000000000000002/versions/1";

/// What a candidate did with a question: the option they chose, if it has
/// options, and their score.
type Answered = (Option<&'static str>, f64);

/// A question of the paper the stand-in kernel holds.
#[derive(Clone)]
struct Asked {
    /// The interactions of its item, after the declaration of its response.
    item: String,
    /// The greatest score it declares.
    maximum: Option<f64>,
    /// The outcome that a person gives, `SCORE` or a part of it, if one does.
    given: Option<&'static str>,
    /// Whether its score rests on one still awaited, or on processing that
    /// stopped.
    is_unsettled: bool,
    /// How many questions it stands for.
    stands_for: u32,
    /// How many candidates opened it, from the first on.
    opened_by: usize,
    /// What the candidate at a place did, counted from 0.
    answered: fn(usize) -> Answered,
}

/// What the stand-in kernel holds, and what it was asked for.
#[derive(Default)]
struct Kept {
    asked: Vec<Asked>,
    /// Whether the test shuffles its questions.
    shuffled: bool,
    /// The version of each item that scored the answers, 1 where none is told.
    version: Option<u32>,
    /// The place of a question annulled, whose point everyone has.
    annulled: Option<usize>,
    /// The place of a question of which a later version is stored, and
    /// whether that is an earlier one again, which a rescoring replaced.
    corrected: Option<(usize, bool)>,
    /// Whether a CAT engine chooses the questions.
    is_adaptive: bool,
    /// Whether another client of the tenant deleted the delivery.
    is_deleted: bool,
    /// How many more results it reads before it fails once.
    fails_after: Option<usize>,
    /// The attempts of each request for results, and what else was read.
    results: Vec<Vec<String>>,
    read: Vec<String>,
}

type Kernel = Arc<Mutex<Kept>>;

/// A choice between Mercury, Venus, and Mars, of which `right` is right, with
/// `attributes` and `mapping`.
fn choice(right: &str, attributes: &str, mapping: &str) -> String {
    format!(
        r#"<qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="identifier">
             <qti-correct-response><qti-value>{right}</qti-value></qti-correct-response>{mapping}
           </qti-response-declaration>
           <qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float"/>
           <qti-item-body><qti-choice-interaction response-identifier="RESPONSE" max-choices="1" {attributes}>
             <qti-prompt>Which is it?</qti-prompt>
             <qti-simple-choice identifier="A">Mercury</qti-simple-choice>
             <qti-simple-choice identifier="B"><em>Venus</em></qti-simple-choice>
             <qti-simple-choice identifier="C">Mars</qti-simple-choice>
           </qti-choice-interaction></qti-item-body>"#
    )
}

/// The labels A, B, C before the options.
const LETTERS: &str = r#"class="qti-labels-upper-alpha""#;

/// A question of [`choice`] that gives 1 point for its right option.
fn asked(item: String, answered: fn(usize) -> Answered) -> Asked {
    Asked {
        item,
        maximum: Some(1.0),
        given: None,
        is_unsettled: false,
        stands_for: 1,
        opened_by: usize::MAX,
        answered,
    }
}

/// `option`, with a point when it is `right`.
fn chose(option: &'static str, right: &str) -> Answered {
    (Some(option), f64::from(u8::from(option == right)))
}

/// The options chosen of a question whose key names B, and whose right option
/// is C: 2 of 40 chose B, 30 C, and 8 A.
fn wrong_key(place: usize) -> &'static str {
    match place % 20 {
        0 => "B",
        1..=4 => "A",
        _ => "C",
    }
}

/// The question whose key is wrong, among questions that 36, 32, and 28 of 40
/// answered right.
fn paper() -> Vec<Asked> {
    let one_in = |answered| asked(choice("A", LETTERS, ""), answered);
    vec![
        one_in(|place| chose(if place % 10 == 0 { "B" } else { "A" }, "A")),
        asked(choice("B", LETTERS, ""), |place| {
            chose(wrong_key(place), "B")
        }),
        one_in(|place| chose(if place % 5 == 0 { "C" } else { "A" }, "A")),
        one_in(|place| chose(if place % 10 < 3 { "B" } else { "A" }, "A")),
    ]
}

/// The item of the question at `place`, counted from 1.
fn item(place: usize) -> String {
    format!("itm_{place:026}")
}

/// The place of the candidate of `attempt`, or of the question of an item.
fn place_of(attempt: &str) -> usize {
    attempt[attempt.len() - 3..].parse().expect("a place")
}

/// A stand-in kernel that holds `kept`.
async fn kernel(kept: Kernel) -> LocalServer {
    let results = {
        let kept = Arc::clone(&kept);
        async move |RawQuery(query): RawQuery| -> Response {
            let mut asked = Url::parse("http://kernel.example").expect("a URL");
            asked.set_query(query.as_deref());
            let attempts: Vec<String> = asked
                .query_pairs()
                .filter(|(name, _)| name == "attempts")
                .flat_map(|(_, named)| named.split(',').map(str::to_owned).collect::<Vec<_>>())
                .collect();
            let mut kept = kept.lock().expect("what is kept");
            if kept.is_deleted {
                return refusal(StatusCode::NOT_FOUND, "not_found");
            }
            if kept.fails_after == Some(0) {
                kept.fails_after = None;
                return refusal(StatusCode::CONFLICT, "tenant_changed");
            }
            kept.fails_after = kept.fails_after.map(|left| left - 1);
            let data: Vec<Value> = attempts
                .iter()
                .map(|attempt| result(attempt, &kept))
                .collect();
            kept.results.push(attempts);
            Json(json!({ "data": data, "next_cursor": null })).into_response()
        }
    };
    let described = {
        let kept = Arc::clone(&kept);
        async move |Path((content, version)): Path<(String, u32)>| {
            let mut kept = kept.lock().expect("what is kept");
            kept.read
                .push(format!("{content}/versions/{version}/description"));
            Json(description(&content, &kept))
        }
    };
    let corrected = {
        let kept = Arc::clone(&kept);
        async move || {
            let kept = kept.lock().expect("what is kept");
            if kept.is_deleted {
                return refusal(StatusCode::NOT_FOUND, "not_found");
            }
            let later = kept.corrected.map(corrected_item);
            let listed: Vec<Value> = later.into_iter().collect();
            Json(json!({ "data": listed, "next_cursor": null })).into_response()
        }
    };
    let document = async move |Path((content, version)): Path<(String, u32)>| {
        let mut kept = kept.lock().expect("what is kept");
        kept.read.push(format!("{content}/versions/{version}"));
        if content.starts_with("tst_") {
            test(&kept)
        } else {
            let place = place_of(&content);
            format!(
                r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0"
                     identifier="i{place}" title="Question {place}" adaptive="false" time-dependent="false" xml:lang="en">{}</qti-assessment-item>"#,
                kept.asked[place - 1].item
            )
        }
    };
    let content = async |Path(content): Path<String>| {
        Json(answer(
            "ContentObject",
            json!({ "id": content, "kind": "test", "title": "Planets", "items": [] }),
        ))
    };
    let app = Router::new()
        .route("/v1/content/{content}", get(content))
        .route("/v1/deliveries/{delivery}/results", get(results))
        .route(
            "/v1/deliveries/{delivery}/corrected-content",
            get(corrected),
        )
        .route(
            "/v1/content/{content}/versions/{version}/description",
            get(described),
        )
        .route("/v1/content/{content}/versions/{version}", get(document));
    LocalServer::start(std::future::ready(app)).await
}

/// The result of `attempt`, whose candidate answered what is `kept`.
fn result(attempt: &str, kept: &Kept) -> Value {
    let is_annulled = |at: usize| kept.annulled == Some(at + 1);
    let items: Vec<Value> = kept
        .asked
        .iter()
        .enumerate()
        .filter(|(_, asked)| place_of(attempt) < asked.opened_by)
        .map(|(at, asked)| {
            let (option, score) = (asked.answered)(place_of(attempt));
            let score = if is_annulled(at) { 1.0 } else { score };
            let responses = match option {
                Some(option) => json!({ "RESPONSE": { "base": { "identifier": option } } }),
                None => json!({ "RESPONSE": { "base": { "string": "a text" } } }),
            };
            json!({
                "key": format!("q{}", at + 1), "item": item(at + 1),
                "scored_version": kept.version.unwrap_or(1),
                "outcomes": { "SCORE": { "base": { "float": score } } },
                "unsettled_outcomes": if asked.is_unsettled { json!(["SCORE"]) } else { json!([]) },
                "responses": responses,
            })
        })
        .collect();
    let annulled = kept
        .annulled
        .map(|place| json!({ "item": item(place), "rescoring": 1 }));
    let annulled: Vec<Value> = annulled.into_iter().collect();
    answer(
        "AttemptResult",
        json!({
            "attempt": attempt, "status": "final", "revised_at": "2027-01-11T09:41:07Z",
            "completed_at": "2027-01-11T09:41:07Z", "items": items, "annulled_items": annulled,
        }),
    )
}

/// The later version of the question at `place`, with another key, or with
/// that of an earlier one again, which a rescoring replaced.
fn corrected_item((place, is_put_back): (usize, bool)) -> Value {
    let mut version = json!({
        "id": item(place), "kind": "item", "title": format!("Question {place}"), "version": 2,
        "created_at": "2027-01-11T12:00:00Z", "changes": ["key"],
    });
    if is_put_back {
        version["restored_version"] = json!(1);
        version["replaced_by"] = json!(1);
    }
    answer("CorrectedContent", version)
}

/// The description of `content`, the test or an item of what is `kept`.
fn description(content: &str, kept: &Kept) -> Value {
    let asked = &kept.asked;
    let mut described = answer("ContentDescription", json!({ "title": "Planets" }));
    if content.starts_with("tst_") && kept.is_adaptive {
        let references: Vec<String> = (1..=asked.len()).map(|place| format!("q{place}")).collect();
        described = answer(
            "ContentDescription",
            json!({
                "title": "Planets",
                "adaptive_sections": [{ "identifier": "S1", "engine": "https://cat.example/engine" }],
                "structure": { "parts": [{
                    "identifier": "P1",
                    "sections": [{ "identifier": "S1", "item_references": references }],
                }] },
            }),
        );
    }
    if content.starts_with("tst_") {
        let questions: BTreeMap<String, u32> = asked
            .iter()
            .enumerate()
            .filter(|(_, asked)| asked.stands_for != 1)
            .map(|(at, asked)| (format!("q{}", at + 1), asked.stands_for))
            .collect();
        described["questions"] = json!(questions);
    } else {
        let place = place_of(content);
        let asked = &asked[place - 1];
        described["title"] = json!(format!("Question {place}"));
        let outcomes: BTreeSet<&str> = asked.given.into_iter().chain(["SCORE"]).collect();
        let outcomes: Vec<Value> = outcomes
            .into_iter()
            .map(|outcome| {
                json!({
                    "identifier": outcome, "cardinality": "single", "base_type": "float",
                    "minimum": null, "maximum": asked.maximum,
                    "external_scored": asked.given.filter(|given| *given == outcome).map(|_| "human"),
                    "view": null, "interpretation": null,
                })
            })
            .collect();
        described["outcomes"] = json!(outcomes);
    }
    described
}

/// The document of the test of what is `kept`.
fn test(kept: &Kept) -> String {
    let items: Vec<String> = (1..=kept.asked.len())
        .map(|place| {
            format!(r#"<qti-assessment-item-ref identifier="q{place}" href="q{place}.xml"/>"#)
        })
        .collect();
    let items = items.concat();
    let ordering = if kept.shuffled {
        r#"<qti-ordering shuffle="true"/>"#
    } else {
        ""
    };
    format!(
        r#"<qti-assessment-test xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="planets" title="Planets">
             <qti-test-part identifier="P1" navigation-mode="nonlinear" submission-mode="simultaneous">
               <qti-assessment-section identifier="S1" title="Planets" visible="true">{ordering}{items}</qti-assessment-section>
             </qti-test-part>
           </qti-assessment-test>"#
    )
}

/// An examination whose candidates have each completed an attempt.
struct Sat {
    instance: Instance,
    organization: OrganizationId,
    examination: ExaminationId,
    kernel: LocalServer,
    kept: Kernel,
}

impl Sat {
    /// The examination that `candidates` sat, who were asked `questions`.
    async fn by(candidates: usize, questions: Vec<Asked>) -> Self {
        Self::on(PlatformDatabase::create().await, candidates, questions).await
    }

    /// The examination on `database`.
    async fn on(database: PlatformDatabase, candidates: usize, questions: Vec<Asked>) -> Self {
        let kept = Kernel::default();
        kept.lock().expect("what is kept").asked = questions;
        let kernel = kernel(Arc::clone(&kept)).await;
        let instance = Instance::on(database, kernel.url().as_str()).await;
        let (instance, organization, examination, entries) =
            published_on(instance, candidates).await;
        rank_by_scores(&instance.database.pool, &entries, &vec![1.0; candidates]).await;
        Self {
            instance,
            organization,
            examination,
            kernel,
            kept,
        }
    }

    /// Makes the count due again, as the end of a rescoring does.
    async fn make_due(&self) {
        let mut transaction =
            organization_transaction(&self.instance.database.pool, self.organization)
                .await
                .expect("a transaction");
        right_answers::make_due(&mut transaction, self.examination)
            .await
            .expect("the count is due");
        transaction.commit().await.expect("it stays due");
    }

    /// Makes the count due within a day, as the end of an attempt does.
    async fn end_one(&self) {
        let mut transaction =
            organization_transaction(&self.instance.database.pool, self.organization)
                .await
                .expect("a transaction");
        right_answers::make_due_within_a_day(&mut transaction, &[self.examination])
            .await
            .expect("the count is due");
        transaction.commit().await.expect("it stays due");
    }

    /// Closes the examination.
    async fn close(&self) {
        let mut transaction =
            organization_transaction(&self.instance.database.pool, self.organization)
                .await
                .expect("a transaction");
        closing::record(&mut transaction, self.organization, self.examination)
            .await
            .expect("the close is recorded")
            .expect("it was published");
        transaction.commit().await.expect("the close stays");
    }

    /// Goes on with the count, and returns whether the run ended without a
    /// failure.
    async fn count(&self) -> bool {
        let tenant = self
            .instance
            .database
            .tenant(self.organization, self.kernel.url().as_str())
            .await;
        right_answers::count_due(&tenant).await.is_ok()
    }

    /// Whether the count is still due.
    async fn is_due(&self) -> bool {
        sqlx::query_scalar("SELECT EXISTS (SELECT FROM right_answers WHERE due_at IS NOT NULL)")
            .fetch_one(&self.instance.database.pool)
            .await
            .expect("the count")
    }

    /// The session of a staff member with `role`.
    async fn session(&self, role: Role) -> String {
        self.instance
            .staff_session(self.organization, "ani@example.org", &[role])
            .await
    }

    /// The questions whose keys are to be checked, as `session` reads them.
    async fn read(&self, session: &str) -> Value {
        self.counted(session).await["keys_to_check"].clone()
    }

    /// The counts of a release, as `session` reads them.
    async fn counted(&self, session: &str) -> Value {
        let path = format!("/v1/examinations/{}/release", self.examination);
        let counted = self.instance.get(&path, session).await;
        assert_eq!(counted.status(), StatusCode::OK, "{}", counted.text());
        counted.json()
    }

    /// Has `session` say that the key of `version` of the question at `place`
    /// is right, and returns how that was answered.
    async fn confirm(&self, session: &str, (place, version): (usize, u32)) -> StatusCode {
        let path = format!("/v1/examinations/{}/key-confirmation", self.examination);
        let key = json!({ "item": item(place), "version": version });
        let confirmed = self.instance.post(&path, session, &key).await;
        if confirmed.status() == StatusCode::OK {
            assert_eq!(confirmed.json::<Value>(), key);
        }
        confirmed.status()
    }

    /// How many keys in doubt the list of the examinations that await staff
    /// states of this one, as `session` reads it, if it holds it.
    async fn awaited(&self, session: &str) -> Option<i64> {
        let listed = self.instance.get("/v1/examinations?awaiting=true", session);
        let listed: Value = listed.await.json();
        listed["data"][0]["keys_in_doubt"].as_i64()
    }

    /// Whether the examination says that its answers are being counted, as
    /// `session` reads it; null where it says nothing of them.
    async fn is_counting(&self, session: &str) -> Value {
        let path = format!("/v1/examinations/{}", self.examination);
        let examination = self.instance.get(&path, session).await;
        assert_eq!(
            examination.status(),
            StatusCode::OK,
            "{}",
            examination.text()
        );
        let examination: Value = examination.json();
        examination["counting_right_answers"].clone()
    }

    async fn run(&self, statement: &'static str) {
        sqlx::query(statement)
            .execute(&self.instance.database.pool)
            .await
            .expect("the statement runs");
    }

    /// Changes what the kernel holds.
    fn keep(&self, change: impl FnOnce(&mut Kept)) {
        change(&mut self.kept.lock().expect("what is kept"));
    }
}

/// The numbers of the questions `to_check`, each with how many opened it and
/// answered it right.
fn counts(to_check: &Value) -> Vec<(Option<u64>, u64, u64)> {
    let questions = to_check.as_array().expect("a list");
    let count = |question: &Value, name: &str| question[name].as_u64();
    questions
        .iter()
        .map(|question| {
            let [opened, right] =
                ["opened", "right"].map(|name| count(question, name).expect("a count"));
            (count(question, "number"), opened, right)
        })
        .collect()
}

/// The attempts of each request of `sat` for results.
fn asked_for(sat: &Sat) -> Vec<Vec<String>> {
    sat.kept.lock().expect("what is kept").results.clone()
}

/// The counts of [`paper`], 40 candidates of which sat it.
const COUNTS: [(Option<u64>, u64, u64); 3] =
    [(Some(2), 40, 2), (Some(4), 40, 28), (Some(3), 40, 32)];

/// platform/results-release#Counted at the close
/// platform/results-release#Key that names the wrong option
/// platform/results-release#Release counted before the answers are
/// platform/results-release#Every result released
#[tokio::test]
async fn a_wrong_key_is_the_first_of_the_three_to_check() {
    let sat = Sat::by(40, paper()).await;
    let session = sat.session(Role::Administrator).await;
    assert_eq!(sat.read(&session).await, json!([]));
    assert_eq!(sat.is_counting(&session).await, Value::Null, "still open");

    sat.close().await;
    assert_eq!(sat.read(&session).await, json!([]), "not counted yet");
    assert_eq!(sat.is_counting(&session).await, true);
    assert!(sat.count().await);
    assert_eq!(sat.is_counting(&session).await, false);

    assert!(!sat.is_due().await);
    let to_check = sat.read(&session).await;
    assert_eq!(counts(&to_check), COUNTS);
    assert_eq!(
        to_check[0]["question"],
        json!({
            "item": item(2), "version": 1, "title": "Question 2",
            "key": { "label": "B", "chosen": 2 },
            "most_chosen_wrong": { "label": "C", "chosen": 30 },
        })
    );
    assert_eq!(doubted(&to_check), [true, false, false]);
    assert_eq!(sat.counted(&session).await["keys_unchecked"], json!([]));

    // Once the last of them is released, that in doubt alone.
    sat.run("UPDATE entries SET released_at = now(), released_by = 'assessment_platform' WHERE number > 1")
        .await;
    assert_eq!(counts(&sat.read(&session).await), COUNTS);
    sat.run("UPDATE entries SET released_at = now(), released_by = 'assessment_platform'")
        .await;
    assert_eq!(counts(&sat.read(&session).await), COUNTS[..1]);
    assert_eq!(sat.awaited(&session).await, Some(1));
    sat.make_due().await;
    assert_eq!(sat.is_counting(&session).await, true);
    assert_eq!(sat.counted(&session).await["keys_counted"], false);
    assert!(sat.count().await);
    assert_eq!(counts(&sat.read(&session).await), COUNTS[..1]);
    assert_eq!(sat.counted(&session).await["keys_counted"], true);
}

/// Whether the key of each of the questions `to_check` is in doubt.
fn doubted(to_check: &Value) -> Vec<bool> {
    let questions = to_check.as_array().expect("a list").iter();
    questions
        .map(|question| question["key_doubted"].as_bool().expect("a boolean"))
        .collect()
}

/// Eight questions that 60 candidates answered, the better the higher their
/// place. Three are hard, and the best alone answered them right. The key of
/// the fourth names C where B is right: 36 chose B, the best among them, and 18
/// chose C.
///
/// platform/results-release#Wrong key among harder questions
#[tokio::test]
async fn a_wrong_key_comes_before_harder_questions_that_the_best_answered_right() {
    /// What the candidate at `place` answered to a question that `right` of the
    /// best answered right, by A; the others chose B or C, or nothing, in turn.
    fn hard(place: usize, right: usize) -> Answered {
        if place >= 60 - right {
            chose("A", "A")
        } else {
            ([Some("B"), Some("C"), None][place % 3], 0.0)
        }
    }
    fn easy(place: usize, wrong: usize) -> Answered {
        chose(if place < wrong { "B" } else { "A" }, "A")
    }
    let sound = |answered| asked(choice("A", LETTERS, ""), answered);
    let questions = vec![
        sound(|place| hard(place, 9)),
        sound(|place| hard(place, 11)),
        sound(|place| hard(place, 12)),
        asked(choice("C", LETTERS, ""), |place| match place {
            0..18 => chose("C", "C"),
            18..24 => chose("A", "C"),
            _ => chose("B", "C"),
        }),
        sound(|place| easy(place, 10)),
        sound(|place| easy(place, 15)),
        sound(|place| easy(place, 20)),
        sound(|place| easy(place, 30)),
    ];
    let sat = Sat::by(60, questions).await;
    sat.close().await;
    assert!(sat.count().await);

    let to_check = sat.read(&sat.session(Role::Administrator).await).await;
    let counted = [(Some(4), 60, 18), (Some(1), 60, 9), (Some(2), 60, 11)];
    assert_eq!(counts(&to_check), counted);
    assert_eq!(doubted(&to_check), [true, false, false]);
    assert_eq!(
        to_check[0]["question"]["most_chosen_wrong"],
        json!({ "label": "B", "chosen": 36 })
    );
}

/// The keys of five questions name B, and all but one of 40 candidates chose
/// C. The options of the last have points of their own, of which those of B
/// alone are above 0.
///
/// platform/results-release#Shifted key
/// platform/results-release#Options with points of which one is right
#[tokio::test]
async fn every_question_whose_key_is_in_doubt_is_named() {
    let answered = |place| chose(if place == 0 { "B" } else { "C" }, "B");
    let points = r#"<qti-mapping default-value="0"><qti-map-entry map-key="A" mapped-value="0"/>
        <qti-map-entry map-key="B" mapped-value="1"/><qti-map-entry map-key="C" mapped-value="0"/></qti-mapping>"#;
    let mut questions = vec![asked(choice("B", LETTERS, ""), answered); 4];
    questions.push(asked(choice("B", LETTERS, points), answered));
    questions.push(asked(choice("A", LETTERS, ""), |_| chose("A", "A")));
    let sat = Sat::by(40, questions).await;
    sat.close().await;
    assert!(sat.count().await);

    let session = sat.session(Role::Administrator).await;
    let to_check = sat.read(&session).await;
    let numbers: Vec<_> = counts(&to_check).iter().map(|counted| counted.0).collect();
    assert_eq!(numbers, [1, 2, 3, 4, 5].map(Some));
    assert_eq!(doubted(&to_check), [true; 5]);
}

/// The rescoring gives the question another right option, and each result its
/// new score.
///
/// platform/results-release#Counted again after a rescoring
#[tokio::test]
async fn a_rescoring_makes_the_count_anew() {
    let sat = Sat::by(40, paper()).await;
    let session = sat.session(Role::Administrator).await;
    sat.close().await;
    assert!(sat.count().await);
    sat.keep(|kept| {
        kept.asked[1] = asked(choice("C", LETTERS, ""), |place| {
            chose(wrong_key(place), "C")
        });
    });

    sat.make_due().await;
    assert_eq!(
        sat.read(&session).await,
        json!([]),
        "the last count is of the old key"
    );
    assert!(sat.count().await);

    let to_check = sat.read(&session).await;
    let corrected = [(Some(4), 40, 28), (Some(2), 40, 30), (Some(3), 40, 32)];
    assert_eq!(counts(&to_check), corrected);
    let question = &to_check[1]["question"];
    assert_eq!(question["key"], json!({ "label": "C", "chosen": 30 }));
    assert_eq!(
        question["most_chosen_wrong"],
        json!({ "label": "A", "chosen": 8 })
    );
}

/// Everyone has the point of the annulled question, which would make it one
/// that everyone answered right.
///
/// platform/results-release#Question annulled before the release
#[tokio::test]
async fn the_key_of_an_annulled_question_is_not_to_be_checked() {
    let sat = Sat::by(40, paper().into_iter().take(3).collect()).await;
    let session = sat.session(Role::Administrator).await;
    sat.close().await;
    assert!(sat.count().await);
    let paper = [(Some(2), 40, 2), (Some(3), 40, 32), (Some(1), 40, 36)];
    assert_eq!(counts(&sat.read(&session).await), paper);

    sat.keep(|kept| kept.annulled = Some(2));
    sat.make_due().await;
    assert!(sat.count().await);
    assert_eq!(counts(&sat.read(&session).await), paper[1..]);
}

/// platform/results-release#Questions that not everyone opened
#[tokio::test]
async fn a_question_is_named_by_the_share_right_of_those_who_opened_it() {
    let opened_by_31 = Asked {
        opened_by: 31,
        ..asked(choice("A", LETTERS, ""), |place| {
            chose(if place < 14 { "A" } else { "B" }, "A")
        })
    };
    let mut questions = vec![opened_by_31; 3];
    questions.push(asked(choice("B", LETTERS, ""), |place| {
        chose(if place < 5 { "B" } else { "C" }, "B")
    }));
    let sat = Sat::by(100, questions).await;
    let session = sat.session(Role::Administrator).await;
    sat.close().await;
    assert!(sat.count().await);

    let expected = [(Some(4), 100, 5), (Some(1), 31, 14), (Some(2), 31, 14)];
    assert_eq!(counts(&sat.read(&session).await), expected);
}

/// The key of a question whose options are shuffled is named by its text, as
/// is that of one without labels, and a question the test may give each
/// candidate at another place by no number.
///
/// platform/results-release#Shuffled options
/// platform/results-release#Question of gaps
#[tokio::test]
async fn an_option_that_no_candidate_knew_by_one_label_is_named_by_its_text() {
    let answered = |place| chose(wrong_key(place), "B");
    let shuffled = format!(r#"{LETTERS} shuffle="true""#);
    let gaps = r#"<qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="string">
            <qti-correct-response><qti-value>Mars</qti-value></qti-correct-response></qti-response-declaration>
          <qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float"/>
          <qti-item-body><p>The red one is <qti-text-entry-interaction response-identifier="RESPONSE"/>.</p></qti-item-body>"#;
    let questions = vec![
        asked(gaps.to_owned(), |_| (None, 0.0)),
        asked(choice("B", &shuffled, ""), answered),
        asked(choice("B", "", ""), |place| {
            chose(if place == 0 { "A" } else { "B" }, "B")
        }),
    ];
    let sat = Sat::by(40, questions).await;
    sat.keep(|kept| kept.shuffled = true);
    sat.close().await;
    assert!(sat.count().await);

    let to_check = sat.read(&sat.session(Role::Administrator).await).await;
    assert_eq!(
        counts(&to_check),
        [(None, 40, 2), (None, 40, 0), (None, 40, 39)]
    );
    assert_eq!(doubted(&to_check), [true, true, false]);
    assert_eq!(
        to_check[1]["question"],
        json!({ "item": item(1), "version": 1, "title": "Question 1" })
    );
    let named = |question: &Value| {
        ["key", "most_chosen_wrong"].map(|option| question["question"][option].clone())
    };
    assert_eq!(
        named(&to_check[0]),
        [
            json!({ "text": "Venus", "chosen": 2 }),
            json!({ "text": "Mars", "chosen": 30 })
        ]
    );
    assert_eq!(
        named(&to_check[2]),
        [
            json!({ "text": "Venus", "chosen": 39 }),
            json!({ "text": "Mercury", "chosen": 1 })
        ]
    );
}

/// What nobody or a person can say is right, and what holds several questions,
/// is asked beside the question with the wrong key, which only 29 opened.
///
/// platform/results-release#Questions of a personality test
/// platform/results-release#Trial question that counts for nothing
/// platform/results-release#Text of ten gaps
/// platform/results-release#Essay not marked yet
/// platform/results-release#Essay marked by criteria
/// platform/results-release#Class of 25
#[tokio::test]
async fn questions_whose_answers_say_nothing_of_a_key_are_counted_apart() {
    let own = r#"<qti-mapping default-value="0"><qti-map-entry map-key="A" mapped-value="1"/>
        <qti-map-entry map-key="B" mapped-value="5"/><qti-map-entry map-key="C" mapped-value="3"/></qti-mapping>"#;
    let mut personality = asked(choice("B", LETTERS, own), |place| {
        (Some("C"), if place == 0 { 5.0 } else { 3.0 })
    });
    personality.maximum = Some(5.0);
    let mut essay = asked(choice("A", "", ""), |_| (None, 0.0));
    essay.given = Some("SCORE");
    essay.is_unsettled = true;
    let mut marked_by_criteria = asked(choice("A", "", ""), |_| (None, 0.6));
    marked_by_criteria.given = Some("CONTENT");
    let mut stopped = asked(choice("A", "", ""), |_| (None, 0.0));
    stopped.is_unsettled = true;
    let mut without_a_greatest = asked(choice("A", "", ""), |_| (None, 0.0));
    without_a_greatest.maximum = None;
    let mut trial = asked(choice("A", LETTERS, ""), |place| {
        (Some(if place < 10 { "A" } else { "B" }), 0.0)
    });
    trial.maximum = Some(0.0);
    let mut of_three = asked(choice("A", "", ""), |_| (None, 0.0));
    of_three.stands_for = 3;
    let mut opened_by_29 = asked(choice("B", LETTERS, ""), |_| chose("C", "B"));
    opened_by_29.opened_by = 29;
    let answered = asked(choice("A", LETTERS, ""), |_| chose("A", "A"));
    let questions = vec![
        personality,
        essay,
        marked_by_criteria,
        stopped,
        without_a_greatest,
        trial,
        of_three,
        opened_by_29,
        answered,
    ];
    let sat = Sat::by(40, questions.clone()).await;
    sat.close().await;
    assert!(sat.count().await);
    let session = sat.session(Role::Administrator).await;
    let to_check = sat.read(&session).await;
    // The first question after the one that stands for three is the tenth.
    assert_eq!(counts(&to_check), [(Some(11), 40, 40)]);
    assert_eq!(
        to_check[0]["question"]["key"],
        json!({ "label": "A", "chosen": 40 })
    );
    assert_eq!(to_check[0]["question"]["most_chosen_wrong"], Value::Null);
    assert_eq!(
        sat.counted(&session).await["keys_unchecked"],
        json!([
            { "reason": "few_candidates", "questions": 2 },
            { "reason": "scored_elsewhere", "questions": 2 },
            { "reason": "no_greatest_score", "questions": 2 },
            { "reason": "every_option_scores", "questions": 1 },
            { "reason": "several_questions", "questions": 3 },
        ])
    );

    let class = Sat::by(25, paper()).await;
    let session = class.session(Role::Administrator).await;
    class.close().await;
    assert_eq!(class.is_counting(&session).await, false);
    class.keep(|kept| kept.read.clear());
    assert!(class.count().await);
    let read = class.kept.lock().expect("what is kept").read.clone();
    let is_read = |version: &String| version.starts_with("itm_") && version.ends_with("/1");
    assert!(!read.iter().any(is_read), "no question is read: {read:?}");
    let counted = class.counted(&session).await;
    assert_eq!(counted["keys_to_check"], json!([]));
    assert_eq!(
        counted["keys_unchecked"],
        json!([{ "reason": "few_candidates", "questions": 4 }])
    );
}

/// Before the close the role reads a number at most, which a shuffled test has
/// none of, and after it what an administrator does.
///
/// platform/results-release#Role that reads results alone
/// platform/results-release#Questions told to the results role after the close
/// platform/audit#Right options read before a release
#[tokio::test]
async fn a_key_is_told_to_who_reads_the_answers_and_its_reading_recorded() {
    let unnamed = json!({
        "number": 2, "opened": 40, "right": 2, "key_doubted": true, "corrected": false,
    });
    for (shuffled, told) in [(false, json!([unnamed])), (true, json!([]))] {
        let sat = Sat::by(40, paper()).await;
        sat.keep(|kept| kept.shuffled = shuffled);
        let results = sat.session(Role::Results).await;
        let administrator = sat
            .instance
            .staff_session(sat.organization, "budi@example.org", &[Role::Administrator])
            .await;
        sat.run("UPDATE examinations SET results_released = 'at_completion'")
            .await;
        sat.make_due().await;
        sat.run("UPDATE right_answers SET due_at = now()").await;
        assert!(sat.count().await);

        let readings = |count| vec![("staff_member".to_owned(), TEST.to_owned()); count];
        assert_eq!(sat.read(&results).await, told);
        let read = records_of(&sat.instance, "content.read").await;
        assert_eq!(read, readings(0));
        for _ in 0..2 {
            assert_eq!(doubted(&sat.read(&administrator).await), [true]);
        }
        let read = records_of(&sat.instance, "content.read").await;
        assert_eq!(read, readings(1));

        sat.close().await;
        assert!(sat.count().await);
        let named = sat.read(&results).await;
        assert_eq!(named, sat.read(&administrator).await);
        assert_eq!(named[0]["question"]["title"], "Question 2");
        assert_eq!(
            named[0]["question"]["key"],
            json!({ "label": "B", "chosen": 2 })
        );
        let read = records_of(&sat.instance, "content.read").await;
        assert_eq!(read, readings(2));
    }
}

/// The candidate at the first place, who alone chose C, sat a second attempt,
/// in which they chose A, which the key names, and another withdrew.
///
/// platform/results-release#Candidate with two attempts
/// platform/results-release#Attempt that the close ended
#[tokio::test]
async fn a_candidate_is_counted_once_and_only_when_every_attempt_has_ended() {
    let answered = |place| chose(if place == 0 { "C" } else { "A" }, "A");
    let sat = Sat::by(41, vec![asked(choice("A", LETTERS, ""), answered)]).await;
    let session = sat.session(Role::Administrator).await;
    sat.run(
        "INSERT INTO entry_attempts (organization_id, attempt_id, entry_id, started_at)
         SELECT organization_id, 'att_01m92pkxv0e2gsdxbq5m1vj900', entry_id,
                started_at + interval '1 minute'
         FROM entry_attempts WHERE attempt_id LIKE '%000'",
    )
    .await;
    sat.run("UPDATE entries SET state = 'withdrawn' WHERE attempt_id LIKE '%040'")
        .await;
    sat.close().await;
    assert!(sat.count().await);
    assert!(sat.is_due().await, "an attempt is open");
    assert_eq!(asked_for(&sat), [] as [Vec<String>; 0]);

    sat.run("UPDATE entry_attempts SET completed_at = now() WHERE completed_at IS NULL")
        .await;
    assert!(sat.count().await);
    assert_eq!(counts(&sat.read(&session).await), [(Some(1), 40, 39)]);
}

/// The kernel fails after 100 of 240 results, and the count goes on with the
/// others; it reads as much for 240 candidates as for 40 beside the results.
#[tokio::test]
async fn a_count_reads_each_result_once_and_goes_on_where_it_was_cut_off() {
    let mut read = Vec::new();
    let mut statements = Vec::new();
    for candidates in [40, 240] {
        let sat = Sat::on(PlatformDatabase::create_logged().await, candidates, paper()).await;
        sat.close().await;
        if candidates == 240 {
            sat.keep(|kept| kept.fails_after = Some(1));
            assert!(sat.count().await, "a refusal is left for the next run");
            assert!(sat.is_due().await);
        }
        let counting = sat.instance.database.statements_of(sat.count());
        let (counted, sent) = Box::pin(counting).await;
        assert!(counted);
        let kept = sat.kept.lock().expect("what is kept");
        let named: Vec<&String> = kept.results.iter().flatten().collect();
        assert_eq!(named.len(), candidates);
        assert_eq!(named.iter().collect::<BTreeSet<_>>().len(), candidates);
        assert_eq!(kept.results.len(), candidates.div_ceil(100));
        read.push(kept.read.iter().cloned().collect::<BTreeSet<_>>());
        assert_eq!(kept.read.len(), read[0].len(), "each once");
        statements.push(sent);
    }
    assert_eq!(read[0], read[1]);
    // Of 240 results, 100 were counted before, and 140 are asked for in two
    // requests: a transaction more reads whose results are asked for, and one
    // keeps the count.
    let sent: Vec<usize> = statements.iter().map(Vec::len).collect();
    assert_eq!(sent, [21, 27], "{statements:?}");
}

/// The first of 102 candidates ends once 100 others are counted, and the kernel
/// tells of it later: by its clock they had ended before the count was due.
///
/// platform/results-release#Attempt that ends during a count
#[tokio::test]
async fn an_attempt_that_ends_during_a_count_is_counted_a_day_later() {
    let sat = Sat::by(102, paper()).await;
    let session = sat.session(Role::Administrator).await;
    sat.run("UPDATE examinations SET results_released = 'at_completion'")
        .await;
    sat.run("UPDATE entry_attempts SET completed_at = NULL WHERE attempt_id LIKE '%000'")
        .await;
    sat.make_due().await;
    sat.keep(|kept| kept.fails_after = Some(1));
    assert!(sat.count().await, "a refusal is left for the next run");
    sat.run("UPDATE entry_attempts SET completed_at = started_at WHERE completed_at IS NULL")
        .await;
    for _ in 0..2 {
        sat.end_one().await;
    }

    for _ in 0..2 {
        assert!(sat.count().await);
        assert_eq!(counts(&sat.read(&session).await), [(Some(2), 101, 5)]);
        assert!(sat.is_due().await, "once a day has passed");
    }
    sat.run("UPDATE right_answers SET due_at = due_at - interval '1 day'")
        .await;
    assert!(sat.count().await);
    assert_eq!(counts(&sat.read(&session).await), [(Some(2), 102, 6)]);
    assert!(!sat.is_due().await, "nobody ended meanwhile");
}

/// Results are released as each candidate ends, and the examination stays open,
/// in which the last of 41 candidates is still writing.
///
/// platform/results-release#Wrong key of a tryout that stays open
/// platform/results-release#Key found right
/// platform/results-release#Corrected version in doubt
#[tokio::test]
async fn a_key_in_doubt_is_told_while_an_examination_is_open_until_staff_find_it_right() {
    let sat = Sat::by(41, paper()).await;
    let session = sat.session(Role::Administrator).await;
    sat.make_due().await;
    assert!(!sat.is_due().await, "staff release its results once closed");
    sat.run("UPDATE examinations SET results_released = 'at_completion'")
        .await;
    sat.run("UPDATE entries SET released_at = now(), released_by = 'assessment_platform'")
        .await;
    sat.run(
        "UPDATE entry_attempts SET completed_at = NULL, attempt_end = NULL, finalized_at = NULL
         WHERE attempt_id LIKE '%040'",
    )
    .await;

    sat.make_due().await;
    sat.run("UPDATE right_answers SET due_at = now() + interval '1 minute'")
        .await;
    assert!(sat.count().await);
    assert!(sat.is_due().await, "the day has not passed");
    sat.run("UPDATE right_answers SET due_at = now()").await;
    assert!(sat.count().await);
    assert_eq!(counts(&sat.read(&session).await), COUNTS[..1]);
    assert_eq!(sat.awaited(&session).await, Some(1));
    assert_eq!(sat.is_counting(&session).await, Value::Null, "still open");

    let refused = StatusCode::UNPROCESSABLE_ENTITY;
    assert_eq!(sat.confirm(&session, (4, 1)).await, refused, "not in doubt");
    assert_eq!(sat.confirm(&session, (2, 2)).await, refused);
    assert_eq!(sat.confirm(&session, (2, 1)).await, StatusCode::OK);
    assert_eq!(sat.confirm(&session, (2, 1)).await, StatusCode::OK);
    let recorded = records_of(&sat.instance, "examination.confirm_key").await;
    let of: Vec<_> = recorded.iter().map(|(_, resource)| resource).collect();
    assert_eq!(of.len(), 2, "of the examination and of the question");
    assert!(
        of.iter().any(|of| of.ends_with("/versions/1")),
        "of its version: {of:?}"
    );
    for _ in 0..2 {
        assert_eq!(sat.read(&session).await, json!([]));
        assert_eq!(sat.awaited(&session).await, None);
        sat.make_due().await;
        assert!(sat.count().await);
    }

    sat.keep(|kept| kept.version = Some(2));
    sat.close().await;
    assert!(sat.count().await);
    assert_eq!(sat.is_counting(&session).await, true, "one still writes");
    sat.run("UPDATE entry_attempts SET completed_at = now(), finalized_at = now() WHERE completed_at IS NULL")
        .await;
    assert!(sat.count().await);
    assert_eq!(sat.is_counting(&session).await, false);
    assert_eq!(counts(&sat.read(&session).await), [(Some(2), 41, 3)]);
    assert_eq!(sat.awaited(&session).await, Some(1));
}

/// Staff release the results, and candidates read theirs before, to keep or
/// cancel it. Beside the question whose key is in doubt, none is named before
/// there is a result to release.
///
/// platform/results-release#Wrong key where candidates may cancel a result
#[tokio::test]
async fn a_key_in_doubt_is_told_while_candidates_may_cancel_a_result_that_rests_on_it() {
    let sat = Sat::by(40, paper()).await;
    let session = sat.session(Role::Administrator).await;
    sat.run("UPDATE examinations SET candidates_may_cancel = true")
        .await;

    sat.make_due().await;
    sat.run("UPDATE right_answers SET due_at = now()").await;
    assert!(sat.count().await);

    assert_eq!(counts(&sat.read(&session).await), COUNTS[..1]);
    assert_eq!(sat.awaited(&session).await, Some(1));
    sat.close().await;
    assert!(sat.count().await);
    assert_eq!(counts(&sat.read(&session).await), COUNTS[..3]);
}

/// Those left are too few to say anything of a key.
///
/// platform/results-release#Wrong key for which candidates cancelled
#[tokio::test]
async fn the_answers_of_whoever_cancelled_the_result_count_for_the_keys() {
    let sat = Sat::by(30, paper()).await;
    let session = sat.session(Role::Administrator).await;
    sat.run("UPDATE entry_attempts SET chosen = 'cancelled' WHERE attempt_id LIKE '%00_'")
        .await;

    sat.close().await;
    assert!(sat.count().await);

    let to_check = sat.read(&session).await;
    assert_eq!(counts(&to_check)[0], (Some(2), 30, 2));
    assert_eq!(doubted(&to_check), [true, false, false]);
}

/// Those of the lower places alone answered the first question right, a typed
/// one, and the others alone each of the next; nobody answered the last right.
///
/// platform/results-release#Harder questions for whoever is right
#[tokio::test]
async fn a_typed_question_of_an_engine_is_in_doubt_only_where_nobody_is_right() {
    let typed = |answered| {
        let item = r#"<qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="string">
                        <qti-correct-response><qti-value>Mars</qti-value></qti-correct-response>
                      </qti-response-declaration>
                      <qti-item-body><p>Which? <qti-text-entry-interaction response-identifier="RESPONSE"/></p></qti-item-body>"#;
        asked(item.to_owned(), answered)
    };
    let harder = || {
        asked(choice("A", LETTERS, ""), |place| {
            chose(if place < 20 { "B" } else { "A" }, "A")
        })
    };
    let paper = vec![
        typed(|place| (None, f64::from(u8::from(place < 20)))),
        harder(),
        harder(),
        typed(|_| (None, 0.0)),
    ];
    let sat = Sat::by(40, paper).await;
    let session = sat.session(Role::Administrator).await;
    sat.close().await;
    for (is_adaptive, in_doubt) in [(false, 2), (true, 1)] {
        sat.keep(|kept| kept.is_adaptive = is_adaptive);
        sat.make_due().await;
        assert!(sat.count().await);
        let to_check = sat.read(&session).await;
        assert_eq!(counts(&to_check)[0], (Some(4), 40, 0));
        let doubted = doubted(&to_check).into_iter().filter(|is| *is).count();
        assert_eq!(doubted, in_doubt, "{is_adaptive}");
    }
}

/// A quarter of the candidates chose what the key of each question names, and
/// the others another option, so that whoever is right has the greater share.
///
/// platform/results-release#Key of another paper
/// platform/results-release#Hard test
#[tokio::test]
async fn a_key_that_most_answers_speak_against_is_said_to_be_perhaps_of_another_paper() {
    let of_another = || {
        asked(choice("B", LETTERS, ""), |place| {
            chose(if place % 4 == 0 { "B" } else { "C" }, "B")
        })
    };
    let sat = Sat::by(40, Vec::new()).await;
    let session = sat.session(Role::Administrator).await;
    sat.close().await;
    for (questions, wrong, is_said) in [
        (9, 9, false),
        (12, 9, false),
        (12, 10, true),
        (12, 12, true),
    ] {
        let right = || asked(choice("C", LETTERS, ""), |_| chose("C", "C"));
        let paper = (0..questions).map(|place| if place < wrong { of_another() } else { right() });
        sat.keep(|kept| kept.asked = paper.collect());
        sat.make_due().await;
        assert!(sat.count().await);
        let counted = sat.counted(&session).await;
        assert_eq!(doubted(&counted["keys_to_check"]), [false; 3]);
        assert_eq!(
            counted["wrong_options_lead"], is_said,
            "{wrong} of {questions}"
        );
    }
    sat.make_due().await;
    assert_eq!(sat.counted(&session).await["wrong_options_lead"], false);
}

/// An author corrected the key, and no rescoring has taken that over.
///
/// platform/results-release#Key corrected before the rescoring
#[tokio::test]
async fn a_key_that_was_corrected_is_not_found_right_until_a_rescoring() {
    let sat = Sat::by(40, paper()).await;
    let session = sat.session(Role::Administrator).await;
    sat.close().await;
    assert!(sat.count().await);
    let corrected = |to_check: &Value| -> Vec<bool> {
        let questions = to_check.as_array().expect("a list").iter();
        questions
            .map(|question| question["corrected"] == true)
            .collect()
    };
    sat.keep(|kept| kept.corrected = Some((4, false)));
    assert_eq!(
        corrected(&sat.read(&session).await),
        [false; 3],
        "not in doubt"
    );

    sat.keep(|kept| kept.corrected = Some((2, false)));
    assert_eq!(corrected(&sat.read(&session).await), [true, false, false]);
    let refused = StatusCode::UNPROCESSABLE_ENTITY;
    assert_eq!(sat.confirm(&session, (2, 1)).await, refused);
    assert_eq!(sat.awaited(&session).await, Some(1));

    sat.run("UPDATE entries SET released_at = now(), released_by = 'assessment_platform'")
        .await;
    let counted = sat.counted(&session).await;
    assert_eq!(corrected(&counted["keys_to_check"]), [true]);
    assert_eq!(
        counted["corrected_content"],
        Value::Null,
        "nothing to release"
    );
    sat.keep(|kept| kept.corrected = None);
    assert_eq!(sat.confirm(&session, (2, 1)).await, StatusCode::OK);
}

/// platform/rescoring#Wrong key put back by an older package
#[tokio::test]
async fn a_key_in_doubt_is_found_right_though_the_one_before_it_was_put_back() {
    let sat = Sat::by(40, paper()).await;
    let session = sat.session(Role::Administrator).await;
    sat.close().await;
    assert!(sat.count().await);
    sat.keep(|kept| kept.corrected = Some((2, true)));
    assert_eq!(sat.read(&session).await[0]["corrected"], false);
    assert_eq!(sat.confirm(&session, (2, 1)).await, StatusCode::OK);
}

/// platform/results-release#Next question in the place of one found right
#[tokio::test]
async fn a_key_found_right_before_the_release_makes_place_for_the_next() {
    let sat = Sat::by(40, paper()).await;
    let session = sat.session(Role::Administrator).await;
    sat.close().await;
    assert!(sat.count().await);
    assert_eq!(sat.awaited(&session).await, Some(1));

    assert_eq!(sat.confirm(&session, (2, 1)).await, StatusCode::OK);

    let next = [COUNTS[1], COUNTS[2], (Some(1), 40, 36)];
    assert_eq!(counts(&sat.read(&session).await), next);
    assert_eq!(sat.awaited(&session).await, Some(0), "a release is awaited");
}

/// platform/results-release#Counted after the delivery is deleted
#[tokio::test]
async fn a_count_ends_once_another_client_has_deleted_the_delivery() {
    let sat = Sat::by(40, paper()).await;
    let session = sat.session(Role::Administrator).await;
    sat.close().await;
    assert!(sat.count().await);
    assert_eq!(sat.awaited(&session).await, Some(1));

    sat.keep(|kept| kept.is_deleted = true);
    assert_eq!(sat.confirm(&session, (2, 1)).await, StatusCode::OK);
    assert_eq!(sat.awaited(&session).await, Some(0));

    sat.make_due().await;
    assert!(sat.count().await);
    assert!(!sat.is_due().await, "no answer is left to count");
    assert_eq!(sat.is_counting(&session).await, false);
    assert_eq!(sat.read(&session).await, json!([]));
}
