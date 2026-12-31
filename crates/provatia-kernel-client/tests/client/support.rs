//! Clients of a stand-in kernel, the delivery it answers with, and an item.

use provatia_kernel_client::{ApiCredential, Client, DeliveryId, HttpClient, ItemId, KernelUrl};
use provatia_kernel_testing::answer;
use provatia_service_testing::StandIn;
use reqwest::Url;
use serde_json::json;

/// The identifier of a delivery.
pub(crate) fn delivery() -> DeliveryId {
    DeliveryId::from("dlv_01m92q79rwft48nwwxbdjt2j29".to_owned())
}

/// An item.
pub(crate) fn item() -> ItemId {
    ItemId::from("itm_01m92px12tetsrnqd61a3davm3".to_owned())
}

/// [`delivery`] as the kernel answers it.
pub(crate) fn served_delivery() -> String {
    answer("Delivery", json!({ "id": delivery() })).to_string()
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
