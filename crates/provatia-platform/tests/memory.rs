//! The memory that an instance takes for the files staff send it, for the
//! results it sends them, and for the cohort scores it computes, counted by
//! the allocator of this process, which therefore runs one test. The client
//! and the stand-in kernel run in the process too, and count with it.

use std::collections::HashMap;
use std::future;
use std::io::Cursor;

use axum::Router;
use axum::body::Bytes;
use axum::extract::Query;
use axum::routing::{MethodRouter, get, post};
use image::{ImageBuffer, ImageFormat, Rgba};
use peak_alloc::PeakAlloc;
use provatia_platform::access::Role;
use provatia_platform::cohort_scoring;
use provatia_platform::id::ExaminationId;
use provatia_service_testing::LocalServer;
use reqwest::header::CONTENT_TYPE;
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};
use uuid::Uuid;

use crate::instance::results::{final_results, kernel_with_results};
use crate::instance::{Instance, SendChecked};

#[path = "instance/mod.rs"]
#[expect(dead_code, unused_imports, reason = "this test uses a part of them")]
mod instance;

#[global_allocator]
static ALLOCATOR: PeakAlloc = PeakAlloc;

const MIB: usize = 1024 * 1024;

/// The bytes of the longest file of candidate records an import takes.
const MAX_FILE_BYTES: usize = 2 * MIB;

/// A file of candidate records of `rows` rows, each in the groups `groups`
/// gives, within [`MAX_FILE_BYTES`].
fn file(rows: usize, groups: impl Fn(usize) -> String) -> String {
    let file: String = std::iter::once("reference,name,groups\n".to_owned())
        .chain((0..rows).map(|row| format!("R{row},Ani,{}\n", groups(row))))
        .collect();
    assert!(file.len() <= MAX_FILE_BYTES, "{} bytes", file.len());
    file
}

/// `count` names of `width` letters, all different, separated by `;`.
fn distinct_names(count: usize, width: u32) -> String {
    const LETTERS: usize = 58;
    (0..count)
        .map(|place| {
            (0..width)
                .map(|digit| {
                    let letter = place / LETTERS.pow(digit) % LETTERS;
                    char::from(b'A' + u8::try_from(letter).expect("a letter"))
                })
                .collect::<String>()
        })
        .collect::<Vec<_>>()
        .join(";")
}

/// One after the other, since the allocator counts the whole process.
#[tokio::test(flavor = "multi_thread")]
async fn what_staff_send_export_and_have_computed_takes_no_more_memory_than_stated() {
    imports_of_candidate_records().await;
    pictures_of_questions().await;
    results_as_qti_documents().await;
    results_as_a_table().await;
    reports_in_one_document().await;
    cohort_scores().await;
}

/// An import within the bounds of a file, of the most groups or the most
/// memberships, and one past them, of 400,000 groups or 580,000
/// memberships, which took 387 MiB and 201 MiB unbounded.
///
/// platform/candidates#Groups beyond the bounds of a file
async fn imports_of_candidate_records() {
    let instance = Instance::start("http://kernel.invalid").await;
    let organization = instance.database.store_organization("Northfield").await;
    let session = instance
        .staff_session(organization, "rina@example.org", &[Role::Administrator])
        .await;
    for (shape, text, status, most) in [
        (
            "the most groups",
            file(1, |_| distinct_names(1_000, 2)),
            StatusCode::OK,
            11 * MIB,
        ),
        (
            "the most memberships",
            file(10_000, |row| {
                distinct_names(10, 2).replace('A', &(row % 10).to_string())
            }),
            StatusCode::OK,
            40 * MIB,
        ),
        (
            "distinct groups",
            file(1, |_| distinct_names(400_000, 4)),
            StatusCode::UNPROCESSABLE_ENTITY,
            8 * MIB,
        ),
        (
            "memberships",
            file(10_000, |_| distinct_names(58, 1)),
            StatusCode::UNPROCESSABLE_ENTITY,
            8 * MIB,
        ),
    ] {
        let peak = peak_of(async {
            let answer = instance
                .with_session(Method::POST, "/v1/candidate-records/import", &session)
                .header(CONTENT_TYPE, "text/csv; charset=utf-8")
                .body(text)
                .send_checked()
                .await;
            assert_eq!(answer.status(), status, "{shape}: {}", answer.text());
        })
        .await;
        assert!(peak < most, "{shape} took {} KiB", peak / 1024);
    }
}

/// Three pictures at once, each of the most that one may take, of which an
/// instance makes one at a time. The kernel, which is asked for a root once a
/// copy is made, answers none.
async fn pictures_of_questions() {
    let instance = Instance::start("http://kernel.invalid").await;
    let secret = format!("pvk_ten_01m92pkxq2ebc9va3d6mefk9v4_{}", "0f".repeat(32));
    let organization = instance
        .database
        .bind_organization("Southfield", &secret)
        .await;
    let session = instance
        .staff_session(organization, "wayan@example.org", &[Role::Author])
        .await;
    let mut picture = Cursor::new(Vec::new());
    ImageBuffer::from_pixel(3546, 3546, Rgba([40_000_u16, 9, 9, 9]))
        .write_to(&mut picture, ImageFormat::Png)
        .expect("a PNG");
    let picture = picture.into_inner();
    let store = async || {
        let answer = instance
            .with_session(Method::POST, "/v1/question-files", &session)
            .header(CONTENT_TYPE, "application/octet-stream")
            .body(picture.clone())
            .send_checked()
            .await;
        assert_eq!(answer.status(), StatusCode::SERVICE_UNAVAILABLE);
        assert!(
            answer.text().contains("kernel_unavailable"),
            "{}",
            answer.text()
        );
    };
    let peak = peak_of(async { tokio::join!(store(), store(), store()) }).await;
    assert!(
        peak > 96 * MIB,
        "the pictures were made: {} MiB",
        peak / MIB
    );
    assert!(peak < 160 * MIB, "three pictures took {} MiB", peak / MIB);
}

/// The archive of the documents of 100 attempts and of 1,000, each of an
/// answer of 20 kB that no compression shortens much, sent to a client that
/// keeps none of it.
async fn results_as_qti_documents() {
    let mut state = 1_u32;
    let answer: String = (0..20_000)
        .map(|_| {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            char::from(b'0' + u8::try_from((state >> 24) % 75).expect("a letter"))
        })
        .filter(|letter| *letter != '\\')
        .collect();
    let result = json!({
        "attempt": "att_01m92px12qfcma3avvey6jgs5a", "delivery": "dlv_1", "status": "final",
        "scored_test_version": 1, "revision": 1, "reason": "completion",
        "revised_at": "2027-01-11T09:41:07Z",
        "completed_at": "2027-01-11T09:41:07Z", "test_outcomes": {},
        "items": [{
            "key": "ESSAY", "item": "itm_01m92px12qfcma3avvey6jgs5a", "delivered_version": 1,
            "scored_version": 1, "outcomes": {}, "awaiting_scores": [], "unsettled_outcomes": [],
            "template_values": {}, "num_attempts": 1, "duration": 60.0,
            "responses": { "RESPONSE": { "base": { "string": answer } } },
        }],
    });
    let kernel = kernel_with_results(get(async |query| final_results(query, |_| 4.0)))
        .route("/v1/attempts/{attempt}/result", served(&result));
    let [(few, _), (many, sent)] =
        exports_of(kernel, "results/documents", None, [(1, 100), (2, 1_000)]).await;
    assert!(sent > 10_000 * 1_000, "{sent} bytes");
    assert!(
        many < few + MIB / 2,
        "100 attempts took {} KiB, and 1,000 took {} KiB",
        few / 1024,
        many / 1024
    );
}

/// The table of the results of 100 attempts and of 10,000.
///
/// platform/results#Export of a large examination
async fn results_as_a_table() {
    let kernel = kernel_with_results(get(async |query| final_results(query, |_| 4.0)));
    let [(few, _), (many, sent)] =
        exports_of(kernel, "results/export", None, [(3, 100), (4, 10_000)]).await;
    assert!(sent > 50 * 10_000, "{sent} bytes");
    assert!(
        many < few + MIB,
        "100 attempts took {} KiB, and 10,000 took {} KiB",
        few / 1024,
        many / 1024
    );
}

/// The document of the score reports of 10 attempts and of 110, which are read
/// in two parts, and whose table of objects is written in two.
///
/// platform/score-reports#Reports of a large examination
async fn reports_in_one_document() {
    let asked = json!({ "language": "id", "time_zone": "Asia/Jakarta" });
    let [(few, _), (many, sent)] = exports_of(
        Router::new(),
        "results/reports",
        Some(asked),
        [(5, 10), (6, 110)],
    )
    .await;
    assert!(sent > 20_000 * 110, "{sent} bytes");
    assert!(
        many < few + MIB / 2,
        "10 reports took {} KiB, and 110 took {} KiB",
        few / 1024,
        many / 1024
    );
}

/// The most bytes that the export at `path` below each of two examinations,
/// each given by its number and its attempts, held, sent to a client that
/// keeps none of it, and the bytes it sent, as a client of `kernel`. One that
/// is asked for with a body is `asked` for with a POST.
async fn exports_of(
    kernel: Router,
    path: &str,
    asked: Option<Value>,
    examinations: [(u32, usize); 2],
) -> [(usize, usize); 2] {
    let kernel = LocalServer::start(future::ready(kernel)).await;
    let instance = Instance::start(kernel.url().as_str()).await;
    let organization = instance.database.store_organization("Eastfield").await;
    let session = instance
        .staff_session(organization, "dewi@example.org", &[Role::Administrator])
        .await;
    let mut measured = [(0, 0); 2];
    for ((number, attempts), (peak, sent)) in examinations.into_iter().zip(&mut measured) {
        store_attempts(&instance, number, attempts).await;
        let examination = ExaminationId::from(numbered(number));
        let path = format!("/v1/examinations/{examination}/{path}");
        let request = match &asked {
            None => instance.with_session(Method::GET, &path, &session),
            Some(asked) => {
                instance
                    .database
                    .issue_reports(organization, examination)
                    .await;
                instance
                    .with_session(Method::POST, &path, &session)
                    .json(asked)
            }
        };
        *peak = peak_of(async {
            let mut answer = request.send().await.expect("an answer");
            assert_eq!(answer.status(), StatusCode::OK);
            while let Some(part) = answer.chunk().await.expect("a whole export") {
                *sent += part.len();
            }
        })
        .await;
    }
    measured
}

/// The abilities of 100 attempts and of 1,000, from results of 160 items of
/// four outcomes each, of which one takes a megabyte once it is read.
async fn cohort_scores() {
    let float = |value: f64| json!({ "base": { "float": value } });
    let items: Vec<Value> = (0..160)
        .map(|number| {
            json!({
                "key": format!("Q{number}"), "item": "itm_01m92px12qfcma3avvey6jgs5a",
                "delivered_version": 1, "scored_version": 1,
                "awaiting_scores": [], "unsettled_outcomes": [],
                "outcomes": { "SCORE": float(1.0), "MAXSCORE": float(1.0),
                    "IRT_A": float(1.2), "IRT_B": float(-0.4) },
            })
        })
        .collect();
    let items = Value::from(items).to_string();
    let result = move |attempt: &str| {
        format!(
            r#"{{"attempt":"{attempt}","delivery":"dlv_1","scored_test_version":1,"revision":1,
                "status":"pending_external_scoring","reason":"completion",
                "revised_at":"2027-01-11T09:41:07Z","completed_at":"2027-01-11T09:41:07Z",
                "test_outcomes":{{}},"awaiting_scores":["ABILITY"],"items":{items}}}"#
        )
    };
    let revised = result("att_01m92px12qfcma3avvey6jgs5a");
    let page = async move |Query(asked): Query<HashMap<String, String>>| {
        let results: Vec<String> = asked["attempts"].split(',').map(&result).collect();
        let page = format!(r#"{{"data":[{}],"next_cursor":null}}"#, results.join(","));
        ([(CONTENT_TYPE, "application/json")], page)
    };
    let kernel = kernel_with_results(get(page)).route(
        "/v1/attempts/{attempt}/result/scores",
        post(async move || ([(CONTENT_TYPE, "application/json")], revised)),
    );
    let kernel = LocalServer::start(future::ready(kernel)).await;
    let instance = Instance::start(kernel.url().as_str()).await;
    let organization = instance.database.store_organization("Westfield").await;
    let tenant = (instance.database)
        .tenant(organization, kernel.url().as_str())
        .await;
    let mut measured = [0; 2];
    for ((number, attempts), peak) in [(5, 100), (6, 1_000)].into_iter().zip(&mut measured) {
        store_attempts(&instance, number, attempts).await;
        for statement in [
            "UPDATE examinations SET cohort_scores =
                 '[{\"method\": \"irt_2pl\", \"discrimination\": \"IRT_A\", \"difficulty\": \"IRT_B\",
                    \"mean\": 500, \"standard_deviation\": 100, \"target\": \"ABILITY\"}]'
             WHERE examination_id = $1",
            "INSERT INTO cohort_computations (organization_id, examination_id, due_at)
             SELECT organization_id, examination_id, now() FROM examinations
             WHERE examination_id = $1",
        ] {
            sqlx::query(statement)
                .bind(numbered(number))
                .execute(&instance.database.pool)
                .await
                .expect("a computation is due");
        }
        *peak = peak_of(async {
            cohort_scoring::compute_due(&tenant)
                .await
                .expect("the cohort scores are computed");
        })
        .await;
        let ended: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM cohort_computations
             WHERE examination_id = $1 AND ended_at IS NOT NULL AND refusal IS NULL",
        )
        .bind(numbered(number))
        .fetch_one(&instance.database.pool)
        .await
        .expect("the computation");
        assert_eq!(ended, 1, "{attempts} attempts");
    }
    let [few, many] = measured;
    assert!(
        few < 25 * MIB && many < few + 2 * MIB,
        "100 attempts took {} KiB, and 1,000 took {} KiB",
        few / 1024,
        many / 1024
    );
}

/// Answers each GET with `body`.
fn served(body: &Value) -> MethodRouter {
    let body = Bytes::from(body.to_string());
    get(async move || ([(CONTENT_TYPE, "application/json")], body))
}

/// The identifier that ends in `number`.
fn numbered(number: u32) -> Uuid {
    Uuid::from_u128(number.into())
}

/// Stores the closed examination `number` with `attempts` ranked entries, each
/// of one completed attempt.
async fn store_attempts(instance: &Instance, number: u32, attempts: usize) {
    for statement in [
        "INSERT INTO candidate_records
             (organization_id, candidate_record_id, name, reference, candidate)
         SELECT organization_id, md5($1 || '-' || n)::uuid, 'Candidate ' || n,
                $1 || '-' || n, gen_random_uuid()
         FROM organizations, generate_series(1, $2) AS n",
        "INSERT INTO examinations
             (organization_id, examination_id, title, test_id, test_version, opens_at, closes_at,
              attempt_limit, markers, candidates_read, state, delivery_id, context_values,
              rank)
         SELECT organization_id, lpad($1, 32, '0')::uuid, 'Mars',
                'tst_01m92px12qfcma3avvey6jgs5a', 1, now(), now() + interval '1 hour', 1, 1,
                'score', 'closed', 'dlv_' || $1 || $2, '{}',
                '{\"outcomes\": [\"SCORE\"], \"shown_to_candidates\": false,
                  \"cut\": {\"places\": 1, \"multiple\": 1, \"label\": \"1\"}}'
         FROM organizations",
        "INSERT INTO entries
             (organization_id, entry_id, examination_id, candidate_record_id, number, state,
              attempt_id)
         SELECT organization_id, md5($1 || '-' || n)::uuid, lpad($1, 32, '0')::uuid,
                md5($1 || '-' || n)::uuid, n, 'completed',
                'att_' || lpad($1 || '0' || n, 26, '0')
         FROM organizations, generate_series(1, $2) AS n",
        "INSERT INTO entry_attempts
             (organization_id, attempt_id, entry_id, started_at, completed_at)
         SELECT organization_id, 'att_' || lpad($1 || '0' || n, 26, '0'),
                md5($1 || '-' || n)::uuid, now(), now()
         FROM organizations, generate_series(1, $2) AS n",
        "INSERT INTO rankings
             (organization_id, examination_id, ranked, within_cut, computed_at)
         SELECT organization_id, lpad($1, 32, '0')::uuid, $2, 1, now()
         FROM organizations",
        "INSERT INTO entry_ranks
             (organization_id, entry_id, examination_id, attempt_id, rank, within_cut, basis)
         SELECT organization_id, md5($1 || '-' || n)::uuid, lpad($1, 32, '0')::uuid,
                'att_' || lpad($1 || '0' || n, 26, '0'), n, n = 1, '4 false'
         FROM organizations, generate_series(1, $2) AS n",
    ] {
        sqlx::query(statement)
            .bind(number.to_string())
            .bind(i32::try_from(attempts).expect("a count"))
            .execute(&instance.database.pool)
            .await
            .expect("the examination is stored");
    }
}

/// The most bytes that `work` held beside those held before it.
async fn peak_of<T>(work: impl Future<Output = T>) -> usize {
    let before = ALLOCATOR.current_usage();
    ALLOCATOR.reset_peak_usage();
    work.await;
    let peak = ALLOCATOR.peak_usage().saturating_sub(before);
    assert!(peak > 0, "nothing the work held was counted");
    peak
}
