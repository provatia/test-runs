//! Registered learning platforms, and the URLs the tool takes from one.

use std::net::IpAddr;

use reqwest::Url;

/// A learning platform as the tool has registered it: what the tool checks
/// its messages against, and where it reaches its services.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Platform {
    /// The issuer identifier, the `iss` of the learning platform's messages.
    pub issuer: String,
    /// The client identifier the learning platform assigned to the tool.
    pub client_id: String,
    /// The deployments of the tool on the learning platform that the tool
    /// accepts messages for.
    pub deployment_ids: Vec<String>,
    /// The URL of the learning platform's key set.
    pub key_set_url: Url,
    /// The learning platform's OpenID Connect authorisation endpoint, to
    /// which the tool sends its authentication requests.
    pub authorization_url: Url,
    /// The learning platform's OAuth 2.0 token endpoint, from which the tool
    /// obtains access tokens for its services.
    pub token_url: Url,
    /// The audience of the tool's client assertions, where the learning
    /// platform names one other than its token endpoint: the Security
    /// Framework, section 4.1.1, has the two parties agree on it.
    pub token_audience: Option<String>,
}

/// Whether what is sent to `url` cannot be read on its way: it is an `https`
/// URL, or an `http` URL whose host is a loopback address, from which nothing
/// leaves the machine. LTI 1.3 Core, section 3, requires HTTPS for every URL
/// in a message or a service.
///
/// # Examples
///
/// ```
/// use provatia_lti::is_https_or_loopback;
/// use reqwest::Url;
///
/// assert!(is_https_or_loopback(&Url::parse("https://platform.example/token")?));
/// assert!(is_https_or_loopback(&Url::parse("http://127.0.0.1:7300/token")?));
/// assert!(!is_https_or_loopback(&Url::parse("http://platform.example/token")?));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[must_use]
pub fn is_https_or_loopback(url: &Url) -> bool {
    let is_on_loopback = || {
        url.host_str()
            .and_then(|host| host.trim_matches(['[', ']']).parse::<IpAddr>().ok())
            .is_some_and(|address| address.is_loopback())
    };
    url.scheme() == "https" || (url.scheme() == "http" && is_on_loopback())
}

/// The URL `text`, a claim of a learning platform's message, or why the tool
/// sends nothing to it.
pub(crate) fn url_of_message(text: &str) -> Result<Url, String> {
    let url = Url::parse(text).map_err(|error| error.to_string())?;
    if !is_https_or_loopback(&url) {
        return Err("the URL is no https:// URL".to_owned());
    }
    if !url.username().is_empty() || url.password().is_some() {
        return Err("the URL holds a user name or a password".to_owned());
    }
    Ok(url)
}
