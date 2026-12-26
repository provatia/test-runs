//! The Provatia kernel.
//!
//! `provatia-kernel serve` serves the HTTP API; `provatia-kernel migrate`
//! applies the schema's migrations to every configured database.
//! `docs/operating.md` lists the commands, and `docs/installing.md` the
//! environment variables each reads.

use std::error::Error;
use std::process::ExitCode;

use clap::{Parser, Subcommand};
use provatia_kernel::configuration::{
    CAT_CREDENTIAL_KEYS, Configuration, DatabaseConfiguration, DatabaseName, KeyConfiguration,
    StoresConfiguration,
};
use provatia_kernel::database::Databases;
use provatia_kernel::database::schema::{MigrationError, SchemaError};
use provatia_kernel::endpoints;
use provatia_kernel::id::{CredentialId, TenantId};
use provatia_kernel::instance::Instance;
use provatia_kernel::key_replacement::{self, KeyReplacementError};
use provatia_kernel::storage::Storage;
use provatia_kernel::tenancy::Directory;
use provatia_kernel::tenancy::credentials::{self, CredentialError};
use provatia_kernel::tenancy::scope::Scope;
use provatia_kernel::tenancy::tenants::{
    self, TenantError, TenantName, TenantProvisionError, TenantState,
};
use provatia_kernel::tenancy::usage::{self, Month, TenantUsageError};
use provatia_kernel::tenant_deletion::{self, TenantDeletionError};
use provatia_service::{Process, refused_if, run_command};
use serde::Serialize;
use serde_json::json;
use time::OffsetDateTime;
use uuid::Uuid;

/// The program's name in its messages.
const PROGRAM: &str = "provatia-kernel";
/// The tenants or credentials a listing command reads in one transaction.
const LISTED_AT_ONCE: u8 = 100;
/// The connections a command other than `serve` keeps to each database
/// besides those of the tenant directory: it holds one transaction at a
/// time.
const COMMAND_POOL_SIZE: u32 = 1;

#[derive(Debug, Parser)]
#[command(name = "provatia-kernel", version = provatia_service::VERSION, about = "The Provatia kernel")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

/// The commands. Each that acts on the configured databases, but `migrate`,
/// first checks that the kernel may serve every database's schema.
#[derive(Debug, Subcommand)]
enum Command {
    /// Print the OpenAPI description of the HTTP API.
    Openapi,
    /// Serve the HTTP API.
    Serve,
    /// Apply the schema's migrations to every configured database.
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
    /// a deletion that was interrupted. Nothing brings a deleted tenant back.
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

/// The commands on a tenant's entry in the tenant directory.
#[derive(Debug, Subcommand)]
enum TenantEntryCommand {
    /// Create a tenant on a configured database, and print its identifier.
    Create {
        /// The tenant's name, of 1 to 255 characters.
        #[arg(long)]
        name: TenantName,
        /// The database that holds the tenant's data, by its configured
        /// name.
        #[arg(long, default_value_t = DatabaseName::main())]
        database: DatabaseName,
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
        let databases = open(&configuration.databases, configuration.database_pool_size).await?;
        let names: Vec<&str> = databases.names().map(DatabaseName::as_str).collect();
        let fields = [("databases", json!(names))];
        let directory = Directory::new(databases);
        key_replacement::check(&directory, configuration.cat_credential_keys.as_ref())
            .await
            .map_err(key_failure)?;
        let main = directory.databases().main().pool();
        let storage = Storage::open(&configuration.object_store, main).await?;
        let instance = Instance::new(directory, storage, &configuration).await?;
        Ok((instance, fields))
    };
    process.serve(starting, configuration.listen_address).await
}

/// Applies the schema's migrations to every database `configuration` names.
async fn migrate(configuration: DatabaseConfiguration) -> Result<(), Box<dyn Error>> {
    let databases = Databases::connect(&configuration, COMMAND_POOL_SIZE).await?;
    databases
        .migrate()
        .await
        .map_err(|error| refused_if(MigrationError::is_refusal, error))?;
    println!("migrated");
    Ok(())
}

/// The tenant directory of the databases `configuration` names, once the
/// kernel may serve their schemas.
async fn directory(configuration: &DatabaseConfiguration) -> Result<Directory, Box<dyn Error>> {
    Ok(Directory::new(
        open(configuration, COMMAND_POOL_SIZE).await?,
    ))
}

/// The databases `configuration` names, with `pool_size` connections to
/// each, once the kernel may serve their schemas.
async fn open(
    configuration: &DatabaseConfiguration,
    pool_size: u32,
) -> Result<Databases, Box<dyn Error>> {
    let databases = Databases::connect(configuration, pool_size).await?;
    databases
        .check_schemas()
        .await
        .map_err(|error| refused_if(SchemaError::is_refusal, error))?;
    Ok(databases)
}

/// Prints the use of `tenant` in `month`, read from the databases
/// `configuration` names.
async fn print_usage(
    tenant: TenantId,
    month: Month,
    configuration: DatabaseConfiguration,
) -> Result<(), Box<dyn Error>> {
    let directory = directory(&configuration).await?;
    let usage = usage::get(&directory, tenant, month)
        .await
        .map_err(|error| refused_if(TenantUsageError::is_refusal, error))?;
    print_one(&usage)?;
    Ok(())
}

/// Deletes `tenant` from the databases and the object store `configuration`
/// names.
async fn delete_tenant(
    tenant: TenantId,
    even_if_open: bool,
    configuration: StoresConfiguration,
) -> Result<(), Box<dyn Error>> {
    let directory = directory(&configuration.databases).await?;
    let main = directory.databases().main().pool();
    let storage = Storage::open(&configuration.object_store, main).await?;
    tenant_deletion::delete(&directory, &storage, tenant, even_if_open)
        .await
        .map_err(|error| refused_if(TenantDeletionError::is_refusal, error))
}

/// Runs `command` on the databases `configuration` names.
async fn manage_tenant(
    command: TenantEntryCommand,
    configuration: DatabaseConfiguration,
) -> Result<(), Box<dyn Error>> {
    let directory = directory(&configuration).await?;
    match command {
        TenantEntryCommand::Create { name, database } => {
            let tenant = tenants::create(&directory, &name, &database)
                .await
                .map_err(|error| refused_if(TenantProvisionError::is_refusal, error))?;
            println!("{tenant}");
        }
        TenantEntryCommand::List => {
            print_all(
                async |after, count| tenants::list(&directory, after, count).await,
                |tenant| tenant.id.uuid(),
            )
            .await?;
        }
        TenantEntryCommand::Suspend { tenant } => {
            let suspended = tenants::set_state(&directory, tenant, TenantState::Suspended)
                .await
                .map_err(tenant_failure)?;
            print_one(&suspended)?;
        }
        TenantEntryCommand::Reinstate { tenant } => {
            let reinstated = tenants::set_state(&directory, tenant, TenantState::Active)
                .await
                .map_err(tenant_failure)?;
            print_one(&reinstated)?;
        }
    }
    Ok(())
}

/// Runs `command` on the databases `configuration` names.
async fn manage_credential(
    command: CredentialCommand,
    configuration: DatabaseConfiguration,
) -> Result<(), Box<dyn Error>> {
    let directory = directory(&configuration).await?;
    match command {
        CredentialCommand::Issue {
            tenant,
            scopes,
            expires_at,
            even_if_another_starts_attempts,
        } => {
            let database = credentials::tenant_database(&directory, tenant)
                .await
                .map_err(credential_failure)?;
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
            let database = credentials::tenant_database(&directory, tenant)
                .await
                .map_err(credential_failure)?;
            print_all(
                async |after, count| credentials::list(&database, tenant, after, count).await,
                |credential| credential.id.uuid(),
            )
            .await?;
        }
        CredentialCommand::Revoke { tenant, credential } => {
            let database = credentials::tenant_database(&directory, tenant)
                .await
                .map_err(credential_failure)?;
            print_one(
                &credentials::revoke(&database, tenant, credential)
                    .await
                    .map_err(credential_failure)?,
            )?;
        }
    }
    Ok(())
}

/// Seals the credentials of the databases `configuration` names again under
/// the first of its keys.
async fn replace_key(configuration: KeyConfiguration) -> Result<(), Box<dyn Error>> {
    let keys = &configuration.cat_credential_keys;
    let second = CAT_CREDENTIAL_KEYS.replaced(keys)?;
    let directory = directory(&configuration.databases).await?;
    let replaced = key_replacement::replace(&directory, keys, second)
        .await
        .map_err(key_failure)?;
    println!("{replaced}");
    Ok(())
}

/// Goes on under the first key of `configuration` without the one lost.
async fn replace_lost_key(configuration: KeyConfiguration) -> Result<(), Box<dyn Error>> {
    let directory = directory(&configuration.databases).await?;
    let unopened =
        key_replacement::replace_lost(&directory, &configuration.cat_credential_keys).await?;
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
