//! A client of the operator endpoints, authenticated with the operator
//! credential of the installations of the tests.

use reqwest::{Method, RequestBuilder, StatusCode, Url};
use serde_json::{Value, json};

use super::api::with_idempotency_key;
use super::{Api, CONFIGURED_OPERATOR_CREDENTIAL, Checked};

/// A client of a kernel's operator endpoints.
pub(crate) struct OperatorClient {
    /// The client of the kernel's API.
    pub(crate) api: Api,
}

impl OperatorClient {
    /// A client of the kernel at `base`.
    pub(crate) async fn new(base: &Url) -> Self {
        Self {
            api: Api::new(base).await,
        }
    }

    /// A request for `path`, authenticated with the operator credential.
    pub(crate) fn request(&self, method: Method, path: &str) -> RequestBuilder {
        self.api
            .request(method, path)
            .bearer_auth(CONFIGURED_OPERATOR_CREDENTIAL)
    }

    pub(crate) async fn get(&self, path: &str) -> Checked {
        self.api.send(self.request(Method::GET, path)).await
    }

    /// POSTs `body` as JSON to `path`, with an idempotency key when given.
    pub(crate) async fn post_json(&self, path: &str, body: &Value, key: Option<&str>) -> Checked {
        let request = self.request(Method::POST, path).json(body);
        self.api.send(with_idempotency_key(request, key)).await
    }

    /// Creates the tenant `name` on the database `database`, returning it.
    pub(crate) async fn create_tenant(&self, name: &str, database: &str) -> Value {
        let created = self
            .post_json(
                "/v1/tenants",
                &json!({ "name": name, "database": database }),
                None,
            )
            .await;
        assert_eq!(created.status, StatusCode::CREATED, "{}", created.text());
        created.json()
    }

    /// Issues `tenant` an API credential with `scopes`, returning its
    /// secret.
    pub(crate) async fn issue_credential(&self, tenant: &str, scopes: &[&str]) -> String {
        let issued = self
            .post_json(
                &format!("/v1/tenants/{tenant}/credentials"),
                &json!({ "scopes": scopes }),
                None,
            )
            .await;
        assert_eq!(issued.status, StatusCode::CREATED, "{}", issued.text());
        issued.json()["secret"]
            .as_str()
            .expect("the issuing response holds the secret")
            .to_owned()
    }
}
