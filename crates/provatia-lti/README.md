# provatia-lti

LTI 1.3 as a tool speaks it: the login and the validation of launches and deep linking requests, the responses of Deep Linking 2.0, and the score service of Assignment and Grade Services 2.0. The LTI tool and the test learning platform are built on it.

## Use

```rust
use provatia_lti::{LoginInitiation, PendingLogin, Platform};
use reqwest::Url;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // A registered learning platform, and its login initiation.
    let (platform, initiation): (Platform, LoginInitiation) =
        include!(concat!(env!("CARGO_MANIFEST_DIR"), "/doc/login.rs"));
    let redirect_uri = Url::parse("https://tool.example/launch")?;
    let (request, login) = PendingLogin::begin(&platform, &initiation, &redirect_uri);
    assert!(request.query_pairs().any(|(name, value)| name == "state" && value == login.state));
    Ok(())
}
```

The learning platform's answer completes the login: `login.complete(&platform, &response, &key_sets)` validates its ID token into a `PendingLaunch`. The tool looks its deployment up, and `complete` then gives the `Launch`, whose `Message` is a resource link launch or a deep linking request.

## How it works

```mermaid
sequenceDiagram
  participant platform as Learning platform
  participant tool as Tool, on provatia-lti
  platform->>tool: LoginInitiation
  tool-->>platform: PendingLogin::begin: the authorisation request, with a state and a nonce
  platform->>tool: AuthenticationResponse, an ID token
  tool->>platform: KeySetCache: the key set, when it lacks the key
  tool->>tool: PendingLogin::complete: a PendingLaunch, or a LaunchError
  tool-->>platform: DeepLinkingResponse, to a deep linking request
  tool->>platform: publish_score, with an access token of AccessTokenCache
```

Messages are JSON Web Tokens signed with RS256 under a key that their `kid` header names (1EdTech Security Framework 1.0, sections 6.1 and 6.3). They are read and signed with `jsonwebtoken`; [Dependencies](../../docs/dependencies.md) says why the login is written here.

## Tests

`cargo test --package provatia-lti`, for which the [test learning platform](../../tools/provatia-test-learning-platform/README.md) takes the scores, and itself tests the deep linking responses.
