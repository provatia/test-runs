//! The tool's signing keys and the key set that publishes them.

use provatia_lti::KeySet;
use serde_json::json;

use crate::support::KEYS;

#[test]
fn the_published_key_set_holds_public_rs256_signing_keys_only() {
    let [first, second] = &*KEYS;
    let set: KeySet = [first, second].into_iter().collect();
    let published = json!(set);
    let keys = published["keys"].as_array().expect("a list of keys");
    assert_eq!(keys.len(), 2);
    for (key, signing) in keys.iter().zip([first, second]) {
        let mut members: Vec<&str> = key
            .as_object()
            .expect("a key")
            .keys()
            .map(String::as_str)
            .collect();
        members.sort_unstable();
        assert_eq!(members, ["alg", "e", "kid", "kty", "n", "use"]);
        assert_eq!(key["kty"], "RSA");
        assert_eq!(key["alg"], "RS256");
        assert_eq!(key["use"], "sig");
        assert_eq!(key["kid"], signing.key_id());
    }
    assert_ne!(first.key_id(), second.key_id());
}
