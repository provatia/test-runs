//! The registration of the test learning platform with the tool, and of the
//! tool with it.

use provatia_kernel_client::ApiCredential;
use provatia_lti::Platform;
use provatia_lti_tool::configuration::Configuration;
use provatia_lti_tool::id::RegistrationId;
use provatia_lti_tool::registrations::{self, Registration};
use provatia_test_learning_platform::{TestLearningPlatform, Tool};
use tokio::net::TcpListener;

use crate::database::{ToolDatabase, secret_keys};

/// The client identifier the test learning platform assigns to the tool.
pub(crate) const CLIENT_ID: &str = "provatia-tool";
/// The client identifier of a second registration of the test learning
/// platform.
pub const SECOND_CLIENT_ID: &str = "provatia-tool-2";
/// The tool's deployment on the test learning platform.
pub const DEPLOYMENT_ID: &str = "deployment-1";

/// Registers `platform` with the tool of `database` as the client
/// `client_id`, bound to the tenant of `credential`.
///
/// # Panics
///
/// Panics if `credential` is not an API credential, or the registration
/// cannot be stored.
pub(crate) async fn register(
    database: &ToolDatabase,
    platform: &TestLearningPlatform,
    client_id: &str,
    credential: &str,
) -> RegistrationId {
    let registration = Registration {
        platform: Platform {
            issuer: platform.issuer(),
            client_id: client_id.to_owned(),
            key_set_url: platform.key_set_url(),
            authorization_url: platform.authorization_url(),
            token_url: platform.token_url(),
            token_audience: None,
        },
        api_credential: ApiCredential::new(credential.to_owned()).expect("an API credential"),
    };
    let deployment_ids = [DEPLOYMENT_ID.to_owned()];
    registrations::insert(
        &database.pool,
        &secret_keys(),
        &registration,
        &deployment_ids,
    )
    .await
    .expect("a registration")
}

/// A test learning platform that has registered the tool configured with
/// `configuration`.
///
/// # Panics
///
/// Panics if the learning platform cannot be started.
pub(crate) async fn platform_registering(configuration: &Configuration) -> TestLearningPlatform {
    let urls = &configuration.public_urls;
    TestLearningPlatform::start(
        TcpListener::bind("127.0.0.1:0").await.expect("a port"),
        Tool {
            client_id: CLIENT_ID.to_owned(),
            deployment_id: DEPLOYMENT_ID.to_owned(),
            login_url: urls.login.clone(),
            launch_url: urls.launch.clone(),
            key_set_url: urls.key_set.clone(),
        },
    )
    .await
    .expect("a learning platform")
}
