//! Deep linking against a stand-in kernel whose tenant holds a test with an
//! adaptive section and an open delivery of it.

use std::future;
use std::sync::{Arc, Mutex, PoisonError};

use axum::extract::{Path, RawQuery, Request};
use axum::http::{StatusCode, Uri};
use axum::middleware::{self, Next};
use axum::response::IntoResponse;
use axum::routing::get;
use axum::{Json, Router};
use provatia_kernel_testing::answer;
use provatia_lti_tool::id::DeepLinkId;
use provatia_lti_tool_testing::{DeepLinking, Installation, served_delivery};
use provatia_service_testing::{LocalServer, LogCapture, http_client};
use provatia_test_learning_platform::{Browser, DeepLinkingRequest, LaunchRequest, Page, Role};
use reqwest::Url;
use serde_json::{Value, json};
use sqlx::types::Uuid;

use crate::support::{UNUSED_CREDENTIAL, rotate, rotated_ago};

/// An open delivery of the stand-in kernel's tenant.
const DELIVERY: &str = "dlv_01m92q79rwft48nwwxbdjt2j29";
/// Another, of the same test and title.
const RESIT: &str = "dlv_01m92q79rwft48nwwxbdjt2jaa";
/// The test of the stand-in kernel's tenant, which has an adaptive section.
const TEST: &str = "tst_01m92px12yf8qvgv88322cfnjs";

/// The requests a stand-in kernel received, as method and path.
type Requests = Arc<Mutex<Vec<String>>>;

/// A stand-in kernel whose tenant holds [`TEST`], with an adaptive section,
/// and [`DELIVERY`] and [`RESIT`], open, of it, which records each request.
async fn kernel() -> (LocalServer, Requests) {
    kernel_declaring(json!([{ "identifier": "SCORE", "cardinality": "single", "base_type": "float", "maximum": 40.0 }])).await
}

/// A stand-in kernel as [`kernel`] gives, whose test declares `outcomes` in
/// the version that a rescoring of its deliveries put in the place of the one
/// delivered, which declares none.
async fn kernel_declaring(outcomes: Value) -> (LocalServer, Requests) {
    let test = listed_test(TEST, "Placement test", &[]);
    kernel_listing(json!([test]), outcomes).await
}

/// The test `id` with `title` in a list of the kernel, of which `scorers`
/// score an outcome.
fn listed_test(id: &str, title: &str, scorers: &[&str]) -> Value {
    json!({
        "id": id,
        "kind": "test",
        "qti_identifier": "placement",
        "title": title,
        "version": 1,
        "external_scored": scorers,
        "created_at": "2026-12-05T09:00:00.481207Z",
    })
}

/// A stand-in kernel as [`kernel_declaring`] gives, which lists `tests`.
async fn kernel_listing(tests: Value, outcomes: Value) -> (LocalServer, Requests) {
    let requests = Requests::default();
    let recorded = Arc::clone(&requests);
    let record = move |request: Request, next: Next| {
        let recorded = Arc::clone(&recorded);
        async move {
            recorded
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push(format!("{} {}", request.method(), request.uri().path()));
            next.run(request).await
        }
    };
    let mut delivery = served_delivery(DELIVERY);
    delivery["title"] = json!("Placement");
    delivery["scored_test_version"] = json!(2);
    delivery["created_at"] = json!("2026-12-05T09:00:00Z");
    let mut resit = delivery.clone();
    resit["id"] = json!(RESIT);
    resit["review_policy"] = json!("responses");
    resit["created_at"] = json!("2026-12-07T23:30:00Z");
    let listed = json!({ "data": [delivery.clone(), resit] });
    let tests = json!({ "data": tests });
    let app = Router::new()
        .route("/v1/deliveries", get(move || future::ready(Json(listed))))
        .route(
            "/v1/deliveries/{delivery}",
            get(move || future::ready(Json(delivery))),
        )
        .route("/v1/content", get(move || future::ready(Json(tests))))
        .route(
            "/v1/content/{test}/versions/{version}/description",
            get(move |Path((_, version)): Path<(String, u32)>| {
                let outcomes = if version == 2 { outcomes } else { json!([]) };
                future::ready(Json(answer(
                    "ContentDescription",
                    json!({
                        "kind": "test",
                        "title": "Placement test",
                        "outcomes": outcomes,
                        "adaptive_sections": [{ "identifier": "S2", "engine": "https://cat.example/" }],
                    }),
                )))
            }),
        )
        .fallback(|| future::ready(StatusCode::METHOD_NOT_ALLOWED.into_response()))
        .layer(middleware::from_fn(record));
    (LocalServer::start(future::ready(app)).await, requests)
}

/// A tool on the stand-in `kernel` whose learning platform is registered.
async fn tool(kernel: &LocalServer) -> Installation {
    let tool = Installation::start(kernel.url().as_str()).await;
    tool.register_platform(UNUSED_CREDENTIAL).await;
    tool
}

/// The maximum score of the line item of the link deep linking [`DELIVERY`]
/// creates on the learning platform of a tool on `kernel`, if it has one.
async fn line_item_maximum(kernel: &LocalServer) -> Option<f64> {
    let tool = tool(kernel).await;
    let deep_linking = DeepLinking::open(&tool.platform).await;
    let answer = deep_linking
        .choose(&[("delivery", DELIVERY), ("attempt_limit", "")])
        .await;
    let returned = deep_linking.return_response(&answer).await;
    assert_eq!(returned.status, StatusCode::OK, "{}", returned.body);
    let created = tool.platform.created_links();
    let [link] = created.as_slice() else {
        panic!("one link, not {created:?}");
    };
    link.score_maximum
}

/// The deep links `tool` stores.
async fn deep_links(tool: &Installation) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM deep_links")
        .fetch_one(&tool.database.pool)
        .await
        .expect("the deep links")
}

/// Whether the stand-in kernel was asked to create a delivery.
fn created_a_delivery(requests: &Requests) -> bool {
    requests
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .iter()
        .any(|request| request == "POST /v1/deliveries")
}

/// lti/deep-linking#Titles of deliveries and tests
/// lti/deep-linking#Two open deliveries of one title
#[tokio::test]
async fn the_picker_lists_open_deliveries_and_tests_by_title_and_tells_deliveries_apart() {
    let (kernel, _) = kernel().await;
    let tool = tool(&kernel).await;
    let deep_linking = DeepLinking::open(&tool.platform).await;
    let picker = &deep_linking.picker.body;
    let mut choices = Vec::new();
    for (delivery, seen, created) in [
        (DELIVERY, "Nothing", "2026-12-05 09:00"),
        (
            RESIT,
            "The questions and their responses",
            "2026-12-07 23:30",
        ),
    ] {
        choices.push(format!(
            "name=\"delivery\" value=\"{delivery}\" required aria-describedby=\"about-{delivery}\"> \
             <span lang=\"\">Placement</span></label>\n\
             <p class=\"provatia-field-description\" id=\"about-{delivery}\">\
             What a learner sees after an attempt: {seen}. Created: {created} UTC.</p>"
        ));
    }
    for choice in choices {
        assert!(picker.contains(&choice), "{choice}: {picker}");
    }
}

/// lti/deep-linking#Titles of deliveries and tests
/// lti/deep-linking#Two tests of one title
#[tokio::test]
async fn the_picker_says_under_each_of_two_tests_of_one_title_when_it_was_created() {
    let other = "tst_01m92px12zeeaarq4hdhqvqpd5";
    let mut later = listed_test(other, "Placement test", &[]);
    later["created_at"] = json!("2026-12-05T13:07:00Z");
    let tests = json!([later, listed_test(TEST, "Placement test", &[])]);
    let (kernel, _) = kernel_listing(tests, json!([])).await;
    let tool = tool(&kernel).await;
    let picker = DeepLinking::open(&tool.platform).await.picker.body;
    for (test, created) in [(other, "13:07"), (TEST, "09:00")] {
        let choice = format!(
            "name=\"test\" value=\"{test}\" required aria-describedby=\"about-{test}\"> \
             <span lang=\"\">Placement test</span></label>\n\
             <p class=\"provatia-field-description\" id=\"about-{test}\">\
             Created: 2026-12-05 {created} UTC.</p>"
        );
        assert!(picker.contains(&choice), "{choice}: {picker}");
    }
}

/// lti/deep-linking#Title that holds markup
#[tokio::test]
async fn a_title_and_a_search_that_hold_markup_are_shown_as_they_were_written() {
    let markup = "\"><img src=x onerror=alert(1)>";
    let test = listed_test(TEST, markup, &[]);
    let (kernel, _) = kernel_listing(json!([test]), json!([])).await;
    let tool = tool(&kernel).await;
    let mut search = DeepLinking::open(&tool.platform).await.picker.url;
    search.query_pairs_mut().append_pair("title", markup);
    let found = http_client().get(search).send().await.expect("a response");
    let found = found.text().await.expect("a page");
    let written = "&quot;&gt;&lt;img src=x onerror=alert(1)&gt;";
    for shown in [
        format!("<span lang=\"\">{written}</span>"),
        format!("value=\"{written}\""),
    ] {
        assert!(found.contains(&shown), "{shown}: {found}");
    }
    assert!(!found.contains("<img"), "{found}");
}

/// Without the field an instructor could link an assessment, but not limit
/// how often a learner takes it.
#[tokio::test]
async fn an_attempt_limit_can_be_set_for_an_open_delivery_and_for_a_new_one() {
    let (kernel, _) = kernel().await;
    let tool = tool(&kernel).await;
    let deep_linking = DeepLinking::open(&tool.platform).await;
    for chosen in ["delivery", "test"] {
        let form = deep_linking
            .picker
            .body
            .split("</form>")
            .find(|form| form.contains(&format!("name=\"{chosen}\"")))
            .expect("a form of the choice");
        assert!(form.contains("name=\"attempt_limit\""), "{chosen}: {form}");
    }
}

/// The instructor's browser prefers English.
///
/// lti/launches#Picker in the language of the launch
#[tokio::test]
async fn the_picker_and_what_answers_its_choice_are_in_the_language_of_the_launch() {
    let (kernel, _) = kernel().await;
    let tool = tool(&kernel).await;
    let deep_linking = DeepLinking::open_in(&tool.platform, Some("id")).await;
    let refused = deep_linking.choose(&[("delivery", DELIVERY), ("attempt_limit", "0")]);
    let refused = refused.await;
    let linked = deep_linking.choose(&[("delivery", DELIVERY), ("attempt_limit", "")]);
    let linked = linked.await;
    for (page, said) in [
        (&deep_linking.picker, "Asesmen yang masih dibuka"),
        (&refused, "Batas pengerjaan"),
        (&linked, "Kembali ke platform pembelajaran"),
    ] {
        assert!(page.body.contains("<html lang=\"id\">"), "{}", page.body);
        assert!(page.body.contains(said), "{}", page.body);
    }
}

/// A picker's URL whose cursor the kernel does not take, as one cut short in
/// the browser's address, is the request's fault and none of the tool's.
#[tokio::test]
async fn a_picker_asked_for_a_page_the_kernel_refuses_says_so_and_logs_no_error() {
    let list = |RawQuery(query): RawQuery| {
        future::ready(if query.is_some_and(|query| query.contains("cursor=")) {
            (
                StatusCode::UNPROCESSABLE_ENTITY,
                [("content-type", "application/problem+json")],
                r#"{ "type": "about:blank", "title": "Unprocessable Entity", "status": 422,
                     "code": "invalid_request", "detail": "the cursor is none of a page",
                     "errors": [{ "field": "cursor", "detail": "is not a cursor" }] }"#,
            )
        } else {
            (
                StatusCode::OK,
                [("content-type", "application/json")],
                r#"{ "data": [] }"#,
            )
        })
    };
    let kernel = LocalServer::start(future::ready(
        Router::new()
            .route("/v1/deliveries", get(list))
            .route("/v1/content", get(list)),
    ))
    .await;
    let tool = tool(&kernel).await;
    let logs = LogCapture::start();
    let mut url = DeepLinking::open(&tool.platform).await.picker.url;
    url.set_query(Some("deliveries=cut"));
    let response = http_client().get(url).send().await.expect("a response");
    assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);
    let page = response.text().await.expect("a page");
    assert!(page.contains("Open it again"), "{page}");
    let logged = logs.records(|record| record.to_string().contains("the cursor is none of a page"));
    assert_eq!(logged, Vec::<Value>::new());
}

/// What a list of a kernel answers to the request for `uri`: one entry, which
/// `entry` makes of a title that says what the page was asked for, and a
/// second page for its cursor.
fn page_of(uri: &Uri, entry: impl Fn(&str) -> Value) -> Json<Value> {
    let asked = Url::parse("http://kernel.invalid")
        .and_then(|kernel| kernel.join(&uri.to_string()))
        .expect("a URL");
    let given = |name| {
        let mut pairs = asked.query_pairs();
        pairs.find_map(|(key, value)| (key == name).then(|| value.into_owned()))
    };
    let [title, order] = ["title", "order"].map(|name| given(name).unwrap_or_default());
    let (page, next) = match given("cursor") {
        None => ("first", Some("cur_second")),
        Some(_) => ("second", None),
    };
    let entry = entry(&format!("{title}, {order}, {page} page"));
    Json(json!({ "data": [entry], "next_cursor": next }))
}

/// lti/deep-linking#Title on a later page
#[tokio::test]
async fn the_picker_leads_to_the_next_page_of_each_list_that_a_title_finds() {
    let deliveries = |uri: Uri| {
        future::ready(page_of(&uri, |title| {
            let mut delivery = served_delivery(DELIVERY);
            delivery["title"] = json!(title);
            delivery
        }))
    };
    let tests = |uri: Uri| future::ready(page_of(&uri, |title| listed_test(TEST, title, &[])));
    let kernel = LocalServer::start(future::ready(
        Router::new()
            .route("/v1/deliveries", get(deliveries))
            .route("/v1/content", get(tests)),
    ))
    .await;
    let tool = tool(&kernel).await;
    let picker = DeepLinking::open(&tool.platform).await.picker.url;
    let read = async |url: Url| {
        let answer = http_client().get(url).send().await.expect("an answer");
        answer.text().await.expect("a page")
    };
    let mut searched = picker.clone();
    searched.query_pairs_mut().append_pair("title", "algebra");
    let found = read(searched).await;
    let [first, second] =
        ["first", "second"].map(|page| format!("algebra, newest_first, {page} page"));
    assert_eq!(found.matches(&first).count(), 2, "{found}");
    for more in ["\">More assessments</a>", "\">More tests</a>"] {
        let (before, _) = found.split_once(more).expect("a link");
        let (_, link) = before.rsplit_once("href=\"").expect("its address");
        let next = picker.join(&link.replace("&amp;", "&")).expect("a URL");
        let last = read(next).await;
        assert_eq!(last.matches(&second).count(), 1, "{last}");
        assert!(!last.contains(more), "{last}");
    }
}

/// lti/deep-linking#Existing delivery linked by an instructor
#[tokio::test]
async fn an_existing_delivery_with_an_adaptive_section_is_linked_without_creating_one() {
    let (kernel, requests) = kernel().await;
    let tool = tool(&kernel).await;
    let deep_linking = DeepLinking::open(&tool.platform).await;
    let answer = deep_linking
        .choose(&[("delivery", DELIVERY), ("attempt_limit", "")])
        .await;
    assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);
    let returned = deep_linking.return_response(&answer).await;
    assert_eq!(returned.status, StatusCode::OK, "{}", returned.body);
    let created = tool.platform.created_links();
    let [link] = created.as_slice() else {
        panic!("one link, not {created:?}");
    };
    assert_eq!(link.title.as_deref(), Some("Placement"));
    assert!(!created_a_delivery(&requests));
}

/// lti/deep-linking#Test with an essay
#[tokio::test]
async fn a_test_that_a_person_must_mark_stands_in_the_picker_without_a_choice() {
    let essay = "tst_01m92px12zeeaarq4hdhqvqpd5";
    let tests = json!([
        listed_test(essay, "Essay", &["externalMachine", "human"]),
        listed_test(TEST, "Placement test", &["externalMachine"]),
    ]);
    let (kernel, _) = kernel_listing(tests, json!([])).await;
    let tool = tool(&kernel).await;
    for (locale, reason) in [
        ("en", "nobody can mark them here.</p>"),
        ("id", "tidak ada yang bisa menilainya.</p>"),
    ] {
        let deep_linking = DeepLinking::open_in(&tool.platform, Some(locale)).await;
        let picker = &deep_linking.picker.body;
        let (_, tests) = picker.split_once(essay).expect("the essay is listed");
        let (row, tests) = tests.split_once(reason).expect("the reason stands by it");
        for shown in [
            &format!("\" disabled aria-describedby=\"about-{essay}\">"),
            "<span lang=\"\">Essay</span>",
            &format!("<p class=\"provatia-field-description\" id=\"about-{essay}\">"),
        ] {
            assert!(row.contains(shown), "{shown}: {row}");
        }
        let usable = format!("value=\"{TEST}\" required aria-describedby=\"about-{TEST}\">");
        assert!(tests.contains(&usable), "{usable}: {tests}");
    }
}

/// A test that the picker, opened before, still let the instructor choose.
#[tokio::test]
async fn a_chosen_test_that_a_person_must_mark_is_explained_and_creates_nothing() {
    let test = listed_test(TEST, "Placement test", &["human"]);
    let kernel = kernel_listing(json!([test]), json!([])).await;
    assert_refuses_test(kernel, "learners would get no score").await;
}

/// lti/deep-linking#Test with adaptive sections
#[tokio::test]
async fn a_test_with_adaptive_sections_is_explained_and_creates_nothing() {
    assert_refuses_test(kernel().await, "through the API").await;
}

#[tokio::test]
async fn a_test_the_tenant_no_longer_holds_is_refused_as_not_found() {
    let kernel = kernel_listing(json!([]), json!([])).await;
    let (status, _) = refusal_of_test(kernel).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

/// Asserts that a tool on the stand-in `kernel` refuses the choice of
/// [`TEST`] with 422 and a page that says `reason`.
async fn assert_refuses_test(kernel: (LocalServer, Requests), reason: &str) {
    let (status, page) = refusal_of_test(kernel).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{page}");
    assert!(page.contains(reason), "{reason}: {page}");
}

/// The status and the page with which a tool on the stand-in `kernel` refuses
/// the choice of [`TEST`], before which it created nothing.
async fn refusal_of_test((kernel, requests): (LocalServer, Requests)) -> (StatusCode, String) {
    let choice = [
        ("test", TEST),
        ("review_policy", "responses"),
        ("attempt_limit", "1"),
    ];
    let refusal = refusal(&kernel, &choice).await;
    assert!(!created_a_delivery(&requests));
    refusal
}

/// The status and the page with which a tool on the stand-in `kernel` refuses
/// `choice`, which leads back to the picker, and by which it linked nothing.
async fn refusal(kernel: &LocalServer, choice: &[(&str, &str)]) -> (StatusCode, String) {
    let tool = tool(kernel).await;
    let deep_linking = DeepLinking::open(&tool.platform).await;
    let answer = deep_linking.choose(choice).await;
    let way_back = format!("href=\"{}\">Choose again</a>", deep_linking.picker.url);
    assert!(
        answer.body.contains(&way_back),
        "{way_back}: {}",
        answer.body
    );
    assert_eq!(tool.platform.created_links(), []);
    assert_eq!(deep_links(&tool).await, 0);
    (answer.status, answer.body)
}

/// lti/deep-linking#Delivery closed after the picker was opened
#[tokio::test]
async fn a_delivery_closed_since_the_picker_was_opened_is_refused_and_not_linked() {
    let mut closed = served_delivery(DELIVERY);
    closed["state"] = json!("closed");
    let kernel = Router::new()
        .route(
            "/v1/deliveries/{delivery}",
            get(move || future::ready(Json(closed))),
        )
        .fallback(|| future::ready(Json(json!({ "data": [] }))));
    let kernel = LocalServer::start(future::ready(kernel)).await;
    let choice = [("delivery", DELIVERY), ("attempt_limit", "")];
    let (status, page) = refusal(&kernel, &choice).await;
    assert_eq!(status, StatusCode::CONFLICT, "{page}");
    assert!(page.contains("The assessment is closed"), "{page}");
}

/// lti/deep-linking#Learning platform accepting no resource link
#[tokio::test]
async fn a_deep_linking_request_accepting_no_resource_link_is_refused_and_keeps_no_session() {
    let (kernel, _) = kernel().await;
    let tool = tool(&kernel).await;
    let request = DeepLinkingRequest {
        user: "instructor-1".to_owned(),
        role: Role::Instructor,
        locale: None,
        files_only: true,
    };
    let page = Browser::new()
        .open(tool.platform.deep_linking_url(&request))
        .await
        .expect("a page");
    assert_eq!(page.status, StatusCode::BAD_REQUEST, "{}", page.body);
    assert!(
        page.body.contains("accepts no resource link"),
        "{}",
        page.body
    );
    let sessions: i64 = sqlx::query_scalar("SELECT count(*) FROM deep_linking_sessions")
        .fetch_one(&tool.database.pool)
        .await
        .expect("the sessions");
    assert_eq!(sessions, 0);
}

/// lti/launches#Picker of a tenant without tests
#[tokio::test]
async fn an_empty_picker_says_whether_there_is_nothing_or_nothing_matches() {
    let nothing = || future::ready(Json(json!({ "data": [] })));
    let kernel = LocalServer::start(future::ready(
        Router::new()
            .route("/v1/deliveries", get(nothing))
            .route("/v1/content", get(nothing)),
    ))
    .await;
    let tool = tool(&kernel).await;
    let picker = DeepLinking::open(&tool.platform).await.picker;
    let mut searched = picker.url.clone();
    searched.query_pairs_mut().append_pair("title", "algebra");
    let answer = http_client().get(searched).send().await.expect("an answer");
    let found = answer.text().await.expect("a page");
    let said = |page: &str| {
        let texts = [
            "No assessment is open.",
            "There is no test yet.",
            "No title matches.",
        ];
        texts.map(|text| page.matches(text).count())
    };
    assert_eq!(said(&picker.body), [1, 1, 0], "{}", picker.body);
    assert_eq!(said(&found), [0, 0, 2], "{found}");
}

/// lti/deep-linking#Deep linking request of a learner
/// lti/deep-linking#Deep linking request of an institution's student
#[tokio::test]
async fn a_learners_deep_linking_request_is_refused_and_shows_nothing_of_the_tenant() {
    let (kernel, requests) = kernel().await;
    let tool = tool(&kernel).await;
    let before = requests
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .len();
    for role in [Role::Learner, Role::InstitutionLearner] {
        let request = DeepLinkingRequest {
            user: "learner-1".to_owned(),
            role,
            locale: None,
            files_only: false,
        };
        let page = Browser::new()
            .open(tool.platform.deep_linking_url(&request))
            .await
            .expect("a page");
        assert_eq!(page.status, StatusCode::FORBIDDEN, "{role:?} {}", page.body);
        assert!(
            page.body.contains("A learner cannot link an assessment."),
            "{role:?} {}",
            page.body
        );
    }
    let requested = requests.lock().unwrap_or_else(PoisonError::into_inner)[before..].to_vec();
    assert_eq!(requested, Vec::<String>::new());
}

/// lti/deep-linking#Choice cancelled
#[tokio::test]
async fn a_cancelled_choice_returns_a_response_that_links_nothing() {
    let (kernel, _) = kernel().await;
    let tool = tool(&kernel).await;
    let deep_linking = DeepLinking::open(&tool.platform).await;
    assert!(
        deep_linking.picker.body.contains("name=\"cancel\""),
        "{}",
        deep_linking.picker.body
    );
    let answer = deep_linking.choose(&[("cancel", "")]).await;
    assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);
    let returned = deep_linking.return_response(&answer).await;
    assert_eq!(returned.status, StatusCode::OK, "{}", returned.body);
    assert_eq!(tool.platform.created_links(), []);
    assert_eq!(deep_links(&tool).await, 0);
}

/// lti/deep-linking#Test with a declared maximum score
/// lti/deep-linking#Assessment rescored with another maximum
#[tokio::test]
async fn a_link_to_a_test_declaring_a_score_maximum_carries_a_line_item_out_of_it() {
    let (kernel, _) = kernel().await;
    assert_eq!(line_item_maximum(&kernel).await, Some(40.0));
}

/// lti/deep-linking#Test without a declared maximum score
#[tokio::test]
async fn a_link_to_a_test_declaring_no_score_maximum_carries_no_line_item() {
    let (kernel, _) = kernel_declaring(
        json!([{ "identifier": "SCORE", "cardinality": "single", "base_type": "float" }]),
    )
    .await;
    assert_eq!(line_item_maximum(&kernel).await, None);
}

/// lti/deep-linking#Test with a declared maximum of 0
#[tokio::test]
async fn a_link_to_a_test_declaring_a_score_maximum_of_0_carries_no_line_item() {
    let (kernel, _) = kernel_declaring(json!([{ "identifier": "SCORE", "cardinality": "single", "base_type": "float", "maximum": 0.0 }])).await;
    assert_eq!(line_item_maximum(&kernel).await, None);
}

#[tokio::test]
async fn an_attempt_limit_that_is_not_a_whole_number_of_1_or_more_is_refused() {
    let (kernel, requests) = kernel().await;
    let tool = tool(&kernel).await;
    let deep_linking = DeepLinking::open(&tool.platform).await;
    let answer = deep_linking
        .choose(&[("delivery", DELIVERY), ("attempt_limit", "0")])
        .await;
    assert_eq!(answer.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(
        requests
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
            .filter(|request| request.starts_with("GET /v1/deliveries/"))
            .count(),
        0
    );
    assert_eq!(deep_links(&tool).await, 0);
}

/// lti/messages#Message signed after rotation
#[tokio::test]
async fn a_deep_linking_response_signed_2_minutes_after_a_rotation_names_the_new_key() {
    let (kernel, _) = kernel().await;
    let tool = tool(&kernel).await;
    let rotated = rotate(&tool).await;
    rotated_ago(&tool, 2).await;
    let deep_linking = DeepLinking::open(&tool.platform).await;
    let answer = deep_linking
        .choose(&[("delivery", DELIVERY), ("attempt_limit", "")])
        .await;
    let header = jsonwebtoken::decode_header(response_jwt(&answer)).expect("a JSON Web Token");
    assert_eq!(header.kid.as_deref(), Some(rotated.as_str()));
    // The learning platform verifies the response with the published key
    // set, which holds the new key.
    let returned = deep_linking.return_response(&answer).await;
    assert_eq!(returned.status, StatusCode::OK, "{}", returned.body);
}

/// The deep linking response that `answer`, a page posting it to the
/// learning platform, carries.
fn response_jwt(answer: &Page) -> &str {
    answer
        .body
        .split_once("name=\"JWT\" value=\"")
        .and_then(|(_, rest)| rest.split_once('"'))
        .map_or_else(|| panic!("a response on {}", answer.body), |(jwt, _)| jwt)
}

/// The deep link that the resource link of the deep linking response of
/// `answer` names. The learning platform verifies the response's signature;
/// this reads its claims alone.
fn response_deep_link(answer: &Page) -> Value {
    let claims: Value = jsonwebtoken::dangerous::insecure_decode_claims(response_jwt(answer))
        .expect("a JSON Web Token");
    claims["https://purl.imsglobal.org/spec/lti-dl/claim/content_items"][0]["custom"]
        ["provatia_deep_link"]
        .clone()
}

#[tokio::test]
async fn a_choice_the_database_cannot_keep_says_to_try_again() {
    let (kernel, _) = kernel().await;
    let tool = tool(&kernel).await;
    let deep_linking = DeepLinking::open(&tool.platform).await;
    sqlx::query("ALTER TABLE deep_links RENAME TO deep_links_lost")
        .execute(&tool.database.pool)
        .await
        .expect("the table is renamed");
    let answer = deep_linking
        .choose(&[("delivery", DELIVERY), ("attempt_limit", "")])
        .await;
    assert_eq!(answer.status, StatusCode::INTERNAL_SERVER_ERROR);
    assert!(
        answer.body.contains("Try again in a moment."),
        "{}",
        answer.body
    );
}

/// lti/deep-linking#Choice posted twice
#[tokio::test]
async fn a_choice_posted_twice_at_once_makes_one_deep_link() {
    let (kernel, _) = kernel().await;
    let tool = tool(&kernel).await;
    let deep_linking = DeepLinking::open(&tool.platform).await;
    let choice = [("delivery", DELIVERY), ("attempt_limit", "")];
    let (first, second) = tokio::join!(deep_linking.choose(&choice), deep_linking.choose(&choice));
    assert_eq!(first.status, StatusCode::OK, "{}", first.body);
    assert_eq!(second.status, StatusCode::OK, "{}", second.body);
    assert_eq!(response_deep_link(&first), response_deep_link(&second));
    assert_eq!(deep_links(&tool).await, 1);
}

/// lti/deep-linking#Choice after an hour
#[tokio::test]
async fn a_choice_an_hour_after_the_request_is_refused() {
    let (kernel, _) = kernel().await;
    let tool = tool(&kernel).await;
    let deep_linking = DeepLinking::open(&tool.platform).await;
    // The picker's secret is valid for an hour, longer than a test may wait.
    sqlx::query("UPDATE deep_linking_sessions SET created_at = created_at - interval '61 minutes'")
        .execute(&tool.database.pool)
        .await
        .expect("the session is aged");
    let late = deep_linking
        .choose(&[("delivery", DELIVERY), ("attempt_limit", "")])
        .await;
    assert_eq!(late.status, StatusCode::NOT_FOUND, "{}", late.body);
    assert!(
        late.body.contains("This choice has expired"),
        "{}",
        late.body
    );
    assert_eq!(deep_links(&tool).await, 0);
}

/// lti/deep-linking#Choice posted twice
#[tokio::test]
async fn a_choice_posted_again_returns_the_deep_link_of_the_first() {
    let (kernel, _) = kernel().await;
    let tool = tool(&kernel).await;
    let deep_linking = DeepLinking::open(&tool.platform).await;
    let first = deep_linking
        .choose(&[("delivery", DELIVERY), ("attempt_limit", "2")])
        .await;
    assert_eq!(first.status, StatusCode::OK, "{}", first.body);
    let second = deep_linking
        .choose(&[("delivery", DELIVERY), ("attempt_limit", "")])
        .await;
    assert_eq!(second.status, StatusCode::OK, "{}", second.body);
    let returned = deep_linking.return_response(&second).await;
    assert_eq!(returned.status, StatusCode::OK, "{}", returned.body);
    let created = tool.platform.created_links();
    let [link] = created.as_slice() else {
        panic!("one link, not {created:?}");
    };
    let deep_links: Vec<(Uuid, Option<i32>)> =
        sqlx::query_as("SELECT deep_link_id, attempt_limit FROM deep_links")
            .fetch_all(&tool.database.pool)
            .await
            .expect("the deep links");
    let [(id, attempt_limit)] = deep_links.as_slice() else {
        panic!("one deep link, not {deep_links:?}");
    };
    let id = DeepLinkId::from(*id);
    assert_eq!(link.custom["provatia_deep_link"], id.to_string());
    assert_eq!(response_deep_link(&first), json!(id.to_string()));
    assert_eq!(response_deep_link(&second), json!(id.to_string()));
    assert_eq!(*attempt_limit, Some(2));
    let picker = http_client()
        .get(deep_linking.picker.url.clone())
        .send()
        .await
        .expect("a response");
    assert_eq!(picker.status(), StatusCode::NOT_FOUND);
}

/// lti/launches#Link chosen after the backup
#[tokio::test]
async fn a_launch_naming_a_deep_link_the_tool_does_not_hold_says_to_choose_again() {
    let (kernel, requests) = kernel().await;
    let tool = tool(&kernel).await;
    let deep_linking = DeepLinking::open(&tool.platform).await;
    let answer = deep_linking
        .choose(&[("delivery", DELIVERY), ("attempt_limit", "")])
        .await;
    let returned = deep_linking.return_response(&answer).await;
    assert_eq!(returned.status, StatusCode::OK, "{}", returned.body);
    let created = tool.platform.created_links();
    // What a backup taken before the choice leaves out.
    sqlx::query("DELETE FROM deep_links")
        .execute(&tool.database.pool)
        .await
        .expect("the deep link is lost");
    let asked = || {
        requests
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .len()
    };
    let before = asked();
    for role in [Role::Learner, Role::Instructor] {
        let launch = LaunchRequest::of("user-1", &created[0].id, role);
        let page = Browser::new()
            .open(tool.platform.launch_url(&launch))
            .await
            .expect("a page");
        assert_eq!(page.status, StatusCode::NOT_FOUND, "{}", page.body);
        assert!(
            page.body
                .contains("A teacher can choose it again in the learning platform."),
            "{}",
            page.body
        );
    }
    assert_eq!(asked(), before, "no request reaches the kernel");
}
