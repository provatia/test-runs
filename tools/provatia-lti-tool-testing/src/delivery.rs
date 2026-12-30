//! A delivery, as the kernel serves it.

use provatia_kernel_testing::answer;
use serde_json::{Value, json};

/// The delivery `id` of the test "Planets" as the kernel serves it.
#[must_use]
pub fn served_delivery(id: &str) -> Value {
    let test = "tst_01m92px12yf8qvgv88322cfnjs";
    answer(
        "Delivery",
        json!({ "id": id, "title": "Planets", "test": test }),
    )
}
