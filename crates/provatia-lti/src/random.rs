//! Random values, such as a login's state and nonce and a client
//! assertion's `jti`.

/// The number of random bytes in a value: 256 bits.
const RANDOM_BYTES: usize = 32;

/// A random value of 256 bits, in lower-case hexadecimal: the form of the
/// states, nonces, and JSON Web Token identifiers this crate issues, which
/// no one can guess.
///
/// # Panics
///
/// Panics if the operating system cannot supply random bytes.
///
/// # Examples
///
/// ```
/// let value = provatia_lti::random_hex();
/// assert_eq!(value.len(), 64);
/// assert!(value.bytes().all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f')));
/// ```
#[must_use]
pub fn random_hex() -> String {
    let mut bytes = [0; RANDOM_BYTES];
    getrandom::fill(&mut bytes).expect("the operating system supplies random bytes");
    base16ct::lower::encode_string(&bytes)
}
