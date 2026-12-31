//! The Provatia kernel.
//!
//! `provatia-kernel serve` serves the HTTP API; `provatia-kernel migrate`
//! applies the schema's migrations to the database.
//! `docs/operating.md` lists the commands, and `docs/installing.md` the
//! environment variables each reads.

use std::error::Error;
use std::process::ExitCode;

use clap::{Parser, Subcommand};
use provatia_kernel::configuration::{
    CAT_CREDENTIAL_KEYS, Configuration, DatabaseConfiguration, KeyConfiguration,
    StoresConfiguration,
};
use provatia_kernel::database::{DATABASE, Database};
use provatia_kernel::endpoints;
use provatia_kernel::id::{CredentialId, TenantId};
use provatia_kernel::instance::Instance;
use provatia_kernel::key_replacement::{self, KeyReplacementError};
use provatia_kernel::storage::Storage;
use provatia_kernel::tenancy::credentials::{self, CredentialError};
use provatia_kernel::tenancy::scope::Scope;
use provatia_kernel::tenancy::tenants::{self, TenantError, TenantName, TenantState};
use provatia_kernel::tenancy::usage::{self, Month, TenantUsageError};
use provatia_kernel::tenant_deletion::{self, TenantDeletionError};
use provatia_service::{Process, refused_if, run_command};
use serde::Serialize;
use time::OffsetDateTime;
use uuid::Uuid;

/// The program's name in its messages.
const PROGRAM: &str = "provatia-kernel";
/// The tenants or credentials a listing command reads in one transaction.
const LISTED_AT_ONCE: u8 = 100;
/// The connections of a command other than `serve`, which holds one
/// transaction at a time.
const COMMAND_POOL_SIZE: u32 = 1;

#[derive(Debug, Parser)]
#[command(name = "provatia-kernel", version = provatia_service::VERSION, about = "The Provatia kernel")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

/// The commands. Each that acts on the database, but `migrate`, first checks
/// that the kernel may serve its schema.
#[derive(Debug, Subcommand)]
enum Command {
    /// Print the OpenAPI description of the HTTP API.
    Openapi,
    /// Serve the HTTP API.
    Serve,
    /// Apply the schema's migrations to the database.
    Migrate,
    /// Manage tenants.
    #[command(subcommand)]
    Tenant(TenantCommand),
    /// Manage API credentials.
    #[command(subcommand)]
    Credential(CredentialCommand),
    /// Seal the stored CAT engine credentials again under the key of
    /// `PROVATIA_CAT_CREDENTIAL_KEY`, in the place of that of
    /// `PROVATIA_SECOND_CAT_CREDENTIAL_KEY`, while the kernel serves.
    ReplaceKey,
    /// Record the key of `PROVATIA_CAT_CREDENTIAL_KEY` in the place of one that
    /// is lost, with every instance stopped, and print how many CAT engines
    /// need their credentials anew, with each as a JSON object.
    ReplaceLostKey,
}

#[derive(Debug, Subcommand)]
enum TenantCommand {
    #[command(flatten)]
    Entry(TenantEntryCommand),
    /// Print how many attempts of a tenant started in a month, and how many
    /// bytes it stores now, as a JSON object.
    Usage {
        /// The tenant's identifier.
        #[arg(long)]
        tenant: TenantId,
        /// The month in UTC, as 2026-11: one that has begun, and whose first
        /// day lies at most 89 days back.
        #[arg(long)]
        month: Month,
    },
    /// Delete a tenant with everything the kernel holds of it, or go on with
    /// a deletion that was interrupted. A backup restored brings it back.
    Delete {
        /// The tenant's identifier.
        #[arg(long)]
        tenant: TenantId,
        /// Delete the tenant even while a delivery of it is open or an
        /// attempt not completed.
        #[arg(long)]
        even_if_open: bool,
    },
}

/// The commands that create, list, suspend, and reinstate tenants.
#[derive(Debug, Subcommand)]
enum TenantEntryCommand {
    /// Create a tenant, and print its identifier.
    Create {
        /// The tenant's name, of 1 to 255 characters.
        #[arg(long)]
        name: TenantName,
    },
    /// Print each tenant as a JSON object on a line of its own.
    List,
    /// Suspend a tenant, whose API credentials and candidate session tokens
    /// every kernel instance then refuses, and print it as a JSON object.
    Suspend {
        /// The tenant's identifier.
        #[arg(long)]
        tenant: TenantId,
    },
    /// Reinstate a suspended tenant, and print it as a JSON object.
    Reinstate {
        /// The tenant's identifier.
        #[arg(long)]
        tenant: TenantId,
    },
}

#[derive(Debug, Subcommand)]
enum CredentialCommand {
    /// Issue an API credential of a tenant, and print its secret, which is
    /// shown only once.
    Issue {
        /// The tenant's identifier.
        #[arg(long)]
        tenant: TenantId,
        /// A scope of the credential; repeat for each.
        #[arg(long = "scope", required = true)]
        scopes: Vec<Scope>,
        /// When the credential stops authenticating, as an RFC 3339 time;
        /// it authenticates until revoked when omitted.
        #[arg(long, value_parser = credentials::read_expiry_time)]
        expires_at: Option<OffsetDateTime>,
        /// Issue it although another credential of the tenant starts attempts
        /// already, as to replace that one.
        #[arg(long)]
        even_if_another_starts_attempts: bool,
    },
    /// Print each API credential of a tenant, without its secret, as a JSON
    /// object on a line of its own.
    List {
        /// The tenant's identifier.
        #[arg(long)]
        tenant: TenantId,
    },
    /// Revoke an API credential, and print it as a JSON object.
    Revoke {
        /// The tenant's identifier.
        #[arg(long)]
        tenant: TenantId,
        /// The credential's identifier.
        #[arg(long)]
        credential: CredentialId,
    },
}

fn main() -> ExitCode {
    match Cli::parse().command {
        Command::Openapi => {
            println!("{}", endpoints::DESCRIPTION.as_str());
            ExitCode::SUCCESS
        }
        Command::Serve => run_command(PROGRAM, serve),
        Command::Migrate => run_command(PROGRAM, migrate),
        Command::Tenant(TenantCommand::Entry(entry)) => {
            run_command(PROGRAM, |configuration| manage_tenant(entry, configuration))
        }
        Command::Tenant(TenantCommand::Usage { tenant, month }) => {
            run_command(PROGRAM, |configuration| {
                print_usage(tenant, month, configuration)
            })
        }
        Command::Tenant(TenantCommand::Delete {
            tenant,
            even_if_open,
        }) => run_command(PROGRAM, |configuration| {
            delete_tenant(tenant, even_if_open, configuration)
        }),
        Command::Credential(credential) => run_command(PROGRAM, |configuration| {
            manage_credential(credential, configuration)
        }),
        Command::ReplaceKey => run_command(PROGRAM, replace_key),
        Command::ReplaceLostKey => run_command(PROGRAM, replace_lost_key),
    }
}

/// Serves the HTTP API as `configuration` says.
async fn serve(configuration: Configuration) -> Result<(), Box<dyn Error>> {
    let process = Process::start(PROGRAM, configuration.otlp_endpoint.as_deref())?;
    let starting = async {
        let pool = DATABASE
            .open_with(
                &configuration.database_url,
                configuration.database_pool_size,
            )
            .await?;
        let database = Database::new(pool).await?;
        key_replacement::check(&database, configuration.cat_credential_keys.as_ref())
            .await
            .map_err(key_failure)?;
        let storage = Storage::open(&configuration.object_store, database.pool()).await?;
        let instance = Instance::new(database, storage, &configuration).await?;
        Ok((instance, []))
    };
    process.serve(starting, configuration.listen_address).await
}

/// Applies the schema's migrations to the database of `configuration`.
async fn migrate(configuration: DatabaseConfiguration) -> Result<(), Box<dyn Error>> {
    DATABASE.migrate(&configuration.url).await?;
    println!("migrated");
    Ok(())
}

/// The database at `url` for a command, once the kernel may serve its schema.
async fn open(url: &str) -> Result<Database, Box<dyn Error>> {
    let pool = DATABASE.open_with(url, COMMAND_POOL_SIZE).await?;
    Ok(Database::new(pool).await?)
}

/// Prints the use of `tenant` in `month`.
async fn print_usage(
    tenant: TenantId,
    month: Month,
    configuration: DatabaseConfiguration,
) -> Result<(), Box<dyn Error>> {
    let database = open(&configuration.url).await?;
    let usage = usage::get(&database, tenant, month)
        .await
        .map_err(|error| refused_if(TenantUsageError::is_refusal, error))?;
    print_one(&usage)?;
    Ok(())
}

/// Deletes `tenant` from the database and the object store.
async fn delete_tenant(
    tenant: TenantId,
    even_if_open: bool,
    configuration: StoresConfiguration,
) -> Result<(), Box<dyn Error>> {
    let database = open(&configuration.database_url).await?;
    let storage = Storage::open(&configuration.object_store, database.pool()).await?;
    tenant_deletion::delete(&database, &storage, tenant, even_if_open)
        .await
        .map_err(|error| refused_if(TenantDeletionError::is_refusal, error))
}

/// Runs `command` on the database of `configuration`.
async fn manage_tenant(
    command: TenantEntryCommand,
    configuration: DatabaseConfiguration,
) -> Result<(), Box<dyn Error>> {
    let database = open(&configuration.url).await?;
    match command {
        TenantEntryCommand::Create { name } => {
            println!("{}", tenants::create(&database, &name).await?);
        }
        TenantEntryCommand::List => {
            print_all(
                async |after, count| tenants::list(&database, after, count).await,
                |tenant| tenant.id.uuid(),
            )
            .await?;
        }
        TenantEntryCommand::Suspend { tenant } => {
            let suspended = tenants::set_state(&database, tenant, TenantState::Suspended)
                .await
                .map_err(tenant_failure)?;
            print_one(&suspended)?;
        }
        TenantEntryCommand::Reinstate { tenant } => {
            let reinstated = tenants::set_state(&database, tenant, TenantState::Active)
                .await
                .map_err(tenant_failure)?;
            print_one(&reinstated)?;
        }
    }
    Ok(())
}

/// Runs `command` on the database of `configuration`.
async fn manage_credential(
    command: CredentialCommand,
    configuration: DatabaseConfiguration,
) -> Result<(), Box<dyn Error>> {
    let database = open(&configuration.url).await?;
    let (CredentialCommand::Issue { tenant, .. }
    | CredentialCommand::List { tenant }
    | CredentialCommand::Revoke { tenant, .. }) = &command;
    tenants::get(&database, *tenant)
        .await
        .map_err(tenant_failure)?;
    match command {
        CredentialCommand::Issue {
            tenant,
            scopes,
            expires_at,
            even_if_another_starts_attempts,
        } => {
            let secret = credentials::issue(
                &database,
                tenant,
                &scopes,
                expires_at,
                even_if_another_starts_attempts,
            )
            .await
            .map_err(credential_failure)?;
            println!("{secret}");
        }
        CredentialCommand::List { tenant } => {
            print_all(
                async |after, count| credentials::list(&database, tenant, after, count).await,
                |credential| credential.id.uuid(),
            )
            .await?;
        }
        CredentialCommand::Revoke { tenant, credential } => {
            print_one(
                &credentials::revoke(&database, tenant, credential)
                    .await
                    .map_err(credential_failure)?,
            )?;
        }
    }
    Ok(())
}

/// Seals the stored credentials again under the first key of `configuration`.
async fn replace_key(configuration: KeyConfiguration) -> Result<(), Box<dyn Error>> {
    let keys = &configuration.cat_credential_keys;
    let second = CAT_CREDENTIAL_KEYS.replaced(keys)?;
    let database = open(&configuration.database_url).await?;
    let replaced = key_replacement::replace(&database, keys, second)
        .await
        .map_err(key_failure)?;
    println!("{replaced}");
    Ok(())
}

/// Goes on under the first key of `configuration` without the one lost.
async fn replace_lost_key(configuration: KeyConfiguration) -> Result<(), Box<dyn Error>> {
    let database = open(&configuration.database_url).await?;
    let unopened =
        key_replacement::replace_lost(&database, &configuration.cat_credential_keys).await?;
    println!(
        "recorded\nCAT engines that need their credentials anew: {}",
        unopened.len()
    );
    for engine in &unopened {
        print_one(engine)?;
    }
    Ok(())
}

/// `error` as a command given a key returns it.
fn key_failure(error: KeyReplacementError) -> Box<dyn Error> {
    refused_if(KeyReplacementError::is_refusal, error)
}

/// `error` as a command on a tenant returns it.
fn tenant_failure(error: TenantError) -> Box<dyn Error> {
    refused_if(TenantError::is_refusal, error)
}

/// `error` as a command on an API credential returns it.
fn credential_failure(error: CredentialError) -> Box<dyn Error> {
    refused_if(CredentialError::is_refusal, error)
}

/// Prints `value` as a JSON object on a line of its own.
fn print_one(value: &impl Serialize) -> Result<(), serde_json::Error> {
    println!("{}", serde_json::to_string(value)?);
    Ok(())
}

/// Prints each item that `read` returns, as [`print_one`] does, reading
/// [`LISTED_AT_ONCE`] at a time after the identifier `identifier` gives of
/// the last one printed.
async fn print_all<T: Serialize, E: Error + 'static>(
    mut read: impl AsyncFnMut(Option<Uuid>, i64) -> Result<Vec<T>, E>,
    identifier: impl Fn(&T) -> Uuid,
) -> Result<(), Box<dyn Error>> {
    let mut after = None;
    loop {
        let page = read(after, i64::from(LISTED_AT_ONCE)).await?;
        for item in &page {
            print_one(item)?;
        }
        match page.last() {
            Some(last) if page.len() == usize::from(LISTED_AT_ONCE) => {
                after = Some(identifier(last));
            }
            _ => return Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use clap::CommandFactory as _;
    use provatia_service_testing::assert_commands_told;

    use super::Cli;

    #[test]
    fn the_guide_gives_each_command_with_its_options() {
        assert_commands_told(&Cli::command(), include_str!("../../../docs/operating.md"));
    }
}
