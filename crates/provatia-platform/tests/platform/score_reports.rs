//! The score reports of an examination, or of a room of it, downloaded in one
//! document, which asks nothing of the kernel.

use std::ops::RangeInclusive;

use provatia_platform::access::Role;
use provatia_platform::id::ExaminationId;
use reqwest::{Method, RequestBuilder, StatusCode};
use serde_json::{Value, json};

use crate::instance::document::Read;
use crate::instance::{Answer, Instance, SendChecked};
use crate::support::{KERNEL, audit_trail, published_entries, rank_by_scores};

/// A name in Ol Chiki, the script of Santali.
const IN_OL_CHIKI: &str = "\u{1c65}\u{1c5a}\u{1c71}\u{1c5b}\u{1c5f}\u{1c72}";

/// The request by `session` of the document of the reports of `examination` in
/// Indonesian, of `room` alone where it names one.
fn asked_for(
    instance: &Instance,
    session: &str,
    examination: ExaminationId,
    room: Option<&str>,
) -> RequestBuilder {
    let mut asked = json!({ "language": "id", "time_zone": "Asia/Jakarta" });
    if let Some(room) = room {
        asked["room"] = json!(room);
    }
    instance
        .with_session(
            Method::POST,
            &format!("/v1/examinations/{examination}/results/reports"),
            session,
        )
        .json(&asked)
}

/// The answer to it.
pub(crate) async fn reports_of(
    instance: &Instance,
    session: &str,
    examination: ExaminationId,
    room: Option<&str>,
) -> Answer {
    let asked = asked_for(instance, session, examination, room);
    asked.send_checked().await
}

/// The text of the cells of `page` that head nothing.
fn values(page: &Read) -> Vec<&str> {
    let values = page.elements.iter().filter(|element| element.kind == "TD");
    values.map(|element| element.text.as_str()).collect()
}

/// The lines of the lists of who has no report, the first of `pages`: the
/// entry number, the name, the reference, and the reason of each.
pub(crate) fn listed(pages: &[Read]) -> Vec<[String; 4]> {
    let lists = pages
        .iter()
        .take_while(|page| page.elements[0].text == "Peserta tanpa laporan skor");
    lists
        .flat_map(|page| {
            let heads = page.elements.iter().filter(|element| element.kind == "TH");
            // The examination, and the room where the document is of one.
            let above = heads.count() - 4;
            let cells = values(page).split_off(above);
            let rows = cells.chunks(4).map(|row| {
                let row: [&str; 4] = row.try_into().expect("four cells");
                row.map(str::to_owned)
            });
            rows.collect::<Vec<_>>()
        })
        .collect()
}

/// An examination of 13 entries in the room "Lab 2", but for the entry 11, in
/// "Lab 3": 5, 10, and 11 have a report, 13 one with a name in letters that
/// no font of the documents has, and each other lacks it for a reason of its
/// own; a session of the role `results`; and the access code of the entry 13.
async fn examined() -> (Instance, String, ExaminationId, String) {
    let (instance, organization, examination, mut entries) = published_entries(KERNEL, 13).await;
    let pool = &instance.database.pool;
    let results = instance
        .staff_session(organization, "tuti@example.org", &[Role::Results])
        .await;
    // From here on each stands at its number, less one.
    entries.reverse();
    rank_by_scores(pool, &entries[1..], &[4.0; 12]).await;
    sqlx::query(
        "UPDATE entries SET room = 'Lab 2', released_at = now(),
                            released_by = 'assessment_platform'",
    )
    .execute(pool)
    .await
    .expect("every entry is released");
    sqlx::query(
        "UPDATE candidate_records AS record SET name = $2 FROM entries AS entry
         WHERE entry.candidate_record_id = record.candidate_record_id AND entry.entry_id = $1",
    )
    .bind(entries[12].0.uuid())
    .bind(IN_OL_CHIKI)
    .execute(pool)
    .await
    .expect("a name in Ol Chiki");
    instance
        .database
        .issue_reports(organization, examination)
        .await;
    let without = [2, 3, 4, 6, 7, 8, 9, 12].map(|number: usize| entries[number - 1].0.uuid());
    sqlx::query(
        "UPDATE score_reports SET withdrawn_at = now(), held = NULL, statement = NULL,
                                  report_key_id = NULL
         WHERE entry_id = ANY($1)",
    )
    .bind(&without[..])
    .execute(pool)
    .await
    .expect("eight reports are withdrawn");
    for (number, change) in [
        (
            2,
            "UPDATE entries SET state = 'withdrawn' WHERE entry_id = $1",
        ),
        (
            3,
            "UPDATE entry_attempts SET completed_at = NULL, finalized_at = NULL WHERE entry_id = $1",
        ),
        (
            4,
            "INSERT INTO interventions
                 (organization_id, intervention_id, entry_id, attempt_id, kind, actor, actor_id,
                  stated_reason, kernel_key, asked_at)
             SELECT organization_id, entry_id, entry_id, attempt_id, 'termination', 'staff_member',
                    entry_id, 'A second telephone', 'key', now()
             FROM entry_attempts WHERE entry_id = $1",
        ),
        (
            6,
            "UPDATE entry_attempts SET chosen = 'cancelled' WHERE entry_id = $1",
        ),
        (
            7,
            "UPDATE entry_attempts SET finalized_at = NULL WHERE entry_id = $1",
        ),
        (
            8,
            "UPDATE entries SET released_at = NULL, released_by = NULL WHERE entry_id = $1",
        ),
        (
            9,
            "INSERT INTO due_reports (organization_id, entry_id)
             SELECT organization_id, entry_id FROM entries WHERE entry_id = $1",
        ),
        (11, "UPDATE entries SET room = 'Lab 3' WHERE entry_id = $1"),
    ] {
        sqlx::query(change)
            .bind(entries[number - 1].0.uuid())
            .execute(pool)
            .await
            .unwrap_or_else(|error| panic!("{number}: {error}"));
    }
    (instance, results, examination, entries.remove(12).1)
}

/// The entry numbers of the reports among `pages`, in their order.
fn numbers(pages: &[Read]) -> Vec<&str> {
    let reports = pages
        .iter()
        .filter(|page| page.elements[0].text == "Laporan skor");
    reports
        .map(|page| {
            let mut texts = page.elements.iter().map(|element| element.text.as_str());
            texts.find(|text| *text == "Nomor ujian").and(texts.next())
        })
        .map(|number| number.expect("the entry number"))
        .collect()
}

/// platform/score-reports#Candidates who have none
#[tokio::test]
async fn each_entry_has_its_page_or_a_line_that_says_why_in_the_order_of_the_numbers() {
    let (instance, results, examination, _) = examined().await;

    let answer = reports_of(&instance, &results, examination, None).await;

    assert_eq!(answer.status(), StatusCode::OK, "{}", answer.text());
    assert_eq!(answer.headers()["content-type"], "application/pdf");
    let pages = Read::each(answer.body());
    assert_eq!(
        listed(&pages),
        [
            ["1", "Budi Santoso", "2027-0054", "Tidak mengerjakan"],
            ["2", "Budi Santoso", "2027-0053", "Dikeluarkan"],
            ["3", "Budi Santoso", "2027-0052", "Masih mengerjakan"],
            [
                "4",
                "Budi Santoso",
                "2027-0051",
                "Dihentikan karena pelanggaran"
            ],
            ["6", "Budi Santoso", "2027-0049", "Dibatalkan oleh peserta"],
            ["7", "Budi Santoso", "2027-0048", "Belum final"],
            ["8", "Budi Santoso", "2027-0047", "Belum dirilis"],
            ["9", "Budi Santoso", "2027-0046", "Belum diterbitkan"],
            ["12", "Budi Santoso", "2027-0043", "Tidak ada skornya"],
            ["13", "–", "2027-0042", "Ada huruf yang tidak bisa dicetak"],
        ]
    );
    assert_eq!(numbers(&pages), ["5", "10", "11"]);
    assert_eq!(pages.len(), 4);
}

/// platform/score-reports#Cohort score that counts no more
#[tokio::test]
async fn a_released_entry_whose_cohort_score_is_awaited_is_listed_as_not_final() {
    let (instance, results, examination, _) = examined().await;
    sqlx::query(
        r#"UPDATE examinations SET cohort_scores = '[{"method": "standardised",
             "source": "SCORE", "mean": 500, "standard_deviation": 100, "target": "PU_STD"}]'"#,
    )
    .execute(&instance.database.pool)
    .await
    .expect("a cohort score nothing has computed");

    let answer = reports_of(&instance, &results, examination, None).await;

    let of_the_ninth = ["9", "Budi Santoso", "2027-0046", "Belum final"];
    assert!(listed(&Read::each(answer.body())).contains(&of_the_ninth.map(str::to_owned)));
}

/// platform/score-reports#Name in letters that no font has
#[tokio::test]
async fn a_report_in_letters_that_no_font_has_is_refused_by_their_name() {
    let (instance, results, _, code) = examined().await;
    let number: String =
        sqlx::query_scalar("SELECT report_number FROM score_reports WHERE held ->> 'name' = $1")
            .bind(IN_OL_CHIKI)
            .fetch_one(&instance.database.pool)
            .await
            .expect("the report");

    // Whoever has no attempt left enters again once the examination is closed.
    sqlx::query("UPDATE examinations SET state = 'closed', closed_at = now()")
        .execute(&instance.database.pool)
        .await
        .expect("the examination is closed");
    let entered: Value = instance.enter(&code).await.json();
    let token = entered["entry_token"].as_str().expect("an entry token");
    let by_staff = format!("/v1/reports/{number}/document");
    let by_candidate = format!("/v1/entry/reports/{number}/document");
    for asked in [
        instance.with_session(Method::POST, &by_staff, &results),
        instance
            .request(Method::POST, &by_candidate)
            .bearer_auth(token),
    ] {
        let asked = asked.json(&json!({ "language": "id", "time_zone": "Asia/Jakarta" }));
        let refused = asked.send_checked().await.json_with(StatusCode::CONFLICT);

        assert_eq!(refused["code"], "report_not_printable");
        let detail = refused["detail"].as_str().expect("a detail");
        assert!(detail.contains('\u{1c5a}'), "{detail}");
    }
}

/// platform/score-reports#Reports of a room printed
#[tokio::test]
async fn the_reports_of_a_room_are_printed_alone_and_each_download_is_recorded() {
    let (instance, results, examination, _) = examined().await;

    let all = reports_of(&instance, &results, examination, None).await;
    let of_room = reports_of(&instance, &results, examination, Some("Lab 3")).await;

    assert_eq!(all.status(), StatusCode::OK, "{}", all.text());
    let pages = Read::each(of_room.body());
    assert_eq!((numbers(&pages), pages.len()), (vec!["11"], 1));
    let trail = audit_trail(&instance).await;
    let exports = trail
        .iter()
        .filter(|(_, action, _)| action == "examination.export_results");
    let examinations: Vec<&str> = exports.map(|(.., of)| of.as_str()).collect();
    let examination = examination.to_string();
    assert_eq!(examinations, [&examination, &examination]);
}

/// platform/score-reports#Reports that are not there
#[tokio::test]
async fn an_examination_without_reports_and_a_room_without_an_entry_have_no_document() {
    let (instance, organization, examination, _) = published_entries(KERNEL, 1).await;
    let results = instance
        .staff_session(organization, "tuti@example.org", &[Role::Results])
        .await;
    instance
        .database
        .issue_reports(organization, examination)
        .await;

    let of_nobody = reports_of(&instance, &results, examination, Some("Lab 9")).await;
    assert_eq!(of_nobody.status(), StatusCode::NOT_FOUND);

    sqlx::query("UPDATE examinations SET score_reports = false")
        .execute(&instance.database.pool)
        .await
        .expect("the examination issues none");
    let of_none = reports_of(&instance, &results, examination, None).await;
    assert_eq!(
        of_none.json_with(StatusCode::CONFLICT)["code"],
        "reports_off"
    );
}

/// Issues to the entry numbered `entry` a report like the one it has for each
/// of `numbers`.
async fn issue_more(instance: &Instance, entry: i32, numbers: RangeInclusive<i32>) {
    sqlx::query(
        "INSERT INTO score_reports (organization_id, report_number, entry_id, attempt_id, held,
                                    statement, report_key_id, issued_at)
         SELECT report.organization_id, upper(left(md5(n::text), 16)), report.entry_id,
                'att_' || n, report.held, report.statement, report.report_key_id,
                report.issued_at
         FROM score_reports AS report
         JOIN entries AS entry USING (organization_id, entry_id), generate_series($1, $2) AS n
         WHERE entry.number = $3",
    )
    .bind(*numbers.start())
    .bind(*numbers.end())
    .bind(entry)
    .execute(&instance.database.pool)
    .await
    .expect("more reports");
}

/// The entries are read 100 at a time, one with two reports in two rows.
#[tokio::test]
async fn an_entry_with_two_reports_leaves_nobody_out_after_the_hundredth() {
    let (instance, organization, examination, entries) = published_entries(KERNEL, 101).await;
    let results = instance
        .staff_session(organization, "tuti@example.org", &[Role::Results])
        .await;
    let first = entries.last().expect("the entry numbered 1").clone();
    rank_by_scores(&instance.database.pool, &[first], &[4.0]).await;
    instance
        .database
        .issue_reports(organization, examination)
        .await;
    issue_more(&instance, 1, 1..=1).await;

    let answer = reports_of(&instance, &results, examination, None).await;

    let pages = Read::each(answer.body());
    assert_eq!(numbers(&pages), ["1", "1"]);
    let listed: Vec<String> = listed(&pages)
        .into_iter()
        .map(|[number, ..]| number)
        .collect();
    let others: Vec<String> = (2..=101).map(|number: i32| number.to_string()).collect();
    assert_eq!(listed, others);
}

/// Two of the entries have them, since as many candidates take minutes to
/// enter. Four stand.
///
/// platform/score-reports#More reports than one document holds
#[tokio::test]
async fn a_document_of_more_reports_than_one_holds_is_refused_before_it_is_begun() {
    let (instance, results, examination, _) = examined().await;

    issue_more(&instance, 5, 1..=9_996).await;
    // Left once it has begun, since its 10,000 pages take minutes to draw.
    let begun = asked_for(&instance, &results, examination, None)
        .send()
        .await;
    assert_eq!(begun.expect("an answer").status(), StatusCode::OK);

    issue_more(&instance, 10, 9_997..=9_997).await;
    let refused = reports_of(&instance, &results, examination, None).await;
    assert_eq!(
        refused.json_with(StatusCode::UNPROCESSABLE_ENTITY)["code"],
        "too_many_reports"
    );
    let of_room = reports_of(&instance, &results, examination, Some("Lab 3")).await;
    assert_eq!(numbers(&Read::each(of_room.body())), ["11"]);
}
