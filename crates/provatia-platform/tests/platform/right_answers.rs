//! How often each question of a closed examination was answered right,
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
    /// The place of a question annulled, whose point everyone has.
    annulled: Option<usize>,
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
            Json(description(&content, &kept.asked))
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
    let app = Router::new()
        .route("/v1/deliveries/{delivery}/results", get(results))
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
                "outcomes": { "SCORE": { "base": { "float": score } } },
                "unsettled_outcomes": if asked.is_unsettled { json!(["SCORE"]) } else { json!([]) },
                "responses": responses,
            })
        })
        .collect();
    let annulled: Vec<String> = kept.annulled.map(item).into_iter().collect();
    answer(
        "AttemptResult",
        json!({
            "attempt": attempt, "status": "final", "revised_at": "2027-01-11T09:41:07Z",
            "completed_at": "2027-01-11T09:41:07Z", "items": items, "annulled_items": annulled,
        }),
    )
}

/// The description of `content`, the test or an item of what is `asked`.
fn description(content: &str, asked: &[Asked]) -> Value {
    let mut described = answer("ContentDescription", json!({ "title": "Planets" }));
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

    /// The questions least often answered right, as `session` reads them.
    async fn read(&self, session: &str) -> Value {
        let path = format!("/v1/examinations/{}/release", self.examination);
        let counted = self.instance.get(&path, session).await;
        assert_eq!(counted.status(), StatusCode::OK, "{}", counted.text());
        let counted: Value = counted.json();
        counted["least_right"].clone()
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

/// The numbers of the questions of `least_right`, each with how many opened it
/// and answered it right.
fn counts(least_right: &Value) -> Vec<(Option<u64>, u64, u64)> {
    let questions = least_right.as_array().expect("a list");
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
async fn a_wrong_key_is_the_first_of_the_three_questions_answered_right_least_often() {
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
    let least = sat.read(&session).await;
    assert_eq!(counts(&least), COUNTS);
    assert_eq!(
        least[0]["question"],
        json!({
            "item": item(2), "title": "Question 2",
            "key": { "label": "B", "chosen": 2 },
            "most_chosen_wrong": { "label": "C", "chosen": 30 },
        })
    );

    // Until the last of them is released.
    sat.run("UPDATE entries SET released_at = now(), released_by = 'assessment_platform' WHERE number > 1")
        .await;
    assert_eq!(counts(&sat.read(&session).await), COUNTS);
    sat.run("UPDATE entries SET released_at = now(), released_by = 'assessment_platform'")
        .await;
    assert_eq!(sat.read(&session).await, json!([]));
    // As a rescoring leaves it.
    sat.run("UPDATE right_answers SET due_at = now()").await;
    assert_eq!(sat.is_counting(&session).await, false);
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

    let least = sat.read(&session).await;
    let corrected = [(Some(4), 40, 28), (Some(2), 40, 30), (Some(3), 40, 32)];
    assert_eq!(counts(&least), corrected);
    let question = &least[1]["question"];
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
async fn an_annulled_question_is_none_of_those_answered_right_least_often() {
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

    let least = sat.read(&sat.session(Role::Administrator).await).await;
    assert_eq!(
        counts(&least),
        [(None, 40, 0), (None, 40, 2), (None, 40, 39)]
    );
    let results = sat
        .instance
        .staff_session(sat.organization, "budi@example.org", &[Role::Results])
        .await;
    assert_eq!(sat.read(&results).await, json!([]), "nothing names them");
    assert_eq!(
        least[0]["question"],
        json!({ "item": item(1), "title": "Question 1" })
    );
    let named = |question: &Value| {
        ["key", "most_chosen_wrong"].map(|option| question["question"][option].clone())
    };
    assert_eq!(
        named(&least[1]),
        [
            json!({ "text": "Venus", "chosen": 2 }),
            json!({ "text": "Mars", "chosen": 30 })
        ]
    );
    assert_eq!(
        named(&least[2]),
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
async fn questions_that_say_nothing_of_a_key_are_left_out() {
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
    let least = sat.read(&sat.session(Role::Administrator).await).await;
    // The first question after the one that stands for three is the tenth.
    assert_eq!(counts(&least), [(Some(11), 40, 40)]);
    assert_eq!(
        least[0]["question"]["key"],
        json!({ "label": "A", "chosen": 40 })
    );
    assert_eq!(least[0]["question"]["most_chosen_wrong"], Value::Null);

    let class = Sat::by(25, paper()).await;
    let session = class.session(Role::Administrator).await;
    class.close().await;
    assert_eq!(class.is_counting(&session).await, false);
    class.keep(|kept| kept.read.clear());
    assert!(class.count().await);
    let read = class.kept.lock().expect("what is kept").read.clone();
    assert_eq!(read, [] as [String; 0], "the count asks of no question");
    assert_eq!(class.read(&session).await, json!([]));
}

/// platform/results-release#Role that reads results alone
/// platform/audit#Right options read before a release
#[tokio::test]
async fn a_key_is_told_to_who_reads_content_and_its_reading_recorded() {
    let sat = Sat::by(40, paper()).await;
    sat.close().await;
    assert!(sat.count().await);

    let results = sat.session(Role::Results).await;
    let least = sat.read(&results).await;
    assert_eq!(least[0], json!({ "number": 2, "opened": 40, "right": 2 }));
    assert_eq!(counts(&least), COUNTS);
    assert_eq!(records_of(&sat.instance, "content.read").await, []);

    let administrator = sat
        .instance
        .staff_session(sat.organization, "budi@example.org", &[Role::Administrator])
        .await;
    for _ in 0..2 {
        assert_eq!(counts(&sat.read(&administrator).await), COUNTS);
    }
    let read = records_of(&sat.instance, "content.read").await;
    assert_eq!(read, [("staff_member".to_owned(), TEST.to_owned())]);
}

/// The candidate at the first place, who alone chose C, sat a second attempt,
/// in which they chose A, and another withdrew.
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
    assert_eq!(counts(&sat.read(&session).await), [(Some(1), 40, 40)]);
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
    assert_eq!(sent, [20, 26], "{statements:?}");
}
