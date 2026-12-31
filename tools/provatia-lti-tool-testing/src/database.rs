//! The tool's database, and the keys its secrets are sealed under.

use provatia_lti_tool::database::DATABASE;
use provatia_service::sealing::{KEY_BYTES, SealingKey, SealingKeys};
use provatia_service_testing::TestDatabase;
use sqlx::PgPool;

/// The key the tool's secrets are sealed under, 32 bytes of 7 in base64.
pub const SECRET_KEY: &str = "BwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwc=";

/// The keys the tool's secrets are sealed under, that of [`SECRET_KEY`]
/// alone.
#[must_use]
pub fn secret_keys() -> SealingKeys {
    SealingKey::new([7; KEY_BYTES]).into()
}

/// The tool's database, created for one test with the tool's migrations
/// applied, and dropped when this is dropped.
#[derive(Debug)]
pub struct ToolDatabase {
    /// A pool of connections to it.
    pub pool: PgPool,
    database: TestDatabase,
}

/// Applies the tool's migrations to the database at `url`.
async fn migrate(url: &str) {
    DATABASE.migrate(url).await.expect("the migrations apply");
}

impl ToolDatabase {
    /// Creates a database with the tool's migrations.
    ///
    /// # Panics
    ///
    /// Panics if the database cannot be created or migrated.
    pub async fn create() -> Self {
        Self::open(TestDatabase::create_migrated(migrate).await).await
    }

    /// [`create`](Self::create), with a clock that is `shift`, as
    /// [`TestDatabase::create_with_clock_off`] takes it, off the tool's.
    ///
    /// # Panics
    ///
    /// Panics if the database cannot be created or migrated.
    pub async fn create_with_clock_off(shift: &str) -> Self {
        let database = TestDatabase::create_with_clock_off(shift).await;
        migrate(database.url()).await;
        Self::open(database).await
    }

    /// `database`, which has the migrations.
    async fn open(database: TestDatabase) -> Self {
        let pool = DATABASE
            .open(database.url())
            .await
            .expect("the test database is reachable");
        Self { pool, database }
    }

    /// The database's URL.
    #[must_use]
    pub fn url(&self) -> &str {
        self.database.url()
    }

    /// The database, whose statements a test logs.
    #[must_use]
    pub fn test_database(&self) -> &TestDatabase {
        &self.database
    }
}
