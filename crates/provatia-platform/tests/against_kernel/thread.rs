//! Trial: one examination as a customer lives it, read in every place.
#![allow(clippy::all, clippy::pedantic, dead_code, unused)]

use std::collections::{BTreeMap, HashMap, HashSet};
use std::time::{Duration, Instant};

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use provatia_platform::id::EntryId;
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};

use crate::cancelled_results::release_at_close;
use crate::instance::document::Read;
use crate::moves::move_entry;
use crate::release_at_completion::answer;
use crate::rescoring::replacement;
use crate::score_board::board;
use crate::score_reports::look_up;
use crate::support::{
    Published, access_codes, end, erasure_completed, examination_members, open_window, publish,
    taken_attempt, work_due,
};

const ITEMS: usize = 8;
const POINTS: [f64; ITEMS] = [1.0, 2.0, 3.0, 4.0, 1.0, 2.0, 3.0, 4.0];
const A: [f64; ITEMS] = [1.0, 1.5, 0.8, 1.2, 0.9, 1.1, 1.4, 0.7];
const B: [f64; ITEMS] = [-1.0, 0.0, 1.0, 0.5, -0.5, 0.3, 0.8, -1.2];
const PASSING: f64 = 12.0;
const PASSING_STD: f64 = 450.0;
const PLACES: usize = 10;

fn package(key: &[&str; ITEMS]) -> Vec<(String, Vec<u8>)> {
    const QTI: &str = "http://www.imsglobal.org/xsd/imsqtiasi_v3p0";
    let mut files = Vec::new();
    let mut references = String::new();
    let mut resources = String::new();
    let parameter = |identifier: &str, value: f64| {
        format!(r#"<qti-outcome-declaration identifier="{identifier}" cardinality="single" base-type="float"><qti-default-value><qti-value>{value}</qti-value></qti-default-value></qti-outcome-declaration>"#)
    };
    for place in 0..ITEMS {
        let (points, right) = (POINTS[place], key[place]);
        let number = place + 1;
        let item = format!(
            r#"<qti-assessment-item xmlns="{QTI}" identifier="q{number}" title="Question {number}" adaptive="false" time-dependent="false">
  <qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="identifier">
    <qti-correct-response><qti-value>{right}</qti-value></qti-correct-response>
  </qti-response-declaration>
  {}{}
  <qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float" normal-maximum="{points}"/>
  <qti-item-body>
    <qti-choice-interaction response-identifier="RESPONSE" max-choices="1">
      <qti-simple-choice identifier="A">Yes</qti-simple-choice>
      <qti-simple-choice identifier="B">No</qti-simple-choice>
      <qti-simple-choice identifier="C">Perhaps</qti-simple-choice>
    </qti-choice-interaction>
  </qti-item-body>
  <qti-response-processing>
    <qti-response-condition>
      <qti-response-if>
        <qti-match><qti-variable identifier="RESPONSE"/><qti-correct identifier="RESPONSE"/></qti-match>
        <qti-set-outcome-value identifier="SCORE"><qti-base-value base-type="float">{points}</qti-base-value></qti-set-outcome-value>
      </qti-response-if>
    </qti-response-condition>
  </qti-response-processing>
</qti-assessment-item>"#,
            parameter("IRT_A", A[place]),
            parameter("IRT_B", B[place]),
        );
        references.push_str(&format!(
            r#"<qti-assessment-item-ref identifier="I{number}" href="items/q{number}.xml"/>"#
        ));
        resources.push_str(&format!(r#"<resource identifier="item-{number}" type="imsqti_item_xmlv3p0" href="items/q{number}.xml"><file href="items/q{number}.xml"/></resource>"#));
        files.push((format!("items/q{number}.xml"), item.into_bytes()));
    }
    let test = format!(
        r#"<qti-assessment-test xmlns="{QTI}" identifier="thread" title="Tryout">
  <qti-outcome-declaration identifier="SCORE" view="candidate" interpretation="Total" cardinality="single" base-type="float" normal-maximum="20" mastery-value="12"/>
  <qti-outcome-declaration identifier="PU_STD" view="candidate" interpretation="Ability" cardinality="single" base-type="float" normal-maximum="1000" external-scored="externalMachine"/>
  <qti-outcome-declaration identifier="PASS" view="candidate" interpretation="Passed" cardinality="single" base-type="boolean"/>
  <qti-test-part identifier="P" navigation-mode="nonlinear" submission-mode="individual">
    <qti-assessment-section identifier="S" title="Questions" visible="true">{references}</qti-assessment-section>
  </qti-test-part>
  <qti-outcome-processing>
    <qti-set-outcome-value identifier="SCORE"><qti-sum><qti-test-variables variable-identifier="SCORE"/></qti-sum></qti-set-outcome-value>
    <qti-set-outcome-value identifier="PASS"><qti-and>
      <qti-gte><qti-variable identifier="SCORE"/><qti-base-value base-type="float">12</qti-base-value></qti-gte>
      <qti-gte><qti-variable identifier="PU_STD"/><qti-base-value base-type="float">450</qti-base-value></qti-gte>
    </qti-and></qti-set-outcome-value>
  </qti-outcome-processing>
</qti-assessment-test>"#
    );
    files.push(("test.xml".to_owned(), test.into_bytes()));
    files.push(("imsmanifest.xml".to_owned(), format!(
        r#"<manifest xmlns="http://www.imsglobal.org/xsd/qti/qtiv3p0/imscp_v1p1" identifier="thread-package">
  <metadata><schema>QTI Package</schema><schemaversion>3.0.0</schemaversion></metadata>
  <organizations/>
  <resources><resource identifier="test" type="imsqti_test_xmlv3p0" href="test.xml"><file href="test.xml"/></resource>{resources}</resources>
</manifest>"#).into_bytes()));
    files
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Fate {
    /// Has no completed attempt.
    Absent,
    /// Completed, and counts.
    Counts,
    /// Completed, may still choose.
    Open,
    Withdrawn,
    Cancelled,
    Erased,
}

type Triple = [Option<String>; 3];

struct Candidate {
    entry: EntryId,
    code: String,
    reference: String,
    record: String,
    number: i64,
    token: Option<String>,
    attempt: Option<String>,
    choices: [&'static str; ITEMS],
    fate: Fate,
    released: bool,
    /// What it held at the last check that passed.
    held: Option<Triple>,
    /// Whether a value changed since the release.
    corrected: bool,
    /// Report numbers seen issued, in order.
    numbers: Vec<String>,
}

struct Thread {
    published: Published,
    candidates: Vec<Candidate>,
    key: [&'static str; ITEMS],
    annulled: [bool; ITEMS],
    by_staff: bool,
    closed: bool,
    /// Mean and standard deviation of the scale that stands.
    scale: Option<(f64, f64)>,
    /// Those whose own score was computed by a scale of before: none expected.
    findings: Vec<String>,
}

fn number(value: f64) -> String {
    format!("{value}")
}

/// SCORE, PU_STD, and PASS among `outcomes`, each with an identifier and a value.
fn triple(outcomes: &Value) -> Triple {
    ["SCORE", "PU_STD", "PASS"].map(|identifier| {
        outcomes
            .as_array()?
            .iter()
            .find(|outcome| outcome["identifier"] == identifier)
            .and_then(|outcome| plain(&outcome["value"]))
    })
}

fn plain(value: &Value) -> Option<String> {
    let base = value.get("base")?.as_object()?.values().next()?;
    match base {
        Value::Bool(held) => Some(held.to_string()),
        Value::Number(held) => held.as_f64().map(number),
        _ => None,
    }
}

fn cell(text: &str) -> Option<String> {
    if text.is_empty() {
        None
    } else if let Ok(held) = text.parse::<f64>() {
        Some(number(held))
    } else {
        Some(text.to_owned())
    }
}

/// Whether two triples are the same, an ability to 0.011.
fn close_to(one: &Triple, other: &Triple) -> bool {
    one[0] == other[0]
        && one[2] == other[2]
        && match (&one[1], &other[1]) {
            (Some(one), Some(other)) => {
                (one.parse::<f64>().unwrap() - other.parse::<f64>().unwrap()).abs() < 0.0111
            }
            (one, other) => one == other,
        }
}

struct Places {
    staff: HashMap<String, Value>,
    export: HashMap<String, [String; 12]>,
    export_status: StatusCode,
    board: Option<Value>,
    board_status: StatusCode,
}

impl Thread {
    fn right(&self, candidate: &Candidate, item: usize) -> bool {
        candidate.choices[item] == self.key[item]
    }

    fn score(&self, candidate: &Candidate) -> f64 {
        (0..ITEMS)
            .filter(|&item| self.annulled[item] || self.right(candidate, item))
            .map(|item| POINTS[item])
            .sum()
    }

    fn standardise(&self) -> (f64, f64) {
        let scores: Vec<f64> = self
            .candidates
            .iter()
            .filter(|candidate| matches!(candidate.fate, Fate::Counts | Fate::Open))
            .map(|candidate| self.score(candidate))
            .collect();
        let mean = scores.iter().sum::<f64>() / scores.len() as f64;
        let variance =
            scores.iter().map(|score| (score - mean).powi(2)).sum::<f64>() / scores.len() as f64;
        (mean, variance.sqrt())
    }

    fn expected(&self, candidate: &Candidate) -> Triple {
        let score = self.score(candidate);
        let std = if self.by_staff {
            let Some((mean, deviation)) = self.scale else {
                return [Some(number(score)), None, None];
            };
            ((500.0 + 100.0 * (score - mean) / deviation) * 100.0).round() / 100.0
        } else {
            let slope = |theta: f64| -> f64 {
                -theta
                    + (0..ITEMS)
                        .filter(|&item| !self.annulled[item])
                        .map(|item| {
                            let p = 1.0 / (1.0 + (-A[item] * (theta - B[item])).exp());
                            A[item] * (f64::from(u8::from(self.right(candidate, item))) - p)
                        })
                        .sum::<f64>()
            };
            let (mut low, mut high) = (-4.0, 4.0);
            for _ in 0..80 {
                let middle = (low + high) / 2.0;
                if slope(middle) > 0.0 { low = middle } else { high = middle }
            }
            let theta = (low * 10_000.0_f64).round() / 10_000.0;
            ((500.0 + 100.0 * theta) * 100.0).round() / 100.0
        };
        let passes = score >= PASSING && std >= PASSING_STD;
        [Some(number(score)), Some(number(std)), Some(passes.to_string())]
    }

    fn found(&mut self, step: &str, what: String) {
        println!("FINDING [{step}] {what}");
        self.findings.push(format!("[{step}] {what}"));
    }

    async fn places(&self) -> Places {
        let (instance, session) = (&self.published.instance, &self.published.session);
        let path = format!("/v1/examinations/{}/results", self.published.examination);
        let mut staff = HashMap::new();
        let mut page = path.clone();
        loop {
            let listed = instance.read(&page, session).await;
            for entry in listed["data"].as_array().into_iter().flatten() {
                staff.insert(entry["entry"].as_str().unwrap().to_owned(), entry.clone());
            }
            match listed["next_cursor"].as_str() {
                Some(cursor) => page = format!("{path}?cursor={cursor}"),
                None => break,
            }
        }
        let exported = instance.get(&format!("{path}/export"), session).await;
        let export_status = exported.status();
        let export = if export_status == StatusCode::OK {
            exported
                .columns([
                    "reference", "attempt_id", "status", "completed_at", "released_at",
                    "withdrawn", "terminated", "rank", "within_cut", "SCORE", "PU_STD", "PASS",
                ])
                .into_iter()
                .map(|row| (row[0].clone(), row))
                .collect()
        } else {
            HashMap::new()
        };
        let (board_status, shown) = board(instance, &self.published.examination, 1).await;
        Places {
            staff,
            export,
            export_status,
            board: (board_status == StatusCode::OK).then_some(shown),
            board_status,
        }
    }

    /// What the candidate at `position` reads, with the token they hold.
    async fn page(&mut self, position: usize) -> (StatusCode, Value) {
        for _ in 0..2 {
            if self.candidates[position].token.is_none() {
                let code = self.candidates[position].code.clone();
                let entered = self.published.instance.enter(&code).await;
                if entered.status() != StatusCode::CREATED {
                    return (entered.status(), entered.json());
                }
                let entered: Value = entered.json();
                self.candidates[position].token = entered["entry_token"].as_str().map(str::to_owned);
            }
            let token = self.candidates[position].token.clone().unwrap();
            let answer = self
                .published
                .as_candidate(Method::GET, "/v1/entry/results", &token)
                .await;
            if answer.status() == StatusCode::UNAUTHORIZED {
                self.candidates[position].token = None;
                continue;
            }
            return (answer.status(), answer.json());
        }
        (StatusCode::UNAUTHORIZED, Value::Null)
    }

    async fn quiet(&self) -> bool {
        let read = self
            .published
            .instance
            .read(
                &format!("/v1/examinations/{}", self.published.examination),
                &self.published.session,
            )
            .await;
        let due: i64 = sqlx::query_scalar("SELECT count(*) FROM due_reports")
            .fetch_one(&self.published.instance.database.pool)
            .await
            .unwrap();
        read.get("rescoring").is_none()
            && read["cohort_scoring"]["computing"] != true
            && due == 0
    }

    /// While the step is carried out: no place shows as final a mixture, or a
    /// value that is neither that of before nor the one to come.
    async fn watch(&mut self, step: &str) {
        let started = Instant::now();
        let mut readings = 0;
        let mut said: HashSet<String> = HashSet::new();
        loop {
            readings += 1;
            let places = self.places().await;
            let mut wrong = Vec::new();
            for position in (0..self.candidates.len()).step_by(7) {
                let (status, read) = self.page(position).await;
                let candidate = &self.candidates[position];
                if status != StatusCode::OK {
                    continue;
                }
                let result = &read["results"][0];
                if result["status"] == "final" {
                    let shown = triple(&result["outcomes"]);
                    if !self.known(candidate, &shown) {
                        wrong.push(format!("page of {} shows {shown:?}", candidate.reference));
                    }
                    if let Some(number) = result["report_number"].as_str() {
                        let (status, found) = look_up(&self.published, number).await;
                        let reported = triple(&found["outcomes"]);
                        if status != StatusCode::OK || !(found["state"] == "withdrawn" || self.known(candidate, &reported)) {
                            wrong.push(format!("report {number} of {}: {status} {found}", candidate.reference));
                        }
                    }
                }
            }
            for candidate in &self.candidates {
                if let Some(entry) = places.staff.get(&candidate.entry.to_string()) {
                    let attempt = &entry["attempts"][0];
                    let shown = triple(&attempt["outcomes"]);
                    if attempt["status"] == "final" && !self.known(candidate, &shown) {
                        wrong.push(format!("staff read {} {shown:?}", candidate.reference));
                    }
                }
                if let Some(row) = places.export.get(&candidate.reference) {
                    let shown = [cell(&row[9]), cell(&row[10]), cell(&row[11])];
                    if row[2] == "final" && !self.known(candidate, &shown) {
                        wrong.push(format!("export of {} {shown:?}", candidate.reference));
                    }
                }
                if let Some(shown) = places.board.as_ref().and_then(|board| row_of(board, candidate.number)) {
                    if shown.iter().all(Option::is_some) && !self.known(candidate, &shown) {
                        wrong.push(format!("board of {} {shown:?}", candidate.reference));
                    }
                }
            }
            for what in wrong {
                if said.insert(what.clone()) {
                    self.found(step, format!("while it goes on, after {:.1} s: {what}", started.elapsed().as_secs_f64()));
                }
            }
            if self.quiet().await && readings > 1 {
                break;
            }
            if started.elapsed() > Duration::from_secs(150) {
                self.found(step, "not quiet after 150 s".to_owned());
                break;
            }
            tokio::time::sleep(Duration::from_millis(200)).await;
        }
        println!("STEP [{step}] quiet after {:.1} s, {readings} readings", started.elapsed().as_secs_f64());
    }

    fn known(&self, candidate: &Candidate, shown: &Triple) -> bool {
        candidate.held.as_ref().is_some_and(|held| held == shown)
            || close_to(&self.expected(candidate), shown)
    }

    /// Reads every place until they say the same, for 90 s, and says what
    /// does not agree then.
    async fn check(&mut self, step: &str) {
        self.watch(step).await;
        let started = Instant::now();
        loop {
            self.published.compute_ranks().await;
            let wrong = self.disagreements(step).await;
            if wrong.is_empty() {
                println!("STEP [{step}] every place agrees after {:.1} s more", started.elapsed().as_secs_f64());
                break;
            }
            if started.elapsed() > Duration::from_secs(90) {
                println!("STEP [{step}] {} disagreements stand", wrong.len());
                for what in wrong.into_iter().take(40) {
                    self.found(step, what);
                }
                break;
            }
            println!("STEP [{step}] {} disagreements at {:.1} s, such as {}", wrong.len(), started.elapsed().as_secs_f64(), wrong[0]);
            tokio::time::sleep(Duration::from_secs(3)).await;
        }
        // What stands now is what a later change is measured against.
        for position in 0..self.candidates.len() {
            let candidate = &self.candidates[position];
            if matches!(candidate.fate, Fate::Counts) {
                let expected = self.expected(candidate);
                let candidate = &mut self.candidates[position];
                candidate.held = Some(expected);
            }
        }
    }

    /// Before a step that changes scores: who has a corrected result after it.
    fn about_to_change(&mut self, before: &[Triple]) {
        for (position, before) in before.iter().enumerate() {
            let changed = !close_to(before, &self.expected(&self.candidates[position]));
            let candidate = &mut self.candidates[position];
            if changed && candidate.released {
                candidate.corrected = true;
            }
        }
    }

    fn all_expected(&self) -> Vec<Triple> {
        self.candidates.iter().map(|candidate| self.expected(candidate)).collect()
    }

    /// The rank and the place as to the cut of each that is ranked, by
    /// position, and how many are ranked.
    fn ranks(&self) -> HashMap<usize, (usize, bool)> {
        let sort_key = |position: usize| {
            let [score, std, pass] = self.expected(&self.candidates[position]);
            (
                score.unwrap().parse::<f64>().unwrap(),
                std.map_or(f64::MIN, |std| std.parse::<f64>().unwrap()),
                pass.as_deref() == Some("true"),
            )
        };
        if self.by_staff && self.scale.is_none() {
            return HashMap::new();
        }
        let ranked: Vec<(usize, (f64, f64, bool))> = (0..self.candidates.len())
            .filter(|&position| self.candidates[position].fate == Fate::Counts)
            .map(|position| (position, sort_key(position)))
            .collect();
        let above = |one: &(f64, f64, bool), other: &(f64, f64, bool)| {
            one.0 > other.0 || (one.0 == other.0 && one.1 > other.1)
        };
        ranked
            .iter()
            .map(|(position, own)| {
                let better = ranked.iter().filter(|(_, other)| above(other, own)).count();
                let eligible = ranked.iter().filter(|(_, other)| other.2 && above(other, own)).count();
                (*position, (better + 1, own.2 && eligible < PLACES * 3 / 2))
            })
            .collect()
    }

    async fn disagreements(&mut self, step: &str) -> Vec<String> {
        let mut wrong = Vec::new();
        let places = self.places().await;
        if places.export_status != StatusCode::OK {
            wrong.push(format!("the export answers {}", places.export_status));
            return wrong;
        }
        if !self.by_staff && places.board.is_none() {
            wrong.push(format!("the board answers {}", places.board_status));
        }
        let ranks = self.ranks();
        let printed = self.printed(&mut wrong).await;
        let database = self.published.instance.database.pool.clone();
        let mut on_board = 0;
        let mut issued_in_all = 0;
        for position in 0..self.candidates.len() {
            let expected = self.expected(&self.candidates[position]);
            let (page_status, page) = if self.candidates[position].fate == Fate::Absent {
                (StatusCode::OK, Value::Null)
            } else {
                self.page(position).await
            };
            let candidate = &self.candidates[position];
            let who = &candidate.reference;
            let staff = places.staff.get(&candidate.entry.to_string());
            let row = places.export.get(&candidate.reference);
            let board_row = places.board.as_ref().and_then(|board| row_of(board, candidate.number));
            on_board += usize::from(board_row.is_some());
            let mut say = |what: String| wrong.push(format!("{who} ({:?}): {what}", candidate.fate));
            if candidate.fate == Fate::Erased {
                if staff.is_some() { say("staff still list it".to_owned()) }
                if row.is_some() { say("the export still holds it".to_owned()) }
                if board_row.is_some() { say("the board still shows it".to_owned()) }
                if page_status == StatusCode::OK { say(format!("its page reads {page}")) }
                for number in &candidate.numbers {
                    let (status, found) = look_up(&self.published, number).await;
                    if status != StatusCode::NOT_FOUND { say(format!("report {number}: {status} {found}")) }
                }
                if printed.values().any(|text| text.contains(who.as_str())) { say("it is printed".to_owned()) }
                continue;
            }
            let Some(attempt) = candidate.attempt.clone().filter(|_| candidate.fate != Fate::Absent) else {
                if board_row.is_some() { say(format!("no result, but on the board {board_row:?}")) }
                continue;
            };
            let Some(staff) = staff else { say("staff do not list it".to_owned()); continue };
            let Some(row) = row else { say("the export lacks it".to_owned()); continue };
            let listed = &staff["attempts"][0];
            let result = self
                .published
                .instance
                .read(&format!("/v1/attempts/{attempt}/result"), &self.published.session)
                .await;
            let listed_triple = triple(&listed["outcomes"]);
            let result_triple = triple(&result["outcomes"]);
            let exported = [cell(&row[9]), cell(&row[10]), cell(&row[11])];
            for (place, shown) in [("the result", &result_triple), ("the export", &exported)] {
                if *shown != listed_triple {
                    say(format!("the list says {listed_triple:?}, {place} {shown:?}"));
                }
            }
            let status = listed["status"].as_str().unwrap_or("");
            if result["status"] != status || row[2] != status {
                say(format!("status {status}, of the result {}, exported {}", result["status"], row[2]));
            }
            if listed["completed_at"] != result["completed_at"] || listed["completed_at"] != row[3].as_str() {
                say(format!("completed {} {} {}", listed["completed_at"], result["completed_at"], row[3]));
            }
            let released_at = staff.get("released_at").and_then(Value::as_str).unwrap_or("");
            if released_at != row[4] || released_at != result.get("released_at").and_then(Value::as_str).unwrap_or("") {
                say(format!("released {released_at:?}, of the result {}, exported {:?}", result["released_at"], row[4]));
            }
            if !(candidate.fate == Fate::Withdrawn) && candidate.released == released_at.is_empty() {
                say(format!("released {} but released_at {released_at:?}", candidate.released));
            }
            // Its rank.
            let placed = staff.get("rank").map(|rank| (rank["rank"].as_u64(), rank["ranked"].as_u64(), rank["cut"]["within"].as_bool()));
            let of_result = result.get("rank").map(|rank| (rank["rank"].as_u64(), rank["ranked"].as_u64(), rank["cut"]["within"].as_bool()));
            let of_export = (row[7].parse::<u64>().ok(), row[8].parse::<bool>().ok());
            let due = ranks.get(&position).map(|&(rank, within)| (Some(rank as u64), Some(ranks.len() as u64), Some(within)));
            if placed != due { say(format!("rank {placed:?}, not {due:?}")) }
            if of_result != placed { say(format!("rank {placed:?}, of the result {of_result:?}")) }
            if of_export != placed.map_or((None, None), |(rank, _, within)| (rank, within)) {
                say(format!("rank {placed:?}, exported {of_export:?}"));
            }
            // Its reports.
            let reports = staff["reports"].as_array().cloned().unwrap_or_default();
            let issued: Vec<&Value> = reports.iter().filter(|report| report["state"] == "issued").collect();
            let should = candidate.fate == Fate::Counts && candidate.released;
            if issued.len() != usize::from(should) { say(format!("{} reports issued", issued.len())) }
            if issued.len() == 1 && reports.last() != Some(issued[0]) {
                say(format!("the issued report is not the last: {reports:?}"));
            }
            issued_in_all += issued.len();
            for (place, report) in reports.iter().enumerate() {
                let number = report["number"].as_str().unwrap();
                let (status, found) = look_up(&self.published, number).await;
                if status != StatusCode::OK || found["state"] != report["state"] {
                    say(format!("report {number} is {} to staff, and {status} {found}", report["state"]));
                }
                if report["state"] == "withdrawn" {
                    if found["replaced"] != !issued.is_empty() || found["withdrawn_at"] != report["withdrawn_at"] {
                        say(format!("report {number} withdrawn, {} issued: {found}", issued.len()));
                    }
                    if found.get("outcomes").is_some() { say(format!("withdrawn report still says {found}")) }
                    if printed.contains_key(number) { say(format!("withdrawn report {number} is printed")) }
                    continue;
                }
                if triple(&found["outcomes"]) != listed_triple {
                    say(format!("report {number} says {:?}, staff {listed_triple:?}", triple(&found["outcomes"])));
                }
                if found["completed_at"] != listed["completed_at"] || found["entry_number"] != candidate.number {
                    say(format!("report {number}: {found}"));
                }
                let before = place.checked_sub(1).map(|before| reports[before]["number"].clone());
                if found.get("replaces").map(|replaced| replaced["number"].clone()) != before {
                    say(format!("report {number} replaces {:?}, before it {before:?}", found.get("replaces")));
                }
                if let Some(before) = place.checked_sub(1).map(|before| &reports[before]) {
                    if before["withdrawn_at"].as_str() > report["issued_at"].as_str() {
                        say(format!("report {number} issued {} before {} was withdrawn", report["issued_at"], before["withdrawn_at"]));
                    }
                }
                let statement: Option<String> = sqlx::query_scalar("SELECT statement FROM score_reports WHERE report_number = $1")
                    .bind(number).fetch_one(&database).await.unwrap();
                let stated = payload(statement.as_deref().unwrap_or(".e30."));
                if stated["outcomes"] != found["outcomes"] || stated["number"] != number {
                    // The statement may state its outcomes in another form.
                    let of_code: Vec<String> = stated["outcomes"].as_array().into_iter().flatten().map(|outcome| outcome["value"].to_string()).collect();
                    let values = found["outcomes"].as_array().into_iter().flatten().map(|outcome| outcome["value"].to_string()).collect::<Vec<_>>();
                    if of_code != values || stated["number"] != number {
                        say(format!("the code of {number} states {stated}, the page {found}"));
                    }
                }
                match printed.get(number) {
                    None => say(format!("report {number} is not printed")),
                    Some(text) => {
                        for value in listed_triple[..2].iter().flatten() {
                            if !text.contains(value.as_str()) { say(format!("the print of {number} lacks {value}: {text}")) }
                        }
                        if !text.contains(who.as_str()) { say(format!("the print of {number} lacks {who}")) }
                    }
                }
                let single = self.published.instance.post(&format!("/v1/reports/{number}/document"), &self.published.session, &json!({ "language": "en", "time_zone": "Europe/London" })).await;
                if single.status() != StatusCode::OK { say(format!("the document of {number}: {}", single.status())) }
            }
            // Its page.
            let own = &page["results"];
            match (candidate.fate, candidate.released) {
                (Fate::Counts, true) => {
                    if page_status != StatusCode::OK || own.as_array().map(Vec::len) != Some(1) {
                        say(format!("its page: {page_status} {page}"));
                    } else {
                        let own = &own[0];
                        if triple(&own["outcomes"]) != listed_triple { say(format!("its page says {:?}, staff {listed_triple:?}", triple(&own["outcomes"]))) }
                        if own["outcomes"] != result["candidate_outcomes"] { say(format!("its page {}, the result for its candidate {}", own["outcomes"], result["candidate_outcomes"])) }
                        if own["status"] != status || own["completed_at"] != listed["completed_at"] { say(format!("its page {own}, the list {listed}")) }
                        let shown = own.get("report_number").and_then(Value::as_str);
                        let listed_number = issued.first().and_then(|report| report["number"].as_str());
                        if shown != listed_number || result.get("report_number").and_then(Value::as_str) != listed_number {
                            say(format!("report {listed_number:?} to staff, {shown:?} on its page, {} in the result", result["report_number"]));
                        }
                        if own.get("corrected_at").is_some() != candidate.corrected {
                            say(format!("corrected {} but its page says {}", candidate.corrected, own["corrected_at"]));
                        }
                        let of_page = page.get("rank").map(|rank| (rank["rank"].as_u64(), rank["ranked"].as_u64(), rank["cut"]["within"].as_bool()));
                        let shown = placed.map(|(rank, ranked, within)| (rank, ranked, within.filter(|_| self.closed)));
                        if of_page != shown { say(format!("rank {placed:?}, on its page {of_page:?}")) }
                        if page.get("rank_to_come") == Some(&json!(true)) { say("its page says that a rank is to come".to_owned()) }
                    }
                }
                _ => {
                    if own.as_array().is_some_and(|own| !own.is_empty()) { say(format!("its page reads {page}")) }
                }
            }
            // The board.
            match (&board_row, should && !self.by_staff) {
                (Some(shown), true) if *shown == listed_triple => {}
                (None, false) => {}
                (shown, _) => say(format!("the board shows {shown:?}, staff {listed_triple:?}")),
            }
            // What it should be.
            match candidate.fate {
                Fate::Counts => {
                    if status != "final" { say(format!("status {status}")) }
                    if !close_to(&listed_triple, &expected) { say(format!("staff read {listed_triple:?}, due is {expected:?}")) }
                    if staff["withdrawn"] == true || row[5] == "true" { say("withdrawn".to_owned()) }
                    let revisions = result["revisions"].as_array().cloned().unwrap_or_default();
                    let numbers: Vec<u64> = revisions.iter().filter_map(|revision| revision["number"].as_u64()).collect();
                    if !numbers.is_sorted() || revisions.windows(2).any(|two| two[0]["revised_at"].as_str() > two[1]["revised_at"].as_str()) {
                        say(format!("revisions {revisions:?}"));
                    }
                }
                Fate::Withdrawn => if staff["withdrawn"] != true || result["withdrawn"] != true || row[5] != "true" {
                    say(format!("withdrawn {} {} {}", staff["withdrawn"], result["withdrawn"], row[5]));
                },
                Fate::Cancelled => if status != "cancelled" { say(format!("status {status}")) },
                _ => {}
            }
            let numbers: Vec<String> = reports.iter().map(|report| report["number"].as_str().unwrap().to_owned()).collect();
            if !numbers.starts_with(&candidate.numbers) { say(format!("reports {numbers:?}, before {:?}", candidate.numbers)) }
            self.candidates[position].numbers = numbers;
        }
        if let Some(board) = &places.board {
            if board["rows"].as_array().map(Vec::len) != Some(on_board) || board["awaiting_score"] != 0 || board["closed"] != self.closed {
                wrong.push(format!("the board: {} rows, {on_board} known, {} awaiting, closed {}", board["rows"].as_array().map_or(0, Vec::len), board["awaiting_score"], board["closed"]));
            }
        }
        if printed.len() != issued_in_all { wrong.push(format!("{} printed, {issued_in_all} issued", printed.len())) }
        let _ = step;
        wrong
    }

    /// The text of each report that staff print in one document, by number.
    async fn printed(&self, wrong: &mut Vec<String>) -> HashMap<String, String> {
        let answer = self
            .published
            .instance
            .post(
                &format!("/v1/examinations/{}/results/reports", self.published.examination),
                &self.published.session,
                &json!({ "language": "en", "time_zone": "Europe/London" }),
            )
            .await;
        if answer.status() != StatusCode::OK {
            wrong.push(format!("the document of all reports: {} {}", answer.status(), answer.text()));
            return HashMap::new();
        }
        let mut printed = HashMap::new();
        let numbers: Vec<String> = sqlx::query_scalar("SELECT report_number FROM score_reports")
            .fetch_all(&self.published.instance.database.pool)
            .await
            .unwrap();
        for page in Read::each(answer.body()) {
            let text = page.elements.iter().map(|element| element.text.as_str()).collect::<Vec<_>>().join("\n");
            let squeezed: String = text.chars().filter(|held| !held.is_whitespace() && *held != '-').collect();
            if let Some(number) = numbers.iter().find(|number| squeezed.contains(number.as_str()) && !page.code.is_empty()) {
                printed.insert(number.clone(), text);
            }
        }
        // One that replaces another names both: the page is that of the issued one.
        let issued: HashSet<String> = sqlx::query_scalar::<_, String>("SELECT report_number FROM score_reports WHERE withdrawn_at IS NULL")
            .fetch_all(&self.published.instance.database.pool).await.unwrap().into_iter().collect();
        let mut by_issued = HashMap::new();
        for (number, text) in printed {
            let squeezed: String = text.chars().filter(|held| !held.is_whitespace() && *held != '-').collect();
            let own = issued.iter().find(|issued| squeezed.contains(issued.as_str())).cloned().unwrap_or(number);
            by_issued.insert(own, text);
        }
        by_issued
    }

    /// The candidates at `positions` take their attempts, up to 10 at once.
    async fn sit(&mut self, positions: &[usize], cancelling: Option<usize>, undecided: Option<usize>) {
        for group in positions.chunks(10) {
            let taken = futures_util::future::join_all(group.iter().map(|&position| {
                let (published, candidate) = (&self.published, &self.candidates[position]);
                let choice = if Some(position) == undecided { None } else if Some(position) == cancelling { Some("cancelled") } else { Some("kept") };
                async move {
                    let (token, session, attempt) = begin(published, candidate, 0).await;
                    finish(published, candidate, (&token, &session, &attempt), 0, choice).await;
                    (position, token, attempt)
                }
            }))
            .await;
            for (position, token, attempt) in taken {
                self.took(position, token, attempt, cancelling, undecided);
            }
        }
    }

    fn took(&mut self, position: usize, token: String, attempt: String, cancelling: Option<usize>, undecided: Option<usize>) {
        let by_staff = self.by_staff;
        let candidate = &mut self.candidates[position];
        candidate.token = Some(token);
        candidate.attempt = Some(attempt);
        candidate.fate = if Some(position) == cancelling { Fate::Cancelled } else if Some(position) == undecided { Fate::Open } else { Fate::Counts };
        candidate.released = !by_staff && candidate.fate == Fate::Counts;
    }

    async fn rescore(&mut self, step: &str, request: &Value) {
        let answer = self
            .published
            .instance
            .post(&format!("/v1/examinations/{}/rescoring", self.published.examination), &self.published.session, request)
            .await;
        if answer.status() != StatusCode::ACCEPTED {
            self.found(step, format!("refused: {} {}", answer.status(), answer.text()));
        }
    }

    /// Corrects the key of `item` to `right`, or annuls it.
    async fn correct(&mut self, step: &str, item: usize, right: Option<&'static str>) {
        let before = self.all_expected();
        let request = if let Some(right) = right {
            let mut key = self.key;
            key[item] = right;
            replacement(&self.published, &package(&key), &format!("q{}", item + 1)).await
        } else {
            let content = self.published.instance.read("/v1/content?kind=item", &self.published.session).await;
            let identifier = format!("q{}", item + 1);
            let id = content["data"].as_array().unwrap().iter().find(|held| held["qti_identifier"] == identifier.as_str()).unwrap()["id"].clone();
            json!({ "item": id, "annulled": true, "reason": "Two choices are right" })
        };
        if let Some(right) = right { self.key[item] = right } else { self.annulled[item] = true }
        if self.by_staff && self.scale.is_some() { self.scale = Some(self.standardise()) }
        self.about_to_change(&before);
        self.rescore(step, &request).await;
    }

    async fn act(&mut self, position: usize, action: &str) {
        let answer = self
            .published
            .instance
            .post(
                &format!("/v1/examinations/{}/entries/{}/{action}", self.published.examination, self.candidates[position].entry),
                &self.published.session,
                &json!({ "reason": "Another person in the recording of 09:14" }),
            )
            .await;
        assert_eq!(answer.status(), StatusCode::OK, "{}", answer.text());
        self.candidates[position].fate = if action == "withdrawal" { Fate::Withdrawn } else { Fate::Counts };
    }

    async fn erase(&mut self, position: usize) {
        let answer = self
            .published
            .instance
            .delete(&format!("/v1/candidate-records/{}", self.candidates[position].record), &self.published.session)
            .await;
        assert_eq!(answer.status(), StatusCode::ACCEPTED, "{}", answer.text());
        self.candidates[position].fate = Fate::Erased;
        self.candidates[position].token = None;
    }

    async fn release(&mut self, step: &str, positions: Option<Vec<usize>>) {
        let entries: Option<Vec<EntryId>> = positions.as_ref().map(|positions| positions.iter().map(|&position| self.candidates[position].entry).collect());
        let answer = self.published.release(&self.published.session, entries.as_deref()).await;
        if answer.status() != StatusCode::OK {
            self.found(step, format!("the release: {} {}", answer.status(), answer.text()));
            return;
        }
        for position in positions.unwrap_or_else(|| (0..self.candidates.len()).collect()) {
            if self.candidates[position].fate == Fate::Counts { self.candidates[position].released = true }
        }
    }

    /// The one who cancelled keeps their result, whose score is another now.
    async fn keep_after_all(&mut self, step: &str, position: usize) {
        self.candidates[position].token = None;
        let entered = self.published.instance.enter(&self.candidates[position].code).await;
        if entered.status() != StatusCode::CREATED {
            let said = entered.text().to_owned();
            self.found(step, format!("the code: {} {said}", entered.status()));
            return;
        }
        let token = entered.json::<Value>()["entry_token"].as_str().unwrap().to_owned();
        let attempt = self.candidates[position].attempt.clone().unwrap();
        choose(&self.published, &token, &attempt, "kept").await;
        let candidate = &mut self.candidates[position];
        candidate.token = Some(token);
        candidate.fate = Fate::Counts;
        candidate.released = !self.by_staff;
    }

    /// Moves the entry at `position` to a make-up examination with the same
    /// settings, where its candidate takes the test again; what every place of
    /// that one says is compared too.
    async fn make_up(&mut self, step: &str, position: usize, members: &Value) {
        let (instance, session) = (&self.published.instance, &self.published.session);
        let this = instance.read(&format!("/v1/examinations/{}", self.published.examination), session).await;
        let test = json!({ "id": this["test"], "version": this["test_version"] });
        let mut given = examination_members(&test, &open_window());
        for (name, value) in members.as_object().unwrap() { given[name] = value.clone() }
        given["title"] = json!("Tryout susulan");
        let created = instance.post("/v1/examinations", session, &given).await.json_with(StatusCode::CREATED);
        let id = created["id"].as_str().unwrap().to_owned();
        let published = publish(instance, session, &id).await;
        if published.status() != StatusCode::OK {
            println!("STEP [{step}] the make-up is published by its first entry: {}", published.text());
        }
        let entry = self.candidates[position].entry.to_string();
        let moved = move_entry(&self.published, session, (&entry, &id), "Power cut in Lab 2").await;
        if moved.status() != StatusCode::OK {
            let said = moved.text().to_owned();
            self.found(step, format!("the move: {} {said}", moved.status()));
            return;
        }
        let moved: Value = moved.json();
        self.candidates[position].fate = Fate::Withdrawn;
        let (instance, session) = (&self.published.instance, &self.published.session);
        if published.status() != StatusCode::OK {
            publish(instance, session, &id).await.json_with(StatusCode::OK);
        }
        let added: EntryId = moved["added"]["id"].as_str().unwrap().parse().unwrap();
        let codes = access_codes(instance, session, &id).await;
        let code = codes.iter().find(|(held, _)| *held == added).unwrap().1.clone();
        let entered: Value = instance.enter(&code).await.json();
        let token = entered["entry_token"].as_str().unwrap().to_owned();
        let (candidate_token, attempt) = taken_attempt(&self.published, &token).await;
        for (item, choice) in self.candidates[position].choices.iter().enumerate().take(4) {
            answer(&candidate_token, &attempt, &format!("I{}", item + 1), choice).await;
        }
        end(&candidate_token, &attempt).await;
        println!("STEP [{step}] {} takes the make-up examination {id} as {added}, attempt {attempt}", self.candidates[position].reference);
        if self.by_staff { return }
        choose(&self.published, &token, &attempt, "kept").await;
        let started = Instant::now();
        loop {
            let staff = instance.read(&format!("/v1/examinations/{id}/results"), session).await;
            let entry = staff["data"][0].clone();
            let listed = triple(&entry["attempts"][0]["outcomes"]);
            let page: Value = self.published.as_candidate(Method::GET, "/v1/entry/results", &token).await.json();
            let own = triple(&page["results"][0]["outcomes"]);
            let (_, shown) = board(instance, &id, 1).await;
            let shown = shown["rows"][0]["values"].as_array().map(|values| values.iter().map(plain).collect::<Vec<_>>());
            let number = entry["reports"][0]["number"].as_str().unwrap_or("none").to_owned();
            let (_, report) = look_up(&self.published, &number).await;
            let same = listed == own && shown.as_deref() == Some(&listed[..]) && triple(&report["outcomes"]) == listed && listed[1].is_some();
            if same || started.elapsed() > Duration::from_secs(90) {
                let said = format!("the make-up: staff {listed:?}, page {own:?}, board {shown:?}, report {:?}", triple(&report["outcomes"]));
                if same { println!("STEP [{step}] {said}") } else { self.found(step, said) }
                return;
            }
            tokio::time::sleep(Duration::from_secs(2)).await;
        }
    }
}

fn payload(statement: &str) -> Value {
    let payload = statement.split('.').nth(1).unwrap_or("e30");
    serde_json::from_slice(&URL_SAFE_NO_PAD.decode(payload).unwrap()).unwrap()
}

/// SCORE, PU_STD, and PASS of the row of `number` on `board`.
fn row_of(board: &Value, number: i64) -> Option<Triple> {
    let identifiers: Vec<&str> = board["outcomes"].as_array()?.iter().map(|outcome| outcome["identifier"].as_str().unwrap()).collect();
    let row = board["rows"].as_array()?.iter().find(|row| row["number"] == number)?;
    Some(["SCORE", "PU_STD", "PASS"].map(|identifier| {
        let place = identifiers.iter().position(|held| *held == identifier)?;
        plain(&row["values"][place])
    }))
}

async fn begin(published: &Published, candidate: &Candidate, items: usize) -> (String, String, String) {
    let token = published.instance.enter(&candidate.code).await;
    assert_eq!(token.status(), StatusCode::CREATED, "{}", token.text());
    let token = token.json::<Value>()["entry_token"].as_str().unwrap().to_owned();
    let (session, attempt) = taken_attempt(published, &token).await;
    for item in 0..items {
        answer(&session, &attempt, &format!("I{}", item + 1), candidate.choices[item]).await;
    }
    (token, session, attempt)
}

async fn finish(published: &Published, candidate: &Candidate, (token, session, attempt): (&str, &str, &str), from: usize, choice: Option<&str>) {
    for item in from..ITEMS {
        answer(session, attempt, &format!("I{}", item + 1), candidate.choices[item]).await;
    }
    end(session, attempt).await;
    if let Some(choice) = choice { choose(published, token, attempt, choice).await }
}

async fn choose(published: &Published, token: &str, attempt: &str, choice: &str) {
    let started = Instant::now();
    loop {
        let answer = published.choose(token, attempt, choice).await;
        if answer.status() == StatusCode::OK { return }
        assert!(started.elapsed() < Duration::from_secs(120), "{choice}: {} {}", answer.status(), answer.text());
        tokio::time::sleep(Duration::from_millis(300)).await;
    }
}

async fn thread(entries: usize, by_staff: bool) -> (Thread, Value) {
    let mut members = open_window();
    members["candidates_read"] = json!("score");
    members["admitted_by"] = json!("automatic");
    members["score_reports"] = json!(true);
    members["candidates_may_cancel"] = json!(true);
    members["rank"] = json!({
        "outcomes": ["SCORE", "PU_STD"], "shown_to_candidates": true,
        "cut": { "places": PLACES, "multiple": 1.5, "label": "1.5 x the places", "eligible": "PASS" },
    });
    if by_staff {
        members["cohort_scores"] = json!([{ "method": "standardised", "source": "SCORE", "mean": 500.0, "standard_deviation": 100.0, "target": "PU_STD" }]);
    } else {
        members["results_released"] = json!("at_completion");
        members["score_board"] = json!(true);
        members["cohort_scores"] = json!([{ "method": "irt_2pl", "discrimination": "IRT_A", "difficulty": "IRT_B", "mean": 500.0, "standard_deviation": 100.0, "target": "PU_STD" }]);
    }
    let key = ["A", "B", "A", "C", "A", "B", "A", "C"];
    let published = Published::by_administrator((&package(&key), entries), &members).await;
    let listed = published.entries().await;
    let mut state = 20_270_131_u64;
    let mut next = || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state % 100
    };
    let candidates = published
        .codes
        .iter()
        .enumerate()
        .map(|(position, (entry, code))| {
            let held = listed.iter().find(|held| held["id"] == entry.to_string()).unwrap();
            let able = 25 + (position as u64 * 37) % 65;
            let mut choices: [&'static str; ITEMS] = std::array::from_fn(|item| {
                if next() < able { key[item] } else { ["A", "B", "C"][(next() % 3) as usize] }
            });
            // A second key, corrected to this, gives who cancels another score.
            if position == 45 { choices[6] = "B" }
            Candidate {
                entry: *entry,
                code: code.clone(),
                reference: format!("2027-{:04}", position + 1),
                record: held["candidate_record"].as_str().unwrap().to_owned(),
                number: held["entry_number"].as_i64().unwrap(),
                token: None,
                attempt: None,
                choices,
                fate: Fate::Absent,
                released: false,
                held: None,
                corrected: false,
                numbers: Vec::new(),
            }
        })
        .collect();
    (Thread { published, candidates, key, annulled: [false; ITEMS], by_staff, closed: false, scale: None, findings: Vec::new() }, members)
}

fn range(from: usize, to: usize) -> Vec<usize> {
    (from..to).collect()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn thread_released_as_each_ends() {
    let (mut thread, members) = thread(60, false).await;
    // Day 1: one leaves without choosing.
    thread.sit(&range(0, 20), None, Some(3)).await;
    thread.check("day 1, evening").await;

    // Day 2: two are under way while the key is corrected.
    let mut under_way = Vec::new();
    for position in [38, 39] {
        under_way.push(begin(&thread.published, &thread.candidates[position], 4).await);
    }
    thread.correct("day 2, key corrected", 1, Some("A")).await;
    thread.check("day 2, key corrected").await;
    thread.sit(&range(20, 38), None, None).await;
    for (position, (token, session, attempt)) in [38, 39].into_iter().zip(under_way) {
        finish(&thread.published, &thread.candidates[position], (&token, &session, &attempt), 4, Some("kept")).await;
        thread.took(position, token, attempt, None, None);
    }
    thread.make_up("day 2, moved", 5, &members).await;
    thread.check("day 2, evening").await;

    // Day 3.
    let one = begin(&thread.published, &thread.candidates[59], 5).await;
    thread.correct("day 3, question annulled", 4, None).await;
    thread.sit(&range(40, 59), Some(45), None).await;
    finish(&thread.published, &thread.candidates[59], (&one.0, &one.1, &one.2), 5, Some("kept")).await;
    thread.took(59, one.0, one.2, None, None);
    thread.check("day 3, annulled and one cancelled").await;
    thread.act(12, "withdrawal").await;
    thread.check("day 3, withdrawn").await;
    thread.erase(23).await;
    thread.check("day 3, erased").await;
    erasure_completed(&thread.published.instance).await;

    // The close.
    assert_eq!(thread.published.close().await.status(), StatusCode::OK);
    thread.closed = true;
    thread.candidates[3].fate = Fate::Counts;
    thread.candidates[3].released = true;
    for candidate in &mut thread.candidates { candidate.token = None }
    release_at_close(&thread.published).await;
    thread.check("closed").await;

    // Afterwards.
    thread.correct("a second key corrected", 6, Some("B")).await;
    thread.check("a second key corrected").await;
    thread.act(12, "reinstatement").await;
    thread.check("reinstated").await;
    thread.keep_after_all("kept after all", 45).await;
    thread.check("kept after all").await;
    println!("END {} findings: {:#?}", thread.findings.len(), thread.findings);
    assert!(thread.findings.is_empty());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn thread_released_by_staff_each_evening() {
    let (mut thread, members) = thread(60, true).await;
    thread.sit(&range(0, 60), Some(45), None).await;
    thread.published.completed(60).await;
    assert_eq!(thread.published.close().await.status(), StatusCode::OK);
    thread.closed = true;
    thread.scale = Some(thread.standardise());
    for candidate in &mut thread.candidates { candidate.token = None }
    thread.check("closed").await;
    thread.release("day 1, evening", Some(range(0, 20))).await;
    thread.check("day 1, evening").await;

    thread.correct("day 2, key corrected", 1, Some("A")).await;
    thread.check("day 2, key corrected").await;
    thread.release("day 2, evening", Some(range(20, 40))).await;
    thread.check("day 2, evening").await;
    thread.make_up("day 2, moved", 5, &members).await;
    thread.check("day 2, moved").await;

    thread.correct("day 3, question annulled", 4, None).await;
    thread.check("day 3, question annulled").await;
    thread.release("day 3, evening", None).await;
    thread.check("day 3, evening").await;
    thread.act(12, "withdrawal").await;
    thread.check("withdrawn").await;
    thread.erase(23).await;
    thread.check("erased").await;
    erasure_completed(&thread.published.instance).await;

    let before = thread.all_expected();
    let path = format!("/v1/examinations/{}/cohort-scoring", thread.published.examination);
    let asked = thread.published.instance.post(&path, &thread.published.session, None).await;
    if !asked.status().is_success() { thread.found("computed again", format!("{} {}", asked.status(), asked.text())) }
    thread.scale = Some(thread.standardise());
    thread.about_to_change(&before);
    thread.check("computed again").await;
    thread.act(12, "reinstatement").await;
    thread.check("reinstated").await;
    thread.correct("a second key corrected", 6, Some("B")).await;
    thread.check("a second key corrected").await;
    thread.keep_after_all("kept after all", 45).await;
    thread.check("kept after all").await;
    thread.release("released last", None).await;
    thread.check("released last").await;
    println!("END {} findings: {:#?}", thread.findings.len(), thread.findings);
    assert!(thread.findings.is_empty());
}
