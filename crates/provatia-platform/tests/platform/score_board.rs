//! The score board of an examination read from a stand-in kernel: what its
//! readers cost the database and the kernel, whatever they ask for, what they
//! are answered while the kernel fails, and how soon a board that is turned
//! off is gone.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use axum::extract::RawQuery;
use axum::response::IntoResponse;
use axum::routing::{MethodRouter, get};
use provatia_service_testing::LocalServer;
use reqwest::{Method, StatusCode};
use serde_json::Value;

use crate::instance::results::{final_results, kernel_with_results};
use crate::instance::{Instance, PlatformDatabase, SendChecked};
use crate::support::{published_on, rank_by_scores};

/// A board of released entries, read from an instance on a clock of its own.
struct Board {
    _kernel: LocalServer,
    instance: Instance,
    examination: String,
}

impl Board {
    /// The board of `entries` entries, numbered from 1, each with a final
    /// result, which the kernel answers for with `results`.
    async fn of(entries: usize, results: MethodRouter) -> Self {
        let kernel = LocalServer::start(std::future::ready(kernel_with_results(results))).await;
        let database = PlatformDatabase::create_logged().await;
        let instance = Instance::on_with_test_clock(database, kernel.url().as_str()).await;
        let (instance, _, examination, entries) = published_on(instance, entries).await;
        let scores = vec![4.0; entries.len()];
        rank_by_scores(&instance.database.pool, &entries, &scores).await;
        let board = Self {
            _kernel: kernel,
            instance,
            examination: examination.to_string(),
        };
        board
            .change("UPDATE entries SET released_at = now(), released_by = 'assessment_platform'")
            .await;
        board
            .change(
                "UPDATE examinations SET results_released = 'at_completion', score_board = true",
            )
            .await;
        board
    }

    /// Changes what the database holds by `statement`.
    async fn change(&self, statement: &'static str) {
        sqlx::query(statement)
            .execute(&self.instance.database.pool)
            .await
            .expect("a change of the board");
    }

    /// The status of its page `page`, and the page.
    async fn page(&self, page: i32) -> (StatusCode, Value) {
        let path = format!("/v1/score-boards/{}?page={page}", self.examination);
        let answer = self.instance.request(Method::GET, &path);
        let answer = answer.send_checked().await;
        (answer.status(), answer.json())
    }
}

/// Anyone may ask for any page, also one far past the last: the database
/// reads the entries of a board once in 5 seconds for all of them, and the
/// kernel gives the results of each page once.
///
/// platform/score-board#Examination of 250 released entries
/// platform/score-board#Pages past the last
#[tokio::test]
async fn the_pages_of_a_board_are_drawn_from_one_reading_of_its_entries() {
    let asked = Arc::new(AtomicUsize::new(0));
    let counted = Arc::clone(&asked);
    let results = async move |query: RawQuery| {
        counted.fetch_add(1, Ordering::Relaxed);
        final_results(query, |_| 4.0)
    };
    let board = Board::of(250, get(results)).await;

    let asked_for: Vec<i32> = (1..=10).chain([1, i32::MAX]).collect();
    let (pages, statements) = board
        .instance
        .database
        .statements_of(async {
            let mut pages = Vec::new();
            for page in &asked_for {
                pages.push(board.page(*page).await);
            }
            pages
        })
        .await;

    for (asked_for, (status, page)) in asked_for.iter().zip(&pages) {
        assert_eq!(*status, StatusCode::OK, "{page}");
        assert_eq!(page["pages"], 3);
        let numbers: Vec<i64> = page["rows"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|row| row["number"].as_i64())
            .collect();
        let expected: Vec<i64> = match asked_for {
            1 => (1..=100).collect(),
            2 => (101..=200).collect(),
            3 => (201..=250).collect(),
            _ => Vec::new(),
        };
        assert_eq!(numbers, expected, "page {asked_for}");
    }
    let readings = statements
        .iter()
        .filter(|sql| sql.contains("entry_attempts"))
        .count();
    assert_eq!(readings, 1, "{statements:#?}");
    assert_eq!(asked.load(Ordering::Relaxed), 3);
}

/// The readers of a board whose kernel does not answer wait for one reading
/// together, and not for one after another.
///
/// platform/score-board#Board of a kernel that fails
#[tokio::test]
async fn the_readers_of_a_board_share_a_reading_that_fails() {
    let asked = Arc::new(AtomicUsize::new(0));
    let counted = Arc::clone(&asked);
    let results = async move || {
        counted.fetch_add(1, Ordering::Relaxed);
        tokio::time::sleep(Duration::from_millis(500)).await;
        StatusCode::BAD_GATEWAY.into_response()
    };
    let board = Board::of(1, get(results)).await;

    let readers = (0..10).map(|_| board.page(1));
    let answers = futures_util::future::join_all(readers).await;

    for (status, answer) in answers {
        assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE, "{answer}");
        assert_eq!(answer["code"], "kernel_unavailable");
    }
    let together = asked.load(Ordering::Relaxed);
    board.instance.advance(Duration::from_secs(5)).await;
    board.page(1).await;
    let alone = asked.load(Ordering::Relaxed) - together;
    assert_eq!(together, alone);
}

/// platform/score-board#Board turned off
#[tokio::test]
async fn a_board_turned_off_is_gone_once_its_reading_is_five_seconds_old() {
    let results = async |query: RawQuery| final_results(query, |_| 4.0);
    let board = Board::of(1, get(results)).await;
    let (status, shown) = board.page(1).await;
    assert_eq!(status, StatusCode::OK, "{shown}");

    board
        .change("UPDATE examinations SET score_board = false")
        .await;
    board.instance.advance(Duration::from_secs(5)).await;

    let (status, answer) = board.page(1).await;
    assert_eq!(status, StatusCode::NOT_FOUND, "{answer}");
}
