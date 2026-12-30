//! The kernel the tests configure the tool with, a stand-in for it, the API
//! credential they register learning platforms with, an attempt recorded
//! without a launch, a signing key rotated, with its time moved back in place
//! of waiting, the clock of a follower moved on, and the wait for what it does.

mod stand_in_kernel;

pub(crate) use stand_in_kernel::{
    REFUSED_CREDENTIAL, ResultStatus, StandInKernel, kernel, kernel_answering, kernel_with_status,
    problem, served_description, served_result,
};

use std::panic::Location;
use std::time::Duration;

use provatia_lti_tool::signing_keys::{self, NewKey};
use provatia_lti_tool_testing::{DEPLOYMENT_ID, Installation};
use sqlx::PgPool;
use tokio::task::JoinHandle;

/// The kernel these tests configure the tool with: none, since no request
/// reaches it, in a domain reserved to be invalid.
pub(crate) const KERNEL: &str = "http://kernel.invalid";

/// An API credential of the form the kernel issues, which no real kernel
/// checks: the tests that send it send it to stand-in kernels.
pub(crate) const UNUSED_CREDENTIAL: &str = "pvk_ten_01m92pkxq2ebc9va3d6mefk9v4_0000000000000000000000000000000000000000000000000000000000000000";

/// Rotates the signing key of `tool`, and returns the new key's
/// identifier.
pub(crate) async fn rotate(tool: &Installation) -> String {
    signing_keys::insert(
        &tool.database.pool,
        &tool.configuration.secret_keys,
        NewKey::Rotation,
    )
    .await
    .expect("a rotation")
    .expect("a stored key")
}

/// The delivery of the attempts these tests record.
pub(crate) const DELIVERY: &str = "dlv_01m92q79rwft48nwwxbdjt2j29";

/// Records that `subject` launched `attempt` of [`DELIVERY`] through the
/// learning platform registered, with the line item `line_item`, as a launch
/// does. A launch needs a kernel and the player's bundle, which this suite
/// runs without.
pub(crate) async fn record_attempt(
    pool: &PgPool,
    attempt: &str,
    subject: &str,
    line_item: Option<&str>,
) {
    sqlx::query(
        "WITH launched AS (
             INSERT INTO attempts (attempt_id, registration_id, delivery_id, subject, created_at)
             SELECT $1, registration_id, $5, $3, now() FROM registrations
             RETURNING attempt_id, registration_id
         )
         INSERT INTO attempt_line_items (attempt_id, line_item, registration_id, deployment_id)
         SELECT attempt_id, $4, registration_id, $2 FROM launched WHERE $4 IS NOT NULL",
    )
    .bind(attempt)
    .bind(DEPLOYMENT_ID)
    .bind(subject)
    .bind(line_item)
    .bind(DELIVERY)
    .execute(pool)
    .await
    .expect("the launched attempt");
}

/// Runs the command `provatia-lti-tool` with `arguments` on `tool`, as its
/// administrator does, and asserts that it succeeded.
pub(crate) fn command(tool: &Installation, arguments: &[&str]) {
    let output = tool.run(env!("CARGO_BIN_EXE_provatia-lti-tool"), arguments);
    assert!(output.status.success(), "{output:?}");
}

/// Gives the option `option` of the registration of `tool`'s learning
/// platform the value `value`, by `provatia-lti-tool platform update`.
pub(crate) fn update_registration(tool: &Installation, option: &str, value: &str) {
    let issuer = tool.platform.issuer();
    command(
        tool,
        &["platform", "update", "--issuer", &issuer, option, value],
    );
}

/// Moves the time the newest signing key of `tool` was stored back by
/// `minutes`, as if it had been rotated in that long ago. The command
/// rotates a key only at the moment it runs, and the minutes after it are
/// longer than a test may wait.
pub(crate) async fn rotated_ago(tool: &Installation, minutes: i32) {
    sqlx::query(
        "UPDATE signing_keys SET created_at = created_at - make_interval(mins => $1)
         WHERE signing_key_id = (SELECT max(signing_key_id) FROM signing_keys)",
    )
    .bind(minutes)
    .execute(&tool.database.pool)
    .await
    .expect("the key's time moved");
}

/// Waits until `holds` does, for at most 10 seconds. What the tool stores,
/// logs, or exports announces itself to no one, so it is asked every 10 ms.
#[track_caller]
pub(crate) fn until(mut holds: impl AsyncFnMut() -> bool) -> impl Future<Output = ()> {
    let caller = Location::caller();
    async move {
        let held = async {
            while !holds().await {
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        };
        let held = tokio::time::timeout(Duration::from_secs(10), held).await;
        assert!(held.is_ok(), "{caller} waited 10 seconds in vain");
    }
}

/// Moves the clock of the test, and of the follower it runs, on by `duration`.
pub(crate) async fn advance(duration: Duration) {
    tokio::time::pause();
    tokio::time::advance(duration).await;
    tokio::time::resume();
}

/// Stops `follower`, and waits until it has let go of its read of the event
/// log: a stand-in kernel dropped before would serve the read to its end.
pub(crate) async fn stop(follower: JoinHandle<()>) {
    follower.abort();
    assert!(follower.await.is_err_and(|error| error.is_cancelled()));
}
