//! Tests made from templates: the questions and the sets that fill one, the
//! scores their candidates get, the versions they present, and what is
//! refused by its place.

use std::time::Duration;

use provatia_authoring::templates::{AnswerPoints, TEMPLATES};
use provatia_kernel_testing::{IssuedCredential, move_to_item};
use provatia_platform::access::Role;
use provatia_qti::{AssessmentTest, SectionMember, TestPartSection};
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};

use crate::assembled_tests::imported_items;
use crate::changed_questions::change;
use crate::cohort_scores::{PU_STD, cohort_package};
use crate::exchanged_questions::exchange;
use crate::instance::{Answer, Instance, SendChecked};
use crate::kinds_of_question::stored;
use crate::pass_marks::{scored_package, values};
use crate::questions::{create, created, recorded};
use crate::release_at_completion::started;
use crate::support::questions_of_each_kind::question;
use crate::support::{
    PreviewAttempt, Published, SCOPES, end, examination_members, examination_of, import_package,
    open_window, organization_of, publish, respond, respond_to_each, signed_in, within,
};

/// The template of a section whose options give 1 to 5 points, TKP, beside two
/// of one right option.
const CIVIL: &str = "civil-service-basic-competence";

/// The template of sections whose wrong answers take a point away.
const COSTING: &str = "graduate-entry-academic-potential-and-english";

/// The template whose scores are standardised over the cohort, one for each
/// of its seven subtests.
const SEVEN: &str = "university-entry-reasoning-and-literacy";

/// The template of one section, whose score is standardised over the cohort.
const ONE: &str = "upper-secondary-anthropology";

/// The template that has pages of instructions between its subtests.
pub(crate) const WITH_PAGES: &str = "scholarship-scholastic-aptitude";

/// What a request makes a test of from `template`, each of whose sections of
/// questions `item`, which gives a point, fills as often as the section asks
/// for points, or has places.
pub(crate) fn filled(template: &str, item: &str) -> Value {
    filled_by(template, |_| (item, 1.0))
}

/// The same with the question that `fitting` names for what an answer in a
/// section gives, and the points of that question.
fn filled_by<'a>(template: &str, fitting: impl Fn(AnswerPoints) -> (&'a str, f64)) -> Value {
    let template = TEMPLATES
        .iter()
        .find(|held| held.summary.id.as_str() == template);
    let parts = &template.expect("a template of the release").parts;
    let sections = parts.iter().flat_map(|part| &part.sections);
    let sections = sections.filter(|section| section.question_count > 0);
    let sections = sections.map(|section| {
        let (item, points) = fitting(section.answer_points);
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "the templates filled here ask for whole points"
        )]
        let count = match section.places.len() {
            0 => (section.points / points) as usize,
            places => places,
        };
        json!({
            "qti_identifier": section.qti_identifier,
            "questions": vec![json!({ "item": item }); count],
        })
    });
    json!({ "title": "Tryout", "sections": sections.collect::<Vec<_>>() })
}

/// A question of the item bank whose five options give 1 to 5 points, as
/// those about an attitude do.
async fn attitude(instance: &Instance, session: &str) -> String {
    let options = ["A", "B", "C", "D", "E"].iter().zip(1..);
    let options = options.map(|(id, points)| json!({ "id": id, "text": id, "points": points }));
    let stated = json!({ "options": options.collect::<Vec<_>>(), "right": "E" });
    stored_question(instance, session, "attitude", &stated).await
}

/// A question of the item bank whose right option gives 4 points, and whose
/// wrong ones take one away.
async fn costing(instance: &Instance, session: &str) -> String {
    let options = ["A", "B"].map(|id| json!({ "id": id, "text": id }));
    let stated = json!({ "options": options, "right": "A", "points": 4, "wrong_costs": 1 });
    stored_question(instance, session, "costing", &stated).await
}

/// Has the rules of the item at `path` of `package` multiply the point that a
/// right answer gives, so that they do not show what an answer gives.
pub(crate) fn multiply(package: &mut [(String, Vec<u8>)], path: &str) {
    let item = package.iter_mut().find(|(of, _)| of == path);
    let (_, item) = item.expect("the item");
    let document = String::from_utf8(item.clone()).expect("a document");
    let one = r#"<qti-base-value base-type="float">1</qti-base-value>"#;
    assert!(document.contains(one), "{document}");
    let product = format!("<qti-product>{one}</qti-product>");
    *item = document.replace(one, &product).into_bytes();
}

/// The question of one answer that states `answers`, in the item bank under
/// the idempotency key `key`.
async fn stored_question(instance: &Instance, session: &str, key: &str, answers: &Value) -> String {
    let answer = create(instance, session, &question("one_answer", answers), key).await;
    let stored = answer.json_with(StatusCode::CREATED);
    stored["id"].as_str().expect("an identifier").to_owned()
}

/// The questions of the section `section` of `stated`, as [`filled`] states
/// them.
fn questions<'a>(stated: &'a mut Value, section: &str) -> &'a mut Value {
    let sections = stated["sections"].as_array_mut().expect("the sections");
    let mut sections = sections.iter_mut();
    let named = sections.find(|held| held["qti_identifier"] == section);
    &mut named.expect("a section of the template")["questions"]
}

/// The answer to a request with `session` to make the test `stated` from
/// `template`.
async fn ask(instance: &Instance, session: &str, template: &str, stated: &Value) -> Answer {
    let path = format!("/v1/test-templates/{template}/tests");
    instance.post(&path, session, stated).await
}

/// The test `stated` made from `template` with `session`.
pub(crate) async fn made(
    instance: &Instance,
    session: &str,
    template: &str,
    stated: &Value,
) -> Value {
    let answer = ask(instance, session, template, stated).await;
    assert_eq!(answer.status(), StatusCode::CREATED, "{}", answer.text());
    answer.json()
}

/// The keys of the items of the test part `candidate` is in.
async fn keys(candidate: &PreviewAttempt) -> Vec<String> {
    let shown = candidate.item().await;
    let keys = shown["moves"]["items"].as_array().expect("the items");
    let keys = keys.iter().filter_map(Value::as_str);
    keys.map(str::to_owned).collect()
}

/// The question sets of 13, 13, and 14 times `item`, each with instructions
/// that name its passage.
async fn passages(instance: &Instance, session: &str, item: &str) -> Vec<Value> {
    let mut sets = Vec::new();
    for (number, count) in [(1, 13), (2, 13), (3, 14)] {
        let set = json!({
            "title": format!("Passage {number}"),
            "instructions": format!("<p>Read passage {number}.</p>"),
            "items": vec![json!({ "item": item }); count],
        });
        let set = instance
            .post("/v1/question-sets", session, &set)
            .await
            .json_with(StatusCode::CREATED);
        sets.push(json!({ "question_set": set["id"] }));
    }
    sets
}

/// platform/test-templates#Band of a section
/// platform/test-templates#Second task counts twice
/// platform/test-templates#Three passages
#[tokio::test]
async fn a_candidate_gets_the_bands_of_the_reference_simulation_and_reads_each_sets_instructions() {
    let (instance, session, credential) = signed_in(&[Role::Author, Role::Invigilator]).await;
    let items = imported_items(&instance, &session, &scored_package(&[(1, "A")])).await;
    let essay = question("essay", &json!({ "points": 36 }));
    let essay = created(&instance, &session, &essay).await;
    let mut stated = filled("english-for-university", &items[0]);
    *questions(&mut stated, "READING") =
        Value::Array(passages(&instance, &session, &items[0]).await);
    *questions(&mut stated, "WRITING") = json!(vec![json!({ "item": essay["id"] }); 2]);
    let test = made(&instance, &session, "english-for-university", &stated).await;
    let examination = examination_of(&instance, &session, (&test, 1), &open_window()).await;
    let answer = publish(&instance, &session, &examination).await;
    let published =
        Published::conducted((instance, session, credential), examination, &answer).await;
    let (_, token, attempt) = started(&published, 0).await;
    let candidate = PreviewAttempt { attempt, token };

    for key in &keys(&candidate).await[..30] {
        candidate.answer(key, "A").await;
    }
    candidate.moved("end_test_part").await;
    let mut instructions = Vec::new();
    for key in keys(&candidate).await {
        let shown = move_to_item(&candidate.token, &candidate.attempt, &key).await;
        let shown = shown["rubric_blocks"].to_string();
        let mut passages = 1..=3;
        instructions.push(passages.find(|number| shown.contains(&format!("passage {number}."))));
        assert_eq!(shown.matches("Read passage").count(), 1, "{shown}");
    }
    let each = [vec![Some(1); 13], vec![Some(2); 13], vec![Some(3); 14]];
    assert_eq!(instructions, each.concat());
    candidate.moved("end_test_part").await;
    let tasks = keys(&candidate).await;
    for key in &tasks {
        let essay = json!({ "base": { "string": "Iron oxide in its dust." } });
        respond(&candidate.token, &candidate.attempt, key, &essay).await;
    }
    end(&candidate.token, &candidate.attempt).await;
    within(Duration::from_secs(30), async || {
        published.responses().await == 2
    })
    .await;
    let marker = published
        .staff_session("ani@example.org", &[Role::Marker])
        .await;
    for key in &tasks {
        let reserved: Value = published.take_item(&marker, key).await.json();
        let response = reserved["id"].as_str().expect("an identifier");
        let recorded = published
            .mark(&marker, response, &json!({ "SCORE": 24 }))
            .await;
        assert_eq!(
            recorded.status(),
            StatusCode::CREATED,
            "{}",
            recorded.text()
        );
    }

    let administrator = published
        .staff_session("dewi@example.org", &[Role::Administrator])
        .await;
    let outcomes = ["LISTENING_SCALED", "WRITING", "WRITING_SCALED"];
    let attempt = &candidate.attempt;
    let scores = values(&published.instance, &administrator, attempt, &outcomes).await;
    assert_eq!(scores, [json!(7.0), json!(18.0), json!(6.0)]);
}

/// platform/test-templates#Ten gaps in one question
#[tokio::test]
async fn thirty_questions_and_one_of_ten_gaps_give_the_forty_points_of_a_section() {
    let (instance, session, credential) = signed_in(&[Role::Author]).await;
    let items = imported_items(&instance, &session, &scored_package(&[(1, "A")])).await;
    let places = (1..=10).map(|number| format!(r#"<span id="g{number}"/>"#));
    let gaps = (1..=10)
        .map(|number| json!({ "id": format!("g{number}"), "answer": "text", "accepted": ["is"] }));
    let mut ten = question(
        "gaps",
        &json!({ "filled": "typed", "gaps": gaps.collect::<Vec<_>>(), "points_for": "each" }),
    );
    ten["text"] = json!(format!(
        "<p>Mars {} red.</p>",
        places.collect::<Vec<_>>().join(" ")
    ));
    let essay = question("essay", &json!({ "points": 36 }));
    let written = stored(&instance, &session, &[ten, essay]).await;
    let mut stated = filled("english-for-university", &items[0]);
    let reading = questions(&mut stated, "READING")
        .as_array_mut()
        .expect("the questions");
    reading.truncate(30);
    reading.push(json!({ "item": written[0]["id"] }));
    *questions(&mut stated, "WRITING") = json!(vec![json!({ "item": written[1]["id"] }); 2]);

    let test = made(&instance, &session, "english-for-university", &stated).await;

    let candidate = PreviewAttempt::start(&instance, &session, &test, 1).await;
    candidate.moved("end_test_part").await;
    let keys = keys(&candidate).await;
    let (last, ones) = keys.split_last().expect("the questions");
    assert_eq!(ones.len(), 30);
    for key in ones {
        candidate.answer(key, "A").await;
    }
    let typed = (1..=10).map(|number| {
        let response = json!({ "base": { "string": "is" } });
        (format!("g{number}"), response)
    });
    let typed = Value::Object(typed.collect());
    respond_to_each(&candidate.token, &candidate.attempt, last, &typed).await;
    let ended = candidate.ended(&credential).await;
    assert_eq!(ended["READING"]["base"]["float"], 40.0, "{ended}");
}

/// Each section of version `version` of `test`: its identifier, the places of
/// its document, and those that `session` reads as questions of the test.
async fn places(
    (instance, session): (&Instance, &str),
    (test, version): (&str, u32),
) -> Vec<(String, Vec<String>, Vec<String>)> {
    let path = format!("/v1/content/{test}/versions/{version}");
    let document = instance.with_session(Method::GET, &path, session);
    let document = document.send_checked().await;
    let document = AssessmentTest::read(document.text()).expect("the document of the test");
    let listed = instance
        .read(&format!("/v1/tests/{test}/questions"), session)
        .await;
    assert_eq!(listed["version"], version);
    let listed = listed["parts"].as_array().expect("the test parts").iter();
    let listed = listed.flat_map(|part| part["sections"].as_array().expect("the sections"));
    let sections = document.test_parts.iter().flat_map(|part| &part.sections);
    let places = sections.zip(listed).map(|(section, listed)| {
        let TestPartSection::Section(section) = section else {
            panic!("a section of another document");
        };
        assert_eq!(listed["identifier"], section.identifier.as_str());
        let held = section.members.iter().map(|member| match member {
            SectionMember::ItemRef(item) => item.identifier.to_string(),
            _ => panic!("no item stands there"),
        });
        let questions = listed["questions"].as_array().expect("the questions");
        let questions = questions
            .iter()
            .filter_map(|question| question["place"].as_str());
        (
            section.identifier.to_string(),
            held.collect(),
            questions.map(str::to_owned).collect(),
        )
    });
    places.collect()
}

/// Fails unless version `version` of `test`, made from the template
/// [`WITH_PAGES`], holds a page of instructions before its second and its
/// third subtest, which are no questions of it; returns the places of the
/// pages.
async fn pages_between_subtests(bank: (&Instance, &str), test: (&str, u32)) -> [String; 2] {
    let sections = places(bank, test).await;
    let counts = sections
        .iter()
        .map(|(section, held, questions)| (section.as_str(), held.len(), questions.len()));
    assert_eq!(
        counts.collect::<Vec<_>>(),
        [
            ("VERBAL", 23, 23),
            ("PETUNJUK_KUANTITATIF", 1, 0),
            ("KUANTITATIF", 25, 25),
            ("PETUNJUK_MASALAH", 1, 0),
            ("MASALAH", 12, 12),
        ]
    );
    [&sections[1], &sections[3]].map(|(_, held, _)| held[0].clone())
}

/// The pages of instructions in the item bank that `session` reads.
async fn pages(instance: &Instance, session: &str) -> Vec<String> {
    let listed = instance.read("/v1/content?kind=item", session).await;
    let listed = listed["data"].as_array().expect("the items").iter();
    let pages = listed.filter(|item| item["title"] == "Petunjuk (Instructions)");
    let pages = pages.filter_map(|page| page["id"].as_str());
    pages.map(str::to_owned).collect()
}

/// platform/test-templates#Instructions between two subtests
/// platform/test-templates#Tests that share a page
/// platform/item-bank#Page of instructions among the questions
/// platform/item-bank#Place of a page of instructions
#[tokio::test]
async fn tests_of_a_template_hold_one_page_of_instructions_which_no_exchange_replaces() {
    let (instance, session, _) = signed_in(&[Role::Author, Role::Administrator]).await;
    let bank = (&instance, session.as_str());
    let items = imported_items(&instance, &session, &scored_package(&[(1, "A"), (1, "A")])).await;
    let stated = filled(WITH_PAGES, &items[0]);
    let make = || made(&instance, &session, WITH_PAGES, &stated);

    let (first, second) = tokio::join!(make(), make());
    let third = make().await;

    for test in [&first, &second, &third] {
        let test = test["id"].as_str().expect("an identifier");
        pages_between_subtests(bank, (test, 1)).await;
    }
    let pages = pages(&instance, &session).await;
    let [page] = pages.as_slice() else {
        panic!("one page of instructions: {pages:?}");
    };
    let written = ("content.write".to_owned(), format!("{page}/versions/1"));
    assert_eq!(recorded(&instance, &session).await, [written]);
    let events: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM events WHERE type = 'content.versioned' AND resource = $1",
    )
    .bind(page)
    .fetch_one(&instance.database.pool)
    .await
    .expect("the events of the page");
    assert_eq!(events, 1);

    let test = first["id"].as_str().expect("an identifier");
    let [place, _] = pages_between_subtests(bank, (test, 1)).await;
    let questions = json!([{ "place": place, "item": items[1] }]);
    let refused = exchange(&instance, &session, (test, 1), &questions, "page").await;
    let problem: Value = refused.json();
    assert_eq!(refused.status(), StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(problem["errors"][0]["field"], "/questions/0/place");
    let questions = json!([{ "place": "I1", "item": items[1] }]);
    let next = exchange(&instance, &session, (test, 1), &questions, "question").await;
    assert_eq!(next.status(), StatusCode::CREATED, "{}", next.text());
    pages_between_subtests(bank, (test, 2)).await;
}

/// platform/test-templates#Page deleted
#[tokio::test]
async fn each_organization_has_a_page_of_instructions_of_its_own_which_comes_back_once_deleted() {
    let (instance, session, _) = signed_in(&[Role::Author]).await;
    let credential = IssuedCredential::for_new_tenant("Southfield", &SCOPES).await;
    let other = instance
        .database
        .bind_organization("Southfield Examinations Board", &credential.secret)
        .await;
    let other = instance
        .staff_session(other, "wayan@example.org", &[Role::Author])
        .await;
    let mut held = Vec::new();
    for session in [&session, &other] {
        let items = imported_items(&instance, session, &scored_package(&[(1, "A")])).await;
        let stated = filled(WITH_PAGES, &items[0]);
        let test = made(&instance, session, WITH_PAGES, &stated).await;
        let pages = pages(&instance, session).await;
        assert_eq!(pages.len(), 1);
        held.push((stated, test, pages));
    }
    assert_ne!(held[0].2, held[1].2);
    let (stated, test, pages_before) = &held[0];
    let test = test["id"].as_str().expect("an identifier");
    let delete = async |content: &str| {
        let path = format!("/v1/content/{content}");
        let deletion = instance.with_session(Method::DELETE, &path, &session);
        deletion.send_checked().await.status()
    };

    assert_eq!(delete(&pages_before[0]).await, StatusCode::CONFLICT);
    assert_eq!(delete(test).await, StatusCode::NO_CONTENT);
    assert_eq!(delete(&pages_before[0]).await, StatusCode::NO_CONTENT);
    let after = made(&instance, &session, WITH_PAGES, stated).await;

    let after = after["id"].as_str().expect("an identifier");
    pages_between_subtests((&instance, &session), (after, 1)).await;
    let pages_after = pages(&instance, &session).await;
    assert_eq!(pages_after.len(), 1);
    assert_ne!(&pages_after, pages_before);
}

/// Fails unless `answer` refuses `stated`, a test made from a template, for
/// `place` of the questions of the section that `told` names, or of TWK, with
/// a detail that holds `told`.
fn assert_refused_at(answer: &Answer, stated: &Value, place: &str, told: &str) {
    assert_eq!(
        answer.status(),
        StatusCode::UNPROCESSABLE_ENTITY,
        "{}",
        answer.text()
    );
    let problem: Value = answer.json();
    let errors = problem["errors"].as_array().expect("the invalid fields");
    let [error] = errors.as_slice() else {
        panic!("one field is refused: {problem}");
    };
    let refused = ["TKP", "VERBAL", "WRITING"].into_iter();
    let refused = refused.fold("TWK", |named, section| {
        if told.contains(section) {
            section
        } else {
            named
        }
    });
    let sections = stated["sections"].as_array().expect("the sections");
    let section = sections
        .iter()
        .position(|section| section["qti_identifier"] == refused)
        .expect("the section");
    let field = format!("/sections/{section}/questions{place}");
    assert_eq!(error["field"], field, "{problem}");
    let detail = error["detail"].as_str().expect("a detail");
    assert!(detail.contains(told), "{detail}");
}

/// platform/test-templates#Question missing
/// platform/test-templates#Question of other points
/// platform/test-templates#Attitude asked with one right option
/// platform/test-templates#Wrong answer that costs nothing
/// platform/test-templates#Cost in a section without one
#[tokio::test]
async fn what_does_not_give_the_points_asked_for_is_refused_by_its_place() {
    let (instance, session, _) = signed_in(&[Role::Author]).await;
    let package = scored_package(&[(1, "A"), (2, "A"), (5, "A"), (4, "A"), (36, "A")]);
    let items = imported_items(&instance, &session, &package).await;
    let planets = provatia_service_testing::content::files();
    let planets = imported_items(&instance, &session, &planets).await;
    let attitude = attitude(&instance, &session).await;
    let costing = costing(&instance, &session).await;
    let set_with = async |second: &str| {
        let set = json!({ "title": "Ratios", "items": [{ "item": items[0] }, { "item": second }] });
        let set = instance.post("/v1/question-sets", &session, &set).await;
        set.json_with(StatusCode::CREATED)
    };
    let set = set_with(&planets[0]).await;
    let set_that_costs = set_with(&costing).await;
    let tests = async || instance.read("/v1/content?kind=test", &session).await["data"].clone();
    let before = tests().await;
    let fitting = |asks: AnswerPoints| match asks.least {
        1.0.. => (attitude.as_str(), 5.0),
        ..0.0 => (costing.as_str(), 4.0),
        _ => match asks.most {
            36.0 => (items[4].as_str(), 36.0),
            5.0 => (items[2].as_str(), 5.0),
            _ => (items[0].as_str(), 1.0),
        },
    };
    // `stated` for the first section, TWK.
    let with_first = |stated: Vec<Value>| {
        let mut request = filled_by(CIVIL, fitting);
        *questions(&mut request, "TWK") = Value::Array(stated);
        (CIVIL, request)
    };
    // `item` as the second or the third question of a section.
    let with = |template, section: &str, place: usize, item: &str| {
        let mut request = filled_by(template, fitting);
        questions(&mut request, section)[place] = json!({ "item": item });
        (template, request)
    };

    for ((template, stated), place, told) in [
        (
            with_first(vec![json!({ "item": items[2] }); 29]),
            "",
            "the 150 points that TWK asks for, and gives 145",
        ),
        (
            with_first(vec![json!({ "item": planets[0] })]),
            "/0",
            "must declare the maximum of its score",
        ),
        (
            with_first(vec![json!({ "question_set": set["id"] })]),
            "/0",
            "its /items/1 declares none",
        ),
        (
            with_first(vec![
                json!({ "item": items[2] }),
                json!({ "item": items[2], "version": 2 }),
            ]),
            "/1",
            "",
        ),
        (
            with("english-for-university", "WRITING", 1, &items[1]),
            "/1",
            "36 points, as place 2 of WRITING asks, and gives 2",
        ),
        (
            with(CIVIL, "TKP", 1, &items[2]),
            "/1",
            "1 to 5 points for one answer, as TKP asks, and gives 0 to 5 points",
        ),
        (
            with(COSTING, "VERBAL", 1, &items[3]),
            "/1",
            "-1 to 4 points for one answer, as VERBAL asks, and gives 0 to 4 points",
        ),
        (
            with_first(vec![json!({ "question_set": set_that_costs["id"] })]),
            "/0",
            "as TWK asks, and its /items/1 gives -1 to 4 points",
        ),
    ] {
        let answer = ask(&instance, &session, template, &stated).await;
        assert_refused_at(&answer, &stated, place, told);
    }
    assert_eq!(tests().await, before);
}

/// platform/test-templates#Question whose scoring is not shown
/// platform/item-bank#Options of 1 to 5 points
#[tokio::test]
async fn questions_that_score_as_the_sections_do_fill_them_and_one_that_shows_nothing_does() {
    let (instance, session, _) = signed_in(&[Role::Author]).await;
    let mut package = scored_package(&[(1, "A"), (1, "A")]);
    multiply(&mut package, "items/q1.xml");
    let items = imported_items(&instance, &session, &package).await;
    let attitude = attitude(&instance, &session).await;
    let costing = costing(&instance, &session).await;
    let fitting = |asks: AnswerPoints| match asks.least {
        1.0.. => (attitude.as_str(), 5.0),
        ..0.0 => (costing.as_str(), 4.0),
        _ => (items[1].as_str(), 1.0),
    };

    for template in [CIVIL, COSTING] {
        made(&instance, &session, template, &filled_by(template, fitting)).await;
    }

    let set = json!({ "title": "Work", "items": [{ "item": attitude }, { "item": costing }] });
    let set = instance.post("/v1/question-sets", &session, &set).await;
    let set = set.json_with(StatusCode::CREATED);
    let answer_points = async |id: &str| {
        let listed = instance
            .read(&format!("/v1/content?ids={id}"), &session)
            .await;
        listed["data"][0]["answer_points"].clone()
    };
    let options = json!({ "least": 1.0, "most": 5.0 });
    assert_eq!(answer_points(&attitude).await, json!([options]));
    assert_eq!(answer_points(&items[1]).await, Value::Null);
    assert_eq!(
        answer_points(set["id"].as_str().expect("a set")).await,
        json!([options, { "least": -1.0, "most": 4.0 }])
    );
}

/// platform/test-templates#Later version of a question
/// platform/test-templates#Assembly asked for
#[tokio::test]
async fn a_test_keeps_the_version_named_and_its_template_until_deleted_and_has_no_assembly() {
    let (instance, session, _) = signed_in(&[Role::Author]).await;
    let worded = |text: &str| {
        let options = json!([{ "id": "A", "text": "Yes" }, { "id": "B", "text": "No" }]);
        let mut question = question(
            "one_answer",
            &json!({ "options": options, "right": "A", "points": 25 }),
        );
        question["text"] = json!(format!("<p>{text}</p>"));
        question
    };
    let first = created(&instance, &session, &worded("The first.")).await;
    let revise = async |from: u32, text: &str| {
        let version = (&first["id"], from);
        let key = format!("revision-{from}");
        let revised = change(&instance, &session, version, &worded(text), &key).await;
        assert_eq!(revised.status(), StatusCode::CREATED, "{}", revised.text());
    };
    revise(1, "The second.").await;
    let template = ONE;
    let mut stated = filled(template, "");
    *questions(&mut stated, "ANT") = json!([{ "item": first["id"], "version": 2 }]);

    let test = made(&instance, &session, template, &stated).await;
    revise(2, "The third.").await;
    let after = made(&instance, &session, template, &stated).await;

    for test in [&test, &after] {
        let preview = PreviewAttempt::start(&instance, &session, test, 1).await;
        let shown = preview.item().await["markup"].to_string();
        assert!(shown.contains("The second."), "{shown}");
    }
    let id = test["id"].as_str().expect("an identifier");
    let held = instance.read(&format!("/v1/tests/{id}"), &session).await;
    assert_eq!(held["template"], template);
    assert_eq!(held, test);

    let assembly = json!({
        "title": "Tryout",
        "navigation_mode": "linear",
        "parts": [{
            "title": "Tryout",
            "sections": [{ "title": "Tryout", "items": [{ "item": first["id"] }] }],
        }],
    });
    let of_test = |path: &str| format!("/v1/tests/{id}/{path}");
    for refused in [
        instance.get(&of_test("assembly"), &session).await,
        instance
            .post(&of_test("versions"), &session, &assembly)
            .await,
    ] {
        let refused = refused.json_with(StatusCode::CONFLICT);
        assert_eq!(refused["code"], "test_not_assembled");
    }

    // A preview would hold it.
    let other = made(&instance, &session, template, &stated).await;
    let other = other["id"].as_str().expect("an identifier");
    let deleted = instance
        .delete(&format!("/v1/content/{other}"), &session)
        .await;
    assert_eq!(
        deleted.status(),
        StatusCode::NO_CONTENT,
        "{}",
        deleted.text()
    );
    let kept: Vec<String> = sqlx::query_scalar("SELECT test_id FROM template_tests")
        .fetch_all(&instance.database.pool)
        .await
        .expect("the tests made from templates");
    assert_eq!(kept.len(), 2, "{kept:?}");
}

/// platform/test-templates#Seven standardised scores
/// platform/test-templates#Another test for a draft
/// platform/test-templates#Outcome that no cohort score sets any more
/// platform/access#Score that a cohort score of the template sets
#[tokio::test]
async fn a_coordinators_examination_holds_the_cohort_scores_of_its_tests_template_and_is_published()
{
    let (instance, author, _credential) = signed_in(&[Role::Author]).await;
    let organization = organization_of(&instance).await;
    let coordinator = instance
        .staff_session(organization, "dewi@example.org", &[Role::Coordinator])
        .await;
    let items = imported_items(&instance, &author, &scored_package(&[(1, "A")])).await;
    let attitude = attitude(&instance, &author).await;
    let fitting = |asks: AnswerPoints| match asks.least {
        0.0 => (items[0].as_str(), 1.0),
        _ => (attitude.as_str(), 5.0),
    };
    let mut made_of = Vec::new();
    for template in [SEVEN, ONE, CIVIL] {
        let mut stated = filled_by(template, fitting);
        stated["title"] = json!(template);
        made_of.push(made(&instance, &author, template, &stated).await);
    }
    let held = async |examination: &str| {
        let path = format!("/v1/examinations/{examination}");
        let read = instance.with_session(Method::GET, &path, &coordinator);
        read.send_checked().await.json::<Value>()["cohort_scores"].clone()
    };
    let window = open_window();
    let draft = examination_of(&instance, &coordinator, (&made_of[0], 1), &window).await;
    let seven = held(&draft).await;
    let scales = seven.as_array().expect("its cohort scores").iter();
    let scales = scales.map(|score| {
        (
            &score["method"],
            &score["mean"],
            &score["standard_deviation"],
        )
    });
    let scale = (&json!("standardised"), &json!(500.0), &json!(100.0));
    assert_eq!(scales.collect::<Vec<_>>(), [scale; 7]);

    let give = async |test: &Value| {
        let change = json!({ "test": test["id"], "test_version": 1 });
        let path = format!("/v1/examinations/{draft}");
        let changed = instance.patch(&path, &coordinator, &change).await;
        assert_eq!(changed.status(), StatusCode::OK, "{}", changed.text());
        held(&draft).await
    };
    let one = give(&made_of[1]).await;
    assert_eq!(one.as_array().map(Vec::len), Some(1), "{one}");
    assert_eq!(one[0]["target"], "ANT_COHORT");
    assert_eq!(give(&made_of[2]).await, Value::Null);
    assert_eq!(give(&made_of[0]).await, seven);
    let files = cohort_package(PU_STD);
    let imported: Value = import_package(&instance, &author, &files).await.json();
    assert_eq!(give(&imported["content"][0]).await, Value::Null);
    let needed = async |path: String| {
        let needs = &instance.read(&path, &coordinator).await["candidate_needs"]["scores"];
        let scores = needs.as_array().expect("the scores it needs").iter();
        scores
            .map(|score| score["identifier"].clone())
            .collect::<Vec<_>>()
    };
    let of_draft = needed(format!("/v1/examinations/{draft}")).await;
    assert_eq!(of_draft, [json!("PU_STD")]);
    let seven = made_of[0]["id"].as_str().expect("a test");
    assert_eq!(needed(format!("/v1/tests/{seven}")).await, [] as [Value; 0]);

    give(&made_of[0]).await;
    let published = publish(&instance, &coordinator, &draft).await;
    assert_eq!(published.status(), StatusCode::OK, "{}", published.text());
}

/// platform/cohort-scoring#Examination of an imported test
/// platform/test-templates#Released at completion
/// platform/test-templates#Other scores stated
/// platform/test-templates#Scores that staff stated, and another test
#[tokio::test]
async fn an_examination_of_a_template_states_other_cohort_scores_or_none_and_waits_for_all_with_its_own()
 {
    let (instance, session, _credential) = signed_in(&[Role::Author, Role::Administrator]).await;
    let items = imported_items(&instance, &session, &scored_package(&[(1, "A")])).await;
    let test = made(&instance, &session, SEVEN, &filled(SEVEN, &items[0])).await;
    let create = async |given: Value| {
        let mut members = examination_members(&test, &open_window());
        let given = given.as_object().expect("members").clone();
        members.as_object_mut().expect("members").extend(given);
        instance.post("/v1/examinations", &session, &members).await
    };
    let files = scored_package(&[(1, "A")]);
    let imported: Value = import_package(&instance, &session, &files).await.json();
    let imported = &imported["content"][0];
    let given = json!({ "test": imported["id"], "test_version": imported["version"] });
    let of_imported = create(given).await;
    assert_eq!(
        of_imported.status(),
        StatusCode::CREATED,
        "{}",
        of_imported.text()
    );
    assert_eq!(of_imported.json::<Value>()["cohort_scores"], Value::Null);

    let own = create(json!({})).await.json::<Value>();
    let mut others = own["cohort_scores"].clone();
    for score in others.as_array_mut().expect("its cohort scores") {
        score["mean"] = json!(510.0);
    }
    let stated = create(json!({ "cohort_scores": others })).await;
    let stated: Value = stated.json();
    assert_eq!(stated["cohort_scores"], others);
    // The same test again, as with another version of it, leaves them.
    let path = format!("/v1/examinations/{}", stated["id"].as_str().expect("an id"));
    let same = json!({ "test": test["id"], "test_version": 1 });
    let changed = instance.patch(&path, &session, &same).await;
    assert_eq!(changed.json::<Value>()["cohort_scores"], others);
    // Another test takes them with it, and its own test does not bring them.
    let another = made(&instance, &session, ONE, &filled(ONE, &items[0])).await;
    let mut held = Vec::new();
    for given in [&another, &test] {
        let given = json!({ "test": given["id"], "test_version": 1 });
        let changed: Value = instance.patch(&path, &session, &given).await.json();
        held.push(changed["cohort_scores"].clone());
    }
    assert_eq!(held[0].as_array().map(Vec::len), Some(1), "{}", held[0]);
    assert_eq!(held[0][0]["target"], "ANT_COHORT");
    assert_eq!(held[1], own["cohort_scores"]);

    let refused = create(json!({ "results_released": "at_completion" })).await;
    assert_eq!(refused.status(), StatusCode::UNPROCESSABLE_ENTITY);
    let problem: Value = refused.json();
    assert_eq!(
        problem["errors"][0]["field"], "/results_released",
        "{problem}"
    );
}
