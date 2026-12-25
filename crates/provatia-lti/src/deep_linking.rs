//! LTI Deep Linking 2.0: the settings of a deep linking request, and the
//! signed response that returns the content the user chose.

use std::collections::BTreeMap;
use std::fmt;

use reqwest::Url;
use serde::ser::SerializeMap;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::{Value, json};
use time::OffsetDateTime;

use crate::launch::LTI_VERSION;
use crate::platform::{Platform, url_of_message};
use crate::random::random_hex;
use crate::signing::{MESSAGE_LIFETIME, SigningError, SigningKey};

/// The form parameter in which the browser posts a deep linking response,
/// section 2.3.
pub const RESPONSE_PARAMETER: &str = "JWT";

/// The content item type of an LTI resource link, section 3.2.
const RESOURCE_LINK_TYPE: &str = "ltiResourceLink";

/// The message type of a deep linking response, section 4.5.2.
const DEEP_LINKING_RESPONSE: &str = "LtiDeepLinkingResponse";

/// The settings of a deep linking request, section 4.4.1, that a response
/// depends on. The members this crate does not read are not deserialised.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct DeepLinkingSettings {
    /// The URL to which the browser posts the response: an `https` URL, or
    /// one of a loopback address.
    #[serde(deserialize_with = "url")]
    pub deep_link_return_url: Url,
    /// The content item types the learning platform accepts, such as
    /// `ltiResourceLink`.
    pub accept_types: Vec<String>,
    /// An opaque value that the response returns, when the request carries
    /// one (section 4.5.5).
    pub data: Option<String>,
}

impl DeepLinkingSettings {
    /// Whether the learning platform accepts LTI resource links.
    ///
    /// # Examples
    ///
    /// ```
    /// use provatia_lti::DeepLinkingSettings;
    /// use reqwest::Url;
    ///
    /// let settings = DeepLinkingSettings {
    ///     deep_link_return_url: Url::parse("https://platform.example/deep-linking/return")?,
    ///     accept_types: vec!["link".to_owned(), "file".to_owned()],
    ///     data: None,
    /// };
    /// assert!(!settings.accepts_resource_links());
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub fn accepts_resource_links(&self) -> bool {
        self.accept_types
            .iter()
            .any(|accepted| accepted == RESOURCE_LINK_TYPE)
    }
}

/// An LTI resource link content item, section 3.2, launched at the tool's
/// target link URI, since it names no URL of its own.
#[derive(Debug, Clone, PartialEq)]
pub struct ResourceLinkItem {
    /// The link's title, as plain text.
    pub title: Option<String>,
    /// Custom parameters, which every launch of the link carries in its
    /// custom claim (LTI 1.3 Core, section 5.4.6).
    pub custom: BTreeMap<String, String>,
    /// The line item the learning platform creates for the link, which the
    /// title labels.
    pub line_item: Option<LineItem>,
}

impl Serialize for ResourceLinkItem {
    /// Writes the item as section 3.2 names its members, with its `type`,
    /// and without the members it leaves empty.
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut item = serializer.serialize_map(None)?;
        item.serialize_entry("type", RESOURCE_LINK_TYPE)?;
        if let Some(title) = &self.title {
            item.serialize_entry("title", title)?;
        }
        if !self.custom.is_empty() {
            item.serialize_entry("custom", &self.custom)?;
        }
        if let Some(line_item) = &self.line_item {
            item.serialize_entry("lineItem", line_item)?;
        }
        item.end()
    }
}

/// The line item of a resource link content item, section 3.2.
///
/// # Examples
///
/// ```
/// use provatia_lti::LineItem;
///
/// assert!(LineItem::new(40.0).is_some());
/// assert_eq!(LineItem::new(0.0), None);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct LineItem {
    #[serde(rename = "scoreMaximum")]
    score_maximum: f64,
}

impl LineItem {
    /// A line item out of `score_maximum`, or `None` unless it is the
    /// "Positive decimal value" section 3.2 requires.
    #[must_use]
    pub fn new(score_maximum: f64) -> Option<Self> {
        (score_maximum.is_finite() && score_maximum > 0.0).then_some(Self { score_maximum })
    }
}

/// A signed deep linking response, section 4.5, which the browser posts to
/// the learning platform as the form parameter [`RESPONSE_PARAMETER`].
#[derive(Clone)]
pub struct DeepLinkingResponse {
    /// Where the browser posts it: the request's return URL.
    pub return_url: Url,
    /// The response, a JSON Web Token.
    pub jwt: String,
}

impl fmt::Debug for DeepLinkingResponse {
    /// Writes the return URL, and not the signed response.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DeepLinkingResponse")
            .field("return_url", &self.return_url)
            .finish_non_exhaustive()
    }
}

impl DeepLinkingResponse {
    /// Signs with `key` the response to a deep linking request of `platform`
    /// for `deployment_id`, returning `items` to `return_url` with `data`,
    /// the request's settings' members: from the tool's client identifier to
    /// the learning platform's issuer (the Security Framework, section
    /// 5.2.2), and valid for 5 minutes.
    ///
    /// # Errors
    ///
    /// Returns an error when the claims cannot be signed.
    ///
    /// # Panics
    ///
    /// Panics if the operating system cannot supply random bytes.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::collections::BTreeMap;
    ///
    /// use provatia_lti::{
    ///     DeepLinkingResponse, DeepLinkingSettings, LineItem, LoginInitiation, Platform,
    ///     ResourceLinkItem, SigningKey,
    /// };
    /// use reqwest::Url;
    ///
    /// # fn main() -> Result<(), Box<dyn std::error::Error>> {
    /// let (platform, _): (Platform, LoginInitiation) =
    ///     include!(concat!(env!("CARGO_MANIFEST_DIR"), "/doc/login.rs"));
    /// let settings = DeepLinkingSettings {
    ///     deep_link_return_url: Url::parse("https://platform.example/deep-linking/return")?,
    ///     accept_types: vec!["ltiResourceLink".to_owned()],
    ///     data: Some("csrf-7".to_owned()),
    /// };
    /// let item = ResourceLinkItem {
    ///     title: Some("Planets".to_owned()),
    ///     custom: BTreeMap::new(),
    ///     line_item: LineItem::new(3.0),
    /// };
    /// let key = SigningKey::generate()?;
    /// let response = DeepLinkingResponse::sign(
    ///     &key,
    ///     &platform,
    ///     "1",
    ///     &settings.deep_link_return_url,
    ///     settings.data.as_deref(),
    ///     &[item],
    /// )?;
    /// assert_eq!(response.return_url, settings.deep_link_return_url);
    /// # Ok(())
    /// # }
    /// ```
    pub fn sign(
        key: &SigningKey,
        platform: &Platform,
        deployment_id: &str,
        return_url: &Url,
        data: Option<&str>,
        items: &[ResourceLinkItem],
    ) -> Result<Self, SigningError> {
        let claims = response_claims(
            platform,
            deployment_id,
            data,
            items,
            OffsetDateTime::now_utc(),
        );
        Ok(Self {
            return_url: return_url.clone(),
            jwt: key.sign(&claims)?,
        })
    }
}

/// A URL, which a JSON string holds.
fn url<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Url, D::Error> {
    url_of_message(&String::deserialize(deserializer)?).map_err(serde::de::Error::custom)
}

/// The claims of the response returning `items` with `data` to a request
/// of `platform` for `deployment_id`, issued at `issued`.
fn response_claims(
    platform: &Platform,
    deployment_id: &str,
    data: Option<&str>,
    items: &[ResourceLinkItem],
    issued: OffsetDateTime,
) -> Value {
    let mut claims = json!({
        "iss": platform.client_id,
        "aud": platform.issuer,
        "iat": issued.unix_timestamp(),
        "exp": (issued + MESSAGE_LIFETIME).unix_timestamp(),
        "nonce": random_hex(),
        "https://purl.imsglobal.org/spec/lti/claim/message_type": DEEP_LINKING_RESPONSE,
        "https://purl.imsglobal.org/spec/lti/claim/version": LTI_VERSION,
        "https://purl.imsglobal.org/spec/lti/claim/deployment_id": deployment_id,
        "https://purl.imsglobal.org/spec/lti-dl/claim/content_items": items,
    });
    if let Some(data) = data {
        claims["https://purl.imsglobal.org/spec/lti-dl/claim/data"] = json!(data);
    }
    claims
}

#[cfg(test)]
mod tests {
    use super::*;

    use time::macros::datetime;

    fn platform() -> Platform {
        let url =
            |path: &str| Url::parse(&format!("https://platform.example/{path}")).expect("a URL");
        Platform {
            issuer: "https://platform.example".to_owned(),
            client_id: "tool-1".to_owned(),
            deployment_ids: vec!["deployment-1".to_owned()],
            key_set_url: url("jwks"),
            authorization_url: url("authorize"),
            token_url: url("token"),
            token_audience: None,
        }
    }

    /// lti/messages#Deep linking response
    #[test]
    fn a_response_expires_5_minutes_after_it_is_issued() {
        let claims = response_claims(
            &platform(),
            "deployment-1",
            None,
            &[],
            datetime!(2026-12-07 10:00:00 UTC),
        );
        let claim = |name: &str| claims[name].as_i64().expect("a time in seconds");
        assert_eq!(claim("exp") - claim("iat"), 300);
    }

    #[test]
    fn a_response_goes_from_the_client_to_the_issuer_and_returns_the_requests_data() {
        let item = ResourceLinkItem {
            title: Some("Planets".to_owned()),
            custom: BTreeMap::from([("link".to_owned(), "7f3a".to_owned())]),
            line_item: LineItem::new(40.0),
        };
        let mut claims = response_claims(
            &platform(),
            "deployment-1",
            Some("csrf-7"),
            &[item],
            datetime!(2026-12-07 10:00:00 UTC),
        );
        let nonce = claims["nonce"].as_str().expect("a nonce").len();
        assert_eq!(nonce, 64);
        let object = claims.as_object_mut().expect("claims");
        for claim in ["nonce", "iat", "exp"] {
            object.remove(claim);
        }
        assert_eq!(
            claims,
            json!({
                "iss": "tool-1",
                "aud": "https://platform.example",
                "https://purl.imsglobal.org/spec/lti/claim/message_type": "LtiDeepLinkingResponse",
                "https://purl.imsglobal.org/spec/lti/claim/version": "1.3.0",
                "https://purl.imsglobal.org/spec/lti/claim/deployment_id": "deployment-1",
                "https://purl.imsglobal.org/spec/lti-dl/claim/data": "csrf-7",
                "https://purl.imsglobal.org/spec/lti-dl/claim/content_items": [{
                    "type": "ltiResourceLink",
                    "title": "Planets",
                    "custom": { "link": "7f3a" },
                    "lineItem": { "scoreMaximum": 40.0 },
                }],
            })
        );
    }

    #[test]
    fn a_response_to_a_request_without_data_carries_none() {
        let claims = response_claims(
            &platform(),
            "deployment-1",
            None,
            &[],
            datetime!(2026-12-07 10:00:00 UTC),
        );
        assert_eq!(
            claims.get("https://purl.imsglobal.org/spec/lti-dl/claim/data"),
            None
        );
    }

    #[test]
    fn a_line_item_is_out_of_a_positive_finite_maximum() {
        for maximum in [0.0, -1.0, f64::NAN, f64::INFINITY] {
            assert_eq!(LineItem::new(maximum), None, "{maximum}");
        }
        assert!(LineItem::new(0.5).is_some());
    }
}
