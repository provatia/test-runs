// A registered learning platform and its login initiation, which the
// documentation's examples begin a login with. An example includes it as
// an expression, with
// `let (platform, initiation): (Platform, LoginInitiation) = include!(...)`.
(
    provatia_lti::Platform {
        issuer: "https://platform.example".to_owned(),
        client_id: "tool".to_owned(),
        deployment_ids: vec!["1".to_owned()],
        key_set_url: reqwest::Url::parse("https://platform.example/jwks")?,
        authorization_url: reqwest::Url::parse("https://platform.example/authorize")?,
        token_url: reqwest::Url::parse("https://platform.example/token")?,
        token_audience: None,
    },
    provatia_lti::LoginInitiation {
        issuer: "https://platform.example".to_owned(),
        login_hint: "user-7".to_owned(),
        target_link_uri: "https://tool.example/launch".to_owned(),
        lti_message_hint: None,
        client_id: None,
        lti_storage_target: None,
    },
)
