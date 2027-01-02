//! The ranks of an examination once the candidate records of some of its
//! entries are erased, in examinations whose results are stored without a
//! kernel.

use serde_json::{Value, json};
use uuid::Uuid;

use crate::instance::Instance;
use crate::rescoring_changes::Ranked;
use crate::support::KERNEL;

/// What a candidate reads of their rank: the rank, whether it is within the
/// cut, and whether either changed since it was last final.
type Read = (i32, bool, bool);

/// A closed examination with an entry for each of `scores`, ranked, with a cut
/// of 2 places.
async fn with_two_places(scores: &[f64]) -> Ranked {
    let ranked = Ranked::on(Instance::start(KERNEL).await, scores).await;
    ranked
        .run("UPDATE examinations SET rank = jsonb_set(rank, '{cut,places}', '2')")
        .await;
    ranked.run("DELETE FROM final_ranks").await;
    ranked.rank().await;
    ranked
}

/// What the candidate of each entry of `ranked` reads once the ranks are
/// computed, `None` of one without a rank, and how many are ranked and how many
/// are within the cut.
async fn read(ranked: &Ranked) -> (Vec<Option<Read>>, (i32, i32)) {
    ranked.rank().await;
    let places: Vec<(Uuid, i32, bool, bool)> = sqlx::query_as(
        "SELECT entry_id, ranked.rank, ranked.within_cut, given.changed_at IS NOT NULL
         FROM entry_ranks AS ranked JOIN final_ranks AS given USING (entry_id)",
    )
    .fetch_all(ranked.pool())
    .await
    .expect("the ranks");
    let counts = sqlx::query_as("SELECT ranked, within_cut FROM rankings WHERE is_final")
        .fetch_one(ranked.pool())
        .await
        .expect("final ranks");
    let each = ranked.entries.iter().map(|entry| {
        let (_, rank, within, changed) = places.iter().find(|place| place.0 == entry.uuid())?;
        Some((*rank, *within, *changed))
    });
    (each.collect(), counts)
}

/// What is kept of those erased from `ranked`.
async fn kept(ranked: &Ranked) -> Value {
    sqlx::query_scalar("SELECT erased FROM rankings")
        .fetch_one(ranked.pool())
        .await
        .expect("the ranks")
}

/// The last of five overtakes everyone after the first is erased.
///
/// platform/ranks#Candidate erased after the release
/// platform/ranks#Mark corrected after an erasure
#[tokio::test]
async fn an_erasure_moves_nobody_and_later_corrections_count_who_is_gone() {
    let ranked = with_two_places(&[5.0, 4.0, 3.0, 2.0, 1.0]).await;
    let session = ranked.administrator().await;
    let (before, counts) = read(&ranked).await;
    assert_eq!(before[2], Some((3, false, false)));

    ranked.erase(&session, 0).await;

    let (after, counts_after) = read(&ranked).await;
    assert_eq!((&after[1..], after[0]), (&before[1..], None));
    assert_eq!((counts_after, counts), ((5, 2), (5, 2)));
    assert_eq!(kept(&ranked).await, json!([{ "SCORE": 5.0 }]));

    ranked.score(4, Some(6.0)).await;
    let (corrected, counts) = read(&ranked).await;
    let moved = [(3, false, true), (4, false, true), (5, false, true)].map(Some);
    assert_eq!(corrected[1..4], moved);
    assert_eq!((corrected[4], counts), (Some((1, true, true)), (5, 2)));
}

/// platform/ranks#Two candidates erased at once
#[tokio::test]
async fn two_erased_at_once_both_stay_counted() {
    let ranked = with_two_places(&[1.0, 4.0, 3.0, 2.0, 5.0]).await;
    let session = ranked.administrator().await;
    let (before, _) = read(&ranked).await;

    tokio::join!(ranked.erase(&session, 4), ranked.erase(&session, 1));

    let (after, counts) = read(&ranked).await;
    assert_eq!(after, [before[0], None, before[2], before[3], None]);
    assert_eq!(counts, (5, 2));
    assert_eq!(
        kept(&ranked).await,
        json!([{ "SCORE": 4.0 }, { "SCORE": 5.0 }])
    );
}

/// Of the two erased, the first got their result since the ranks were last
/// computed, and the second writes still.
///
/// platform/ranks#Candidate erased while the examination is open
#[tokio::test]
async fn whoever_is_erased_while_the_examination_is_open_is_counted_at_its_end() {
    let ranked = with_two_places(&[5.0, 4.0, 3.0, 2.0]).await;
    let session = ranked.administrator().await;
    ranked
        .run("UPDATE examinations SET state = 'published'")
        .await;
    for position in [0, 3] {
        ranked.score(position, None).await;
    }
    ranked.rank().await;
    ranked.score(0, Some(5.0)).await;

    ranked.erase(&session, 0).await;
    ranked.erase(&session, 3).await;

    ranked.run("UPDATE examinations SET state = 'closed'").await;
    let (read, counts) = read(&ranked).await;
    let places = read.iter().map(|read| read.map(|read| (read.0, read.1)));
    assert_eq!(
        places.collect::<Vec<_>>(),
        [None, Some((2, true)), Some((3, false)), None]
    );
    assert_eq!(counts, (3, 2));
}

/// The first is withdrawn, a marker has taken the mark of the second back, and
/// the third has cancelled their result.
///
/// platform/ranks#Withdrawn candidate erased
#[tokio::test]
async fn whoever_had_no_rank_when_they_were_erased_is_not_counted() {
    let ranked = with_two_places(&[5.0, 4.0, 3.0, 2.0, 1.0]).await;
    let session = ranked.administrator().await;
    for (position, statement) in [
        "UPDATE entries SET state = 'withdrawn' WHERE entry_id = $1",
        "UPDATE entry_attempts SET finalized_at = NULL WHERE entry_id = $1",
        "UPDATE entry_attempts SET chosen = 'cancelled' WHERE entry_id = $1",
    ]
    .into_iter()
    .enumerate()
    {
        sqlx::query(statement)
            .bind(ranked.entries[position].uuid())
            .execute(ranked.pool())
            .await
            .expect("the entry has no rank");
        ranked.erase(&session, position).await;
    }

    assert_eq!(kept(&ranked).await, json!([]));
    let (read, counts) = read(&ranked).await;
    let last = [(1, true, true), (2, true, true)].map(Some);
    assert_eq!((&read[3..], counts), (&last[..], (2, 2)));
}

/// The rank compares a second outcome, and its cut names one of eligibility,
/// which the best result holds false. Another outcome is not kept.
///
/// platform/ranks#Erased candidate below the threshold of the cut
#[tokio::test]
async fn whoever_is_erased_below_the_threshold_of_the_cut_takes_no_place_within_it() {
    let ranked = with_two_places(&[5.0, 4.0, 4.0, 4.0]).await;
    let session = ranked.administrator().await;
    for statement in [
        "UPDATE examinations SET rank = jsonb_set(jsonb_set(rank,
             '{outcomes}', '[\"SCORE\", \"TKP\"]'), '{cut,eligible}', '\"PASS\"')",
        "UPDATE entry_attempts AS attempt
         SET numeric_outcomes = numeric_outcomes || jsonb_build_object(
             'TKP', 10 - position, 'PASS', (position > 1)::integer, 'TWK', 7)
         FROM (SELECT entry_id, row_number() OVER (ORDER BY number DESC) AS position
               FROM entries) AS entry
         WHERE attempt.entry_id = entry.entry_id",
        "DELETE FROM final_ranks",
    ] {
        ranked.run(statement).await;
    }
    let (before, counts) = read(&ranked).await;
    let within = [(1, false), (2, true), (3, true), (4, false)];
    assert_eq!(
        before,
        within.map(|(rank, within)| Some((rank, within, false)))
    );

    ranked.erase(&session, 0).await;
    ranked.erase(&session, 1).await;

    let (after, counts_after) = read(&ranked).await;
    assert_eq!((&after[2..], counts_after), (&before[2..], counts));
    assert_eq!(
        kept(&ranked).await,
        json!([{ "SCORE": 5.0, "TKP": 9.0 }, { "PASS": 1.0, "SCORE": 4.0, "TKP": 8.0 }])
    );
}

/// A rescoring gives the last a point while the first is erased.
///
/// platform/ranks#Candidate erased during a rescoring
#[tokio::test]
async fn whoever_is_erased_during_a_rescoring_is_counted_before_it_and_after() {
    let ranked = with_two_places(&[5.0, 4.0, 3.0, 2.0]).await;
    let session = ranked.administrator().await;
    ranked.ask(1).await;

    ranked.erase(&session, 0).await;
    ranked.score(3, Some(3.5)).await;
    ranked.end().await;

    let changes = ranked.changes().await;
    let ranks: Vec<_> = changes.iter().map(|change| (change.3, change.4)).collect();
    assert_eq!(
        ranks,
        [(Some(4), Some(3)), (Some(3), Some(4))],
        "{changes:?}"
    );
}
