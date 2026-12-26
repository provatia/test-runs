//! A delivery, as the kernel serves it.

use serde_json::{Value, json};

/// The delivery `id` of the test "Planets" as the kernel serves it.
#[must_use]
pub fn served_delivery(id: &str) -> Value {
    json!({
        "id": id,
        "title": "Planets",
        "test": "tst_01m92px12yf8qvgv88322cfnjs",
        "test_version": 1,
        "state": "open",
        "review_policy": "none",
        "end_waits_for_answers": false,
        "answers_final_when_chosen": false,
        "time_warning_minutes": 5,
        "replacements": [],
        "accepted_rescorings": [],
        "created_at": "2026-12-05T10:00:00Z",
    })
}
