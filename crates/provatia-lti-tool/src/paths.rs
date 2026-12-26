//! The paths of the tool's endpoints under its public URL, which
//! `crate::endpoints::router` serves and `crate::configuration::PublicUrls`
//! gives to learning platforms and browsers.

/// The path of the login initiation endpoint.
pub(crate) const LOGIN: &str = "login";
/// The path of the launch endpoint.
pub(crate) const LAUNCH: &str = "launch";
/// The path of the key set.
pub(crate) const KEY_SET: &str = "jwks";
/// The path of the values a learning platform registers the tool with.
pub(crate) const CONFIGURATION: &str = "configuration";
/// The path of the player bundle's files.
pub(crate) const PLAYER: &str = "player";
/// The player bundle's entry module, in [`PLAYER`].
pub(crate) const PLAYER_ENTRY: &str = "provatia-player.js";
/// The stylesheet of the player's tokens, in [`PLAYER`].
pub(crate) const TOKENS_STYLESHEET: &str = "tokens.css";
/// The path under which each deep linking session has its picker.
pub(crate) const DEEP_LINKING: &str = "deep-linking";
/// The path of the stylesheet of the tool's pages.
pub(crate) const PAGES_STYLESHEET: &str = "pages.css";
/// The path of the script that submits a deep linking response's form.
pub(crate) const SUBMIT_SCRIPT: &str = "submit.js";
/// The path of the script that keeps a login's state in the learning
/// platform's postMessage storage and reads it back.
pub(crate) const PLATFORM_STORAGE_SCRIPT: &str = "platform-storage.js";
/// The path of the script that says on the player's page that the learner's
/// session has ended.
pub(crate) const SESSION_END_SCRIPT: &str = "session-end.js";
