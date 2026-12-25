//! Clients of a stand-in kernel, and the delivery it answers with.

use provatia_kernel_client::{ApiCredential, Client, DeliveryId, HttpClient, KernelUrl};
use provatia_service_testing::StandIn;
use reqwest::Url;

/// A delivery as the kernel answers it.
pub(crate) const DELIVERY: &str = r#"{ "id": "dlv_01m92q79rwft48nwwxbdjt2j29", "title": "Planets",
    "test": "tst_01m92px12yf8qvgv88322cfnjs", "test_version": 1, "state": "open",
    "review_policy": "responses", "end_waits_for_answers": false, "answers_final_when_chosen": false,
    "time_warning_minutes": 5,
    "replacements": [], "accepted_rescorings": [],
    "created_at": "2026-12-05T09:05:37.052418Z" }"#;

/// The identifier of [`DELIVERY`].
pub(crate) fn delivery() -> DeliveryId {
    DeliveryId::from("dlv_01m92q79rwft48nwwxbdjt2j29".to_owned())
}

/// A client of the kernel at `url`.
pub(crate) fn client(url: Url) -> Client {
    client_through(HttpClient::new(), url)
}

/// A client of the kernel at `url`, through `http`.
pub(crate) fn client_through(http: HttpClient, url: Url) -> Client {
    Client::with_http_client(
        http,
        KernelUrl::new(url).expect("a kernel's URL"),
        ApiCredential::new(format!(
            "pvk_ten_01m92pkxq2ebc9va3d6mefk9v4_{}",
            "0f".repeat(32)
        ))
        .expect("an API credential"),
    )
}

/// A client of the stand-in `kernel` at `path` under its base URL.
pub(crate) fn client_of(kernel: &StandIn, path: &str) -> Client {
    client(kernel.url().join(path).expect("a URL"))
}
