//! Reading, listing, creating, changing, and closing deliveries, and
//! reading the client's own API credential.

use provatia_kernel_client::{
    ANY_TAG, CreateDelivery, DeliveryEnd, DeliveryQuery, DeliveryState, EventQuery, EventType,
    EventWait, ProblemCode, QtiIdentifier, RequestError, ResourceId, ReviewPolicy, ScheduledPart,
    Scope, StartAttempt, UpdateDelivery,
};
use time::{Duration, OffsetDateTime};

use crate::support::{candidate, client, deliver_planets, planets_test};

#[tokio::test]
async fn a_delivery_is_read_with_the_test_it_delivers() {
    let delivery = client()
        .get_delivery(&deliver_planets().await)
        .await
        .expect("the delivery");
    assert_eq!(delivery.test, planets_test().await);
}

#[tokio::test]
async fn a_created_delivery_is_listed_among_the_open_ones_and_created_once_for_its_key() {
    let client = client();
    let test = client
        .get_content(&planets_test().await)
        .await
        .expect("the test");
    let request = CreateDelivery {
        test: &test.id,
        test_version: test.version,
        title: None,
        review_policy: ReviewPolicy::ResponsesAndSolutions,
        ends_at: None,
        end_waits_for_answers: false,
        answers_final_when_chosen: false,
        exposure_limit_percent: None,
        break_seconds: None,
        part_schedule: &[],
        time_warning_minutes: None,
        safe_exam_browser: None,
        cat_engine_credentials: &[],
    };
    let key = candidate("delivery-key").to_string();
    let created = client
        .create_delivery(&request, &key)
        .await
        .expect("a delivery");
    assert_eq!(
        (created.state, created.review_policy),
        (DeliveryState::Open, ReviewPolicy::ResponsesAndSolutions)
    );
    let repeated = client
        .create_delivery(&request, &key)
        .await
        .expect("the delivery");
    assert_eq!(repeated.id, created.id);
    let mut cursor = None;
    loop {
        let page = client
            .list_deliveries(&DeliveryQuery {
                test: None,
                state: Some(DeliveryState::Open),
                cursor: cursor.as_ref(),
            })
            .await
            .expect("a page of deliveries");
        if page.data.iter().any(|listed| listed.id == created.id) {
            break;
        }
        cursor = Some(page.next_cursor.expect("the delivery on a later page"));
    }
}

/// services/api-conventions#Another's change first
#[tokio::test]
async fn a_delivery_created_and_changed_carries_the_end_given() {
    let client = client();
    let test = client
        .get_content(&planets_test().await)
        .await
        .expect("the test");
    let ends_at = (OffsetDateTime::now_utc() + Duration::HOUR)
        .replace_nanosecond(0)
        .expect("0 nanoseconds is a valid time");
    let request = CreateDelivery {
        test: &test.id,
        test_version: test.version,
        title: None,
        review_policy: ReviewPolicy::None,
        ends_at: Some(ends_at),
        end_waits_for_answers: false,
        answers_final_when_chosen: false,
        exposure_limit_percent: None,
        break_seconds: None,
        part_schedule: &[],
        time_warning_minutes: None,
        safe_exam_browser: None,
        cat_engine_credentials: &[],
    };
    let created = client
        .create_delivery(&request, &candidate("ending-key").to_string())
        .await
        .expect("a delivery");
    assert_eq!(created.ends_at, Some(ends_at));
    let read = client
        .get_tagged_delivery(&created.id)
        .await
        .expect("the delivery");
    let later = ends_at + Duration::HOUR;
    let moved = client
        .update_delivery(
            &created.id,
            &UpdateDelivery {
                ends_at: Some(DeliveryEnd::At(later)),
                ..UpdateDelivery::default()
            },
            &read.tag,
        )
        .await
        .expect("the delivery changed");
    assert_eq!(moved.value.ends_at, Some(later));
    let removal = UpdateDelivery {
        ends_at: Some(DeliveryEnd::Removed),
        ..UpdateDelivery::default()
    };
    match client
        .update_delivery(&created.id, &removal, &read.tag)
        .await
    {
        Err(RequestError::Problem(problem)) => {
            assert_eq!(problem.code.as_str(), "precondition_failed");
        }
        other => panic!("a change of what was read before the last: {other:?}"),
    }
    let removed = client
        .update_delivery(&created.id, &removal, &moved.tag)
        .await
        .expect("the delivery changed");
    assert_eq!(removed.value.ends_at, None);
    assert_eq!(
        client
            .get_delivery(&created.id)
            .await
            .expect("the delivery")
            .ends_at,
        None
    );
}

#[tokio::test]
async fn a_delivery_carries_the_schedule_given_which_changes_until_an_attempt_starts() {
    let client = client();
    let test = client
        .get_content(&planets_test().await)
        .await
        .expect("the test");
    let now = OffsetDateTime::now_utc()
        .replace_nanosecond(0)
        .expect("0 nanoseconds is a valid time");
    let scheduled = |opens_at: OffsetDateTime| {
        [ScheduledPart {
            test_part: QtiIdentifier::from("P1".to_owned()),
            opens_at,
            closes_at: opens_at + Duration::HOUR,
        }]
    };
    let schedule = scheduled(now - Duration::MINUTE);
    let request = CreateDelivery {
        test: &test.id,
        test_version: test.version,
        title: None,
        review_policy: ReviewPolicy::None,
        ends_at: None,
        end_waits_for_answers: false,
        answers_final_when_chosen: false,
        exposure_limit_percent: None,
        break_seconds: None,
        part_schedule: &schedule,
        time_warning_minutes: None,
        safe_exam_browser: None,
        cat_engine_credentials: &[],
    };
    let created = client
        .create_delivery(&request, &candidate("schedule-key").to_string())
        .await
        .expect("a delivery");
    assert_eq!(created.part_schedule.as_deref(), Some(schedule.as_slice()));
    let moved = scheduled(now - Duration::SECOND);
    let change = UpdateDelivery {
        part_schedule: Some(&moved),
        ..UpdateDelivery::default()
    };
    let changed = client
        .update_delivery(&created.id, &change, ANY_TAG)
        .await
        .expect("the delivery changed");
    assert_eq!(
        changed.value.part_schedule.as_deref(),
        Some(moved.as_slice())
    );
    client
        .start_attempt(&created.id, &StartAttempt::of(&candidate("scheduled")))
        .await
        .expect("an attempt");

    let refused = client
        .update_delivery(
            &created.id,
            &UpdateDelivery {
                part_schedule: Some(&schedule),
                ..UpdateDelivery::default()
            },
            ANY_TAG,
        )
        .await;

    match refused {
        Err(RequestError::Problem(problem)) => {
            assert_eq!(problem.code, ProblemCode::AttemptStarted);
        }
        other => panic!("the schedule does not change after a start, not {other:?}"),
    }
}

#[tokio::test]
async fn a_client_reads_the_tenant_and_scopes_of_its_credential() {
    let credential = client().get_credential().await.expect("the credential");
    assert!(
        credential.tenant.as_str().starts_with("ten_"),
        "{credential:?}"
    );
    for scope in [
        Scope::ContentRead,
        Scope::DeliveriesWrite,
        Scope::EventsRead,
    ] {
        assert!(credential.scopes.contains(&scope), "{credential:?}");
    }
}

#[tokio::test]
async fn a_closed_delivery_starts_no_attempt() {
    let client = client();
    let delivery = deliver_planets().await;

    let closed = client
        .close_delivery(&delivery, candidate("close").as_str())
        .await
        .expect("a close");
    let refused = client
        .start_attempt(&delivery, &StartAttempt::of(&candidate("late")))
        .await;

    assert_eq!(closed.state, DeliveryState::Closed);
    match refused {
        Err(RequestError::Problem(problem)) => {
            assert_eq!(problem.code, ProblemCode::DeliveryClosed);
        }
        other => panic!("a closed delivery starts no attempt, not {other:?}"),
    }
}

#[tokio::test]
async fn the_event_log_reports_a_delivery_closed() {
    let client = client();
    let delivery = deliver_planets().await;
    client
        .close_delivery(&delivery, candidate("close-reported").as_str())
        .await
        .expect("a close");

    let mut after = None;
    loop {
        let page = client
            .read_events(&EventQuery {
                after: after.as_ref(),
                types: &[EventType::DeliveryClosed],
                wait: EventWait::MAX,
            })
            .await
            .expect("a page of events");
        assert!(!page.data.is_empty(), "the close is reported within a wait");
        if page.data.iter().any(|event| {
            assert_eq!(event.event_type, EventType::DeliveryClosed.to_string());
            event.resource.id.as_ref().map(ResourceId::as_str) == Some(delivery.as_str())
        }) {
            return;
        }
        after = Some(page.position);
    }
}
