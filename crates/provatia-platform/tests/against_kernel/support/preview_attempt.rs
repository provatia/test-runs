//! A preview attempt, taken as its candidate would.

use provatia_kernel_client::AttemptId;
use provatia_kernel_testing::{IssuedCredential, move_to_item, send_as_candidate};
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};
use uuid::Uuid;

use super::kernel;
use crate::instance::Instance;

/// A preview attempt of a version of a test, taken as its candidate.
pub(crate) struct PreviewAttempt {
    pub(crate) attempt: String,
    pub(crate) token: String,
}

impl PreviewAttempt {
    /// Starts a preview of version `version` of `test` with `session`.
    pub(crate) async fn start(
        instance: &Instance,
        session: &str,
        test: &Value,
        version: u32,
    ) -> Self {
        let previewed = json!({ "test": test["id"], "test_version": version });
        Self::of(instance, session, &previewed).await
    }

    /// Starts the preview `previewed` asks for with `session`.
    pub(crate) async fn of(instance: &Instance, session: &str, previewed: &Value) -> Self {
        let access = instance
            .post("/v1/previews", session, previewed)
            .await
            .json_with(StatusCode::CREATED);
        let member = |name: &str| access[name].as_str().expect("a member").to_owned();
        Self {
            attempt: member("attempt"),
            token: member("candidate_session_token"),
        }
    }

    /// The current item as the candidate is shown it.
    pub(crate) async fn item(&self) -> Value {
        let path = ["v1", "attempts", &self.attempt, "item"];
        send_as_candidate(&self.token, Method::GET, &path, None).await
    }

    /// Saves `choice` as the response to the item `key`.
    pub(crate) async fn answer(&self, key: &str, choice: &str) {
        let response = json!({ "base": { "identifier": choice } });
        respond(&self.token, &self.attempt, key, &response).await;
    }

    /// Moves as the candidate in `direction`, such as `next`, from the
    /// current item.
    pub(crate) async fn moved(&self, direction: &str) {
        let from = self.item().await["item"].clone();
        let path = ["v1", "attempts", &self.attempt, "moves"];
        let moved = json!({ "save": Uuid::now_v7(), "from": from, "move": direction });
        send_as_candidate(&self.token, Method::POST, &path, Some(moved)).await;
    }

    /// The seconds the attempt reports remaining in each timed unit at the
    /// current item, by identifier.
    pub(crate) async fn remaining(&self) -> Vec<(String, f64)> {
        self.item().await["remaining_times"]
            .as_array()
            .expect("the remaining times")
            .iter()
            .map(|time| {
                let identifier = time["identifier"].as_str().expect("an identifier");
                let seconds = time["seconds"].as_f64().expect("the seconds");
                (identifier.to_owned(), seconds)
            })
            .collect()
    }

    /// Ends the attempt as the candidate, and returns the value of each
    /// outcome of the test in its result, by identifier.
    pub(crate) async fn ended(&self, credential: &IssuedCredential) -> Value {
        let path = ["v1", "attempts", &self.attempt, "end"];
        send_as_candidate(&self.token, Method::POST, &path, None).await;
        let result = kernel(credential)
            .get_result(&AttemptId::from(self.attempt.clone()))
            .await
            .expect("the result");
        serde_json::to_value(&result.test_outcomes).expect("the outcomes are JSON")
    }

    /// The QTI identifier of each item of the current test part, in order.
    pub(crate) async fn item_identifiers(&self) -> Vec<String> {
        let first = self.item().await;
        let mut identifiers = Vec::new();
        for key in first["moves"]["items"].as_array().expect("the items") {
            let key = key.as_str().expect("a key");
            let item = move_to_item(&self.token, &self.attempt, key).await;
            identifiers.push(item_identifier(&item));
        }
        identifiers
    }
}

/// Saves `response` as the response to the item `key` of `attempt`, whose
/// candidate holds `token`.
pub(crate) async fn respond(token: &str, attempt: &str, key: &str, response: &Value) {
    respond_to_each(token, attempt, key, &json!({ "RESPONSE": response })).await;
}

/// Saves `responses`, by the identifier of each, to the item `key` of
/// `attempt`, whose candidate holds `token`.
pub(crate) async fn respond_to_each(token: &str, attempt: &str, key: &str, responses: &Value) {
    let item = move_to_item(token, attempt, key).await;
    let path = ["v1", "attempts", attempt, "items", key, "responses"];
    let saved = json!({
        "save": Uuid::now_v7(),
        "revision": item["revision"],
        "responses": responses,
    });
    send_as_candidate(token, Method::POST, &path, Some(saved)).await;
}

/// The QTI identifier of the item a candidate is shown as `view`, who is not
/// told its title.
pub(crate) fn item_identifier(view: &Value) -> String {
    let markup = view["markup"].as_str().expect("the item's markup");
    markup
        .split(" identifier=\"")
        .nth(1)
        .and_then(|rest| rest.split('"').next())
        .expect("the item has an identifier")
        .to_owned()
}
