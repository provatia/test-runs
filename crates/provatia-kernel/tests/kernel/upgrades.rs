//! Upgrades: the instances of this build replaced one at a time, while
//! candidates answer, by instances of a synthetic successor, a build of the
//! kernel's sources with one more migration, against the successor's
//! schema.

use std::fs::File;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use provatia_kernel::configuration::DatabaseName;
use provatia_service_testing::{http_client, output_within};
use reqwest::{StatusCode, Url};
use serde_json::{Value, json};

use crate::support::migrations::statements_not_known_safe;
use crate::support::{
    CandidateAttempt, Installation, KernelProcess, SCOPES, TenantClient, choice, poll,
};

/// The longest the successor takes to build before the test fails: a
/// build of the kernel and every dependency from nothing.
const BUILD_DEADLINE: Duration = Duration::from_mins(30);

/// The candidates answering while the instances are replaced.
const CANDIDATES: usize = 8;

/// The requests the candidates make after each step of the upgrade before
/// the next, so that every step happens under load.
const REQUESTS_PER_STEP: usize = 40;

/// The migration of the successor whose schema version follows `kernel`,
/// this build's: a column, and a field of the test-level state of every
/// attempt record written, which this build ignores. The successor's own
/// code writes no field, so a trigger writes it with every record any
/// instance writes.
fn successor_migration(kernel: i64) -> String {
    format!(
        "-- Successor: a column of attempts, and a field of their test-level state,
-- which the kernel of schema version {kernel} ignores.

INSERT INTO schema_compatibility (version, oldest_compatible_version) VALUES ({}, {kernel});

ALTER TABLE attempts ADD COLUMN added_by_successor boolean NOT NULL DEFAULT true;

CREATE FUNCTION provatia_add_successor_field() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    NEW.test_session := NEW.test_session || '{{\"addedBySuccessor\": true}}';
    RETURN NEW;
END
$$;

CREATE TRIGGER add_successor_field BEFORE INSERT OR UPDATE ON attempts
    FOR EACH ROW EXECUTE FUNCTION provatia_add_successor_field();
",
        kernel + 1
    )
}

/// The successor's binary, and the lock on the directory it was built in,
/// which keeps another test process from building it again, over the
/// binary, until this is dropped.
struct Successor {
    binary: PathBuf,
    _lock: File,
}

/// Builds the successor from a copy of the sources this build was made
/// from, under the target directory, once the directory is locked. The copy
/// keeps each file's modification time, so that a later build compiles
/// again only what changed; the successor's migration is written anew, so
/// the kernel's crate, whose build script watches its migrations, is
/// compiled every time.
fn build_successor() -> Successor {
    let workspace = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let directory = Path::new(env!("CARGO_TARGET_TMPDIR")).join("successor");
    std::fs::create_dir_all(&directory).expect("the successor's directory is created");
    let lock = lock(&directory.join("lock"));
    let (source, target) = (directory.join("source"), directory.join("target"));
    if source.exists() {
        std::fs::remove_dir_all(&source).expect("the earlier copy is removed");
    }
    std::fs::create_dir_all(source.join("tools")).expect("the copy's directory is created");
    for file in ["Cargo.toml", "Cargo.lock", "rust-toolchain.toml"] {
        copy_file(&workspace.join(file), &source.join(file));
    }
    copy_tree(&workspace.join("crates"), &source.join("crates"));
    for entry in std::fs::read_dir(workspace.join("tools")).expect("the tools are listed") {
        let path = entry.expect("a tool is listed").path();
        let name = path.file_name().expect("a tool has a name").to_owned();
        if name.to_string_lossy().starts_with("provatia-") {
            copy_tree(&path, &source.join("tools").join(name));
        }
    }
    let migrations = source.join("crates/provatia-kernel/migrations");
    let kernel = last_migration(&migrations);
    let migration = successor_migration(kernel);
    assert_eq!(
        statements_not_known_safe(&migration),
        Vec::<String>::new(),
        "the successor's migration leaves this build working"
    );
    std::fs::write(
        migrations.join(format!("{:04}_successor.sql", kernel + 1)),
        migration,
    )
    .expect("the successor's migration is written");
    let output = output_within(
        Command::new(env!("CARGO"))
            .args([
                "build",
                "--locked",
                "--offline",
                "--package",
                "provatia-kernel",
                "--bin",
                "provatia-kernel",
            ])
            .current_dir(&source)
            .env("CARGO_TARGET_DIR", &target)
            // The compiler beside this build's Cargo, never rustup's proxy:
            // a test binary run outside Cargo has no `RUSTUP_TOOLCHAIN`, so
            // the proxy takes the toolchain of each dependency's directory,
            // and `quote`'s `rust-toolchain.toml` makes it install a
            // component, which two compilers at once fail to.
            .env("RUSTC", Path::new(env!("CARGO")).with_file_name("rustc")),
        BUILD_DEADLINE,
    )
    .expect("cargo runs");
    assert!(
        output.status.success(),
        "the successor does not build: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    Successor {
        binary: target.join("debug/provatia-kernel"),
        _lock: lock,
    }
}

/// The file at `path`, locked exclusively, once no other test process holds
/// it.
fn lock(path: &Path) -> File {
    let file = File::create(path).expect("the lock file opens");
    file.lock().expect("the lock file is locked");
    file
}

/// The number of the last migration in `directory`, named as
/// `migrations/README.md` says.
fn last_migration(directory: &Path) -> i64 {
    std::fs::read_dir(directory)
        .expect("the migrations are listed")
        .filter_map(|entry| {
            let name = entry.expect("a migration is listed").file_name();
            name.to_string_lossy().get(..4)?.parse().ok()
        })
        .max()
        .expect("the kernel has a migration")
}

/// Copies the directory `from` to `to`, but for build output and npm
/// packages. A symbolic link is copied as a link, never followed, so that
/// the copy reaches nothing outside `from` that the sources do not.
fn copy_tree(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).expect("a directory of the copy is created");
    for entry in std::fs::read_dir(from).expect("a directory is listed") {
        let entry = entry.expect("an entry is listed");
        let (path, name) = (entry.path(), entry.file_name());
        let kind = entry.file_type().expect("an entry's type is read");
        if kind.is_symlink() {
            let target = std::fs::read_link(&path).expect("a link is read");
            std::os::unix::fs::symlink(target, to.join(&name)).expect("a link is copied");
        } else if kind.is_dir() {
            if name != "target" && name != "node_modules" {
                copy_tree(&path, &to.join(&name));
            }
        } else {
            copy_file(&path, &to.join(&name));
        }
    }
}

/// Copies the file `from` to `to`, with its modification time.
fn copy_file(from: &Path, to: &Path) {
    std::fs::copy(from, to).expect("a file is copied");
    let modified = std::fs::metadata(from)
        .and_then(|metadata| metadata.modified())
        .expect("a file's modification time is read");
    File::options()
        .write(true)
        .open(to)
        .and_then(|copy| copy.set_modified(modified))
        .expect("the copy's modification time is set");
}

/// What an item view presents: the view without what changes as the
/// candidate answers or time passes, and with the grant of each asset URL,
/// which changes with the validity window, left out.
fn presented(view: &Value) -> String {
    let mut view = view.clone();
    let members = view.as_object_mut().expect("an item view is an object");
    for member in [
        "revision",
        "responses",
        "remaining_times",
        "asset_urls_valid_seconds",
    ] {
        members.remove(member);
    }
    view["moves"]["answered"].take();
    let text = view.to_string();
    let mut parts = text.split("/v1/assets/");
    let mut presented = parts.next().unwrap_or_default().to_owned();
    for part in parts {
        presented.push_str("/v1/assets/grant");
        presented.push_str(&part[part.find('/').unwrap_or(part.len())..]);
    }
    presented
}

/// The instances that candidates' requests are sent to in turn, as by a
/// load balancer.
#[derive(Default)]
struct Balancer {
    routes: Mutex<Vec<Route>>,
    turn: AtomicUsize,
    /// The requests answered.
    answered: AtomicUsize,
    /// Set once the successor's migration is applied.
    migrated: AtomicBool,
    /// The requests this build's instances answered once it was.
    answered_after_migration: AtomicUsize,
    /// The requests the successor's instances answered.
    answered_by_successor: AtomicUsize,
}

impl Balancer {
    /// Sends requests to `instance` too.
    fn add(&self, instance: &KernelProcess, successor: bool) {
        self.routes
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(Route {
                url: instance.url.clone(),
                successor,
            });
    }

    /// Sends no more requests to `instance` once its readiness no longer
    /// answers 200, as an orchestrator that polls it does, so that requests
    /// keep reaching an instance that was signalled to stop until it says it
    /// is stopping.
    async fn route_until_unready(&self, instance: &KernelProcess) {
        let ready = instance.url.join("/health/ready").expect("a path");
        let status = poll(
            async || {
                http_client()
                    .get(ready.clone())
                    .send()
                    .await
                    .map(|response| response.status())
            },
            |status| {
                status
                    .as_ref()
                    .map_or(true, |status| *status != StatusCode::OK)
            },
        )
        .await;
        assert!(
            status.is_ok_and(|status| status == StatusCode::SERVICE_UNAVAILABLE),
            "{} reports itself stopping",
            instance.url
        );
        self.routes
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .retain(|route| route.url != instance.url);
    }

    /// Sends a request made by `request` from the URL of the next instance,
    /// returning its status and JSON body, or why it was not answered.
    async fn send(
        &self,
        request: impl FnOnce(&Url) -> reqwest::RequestBuilder,
    ) -> Result<(StatusCode, Value), String> {
        let route = {
            let routes = self.routes.lock().unwrap_or_else(PoisonError::into_inner);
            routes[self.turn.fetch_add(1, Ordering::SeqCst) % routes.len()].clone()
        };
        let answer = async {
            let response = request(&route.url)
                .send()
                .await
                .map_err(|error| format!("{}: {error}", route.url))?;
            let status = response.status();
            let body = response
                .json()
                .await
                .map_err(|error| format!("{}: {error}", route.url))?;
            Ok((status, body))
        }
        .await;
        self.answered.fetch_add(1, Ordering::SeqCst);
        if route.successor {
            self.answered_by_successor.fetch_add(1, Ordering::SeqCst);
        } else if self.migrated.load(Ordering::SeqCst) {
            self.answered_after_migration.fetch_add(1, Ordering::SeqCst);
        }
        answer
    }

    /// Returns once the instances have answered [`REQUESTS_PER_STEP`] more
    /// requests.
    async fn progress(&self) {
        let start = self.answered.load(Ordering::SeqCst);
        let answered = poll(
            async || self.answered.load(Ordering::SeqCst),
            |answered| *answered >= start + REQUESTS_PER_STEP,
        )
        .await;
        assert!(
            answered >= start + REQUESTS_PER_STEP,
            "the candidates keep answering"
        );
    }
}

/// An instance requests are sent to.
#[derive(Clone)]
struct Route {
    url: Url,
    successor: bool,
}

/// An attempt of a candidate answering, and what the candidate was last
/// shown.
struct Candidate {
    attempt: CandidateAttempt<Arc<TenantClient>>,
    /// What the item view presented when the attempt started.
    presented: String,
    /// The revision and responses of the last save acknowledged.
    saved: (i64, Value),
}

impl Candidate {
    /// Starts the attempt of `delivery` of the candidate numbered `number`
    /// through `client`, and retrieves its item.
    async fn start(client: &Arc<TenantClient>, delivery: &str, number: usize) -> Self {
        let attempt = CandidateAttempt::start_through(
            Arc::clone(client),
            delivery,
            &format!("candidate-{number}"),
        )
        .await;
        let presented = presented(&attempt.view().await);
        Self {
            attempt,
            presented,
            saved: (0, json!({ "RESPONSE": { "base": null } })),
        }
    }

    /// Retrieves the item and saves a response to it, through `balancer`,
    /// until `stop` is set, returning every request not answered as
    /// expected.
    async fn answer(&mut self, balancer: &Balancer, stop: &AtomicBool) -> Vec<String> {
        let http = http_client();
        let mut failures = Vec::new();
        let mut saves = 0;
        while !stop.load(Ordering::SeqCst) {
            match balancer
                .send(|url| {
                    http.get(
                        url.join(&format!("/v1/attempts/{}/item", self.attempt.id))
                            .expect("a path"),
                    )
                    .bearer_auth(&self.attempt.token)
                })
                .await
            {
                Ok((StatusCode::OK, view)) if presented(&view) == self.presented => {}
                Ok((status, view)) => failures.push(format!("item {status}: {view}")),
                Err(error) => failures.push(error),
            }
            saves += 1;
            let responses = choice(if saves % 2 == 0 { "ChoiceA" } else { "ChoiceB" });
            let body = json!({
                "save": format!("save-{saves:04}"),
                "revision": self.saved.0,
                "responses": responses,
            });
            match balancer
                .send(|url| {
                    http.post(
                        url.join(&format!(
                            "/v1/attempts/{}/items/I1/responses",
                            self.attempt.id
                        ))
                        .expect("a path"),
                    )
                    .bearer_auth(&self.attempt.token)
                    .json(&body)
                })
                .await
            {
                Ok((StatusCode::OK, acknowledged)) => {
                    let revision = acknowledged["revision"].as_i64().expect("a revision");
                    self.saved = (revision, responses);
                }
                Ok((status, refusal)) => failures.push(format!("save {status}: {refusal}")),
                Err(error) => failures.push(error),
            }
        }
        failures
    }
}

/// kernel/operations#Rolling upgrade during an examination
#[tokio::test(flavor = "multi_thread")]
async fn instances_replaced_by_a_successor_under_load_serve_every_attempt_unchanged() {
    let successor = tokio::task::spawn_blocking(build_successor)
        .await
        .expect("the successor is built");
    let installation = Installation::new().await;
    let mut current = vec![installation.spawn(&[]).await, installation.spawn(&[]).await];
    let client =
        Arc::new(TenantClient::new(&current[0].url, installation.credential(&SCOPES)).await);
    let (_, delivery) = client
        .deliver(&provatia_service_testing::content::files())
        .await;
    let mut candidates = Vec::with_capacity(CANDIDATES);
    for number in 0..CANDIDATES {
        candidates.push(Candidate::start(&client, &delivery, number).await);
    }
    let balancer = Arc::new(Balancer::default());
    for instance in &current {
        balancer.add(instance, false);
    }
    let stop = Arc::new(AtomicBool::new(false));
    let answering: Vec<_> = candidates
        .into_iter()
        .map(|mut candidate| {
            let (balancer, stop) = (Arc::clone(&balancer), Arc::clone(&stop));
            tokio::spawn(async move {
                let failures = candidate.answer(&balancer, &stop).await;
                (candidate, failures)
            })
        })
        .collect();

    balancer.progress().await;
    tokio::task::block_in_place(|| installation.run_build(&successor.binary, &["migrate"]));
    balancer.migrated.store(true, Ordering::SeqCst);
    balancer.progress().await;
    let mut replaced = Vec::with_capacity(current.len());
    for mut instance in std::mem::take(&mut current) {
        let replacement = installation.spawn_build(&successor.binary).await;
        balancer.add(&replacement, true);
        // Terminated while still routed to, as an orchestrator does.
        instance.terminate();
        balancer.route_until_unready(&instance).await;
        instance.exited().await;
        replaced.push(replacement);
        balancer.progress().await;
    }
    stop.store(true, Ordering::SeqCst);

    let mut candidates = Vec::with_capacity(CANDIDATES);
    for answering in answering {
        let (candidate, failures) = answering.await.expect("the candidate answers");
        assert_eq!(failures, Vec::<String>::new(), "no request fails");
        candidates.push(candidate);
    }
    assert!(
        balancer.answered_after_migration.load(Ordering::SeqCst) > 0
            && balancer.answered_by_successor.load(Ordering::SeqCst) > 0,
        "both builds serve the successor's schema"
    );
    let successor_client =
        TenantClient::new(&replaced[0].url, client.credential().to_owned()).await;
    for candidate in &candidates {
        let view = candidate.attempt.through(&successor_client).view().await;
        assert_eq!(
            (view["revision"].as_i64(), &view["responses"]),
            (Some(candidate.saved.0), &candidate.saved.1),
            "no response is lost"
        );
        assert_eq!(
            presented(&view),
            candidate.presented,
            "the item is unchanged"
        );
    }
    let extended: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM attempts WHERE test_session ? 'addedBySuccessor' AND added_by_successor",
    )
    .fetch_one(&installation.pool(&DatabaseName::main()))
    .await
    .expect("the attempts are read");
    assert_eq!(
        usize::try_from(extended).expect("a count"),
        CANDIDATES,
        "every attempt record holds the successor's field"
    );
    for mut instance in replaced {
        instance.stop().await;
    }
}
