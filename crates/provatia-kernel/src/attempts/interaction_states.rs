//! The states portable custom interactions report, kept with their item
//! session in a stored form of their own, which carries its version.

use std::collections::{BTreeMap, BTreeSet};

use provatia_qti::{AssessmentItem, Identifier};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::api::problem::ApiError;

/// The version of the stored form of [`InteractionStates`].
const FORM_VERSION: u32 = 1;

/// The longest state a portable custom interaction reports, in bytes of
/// UTF-8: 64 KiB, which the 750 kbit/s upload of `specs/player/performance`
/// "Reference device" sends in 0.7 seconds with every save of the item.
pub(super) const MAX_STATE_BYTES: usize = 65_536;

/// The state each portable custom interaction of an item last reported, an
/// opaque string, by the identifier of the response it is bound to. An
/// interaction that has reported nothing has no state.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct InteractionStates(BTreeMap<Identifier, String>);

impl InteractionStates {
    /// The states, by the identifier of the response each interaction is
    /// bound to.
    pub(super) fn by_response(&self) -> &BTreeMap<Identifier, String> {
        &self.0
    }

    /// Records `states`, which interactions report, in the place of those
    /// they reported before.
    pub(super) fn extend(&mut self, states: BTreeMap<Identifier, String>) {
        self.0.extend(states);
    }

    /// The states in their stored form, which carries its version.
    pub(super) fn stored(&self) -> Value {
        let form = StoredStates {
            version: FORM_VERSION,
            states: self.0.clone(),
        };
        serde_json::to_value(form).expect("states serialise, their keys being strings")
    }

    /// The states `stored` holds in their stored form, for the item `item`.
    ///
    /// # Errors
    ///
    /// Returns that `stored` is not a form of this version, or holds the
    /// state of a response no portable custom interaction of `item` is bound
    /// to, or a state longer than [`MAX_STATE_BYTES`].
    pub(super) fn from_stored(
        item: &AssessmentItem,
        stored: Value,
    ) -> Result<Self, UnusableStates> {
        let misformed = UnusableStates("its interaction states are not in their form");
        let Ok(form) = serde_json::from_value::<StoredStates>(stored) else {
            return Err(misformed);
        };
        if form.version != FORM_VERSION {
            return Err(misformed);
        }
        let bound = bound_responses(item);
        if form.states.keys().any(|response| !bound.contains(response)) {
            return Err(UnusableStates(
                "an interaction state is of a response no portable custom interaction is bound to",
            ));
        }
        if form
            .states
            .values()
            .any(|state| state.len() > MAX_STATE_BYTES)
        {
            return Err(UnusableStates(
                "an interaction state is longer than a state may be",
            ));
        }
        Ok(Self(form.states))
    }
}

/// What is wrong with the interaction states stored with an item session,
/// which the kernel cannot use.
#[derive(Debug)]
pub(super) struct UnusableStates(pub(super) &'static str);

impl From<UnusableStates> for ApiError {
    fn from(UnusableStates(reason): UnusableStates) -> Self {
        ApiError::unusable_stored("item session", reason)
    }
}

/// The states as stored.
#[derive(Serialize, Deserialize)]
struct StoredStates {
    version: u32,
    states: BTreeMap<Identifier, String>,
}

/// The identifiers of the responses that the portable custom interactions
/// of `item` are bound to.
pub(super) fn bound_responses(item: &AssessmentItem) -> BTreeSet<&Identifier> {
    item.portable_custom_interactions()
        .into_iter()
        .map(|interaction| &interaction.response_identifier)
        .collect()
}

#[cfg(test)]
mod tests {
    use axum::http::StatusCode;
    use axum::response::IntoResponse;
    use serde_json::json;

    use super::*;

    /// The status the kernel answers with when it cannot use `stored`.
    fn refusal(stored: Value) -> StatusCode {
        let refused = InteractionStates::from_stored(&item(), stored);
        ApiError::from(refused.expect_err("the form is refused"))
            .into_response()
            .status()
    }

    /// An item with a portable custom interaction bound to `RESPONSE`.
    fn item() -> AssessmentItem {
        AssessmentItem::read(
            r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0"
                identifier="likert" title="Likert" time-dependent="false">
              <qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="integer"/>
              <qti-item-body>
                <qti-portable-custom-interaction response-identifier="RESPONSE"
                    custom-interaction-type-identifier="urn:fdc:example.com:pci:likert" module="likert">
                  <qti-interaction-markup><div class="likert"/></qti-interaction-markup>
                </qti-portable-custom-interaction>
              </qti-item-body>
            </qti-assessment-item>"#,
        )
        .expect("the item reads")
    }

    #[test]
    fn states_are_stored_in_version_1_of_their_form() {
        let mut states = InteractionStates::default();
        states.extend(BTreeMap::from([(
            Identifier::from_static("RESPONSE"),
            "{\"slider\":3}".to_owned(),
        )]));
        let stored = states.stored();
        assert_eq!(
            stored,
            json!({ "version": 1, "states": { "RESPONSE": "{\"slider\":3}" } })
        );
        assert_eq!(
            InteractionStates::from_stored(&item(), stored).expect("the form reads"),
            states
        );
    }

    #[test]
    fn a_stored_state_of_a_response_no_interaction_is_bound_to_is_refused() {
        let stored = json!({ "version": 1, "states": { "OTHER": "x" } });
        assert_eq!(refusal(stored), StatusCode::INTERNAL_SERVER_ERROR);
    }

    #[test]
    fn a_stored_state_longer_than_a_state_may_be_is_refused() {
        let longest = "x".repeat(MAX_STATE_BYTES);
        let stored = json!({ "version": 1, "states": { "RESPONSE": longest } });
        assert!(InteractionStates::from_stored(&item(), stored).is_ok());
        let stored = json!({ "version": 1, "states": { "RESPONSE": format!("{longest}x") } });
        assert_eq!(refusal(stored), StatusCode::INTERNAL_SERVER_ERROR);
    }

    #[test]
    fn a_reported_state_replaces_the_one_before_and_keeps_the_others() {
        let mut states = InteractionStates::default();
        let state = |response: &'static str, text: &str| {
            (Identifier::from_static(response), text.to_owned())
        };
        states.extend(BTreeMap::from([state("A", "1"), state("B", "1")]));
        states.extend(BTreeMap::from([state("A", "2")]));
        assert_eq!(
            states.by_response(),
            &BTreeMap::from([state("A", "2"), state("B", "1")])
        );
    }

    #[test]
    fn a_stored_form_of_another_version_is_refused() {
        let stored = json!({ "version": 2, "states": {} });
        assert_eq!(refusal(stored), StatusCode::INTERNAL_SERVER_ERROR);
    }
}
