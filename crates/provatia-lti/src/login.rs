//! The third-party-initiated OpenID Connect login of the 1EdTech Security
//! Framework, section 5.1.1, with the parameters LTI 1.3 Core, section 4.1,
//! adds.

use std::fmt;

use reqwest::Url;
use serde::{Deserialize, Deserializer, de};

use crate::key_sets::KeySetCache;
use crate::launch::{LaunchError, PendingLaunch, validate_claims};
use crate::platform::Platform;
use crate::random::random_hex;

/// The longest name of a frame whose postMessage storage a login initiation
/// offers, in bytes. A tool keeps it with each login waiting, and nothing
/// else in a login is the learning platform's text: at this bound, 100,000
/// waiting logins took 59.4 MB in PostgreSQL 17, and at the 65,000 bytes a body
/// of 64 KiB holds, 6.9 GB.
const MAX_STORAGE_TARGET_BYTES: usize = 255;

/// A login initiation request, with which a learning platform starts a
/// login at the tool's login initiation endpoint, by `GET` or `POST`. One
/// whose `lti_storage_target` is longer than 255 bytes cannot be read.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct LoginInitiation {
    /// The issuer identifier of the learning platform.
    #[serde(rename = "iss")]
    pub issuer: String,
    /// An opaque value the tool returns in its authentication request.
    pub login_hint: String,
    /// The URL the launch is for.
    pub target_link_uri: String,
    /// An opaque value about the message to be launched, returned in the
    /// authentication request when present.
    pub lti_message_hint: Option<String>,
    /// The client identifier of the registration the launch is for, which a
    /// learning platform with several registrations of the tool sends.
    pub client_id: Option<String>,
    /// The name of the frame of the learning platform's page that keeps
    /// values for the tool through postMessage storage, or `_parent` for
    /// the page that frames the tool, which a learning platform offering
    /// that storage sends (LTI OIDC Login with LTI Client Side
    /// postMessages, section 2.1).
    #[serde(default, deserialize_with = "frame_name")]
    pub lti_storage_target: Option<String>,
}

/// A name of a frame of at most [`MAX_STORAGE_TARGET_BYTES`].
fn frame_name<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<String>, D::Error> {
    let name = String::deserialize(deserializer)?;
    if name.len() > MAX_STORAGE_TARGET_BYTES {
        return Err(de::Error::invalid_length(
            name.len(),
            &"a frame's name of at most 255 bytes",
        ));
    }
    Ok(Some(name))
}

/// An authentication response, posted by the learning platform through the
/// browser to the tool's redirect URI: an ID token, or an error (OpenID
/// Connect Core, section 3.1.2.6).
#[derive(Deserialize)]
pub struct AuthenticationResponse {
    /// The state of the login the response answers.
    pub state: String,
    /// The ID token, absent when the learning platform refuses the request.
    pub id_token: Option<String>,
    /// The OpenID Connect error code of a refusal, such as `login_required`.
    pub error: Option<String>,
    /// The learning platform's text about a refusal, for people.
    pub error_description: Option<String>,
}

impl fmt::Debug for AuthenticationResponse {
    /// Writes the refusal, if it is one, and neither the state nor the ID
    /// token.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AuthenticationResponse")
            .field("error", &self.error)
            .field("error_description", &self.error_description)
            .finish_non_exhaustive()
    }
}

/// A login the tool has begun and the learning platform has not answered:
/// the state and nonce it issued, which the tool keeps until the
/// authentication response arrives.
///
/// [`PendingLogin::complete`] consumes it. A tool that removes it from its
/// store as it takes it out completes each login at most once, so each nonce
/// is accepted once.
pub struct PendingLogin {
    /// The value that binds the authentication response to the browser
    /// that began the login, which the tool also keeps in that browser.
    pub state: String,
    /// The value the ID token must carry as its `nonce` claim.
    pub nonce: String,
}

impl fmt::Debug for PendingLogin {
    /// Names the type, and writes neither the state nor the nonce.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PendingLogin").finish_non_exhaustive()
    }
}

impl PendingLogin {
    /// Begins a login for `initiation` from `platform`: returns the
    /// authentication request to redirect the browser to, which asks for
    /// the ID token to be posted to `redirect_uri`, and the login to keep.
    ///
    /// # Panics
    ///
    /// Panics if the operating system cannot supply random bytes.
    ///
    /// # Examples
    ///
    /// ```
    /// use provatia_lti::{LoginInitiation, PendingLogin, Platform};
    /// use reqwest::Url;
    ///
    /// let (platform, initiation): (Platform, LoginInitiation) =
    ///     include!(concat!(env!("CARGO_MANIFEST_DIR"), "/doc/login.rs"));
    /// let redirect_uri = Url::parse("https://tool.example/launch")?;
    /// let (request, login) = PendingLogin::begin(&platform, &initiation, &redirect_uri);
    /// assert!(request.query_pairs().any(|(name, value)| name == "nonce" && value == login.nonce));
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub fn begin(
        platform: &Platform,
        initiation: &LoginInitiation,
        redirect_uri: &Url,
    ) -> (Url, Self) {
        let login = Self {
            state: random_hex(),
            nonce: random_hex(),
        };
        let mut request = platform.authorization_url.clone();
        {
            let mut query = request.query_pairs_mut();
            query
                .append_pair("scope", "openid")
                .append_pair("response_type", "id_token")
                .append_pair("response_mode", "form_post")
                .append_pair("prompt", "none")
                .append_pair("client_id", &platform.client_id)
                .append_pair("redirect_uri", redirect_uri.as_str())
                .append_pair("login_hint", &initiation.login_hint)
                .append_pair("state", &login.state)
                .append_pair("nonce", &login.nonce);
            if let Some(hint) = &initiation.lti_message_hint {
                query.append_pair("lti_message_hint", hint);
            }
        }
        (request, login)
    }

    /// Completes the login with the learning platform's authentication
    /// `response`: accepts the launch its ID token carries when the
    /// response's state is this login's, and the ID token passes every check
    /// of the Security Framework, section 5.1.3, and LTI 1.3 Core, section
    /// 5.3, against `platform`, with its key from `key_sets`. The one left is
    /// whether the tool has registered the launch's deployment.
    ///
    /// # Errors
    ///
    /// Returns why the launch is rejected.
    ///
    /// # Examples
    ///
    /// ```no_run
    /// use provatia_lti::{AuthenticationResponse, KeySetCache, Message, PendingLogin, Platform};
    ///
    /// # async fn example(
    /// #     platform: &Platform,
    /// #     login: PendingLogin,
    /// #     response: &AuthenticationResponse,
    /// #     deployments: &[String],
    /// # ) -> Result<(), Box<dyn std::error::Error>> {
    /// let key_sets = KeySetCache::new(reqwest::Client::new());
    /// let pending = login.complete(platform, response, &key_sets).await?;
    /// let is_registered = deployments.iter().any(|id| id == pending.deployment_id());
    /// let launch = pending.complete(is_registered)?;
    /// if let Message::ResourceLink { resource_link, .. } = &launch.message {
    ///     println!("resource link {}", resource_link.id);
    /// }
    /// # Ok(())
    /// # }
    /// ```
    pub async fn complete(
        self,
        platform: &Platform,
        response: &AuthenticationResponse,
        key_sets: &KeySetCache,
    ) -> Result<PendingLaunch, LaunchError> {
        if response.state != self.state {
            return Err(LaunchError::StateMismatch);
        }
        let id_token = match (&response.id_token, &response.error) {
            (Some(id_token), _) => id_token,
            (None, Some(error)) => {
                return Err(LaunchError::ErrorResponse {
                    error: error.clone(),
                    description: response.error_description.clone(),
                });
            }
            (None, None) => return Err(LaunchError::MissingIdToken),
        };
        let claims = key_sets.verify(&platform.key_set_url, id_token).await?;
        validate_claims(platform, &self.nonce, claims)
    }
}
