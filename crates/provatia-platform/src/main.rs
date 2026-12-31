//! The Provatia assessment platform: `provatia-platform serve` serves it on
//! a database `provatia-platform migrate` has migrated, and the other
//! commands administer organisations, staff members, and keys. Each command
//! reads the environment variables it uses, which `docs/installing.md`
//! lists, as `docs/operating.md` the commands.

use std::error::Error;
use std::process::ExitCode;

use clap::{Parser, Subcommand};
use provatia_kernel_client::{ApiCredential, TenantId};
use provatia_platform::access::Role;
use provatia_platform::configuration::{
    Configuration, DatabaseConfiguration, KernelConfiguration, KeyConfiguration, LinkConfiguration,
};
use provatia_platform::database::{DATABASE, organization_transaction};
use provatia_platform::id::OrganizationId;
use provatia_platform::instance::Instance;
use provatia_platform::organizations::{
    self, BindingError, OrganizationName, RemovalError, RenamingError,
};
use provatia_platform::pages::Pages;
use provatia_platform::records::{self, Actor, AuditRecord};
use provatia_platform::score_reports::document::ReportFonts;
use provatia_platform::score_reports::keys::{self, ReportKeyError};
use provatia_platform::staff::{self, DisplayName, EmailAddress, NewStaffMember, links};
use provatia_platform::state::ApiState;
use provatia_platform::{endpoints, key_replacement};
use provatia_service::{Process, RefusalError, log, read_secret_line, refused_if, run_command};
use serde_json::json;
use sqlx::PgPool;

/// The executable's name, which its messages begin with.
const PROGRAM: &str = "provatia-platform";

#[derive(Debug, Parser)]
#[command(name = "provatia-platform", version = provatia_service::VERSION, about = "The Provatia assessment platform")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Serve the assessment platform.
    Serve,
    /// Apply the schema's migrations to the assessment platform's database.
    Migrate,
    /// Manage organisations.
    #[command(subcommand)]
    Organization(OrganizationCommand),
    /// Manage staff members.
    #[command(subcommand)]
    Staff(StaffCommand),
    /// Seal each stored secret again under the key of
    /// `PROVATIA_PLATFORM_SECRET_KEY`, in the place of that of
    /// `PROVATIA_PLATFORM_SECOND_SECRET_KEY`, while the platform serves.
    ReplaceKey,
    /// Record the key of `PROVATIA_PLATFORM_SECRET_KEY` in the place of one
    /// that is lost, with every instance stopped, draw anew each access code
    /// that only the lost one opens, and delete the photos that only it opens.
    ReplaceLostKey,
    /// Print the OpenAPI description of the HTTP API.
    Openapi,
}

#[derive(Debug, Subcommand)]
enum OrganizationCommand {
    /// Create an organisation bound to the tenant of the API credential
    /// read from the first line of standard input, and print its
    /// identifier.
    Create {
        /// The organisation's name, of 1 to 200 characters.
        #[arg(long)]
        name: OrganizationName,
    },
    /// Print each organisation as a JSON object on a line of its own: its
    /// identifier, name, tenant, and `created_at`.
    List,
    /// Give an organisation another name, which its candidates read from
    /// then on; the score reports issued keep the one they were issued
    /// with.
    Rename {
        /// The organisation's identifier.
        #[arg(long)]
        organization: OrganizationId,
        /// The organisation's new name, of 1 to 200 characters.
        #[arg(long)]
        name: OrganizationName,
    },
    /// Replace the API credential of an organisation with the one read
    /// from the first line of standard input, of the organisation's tenant.
    ReplaceCredential {
        /// The organisation's identifier.
        #[arg(long)]
        organization: OrganizationId,
    },
    /// Remove an organisation none of whose examinations is published,
    /// with everything the assessment platform stores of it.
    Remove {
        /// The organisation's identifier.
        #[arg(long)]
        organization: OrganizationId,
        /// Remove its published examinations with it, which are not closed in
        /// the kernel: suspend the tenant there first.
        #[arg(long)]
        even_if_published: bool,
    },
    /// Store a new report key of an organisation, which is published at
    /// once and signs its score reports from a minute after, and print its
    /// identifier.
    RotateReportKey {
        /// The organisation's identifier.
        #[arg(long)]
        organization: OrganizationId,
    },
    /// Revoke an earlier report key of an organisation, as after its
    /// private part leaked: sign each report it signed again under the
    /// current key, keeping its number, and remove it from the key set.
    RevokeReportKey {
        /// The organisation's identifier.
        #[arg(long)]
        organization: OrganizationId,
        /// The key's identifier, the `kid` of what it signed.
        #[arg(long)]
        key: uuid::Uuid,
    },
}

#[derive(Debug, Subcommand)]
enum StaffCommand {
    /// Create a staff member with the administrator role in an
    /// organisation, and print their invitation link.
    CreateAdministrator {
        /// The organisation's identifier.
        #[arg(long)]
        organization: OrganizationId,
        /// The email address the administrator signs in with.
        #[arg(long)]
        email_address: EmailAddress,
        /// The administrator's display name, of 1 to 200 characters.
        #[arg(long)]
        display_name: DisplayName,
    },
    /// Reset the sign-in of the staff member with an email address, of
    /// whichever organisation, as an administrator's reset does, and print
    /// their reset link.
    Reset {
        /// The email address the staff member signs in with, compared
        /// without regard to case.
        #[arg(long)]
        email_address: EmailAddress,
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
        Command::ReplaceKey => run_command(PROGRAM, replace_key),
        Command::ReplaceLostKey => run_command(PROGRAM, replace_lost_key),
        Command::Organization(OrganizationCommand::Create { name }) => {
            run_command(PROGRAM, |configuration| {
                create_organization(name, configuration)
            })
        }
        Command::Organization(OrganizationCommand::List) => {
            run_command(PROGRAM, list_organizations)
        }
        Command::Organization(OrganizationCommand::Rename { organization, name }) => {
            run_command(PROGRAM, |configuration| {
                rename_organization(organization, name, configuration)
            })
        }
        Command::Organization(OrganizationCommand::Remove {
            organization,
            even_if_published,
        }) => run_command(PROGRAM, |configuration| {
            remove_organization(organization, even_if_published, configuration)
        }),
        Command::Organization(OrganizationCommand::RotateReportKey { organization }) => {
            run_command(PROGRAM, |configuration| {
                rotate_report_key(organization, configuration)
            })
        }
        Command::Organization(OrganizationCommand::RevokeReportKey { organization, key }) => {
            run_command(PROGRAM, |configuration| {
                revoke_report_key(organization, key, configuration)
            })
        }
        Command::Organization(OrganizationCommand::ReplaceCredential { organization }) => {
            run_command(PROGRAM, |configuration| {
                replace_credential(organization, configuration)
            })
        }
        Command::Staff(StaffCommand::CreateAdministrator {
            organization,
            email_address,
            display_name,
        }) => run_command(PROGRAM, |configuration| async move {
            let member = NewStaffMember {
                email_address: &email_address,
                display_name: &display_name,
                roles: &[Role::Administrator],
            };
            create_administrator(organization, &member, configuration).await
        }),
        Command::Staff(StaffCommand::Reset { email_address }) => {
            run_command(PROGRAM, |configuration| {
                reset_staff_member(email_address, configuration)
            })
        }
    }
}

async fn serve(configuration: Configuration) -> Result<(), Box<dyn Error>> {
    let process = Process::start(PROGRAM, configuration.otlp_endpoint.as_deref())?;
    let starting = async {
        let pages = Pages::read(
            &configuration.staff_interface_directory,
            &configuration.candidate_interface_directory,
            &configuration.kernel_url,
        )
        .await
        .map_err(RefusalError::new)?;
        let report_fonts = ReportFonts::read(&configuration.font_directory)
            .await
            .map_err(RefusalError::new)?;
        let pool = DATABASE
            .open_sealed(&configuration.database_url, &configuration.secret_keys)
            .await?;
        let state = ApiState::start(pool, &configuration, report_fonts)
            .await
            .map_err(|error| {
                format!(
                    "the database cannot be listened on for notifications, or takes no note: {}",
                    log::chain(&error)
                )
            })?;
        let kernel_url = json!(configuration.kernel_url.as_url().as_str());
        Ok((Instance::new(state, pages), [("kernel_url", kernel_url)]))
    };
    process.serve(starting, configuration.listen_address).await
}

async fn migrate(configuration: DatabaseConfiguration) -> Result<(), Box<dyn Error>> {
    DATABASE.migrate(&configuration.database_url).await?;
    println!("migrated");
    Ok(())
}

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

async fn replace_lost_key(configuration: KeyConfiguration) -> Result<(), Box<dyn Error>> {
    let pool = DATABASE.open(&configuration.database_url).await?;
    let unopened = key_replacement::replace_lost(&pool, &configuration.secret_keys).await?;
    println!(
        "recorded\naccess codes drawn anew: {}\nphotos deleted: {}",
        unopened.codes_drawn, unopened.photos_deleted
    );
    Ok(())
}

async fn create_organization(
    name: OrganizationName,
    configuration: KernelConfiguration,
) -> Result<(), Box<dyn Error>> {
    let pool = DATABASE
        .open_sealed(&configuration.database_url, &configuration.secret_keys)
        .await?;
    let credential = read_secret_line(
        "give the API credential of the organisation's tenant on standard input",
        ApiCredential::new,
    )?;
    let tenant = organizations::bound_tenant(configuration.kernel_url, credential.clone())
        .await
        .map_err(|error| refused_if(BindingError::is_refusal, error))?;
    let organization = organizations::create(
        &pool,
        &configuration.secret_keys,
        &name,
        &tenant,
        &credential,
    )
    .await
    .map_err(|error| {
        refused_if(
            |error| matches!(error, organizations::CreationError::TenantBound(_)),
            error,
        )
    })?;
    println!("{organization}");
    Ok(())
}

async fn replace_credential(
    organization: OrganizationId,
    configuration: KernelConfiguration,
) -> Result<(), Box<dyn Error>> {
    let pool = DATABASE
        .open_sealed(&configuration.database_url, &configuration.secret_keys)
        .await?;
    let bound = tenant_of(&pool, organization).await?;
    let credential = read_secret_line(
        "give the new API credential of the organisation's tenant on standard input",
        ApiCredential::new,
    )?;
    let tenant = organizations::bound_tenant(configuration.kernel_url, credential.clone())
        .await
        .map_err(|error| refused_if(BindingError::is_refusal, error))?;
    if tenant != bound {
        return Err(RefusalError::new(format!(
            "the API credential is of the tenant {tenant}; the organisation {organization} is bound to {bound}"
        ))
        .into());
    }
    organizations::update_api_credential(
        &pool,
        &configuration.secret_keys,
        organization,
        &credential,
    )
    .await?;
    Ok(())
}

async fn rotate_report_key(
    organization: OrganizationId,
    configuration: KeyConfiguration,
) -> Result<(), Box<dyn Error>> {
    let pool = DATABASE
        .open_sealed(&configuration.database_url, &configuration.secret_keys)
        .await?;
    tenant_of(&pool, organization).await?;
    let key = keys::rotate(&pool, &configuration.secret_keys, organization).await?;
    println!("{key}");
    Ok(())
}

async fn revoke_report_key(
    organization: OrganizationId,
    key: uuid::Uuid,
    configuration: KeyConfiguration,
) -> Result<(), Box<dyn Error>> {
    let pool = DATABASE
        .open_sealed(&configuration.database_url, &configuration.secret_keys)
        .await?;
    keys::revoke(&pool, &configuration.secret_keys, organization, key)
        .await
        .map_err(|error| {
            refused_if(
                |error| {
                    matches!(
                        error,
                        ReportKeyError::Unknown(_) | ReportKeyError::Current(_)
                    )
                },
                error,
            )
        })?;
    Ok(())
}

async fn rename_organization(
    organization: OrganizationId,
    name: OrganizationName,
    configuration: DatabaseConfiguration,
) -> Result<(), Box<dyn Error>> {
    let pool = DATABASE.open(&configuration.database_url).await?;
    organizations::rename(&pool, organization, &name)
        .await
        .map_err(|error| refused_if(|error| matches!(error, RenamingError::Unknown), error))?;
    Ok(())
}

async fn remove_organization(
    organization: OrganizationId,
    even_if_published: bool,
    configuration: DatabaseConfiguration,
) -> Result<(), Box<dyn Error>> {
    let pool = DATABASE.open(&configuration.database_url).await?;
    let tenant = organizations::delete(&pool, organization, even_if_published)
        .await
        .map_err(|error| {
            refused_if(
                |error| matches!(error, RemovalError::Published(_) | RemovalError::Unknown),
                error,
            )
        })?;
    println!("{tenant}");
    Ok(())
}

async fn list_organizations(configuration: DatabaseConfiguration) -> Result<(), Box<dyn Error>> {
    let pool = DATABASE.open(&configuration.database_url).await?;
    for organization in organizations::list(&pool).await? {
        println!("{}", serde_json::to_string(&organization)?);
    }
    Ok(())
}

async fn create_administrator(
    organization: OrganizationId,
    member: &NewStaffMember<'_>,
    configuration: LinkConfiguration,
) -> Result<(), Box<dyn Error>> {
    let pool = DATABASE.open(&configuration.database_url).await?;
    tenant_of(&pool, organization).await?;
    let mut transaction = organization_transaction(&pool, organization).await?;
    let (staff_member, secret) = staff::invite(&mut transaction, organization, member)
        .await
        .map_err(|error| {
            refused_if(
                |error| matches!(error, staff::StorageError::EmailAddressInUse),
                error,
            )
        })?;
    records::write(
        &mut transaction,
        organization,
        Actor::Operator,
        &[AuditRecord::new("staff.create", &staff_member.id)],
        &[],
    )
    .await?;
    transaction.commit().await?;
    println!(
        "{}",
        links::invitation_url(&configuration.public_url, &secret)
    );
    Ok(())
}

async fn reset_staff_member(
    email_address: EmailAddress,
    configuration: LinkConfiguration,
) -> Result<(), Box<dyn Error>> {
    let pool = DATABASE.open(&configuration.database_url).await?;
    let (organization, staff_member) = staff::load_by_email_address(&pool, &email_address)
        .await?
        .ok_or_else(|| {
        RefusalError::new(format!(
            "no staff member has the email address {}",
            email_address.as_str()
        ))
    })?;
    let mut transaction = organization_transaction(&pool, organization).await?;
    let secret = links::issue_reset(&mut transaction, organization, staff_member)
        .await?
        .ok_or("the staff member was removed meanwhile")?;
    records::write(
        &mut transaction,
        organization,
        Actor::Operator,
        &[AuditRecord::new("staff.reset", &staff_member)],
        &[],
    )
    .await?;
    transaction.commit().await?;
    println!("{}", links::reset_url(&configuration.public_url, &secret));
    Ok(())
}

/// The tenant of `organization`, or the refusal of a command given an
/// identifier that no organisation has.
async fn tenant_of(
    pool: &PgPool,
    organization: OrganizationId,
) -> Result<TenantId, Box<dyn Error>> {
    let tenant = organizations::load_tenant(pool, organization).await?;
    tenant.ok_or_else(|| {
        RefusalError::new(format!("no organisation has the identifier {organization}")).into()
    })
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
