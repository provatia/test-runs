//! The Provatia LTI 1.3 tool.
//!
//! `provatia-lti-tool serve` serves the tool; `provatia-lti-tool migrate`
//! applies the schema's migrations; `provatia-lti-tool platform register`,
//! `list`, `export`, `update`, and `remove` register a learning platform,
//! print the registrations, print the links and attempts of one, and change
//! and remove one; `provatia-lti-tool link bind`
//! binds a resource link to a delivery; `provatia-lti-tool key rotate`
//! rotates the signing key, and `provatia-lti-tool replace-key` and
//! `replace-lost-key` replace the key the tool's secrets are sealed under.
//! Each command reads the environment variables it uses, which
//! `docs/installing.md` lists, as `docs/operating.md` the commands.

use std::error::Error;
use std::io::{self, BufWriter, Write};
use std::num::NonZeroU32;
use std::process::ExitCode;

use clap::builder::NonEmptyStringValueParser;
use clap::{ArgGroup, Parser, Subcommand};
use provatia_kernel_client::{ApiCredential, Client, DeliveryId, KernelUrl, RequestError, Scope};
use provatia_lti::{Platform, is_https_or_loopback};
use provatia_lti_tool::binding::{Binding, parse_attempt_limit};
use provatia_lti_tool::configuration::{
    Configuration, DatabaseConfiguration, KernelConfiguration, KeyConfiguration,
};
use provatia_lti_tool::database::DATABASE;
use provatia_lti_tool::id::RegistrationId;
use provatia_lti_tool::links::{self, BindingError, Link};
use provatia_lti_tool::registrations::{
    self, IssuerRegistration, Registration, RegistrationChange, RegistrationError,
};
use provatia_lti_tool::signing_keys::{self, NewKey};
use provatia_lti_tool::state::{StateError, ToolState};
use provatia_lti_tool::{expiry, export, key_replacement, metrics, score_publication};
use provatia_service::{
    Background, Process, RefusalError, is_web_url_without_user_information, log, read_secret_line,
    refused_if, run_command,
};
use reqwest::Url;
use serde_json::json;
use sqlx::PgPool;

/// The executable's name, which its messages begin with.
const PROGRAM: &str = "provatia-lti-tool";

/// The scopes of the kernel a registration's API credential carries: the
/// tool lists tests and creates deliveries for the picker, reads
/// deliveries, starts and reads attempts, reads their results to publish
/// scores, and follows the event log.
const REQUIRED_SCOPES: [Scope; 7] = [
    Scope::ContentRead,
    Scope::DeliveriesRead,
    Scope::DeliveriesWrite,
    Scope::AttemptsRead,
    Scope::AttemptsWrite,
    Scope::EventsRead,
    Scope::ResultsRead,
];

#[derive(Debug, Parser)]
#[command(name = "provatia-lti-tool", version = provatia_service::VERSION, about = "The Provatia LTI 1.3 tool")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Serve the tool.
    Serve,
    /// Apply the schema's migrations to the tool's database.
    Migrate,
    /// Manage learning platform registrations.
    #[command(subcommand)]
    Platform(Box<PlatformCommand>),
    /// Manage resource links.
    #[command(subcommand)]
    Link(Box<LinkCommand>),
    /// Manage the tool's signing keys.
    #[command(subcommand)]
    Key(KeyCommand),
    /// Seal the stored secrets again under the key of
    /// `PROVATIA_LTI_SECRET_KEY`, in the place of that of
    /// `PROVATIA_LTI_SECOND_SECRET_KEY`, while instances serve.
    ReplaceKey,
    /// Record the key of `PROVATIA_LTI_SECRET_KEY` in the place of one
    /// that is lost, with every instance stopped, and delete the signing
    /// keys only the lost one opens.
    ReplaceLostKey,
}

#[derive(Debug, Subcommand)]
enum PlatformCommand {
    /// Register a learning platform, bound to the tenant of the API
    /// credential read from the first line of standard input.
    Register {
        /// The learning platform's issuer identifier.
        #[arg(long)]
        issuer: String,
        /// The client identifier the learning platform assigned to the tool.
        #[arg(long)]
        client_id: String,
        /// A deployment of the tool on the learning platform; repeat for each.
        #[arg(long = "deployment-id", required = true)]
        deployment_ids: Vec<String>,
        /// The URL of the learning platform's key set.
        #[arg(long, value_parser = learning_platform_url)]
        key_set_url: Url,
        /// The learning platform's OpenID Connect authorisation endpoint.
        #[arg(long, value_parser = learning_platform_url)]
        authorization_url: Url,
        /// The learning platform's OAuth 2.0 token endpoint.
        #[arg(long, value_parser = learning_platform_url)]
        token_url: Url,
        /// The audience the learning platform expects in the tool's client
        /// assertions, if it is not the token endpoint's URL.
        #[arg(long, value_parser = NonEmptyStringValueParser::new())]
        token_audience: Option<String>,
    },
    /// Print each registration, a JSON object on a line, with its deployments
    /// and the number of links bound in each, and without its API credential.
    List,
    /// Print each link and each attempt of a learning platform's registration,
    /// a JSON object on a line. An attempt names its learner by the subject
    /// claim, which is personal data.
    Export {
        /// The learning platform's issuer identifier.
        #[arg(long)]
        issuer: String,
        /// The client identifier of the learning platform's registration,
        /// needed when the issuer has several.
        #[arg(long)]
        client_id: Option<String>,
    },
    /// Change a learning platform's registration: each value given replaces
    /// the stored one, and the others are kept.
    #[command(group(ArgGroup::new("change").required(true).multiple(true)))]
    Update {
        /// The learning platform's issuer identifier.
        #[arg(long)]
        issuer: String,
        /// The client identifier of the learning platform's registration,
        /// needed when the issuer has several.
        #[arg(long)]
        client_id: Option<String>,
        /// A deployment of the tool on the learning platform; repeat for
        /// each. The deployments given replace the stored ones, and a
        /// deployment left out is deleted with the links bound in it.
        #[arg(long = "deployment-id", group = "change")]
        deployment_ids: Vec<String>,
        /// The URL of the learning platform's key set.
        #[arg(long, group = "change", value_parser = learning_platform_url)]
        key_set_url: Option<Url>,
        /// The learning platform's OpenID Connect authorisation endpoint.
        #[arg(long, group = "change", value_parser = learning_platform_url)]
        authorization_url: Option<Url>,
        /// The learning platform's OAuth 2.0 token endpoint.
        #[arg(long, group = "change", value_parser = learning_platform_url)]
        token_url: Option<Url>,
        /// The audience the learning platform expects in the tool's client
        /// assertions; empty for the token endpoint's URL.
        #[arg(long, group = "change")]
        token_audience: Option<String>,
        /// Replace the API credential with one of the same tenant, read from
        /// the first line of standard input.
        #[arg(long, group = "change")]
        api_credential: bool,
    },
    /// Remove a learning platform's registration, with everything the tool
    /// stores about the learning platform.
    Remove {
        /// The learning platform's issuer identifier.
        #[arg(long)]
        issuer: String,
        /// The client identifier of the learning platform's registration,
        /// needed when the issuer has several.
        #[arg(long)]
        client_id: Option<String>,
    },
}

#[derive(Debug, Subcommand)]
enum LinkCommand {
    /// Bind a resource link to a delivery of the tenant its learning platform
    /// is bound to, in place of any delivery it was bound to.
    Bind {
        /// The learning platform's issuer identifier.
        #[arg(long)]
        issuer: String,
        /// The client identifier of the learning platform's registration,
        /// needed when the issuer has several.
        #[arg(long)]
        client_id: Option<String>,
        /// The deployment the resource link belongs to.
        #[arg(long)]
        deployment_id: String,
        /// The resource link's identifier, unique within the deployment.
        #[arg(long)]
        resource_link_id: String,
        /// The delivery's identifier.
        #[arg(long)]
        delivery_id: String,
        /// The attempts a learner may complete; without it, a link bound
        /// again keeps its limit, and a new one has none.
        #[arg(long, value_parser = parse_attempt_limit)]
        attempt_limit: Option<NonZeroU32>,
    },
}

#[derive(Debug, Subcommand)]
enum KeyCommand {
    /// Store a new signing key, published at once and signing from a
    /// minute later on every instance.
    Rotate,
}

fn main() -> ExitCode {
    match Cli::parse().command {
        Command::Serve => run_command(PROGRAM, serve),
        Command::Migrate => run_command(PROGRAM, migrate),
        Command::Platform(platform) => run_command(PROGRAM, |configuration| {
            manage_platform(*platform, configuration)
        }),
        Command::Link(link) => {
            run_command(PROGRAM, |configuration| manage_link(*link, configuration))
        }
        Command::Key(key) => run_command(PROGRAM, |configuration| manage_key(key, configuration)),
        Command::ReplaceKey => run_command(PROGRAM, replace_key),
        Command::ReplaceLostKey => run_command(PROGRAM, replace_lost_key),
    }
}

/// Serves the tool as `configuration` says, and publishes scores, with a
/// signing key generated first when the tool has none.
async fn serve(configuration: Configuration) -> Result<(), Box<dyn Error>> {
    let process = Process::start(PROGRAM, configuration.otlp_endpoint.as_deref())?;
    let address = configuration.listen_address;
    let mut background = Vec::new();
    let starting = async {
        let pool = DATABASE
            .open_sealed(&configuration.database_url, &configuration.secret_keys)
            .await?;
        if configuration.otlp_endpoint.is_some() {
            background.push(metrics::start_gauge(pool.clone()));
        }
        let login_url = json!(configuration.public_urls.login.as_str());
        background.push(expiry::start_deletion(pool.clone()));
        let state = ToolState::load(pool, configuration)
            .await
            .map_err(|error| refused_if(|error| matches!(error, StateError::Bundle(_)), error))?;
        let publication = score_publication::follow_each(state.clone());
        background.push(Background::start(publication));
        Ok((state, [("login_url", login_url)]))
    };
    process.serve(starting, address).await
}

/// Applies the schema's migrations to the database `configuration` names.
async fn migrate(configuration: DatabaseConfiguration) -> Result<(), Box<dyn Error>> {
    DATABASE.migrate(&configuration.database_url).await?;
    println!("migrated");
    Ok(())
}

/// Runs `command` on the database `configuration` names, with an API
/// credential the kernel it names returns with [`REQUIRED_SCOPES`].
async fn manage_platform(
    command: PlatformCommand,
    configuration: KernelConfiguration,
) -> Result<(), Box<dyn Error>> {
    let pool = DATABASE
        .open_sealed(&configuration.database_url, &configuration.secret_keys)
        .await?;
    match command {
        PlatformCommand::Register {
            issuer,
            client_id,
            deployment_ids,
            key_set_url,
            authorization_url,
            token_url,
            token_audience,
        } => {
            let registration = Registration {
                platform: Platform {
                    issuer,
                    client_id,
                    key_set_url,
                    authorization_url,
                    token_url,
                    token_audience,
                },
                api_credential: checked(&configuration.kernel_url, read_api_credential()?).await?,
            };
            let keys = &configuration.secret_keys;
            registrations::insert(&pool, keys, &registration, &deployment_ids)
                .await
                .map_err(registration_failure)?;
            println!("registered");
        }
        PlatformCommand::List => {
            for registration in registrations::describe(&pool).await? {
                println!("{registration}");
            }
        }
        PlatformCommand::Export { issuer, client_id } => {
            let registration_id = find_registration(&pool, &issuer, client_id.as_deref()).await?;
            let mut output = BufWriter::new(io::stdout().lock());
            export::write(&pool, (registration_id, &issuer), &mut output).await?;
            output.flush()?;
        }
        PlatformCommand::Update {
            issuer,
            client_id,
            deployment_ids,
            key_set_url,
            authorization_url,
            token_url,
            token_audience,
            api_credential,
        } => {
            let registration_id = find_registration(&pool, &issuer, client_id.as_deref()).await?;
            let api_credential = if api_credential {
                Some(checked(&configuration.kernel_url, read_api_credential()?).await?)
            } else {
                None
            };
            let change = RegistrationChange {
                deployment_ids,
                key_set_url,
                authorization_url,
                token_url,
                token_audience,
                api_credential,
            };
            let deleted =
                registrations::update(&pool, &configuration.secret_keys, registration_id, &change)
                    .await
                    .map_err(registration_failure)?;
            println!("updated");
            for (deployment, links) in deleted {
                println!("deleted deployment {deployment}, and the links bound in it: {links}");
            }
        }
        PlatformCommand::Remove { issuer, client_id } => {
            let registration_id = find_registration(&pool, &issuer, client_id.as_deref()).await?;
            registrations::delete(&pool, registration_id)
                .await
                .map_err(registration_failure)?;
            println!("removed");
        }
    }
    Ok(())
}

/// Seals the tool's secrets again under the first key of `configuration`.
async fn replace_key(configuration: KeyConfiguration) -> Result<(), Box<dyn Error>> {
    let keys = &configuration.secret_keys;
    let replaced = DATABASE
        .replace_key(&configuration.database_url, keys, async |pool, second| {
            key_replacement::replace(pool, keys, second).await
        })
        .await?;
    println!("{replaced}");
    Ok(())
}

/// Goes on under the first key of `configuration` without the one lost.
async fn replace_lost_key(configuration: KeyConfiguration) -> Result<(), Box<dyn Error>> {
    let pool = DATABASE.open(&configuration.database_url).await?;
    let deleted = key_replacement::replace_lost(&pool, &configuration.secret_keys).await?;
    println!("recorded\nsigning keys deleted: {deleted}");
    Ok(())
}

/// The registration of the learning platform `issuer` with the client
/// identifier `client_id`, or the issuer's only registration when
/// `client_id` is `None`.
async fn find_registration(
    pool: &PgPool,
    issuer: &str,
    client_id: Option<&str>,
) -> Result<RegistrationId, Box<dyn Error>> {
    match registrations::find_by_issuer(pool, issuer, client_id).await? {
        IssuerRegistration::Registered(id) => Ok(id),
        IssuerRegistration::Unregistered => {
            Err(registration_failure(RegistrationError::NotRegistered))
        }
        IssuerRegistration::Ambiguous => Err(RefusalError::new(
            "the issuer has several registrations; --client-id names one",
        )
        .into()),
    }
}

/// Runs `command` on the database and the kernel `configuration` names.
async fn manage_link(
    command: LinkCommand,
    configuration: KernelConfiguration,
) -> Result<(), Box<dyn Error>> {
    let pool = DATABASE
        .open_sealed(&configuration.database_url, &configuration.secret_keys)
        .await?;
    match command {
        LinkCommand::Bind {
            issuer,
            client_id,
            deployment_id,
            resource_link_id,
            delivery_id,
            attempt_limit,
        } => {
            let registration_id = find_registration(&pool, &issuer, client_id.as_deref()).await?;
            let registration =
                registrations::load(&pool, &configuration.secret_keys, registration_id)
                    .await?
                    .ok_or_else(|| registration_failure(RegistrationError::NotRegistered))?;
            let delivery = DeliveryId::from(delivery_id);
            Client::new(configuration.kernel_url, registration.api_credential)
                .get_delivery(&delivery)
                .await
                .map_err(|error| {
                    kernel_failure(&format!("the delivery {delivery} cannot be read"), &error)
                })?;
            let link = Link {
                registration_id,
                deployment_id: &deployment_id,
                resource_link_id: &resource_link_id,
            };
            let attempt_limit = match attempt_limit {
                Some(limit) => Some(limit),
                None => links::load(&pool, &link)
                    .await?
                    .and_then(|bound| bound.attempt_limit),
            };
            let binding = Binding {
                delivery,
                attempt_limit,
            };
            links::insert(&pool, &link, &binding, None)
                .await
                .map_err(|error| {
                    refused_if(
                        |error| matches!(error, BindingError::UnknownDeployment),
                        error,
                    )
                })?;
            println!("bound");
        }
    }
    Ok(())
}

/// Runs `command` on the database `configuration` names.
async fn manage_key(
    command: KeyCommand,
    configuration: KeyConfiguration,
) -> Result<(), Box<dyn Error>> {
    let pool = DATABASE
        .open_sealed(&configuration.database_url, &configuration.secret_keys)
        .await?;
    match command {
        KeyCommand::Rotate => {
            let rotated = signing_keys::insert(&pool, &configuration.secret_keys, NewKey::Rotation)
                .await?
                .ok_or("no signing key is stored")?;
            println!("rotated to key {rotated}");
        }
    }
    Ok(())
}

/// `credential`, once the kernel at `kernel_url` returns it with every scope
/// of [`REQUIRED_SCOPES`] and no other, which another client's would have.
async fn checked(
    kernel_url: &KernelUrl,
    credential: ApiCredential,
) -> Result<ApiCredential, Box<dyn Error>> {
    let read = Client::new(kernel_url.clone(), credential.clone())
        .get_credential()
        .await
        .map_err(|error| kernel_failure("the kernel does not return the API credential", &error))?;
    let lacking = read.lacking(&REQUIRED_SCOPES);
    if !lacking.is_empty() {
        return Err(RefusalError::new(format!(
            "the API credential lacks the scopes {}",
            lacking.join(", ")
        ))
        .into());
    }
    let beyond = read.beyond(&REQUIRED_SCOPES);
    if !beyond.is_empty() {
        return Err(RefusalError::new(format!(
            "this credential is another client's: it has the scopes {}, which the LTI tool does \
             not use. Issue one for the tool, in a tenant that holds no examinations.",
            beyond.join(" and ")
        ))
        .into());
    }
    Ok(credential)
}

/// The API credential on the first line of standard input.
fn read_api_credential() -> Result<ApiCredential, Box<dyn Error>> {
    read_secret_line(
        "give the API credential of the learning platform's tenant on standard input",
        ApiCredential::new,
    )
}

/// The URL `text` of an endpoint of a learning platform: `https`, or `http`
/// on a loopback address, from which nothing leaves the machine.
fn learning_platform_url(text: &str) -> Result<Url, String> {
    Url::parse(text)
        .ok()
        .filter(is_web_url_without_user_information)
        .filter(is_https_or_loopback)
        .ok_or_else(|| "it is no https:// URL without a user name or password".to_owned())
}

/// `error` as a command on a registration returns it.
fn registration_failure(error: RegistrationError) -> Box<dyn Error> {
    refused_if(RegistrationError::is_refusal, error)
}

/// The failure `failed` of a command by `error`, the kernel's answer: a
/// refusal when the kernel refused what the command was given.
fn kernel_failure(failed: &str, error: &RequestError) -> Box<dyn Error> {
    let message = format!("{failed}: {}", log::chain(error));
    if error.is_refusal() {
        RefusalError::new(message).into()
    } else {
        message.into()
    }
}
