//! The tool's signing keys and the key set that publishes them.

use std::fmt;
use std::time::Duration;

use aws_lc_rs::encoding::AsDer;
use aws_lc_rs::rsa::{KeyPair, KeySize};
use jsonwebtoken::jwk::{Jwk, PublicKeyUse, ThumbprintHash};
use jsonwebtoken::{Algorithm, EncodingKey, Header};
use pem::{EncodeConfig, LineEnding, Pem};
use serde::Serialize;
use thiserror::Error;

/// How long a message the tool signs is valid, a client assertion or a deep
/// linking response: the five minutes the 1EdTech Security Framework,
/// section 4.1.1, gives as typical for a client assertion.
pub(crate) const MESSAGE_LIFETIME: Duration = Duration::from_mins(5);

/// The size of the keys [`SigningKey::generate`] makes: 3072 bits, the
/// smallest RSA size NIST SP 800-57 Part 1 rates at 128 bits of security,
/// so a key stays acceptable after 2030, when 2048-bit keys do not.
const GENERATED_KEY_SIZE: KeySize = KeySize::Rsa3072;

/// An RSA private key with which the tool signs its messages, using RS256,
/// the algorithm the 1EdTech Security Framework, section 6.1, requires.
///
/// Its key identifier is the RFC 7638 SHA-256 thumbprint of its public key,
/// so that two keys never share one, as section 6.3 requires.
///
/// # Examples
///
/// ```
/// use provatia_lti::SigningKey;
///
/// let key = SigningKey::generate()?;
/// let restored = SigningKey::from_pem(key.as_pem())?;
/// assert_eq!(restored.key_id(), key.key_id());
/// # Ok::<(), provatia_lti::KeyError>(())
/// ```
pub struct SigningKey {
    encoding: EncodingKey,
    key_id: String,
    public: Jwk,
    pem: String,
}

impl SigningKey {
    /// Generates a new 3072-bit key.
    ///
    /// # Errors
    ///
    /// Returns an error when the cryptographic library cannot generate the
    /// key.
    pub fn generate() -> Result<Self, KeyError> {
        // aws-lc-rs's error says no more than that the operation failed.
        let pair = KeyPair::generate(GENERATED_KEY_SIZE).map_err(|_| KeyError::Generation)?;
        let der = pair.as_der().map_err(|_| KeyError::Encoding)?;
        let pem = pem::encode_config(
            &Pem::new("PRIVATE KEY", der.as_ref()),
            EncodeConfig::new().set_line_ending(LineEnding::LF),
        );
        Self::from_pem(&pem)
    }

    /// Reads a key from its PEM form, PKCS #8 (`PRIVATE KEY`) or PKCS #1
    /// (`RSA PRIVATE KEY`).
    ///
    /// # Errors
    ///
    /// Returns an error when `pem` is not an RSA private key.
    pub fn from_pem(pem: &str) -> Result<Self, KeyError> {
        let encoding =
            EncodingKey::from_rsa_pem(pem.as_bytes()).map_err(KeyError::NotRsaPrivateKey)?;
        let mut public = Jwk::from_encoding_key(&encoding, Algorithm::RS256)
            .map_err(KeyError::NotRsaPrivateKey)?;
        let key_id = public
            .thumbprint(ThumbprintHash::SHA256)
            .map_err(KeyError::Thumbprint)?;
        public.common.key_id = Some(key_id.clone());
        public.common.public_key_use = Some(PublicKeyUse::Signature);
        Ok(Self {
            encoding,
            key_id,
            public,
            pem: pem.to_owned(),
        })
    }

    /// The key in the PEM form it was read from, or PKCS #8 for a generated
    /// key, for storage.
    #[must_use]
    pub fn as_pem(&self) -> &str {
        &self.pem
    }

    /// The key identifier, which a signed message names in its `kid`
    /// header.
    #[must_use]
    pub fn key_id(&self) -> &str {
        &self.key_id
    }

    /// Signs `claims` as a JSON Web Token whose header names the algorithm
    /// RS256 and this key's identifier.
    ///
    /// # Errors
    ///
    /// Returns an error when `claims` cannot be serialised as JSON.
    ///
    /// # Examples
    ///
    /// ```
    /// use provatia_lti::SigningKey;
    /// use serde_json::json;
    ///
    /// let key = SigningKey::generate()?;
    /// let token = key.sign(&json!({ "iss": "https://tool.example", "exp": 1_900_000_000 }))?;
    /// assert_eq!(token.split('.').count(), 3);
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    pub fn sign<C: Serialize>(&self, claims: &C) -> Result<String, SigningError> {
        let mut header = Header::new(Algorithm::RS256);
        header.kid = Some(self.key_id().to_owned());
        jsonwebtoken::encode(&header, claims, &self.encoding).map_err(SigningError)
    }
}

impl fmt::Debug for SigningKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SigningKey")
            .field("key_id", &self.key_id())
            .finish_non_exhaustive()
    }
}

/// A JSON Web Key Set (RFC 7517, section 5) of public keys, the form in
/// which the tool publishes its signing keys at its key set URL.
///
/// # Examples
///
/// ```
/// use provatia_lti::{KeySet, SigningKey};
///
/// let key = SigningKey::generate()?;
/// let set: KeySet = [&key].into_iter().collect();
/// let published = serde_json::to_value(&set)?;
/// assert_eq!(published["keys"][0]["kid"], key.key_id());
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Debug, Serialize)]
pub struct KeySet {
    keys: Vec<Jwk>,
}

impl<'a> FromIterator<&'a SigningKey> for KeySet {
    fn from_iter<I: IntoIterator<Item = &'a SigningKey>>(keys: I) -> Self {
        Self {
            keys: keys.into_iter().map(|key| key.public.clone()).collect(),
        }
    }
}

/// A signing key that cannot be generated, or PEM text that holds no usable
/// RSA private key.
#[derive(Debug, Error)]
pub enum KeyError {
    /// The cryptographic library cannot generate an RSA key.
    #[error("the RSA key cannot be generated")]
    Generation,
    /// The cryptographic library cannot encode the generated key.
    #[error("the RSA key cannot be encoded")]
    Encoding,
    /// The PEM text is not an RSA private key.
    #[error("not an RSA private key")]
    NotRsaPrivateKey(#[source] jsonwebtoken::errors::Error),
    /// The public key's thumbprint cannot be computed.
    #[error("the key's thumbprint cannot be computed")]
    Thumbprint(#[source] jsonwebtoken::errors::Error),
}

/// Claims that cannot be signed, because they do not serialise as JSON.
#[derive(Debug, Clone, Error)]
#[error("the claims cannot be signed")]
pub struct SigningError(#[source] jsonwebtoken::errors::Error);
