//! The check of a request taken in Safe Exam Browser: the hashes it carries
//! of the Config Key and of a Browser Exam Key, each the SHA-256, in
//! lower-case hexadecimal, of an address without its fragment followed by
//! the key in lower-case hexadecimal (`specs/kernel/safe-exam-browser`
//! "Hashes of Safe Exam Browser"). The browser sends them in its own
//! headers for the address of the request; a page reads them from the
//! browser's JavaScript API, computed for the page's address, and sends
//! them in two other headers, with that address in [`PAGE`], since the
//! browser sends its own only to the host of the page
//! (`SafeExamBrowser.Browser/Handlers/ResourceHandler.cs`
//! of `SafeExamBrowser/seb-win-refactoring`). Safe Exam Browser's developer
//! pages "Config Key" and "Browser Exam Key, Request Hash For Validating
//! Safe Exam Browser", read on 2026-12-19, define the hashes.

use axum::http::{HeaderMap, Uri, header};
use sha2::{Digest, Sha256};

/// The header in which Safe Exam Browser sends the hash of the Config Key
/// for the address of the request.
pub const CONFIG_KEY_HASH: &str = "x-safeexambrowser-configkeyhash";
/// The header in which Safe Exam Browser sends the hash of its Browser
/// Exam Key for the address of the request.
const REQUEST_HASH: &str = "x-safeexambrowser-requesthash";
/// The header in which a page sends its address, for which the browser's
/// JavaScript API computed the hashes it sends beside it.
pub const PAGE: &str = "safe-exam-browser-page";
/// The header in which a page sends `SafeExamBrowser.security.configKey`.
const PAGE_CONFIG_KEY_HASH: &str = "safe-exam-browser-config-key-hash";
/// The header in which a page sends
/// `SafeExamBrowser.security.browserExamKey`.
const PAGE_REQUEST_HASH: &str = "safe-exam-browser-request-hash";

/// The digits of a key, or of a hash: 32 bytes in hexadecimal.
const KEY_DIGITS: usize = 64;

/// The most Browser Exam Keys an examination lists, one for each version of
/// the browser its candidates run, a chosen value.
pub const MAX_BROWSER_EXAM_KEYS: usize = 20;

/// The key `text`, a Config Key or a Browser Exam Key, in lower-case
/// hexadecimal, if it is one: 64 hexadecimal digits of either case.
#[must_use]
pub fn key(text: &str) -> Option<String> {
    (text.len() == KEY_DIGITS && text.bytes().all(|digit| digit.is_ascii_hexdigit()))
        .then(|| text.to_ascii_lowercase())
}

/// Whether the request of `uri` and `headers` carries the hashes of
/// `config_key` and of one of `browser_exam_keys`, each in lower-case
/// hexadecimal: in the browser's own headers, for the request's address
/// with either scheme, since a proxy may end TLS before the service; or in
/// the headers of a page, for the page's address.
#[must_use]
pub fn verified(
    headers: &HeaderMap,
    uri: &Uri,
    config_key: &str,
    browser_exam_keys: &[String],
) -> bool {
    hashes_sent(headers, uri).iter().any(|sent| {
        matches(&sent.address, config_key, sent.config_key)
            && sent.browser_exam_key.is_some_and(|hash| {
                browser_exam_keys
                    .iter()
                    .any(|key| matches(&sent.address, key, hash))
            })
    })
}

/// Whether the request of `uri` and `headers` carries the hash of
/// `config_key`, as [`verified`] reads it: Safe Exam Browser of any version
/// is open with that configuration.
#[must_use]
pub fn is_configured(headers: &HeaderMap, uri: &Uri, config_key: &str) -> bool {
    hashes_sent(headers, uri)
        .iter()
        .any(|sent| matches(&sent.address, config_key, sent.config_key))
}

/// The hashes that a request carries for one address.
struct Sent<'a> {
    address: String,
    config_key: &'a str,
    browser_exam_key: Option<&'a str>,
}

/// The hashes that the request of `uri` and `headers` carries: the
/// browser's own, of the request's address with either scheme, and those of
/// a page.
fn hashes_sent<'a>(headers: &'a HeaderMap, uri: &Uri) -> Vec<Sent<'a>> {
    let sent = |name: &str| headers.get(name).and_then(|value| value.to_str().ok());
    let mut hashes = Vec::new();
    if let Some(config_key) = sent(CONFIG_KEY_HASH) {
        let browser_exam_key = sent(REQUEST_HASH);
        hashes.extend(request_addresses(headers, uri).map(|address| Sent {
            address,
            config_key,
            browser_exam_key,
        }));
    }
    hashes.extend(
        sent(PAGE)
            .zip(sent(PAGE_CONFIG_KEY_HASH))
            .map(|(address, config_key)| Sent {
                address: address.to_owned(),
                config_key,
                browser_exam_key: sent(PAGE_REQUEST_HASH),
            }),
    );
    hashes
}

/// The hash of `key` for `address`, without the address's fragment, in
/// lower-case hexadecimal.
#[must_use]
pub fn hash(address: &str, key: &str) -> String {
    let address = address
        .split_once('#')
        .map_or(address, |(address, _)| address);
    let mut digest = Sha256::new();
    digest.update(address.as_bytes());
    digest.update(key.as_bytes());
    base16ct::lower::encode_string(&digest.finalize())
}

/// Whether `sent` is the hash of `key` for `address`, compared in a time
/// that does not depend on where they differ.
fn matches(address: &str, key: &str, sent: &str) -> bool {
    aws_lc_rs::constant_time::verify_slices_are_equal(
        hash(address, key).as_bytes(),
        sent.to_ascii_lowercase().as_bytes(),
    )
    .is_ok()
}

/// The absolute addresses the request of `uri` and `headers` may have been
/// made for, `http` and `https`, at the authority of its target or else of
/// its `Host` header; none without either.
fn request_addresses(headers: &HeaderMap, uri: &Uri) -> impl Iterator<Item = String> {
    let authority = uri.authority().map(ToString::to_string).or_else(|| {
        headers
            .get(header::HOST)
            .and_then(|host| host.to_str().ok())
            .map(str::to_owned)
    });
    let path = uri.path_and_query().map_or("/", |path| path.as_str());
    authority.into_iter().flat_map(move |authority| {
        ["http", "https"].map(|scheme| format!("{scheme}://{authority}{path}"))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    use axum::http::HeaderValue;

    /// The SHA-256 of `config` and of `browser`, keys of no examination.
    const CONFIG_KEY: &str = "b79606fb3afea5bd1609ed40b622142f1c98125abcfe89a76a661b0e8e343910";
    const BROWSER_EXAM_KEY: &str =
        "d4c3e8a11256ab82a4fc72560eb4a2b0e87bad820c290dd9b03616de240aa6db";

    /// The headers named, with the values given.
    fn headers(pairs: &[(&'static str, &str)]) -> HeaderMap {
        let mut headers = HeaderMap::new();
        for (name, value) in pairs {
            headers.insert(*name, HeaderValue::from_str(value).expect("a header value"));
        }
        headers
    }

    /// As `KeyGenerator.CalculateConfigurationKeyHash` of
    /// `SafeExamBrowser/seb-win-refactoring` computes it: the SHA-256 of the
    /// UTF-8 address without its fragment followed by the key; the value
    /// was computed with `printf '%s' <address><key> | shasum -a 256`.
    #[test]
    fn a_hash_is_of_the_address_without_its_fragment_followed_by_the_key() {
        let expected = "ca506483041baafe267b0a298d1f4833687238c023d30c6092c3bc4ebb3262a6";
        assert_eq!(
            hash("https://kernel.example/v1/attempts/a?x=1", CONFIG_KEY),
            expected
        );
        assert_eq!(
            hash("https://kernel.example/v1/attempts/a?x=1#code", CONFIG_KEY),
            expected
        );
    }

    #[test]
    fn a_key_is_64_hexadecimal_digits_of_either_case() {
        assert_eq!(
            key(&CONFIG_KEY.to_ascii_uppercase()).as_deref(),
            Some(CONFIG_KEY)
        );
        assert_eq!(key(&CONFIG_KEY[1..]), None);
        assert_eq!(key(&format!("{}g", &CONFIG_KEY[1..])), None);
    }

    #[test]
    fn the_browsers_headers_pass_for_the_address_of_the_request_alone() {
        let uri: Uri = "/v1/attempts/a/state".parse().expect("a URI");
        let address = "https://kernel.example/v1/attempts/a/state";
        let keys = [BROWSER_EXAM_KEY.to_owned()];
        let sent = headers(&[
            ("host", "kernel.example"),
            (CONFIG_KEY_HASH, &hash(address, CONFIG_KEY)),
            (REQUEST_HASH, &hash(address, BROWSER_EXAM_KEY)),
        ]);
        assert!(verified(&sent, &uri, CONFIG_KEY, &keys));
        let other: Uri = "/v1/attempts/a/items/1".parse().expect("a URI");
        assert!(!verified(&sent, &other, CONFIG_KEY, &keys));
        assert!(!verified(&sent, &uri, BROWSER_EXAM_KEY, &keys));
        assert!(!verified(&sent, &uri, CONFIG_KEY, &[CONFIG_KEY.to_owned()]));
        assert!(is_configured(&sent, &uri, CONFIG_KEY));
        assert!(!is_configured(&sent, &other, CONFIG_KEY));
        assert!(!is_configured(&sent, &uri, BROWSER_EXAM_KEY));
    }

    #[test]
    fn the_headers_of_a_page_pass_for_the_pages_address() {
        let uri: Uri = "/v1/attempts/a/state".parse().expect("a URI");
        let page = "https://platform.example/candidate/";
        let keys = [CONFIG_KEY.to_owned(), BROWSER_EXAM_KEY.to_owned()];
        let sent = headers(&[
            ("host", "kernel.example"),
            (PAGE, page),
            (PAGE_CONFIG_KEY_HASH, &hash(page, CONFIG_KEY)),
            (PAGE_REQUEST_HASH, &hash(page, BROWSER_EXAM_KEY)),
        ]);
        assert!(verified(&sent, &uri, CONFIG_KEY, &keys));
        assert!(is_configured(&sent, &uri, CONFIG_KEY));
        assert!(!is_configured(&sent, &uri, BROWSER_EXAM_KEY));
        let elsewhere = headers(&[
            (PAGE, "https://platform.example/other"),
            (PAGE_CONFIG_KEY_HASH, &hash(page, CONFIG_KEY)),
            (PAGE_REQUEST_HASH, &hash(page, BROWSER_EXAM_KEY)),
        ]);
        for none in [elsewhere, HeaderMap::new()] {
            assert!(!verified(&none, &uri, CONFIG_KEY, &keys));
            assert!(!is_configured(&none, &uri, CONFIG_KEY));
        }
    }
}
