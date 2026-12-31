//! The object store collection, which removes the objects no stored row
//! names once they are old enough that no request will name them.

use std::sync::atomic::AtomicBool;
use std::time::{Duration, SystemTime};

use provatia_kernel::collection::{COLLECTION_AGE, Collected};
use provatia_kernel::id::{RootId, TenantId};
use provatia_service_testing::{database_now, wait_for_locks};
use reqwest::StatusCode;
use serde_json::json;
use sqlx::AssertSqlSafe;
use time::OffsetDateTime;
use uuid::Uuid;

use crate::support::{
    BACKENDS, Backend, Checked, Installation, Tenant, documents, lock_table, server_process,
    waiting_for,
};

/// The scopes of a tenant that imports content and reads it.
const CONTENT_SCOPES: [&str; 2] = ["content:read", "content:write"];

/// The resolution of an object's time of last write in a bucket, whose
/// `Last-Modified` header is given in whole seconds (RFC 9110, section
/// 5.6.7), which a moment compared with it is kept clear of.
const LAST_MODIFIED_RESOLUTION: Duration = Duration::from_secs(1);

/// A moment after every object `installation` has stored so far, so that a
/// collection taken as of it finds each of them old enough to remove when no
/// row names it.
async fn after_every_write(installation: &Installation) -> OffsetDateTime {
    installation.object_store_now().await + LAST_MODIFIED_RESOLUTION
}

/// The planets package with the bytes of its image changed, so that its
/// image is an object no other import stores.
fn package_with_another_image() -> Vec<(String, Vec<u8>)> {
    let mut files = provatia_service_testing::content::files();
    for (path, bytes) in &mut files {
        if path == "images/mars.png" {
            bytes.push(0);
        }
    }
    files
}

/// Imports `files` while the table of assets is locked, so that the
/// import's transaction waits for the lock until its timeout and fails to
/// commit, leaving the objects it stored that no row names; a lock not
/// granted in time is answered as the database too busy.
async fn import_failing_to_commit(tenant: &Tenant, files: &[(String, Vec<u8>)]) {
    let held = lock_table(&tenant.database(), "assets").await;
    let failed = tenant.client.import(files).await;
    held.rollback().await.expect("the assets are released");
    assert_eq!(
        (failed.status, failed.code(), failed.header("retry-after")),
        (
            StatusCode::SERVICE_UNAVAILABLE,
            json!("temporarily_unavailable"),
            "1"
        ),
        "{}",
        failed.text()
    );
}

/// kernel/operations#Import whose commit failed
/// services/api-conventions#Database too busy
/// services/api-conventions#Database too busy for a while
#[tokio::test]
async fn the_objects_of_an_import_whose_commit_failed_are_removed_once_old_enough() {
    assert_eq!(COLLECTION_AGE, Duration::from_mins(60));
    for backend in BACKENDS {
        let tenant = Tenant::on_backend(backend, &CONTENT_SCOPES).await;
        let imported = tenant
            .client
            .import(&provatia_service_testing::content::files())
            .await;
        assert_eq!(imported.status, StatusCode::CREATED, "{}", imported.text());
        let stored = tenant.stored_objects().await;
        import_failing_to_commit(&tenant, &package_with_another_image()).await;
        let with_orphan = tenant.stored_objects().await;
        assert_eq!(with_orphan.len(), stored.len() + 1, "{backend:?}");

        let young = tenant
            .installation()
            .collect(tenant.installation().object_store_now().await - COLLECTION_AGE)
            .await;
        assert_eq!(
            young,
            Collected::default(),
            "{backend:?}: none is old enough"
        );
        assert_eq!(tenant.stored_objects().await, with_orphan, "{backend:?}");

        let old = tenant
            .installation()
            .collect(after_every_write(tenant.installation()).await)
            .await;
        assert_eq!(old.objects, 1, "{backend:?}");
        assert_eq!(
            tenant.stored_objects().await,
            stored,
            "{backend:?}: the objects of stored assets stay"
        );
    }
}

/// kernel/operations#Same bytes stored again during collection
#[tokio::test]
async fn bytes_imported_again_while_their_unnamed_object_is_removed_keep_their_own() {
    for backend in BACKENDS {
        let tenant = Tenant::on_backend(backend, &CONTENT_SCOPES).await;
        let files = provatia_service_testing::content::files();
        import_failing_to_commit(&tenant, &files).await;
        let orphans = tenant.stored_objects().await;
        // The orphans were written before the import's lock wait, seconds
        // ago; the import below writes from this second on.
        let written_before = tenant.installation().object_store_now().await;

        // The collection reads which candidate files rows name after it has
        // listed the objects and read which assets rows name, and before it
        // removes any object; a lock on that table holds it there while the
        // import runs and commits.
        let database = tenant.database();
        let mut held = database.begin().await.expect("the transaction opens");
        sqlx::query("LOCK TABLE candidate_files IN ACCESS EXCLUSIVE MODE")
            .execute(&mut *held)
            .await
            .expect("the candidate files are locked");
        let holder = server_process(&mut held).await;
        let importing = async {
            waiting_for(&database, holder, &AtomicBool::new(false))
                .await
                .expect("the collection waits before it removes an object");
            let imported = tenant.client.import(&files).await;
            held.rollback()
                .await
                .expect("the candidate files are released");
            imported
        };
        let (imported, collected) =
            tokio::join!(importing, tenant.installation().collect(written_before));

        assert_eq!(imported.status, StatusCode::CREATED, "{}", imported.text());
        assert_eq!(collected.objects, orphans.len(), "{backend:?}");
        let stored = tenant.stored_objects().await;
        assert!(
            stored.iter().all(|object| !orphans.contains(object)),
            "{backend:?}: {stored:?}"
        );
        let root = imported.json()["root"]
            .as_str()
            .expect("the import has a root")
            .to_owned();
        let image = tenant
            .client
            .get(&format!("/v1/roots/{root}/file?path=images/mars.png"))
            .await;
        let expected = files
            .iter()
            .find(|(path, _)| path == "images/mars.png")
            .map(|(_, bytes)| bytes.as_slice());
        assert_eq!(
            (image.status, Some(image.body())),
            (StatusCode::OK, expected),
            "{backend:?}"
        );
    }
}

/// kernel/operations#Abandoned staged upload
/// kernel/operations#Upload part left in a directory
///
/// A stopped instance leaves an upload it staged whole, and, on a
/// filesystem, the part of one it was still receiving, which
/// `LocalFileSystem` writes beside the upload's key with `#` and a number.
#[tokio::test]
async fn the_bytes_an_instance_staged_and_left_are_removed_once_old_enough() {
    for backend in BACKENDS {
        let tenant = Tenant::on_backend(backend, &CONTENT_SCOPES).await;
        let uploads = format!("tenants/{}/uploads", tenant.client.tenant());
        tenant
            .store_object(&format!("{uploads}/{}", Uuid::now_v7()), b"<svg/>")
            .await;
        if let Backend::Filesystem = backend {
            let directory = tenant
                .installation()
                .object_store_directory()
                .join(&uploads);
            std::fs::write(directory.join(format!("{}#1", Uuid::now_v7())), b"<svg")
                .expect("the part is written");
        }

        let collected = tenant
            .installation()
            .collect(after_every_write(tenant.installation()).await)
            .await;

        let unfinished = usize::from(matches!(backend, Backend::Filesystem));
        assert_eq!(
            collected,
            Collected {
                roots: 0,
                objects: 1,
                unfinished
            },
            "{backend:?}"
        );
        assert_eq!(
            tenant.stored_objects().await,
            Vec::<String>::new(),
            "{backend:?}"
        );
        if let Backend::Filesystem = backend {
            let left = std::fs::read_dir(
                tenant
                    .installation()
                    .object_store_directory()
                    .join(&uploads),
            )
            .expect("the uploads are listed")
            .count();
            assert_eq!(left, 0, "no part stays");
        }
    }
}

/// An instance collects the store once it serves, and leaves what a request
/// may still name: on a filesystem, where a test can set when an object was
/// written.
#[tokio::test]
async fn an_instance_that_serves_removes_what_is_old_enough_and_no_other() {
    let installation = Installation::on_backend(Backend::Filesystem).await;
    let tenant = installation.create_tenant();
    let uploads = format!("tenants/{tenant}/uploads");
    let [young, old] = [(); 2].map(|()| format!("{uploads}/{}", Uuid::now_v7()));
    for key in [&young, &old] {
        installation.store_object(key, b"<svg/>").await;
    }
    let written = SystemTime::now() - COLLECTION_AGE - Duration::from_mins(1);
    std::fs::File::options()
        .write(true)
        .open(installation.object_store_directory().join(&old))
        .and_then(|file| file.set_modified(written))
        .expect("the object is aged");
    let _server = installation.serve().await;
    installation
        .first_run_ended("object_store_collection")
        .await;
    assert_eq!(installation.stored_objects().await, [young]);
}

/// kernel/operations#Collection past a tenant that fails
#[tokio::test]
async fn the_objects_of_a_tenant_are_collected_while_another_tenant_fails() {
    let installation = Installation::new().await;
    let mut objects = Vec::new();
    for _ in 0..2 {
        let tenant = installation.create_tenant();
        let object = format!(
            "tenants/{tenant}/objects/{}/{}",
            "ab".repeat(32),
            Uuid::now_v7()
        );
        installation.store_object(&object, b"<svg/>").await;
        objects.push((tenant, object));
    }
    let (failing, kept) = &objects[0];
    let failing: TenantId = failing.parse().expect("a tenant identifier");
    // Every statement on a tenant's rows calls the function. An identifier
    // is no text that ends a string.
    sqlx::raw_sql(AssertSqlSafe(format!(
        "CREATE OR REPLACE FUNCTION provatia_current_tenant() RETURNS uuid LANGUAGE plpgsql STABLE AS $$
         BEGIN
             IF current_setting('provatia.tenant') = '{}' THEN
                 RAISE EXCEPTION 'the tenant fails';
             END IF;
             RETURN current_setting('provatia.tenant');
         END $$",
        failing.uuid()
    )))
    .execute(&installation.pool())
    .await
    .expect("the function is replaced");

    let collected = installation
        .collect(after_every_write(&installation).await)
        .await;

    assert_eq!(collected.objects, 1);
    assert_eq!(
        installation.stored_objects().await,
        std::slice::from_ref(kept),
        "the failing tenant's object stays, and the other's is removed"
    );
}

/// Makes `rows` of `root`, `content_roots` for the root itself or `assets`,
/// `days` days old, once no collection but the test's own would delete the
/// root for it.
async fn age(tenant: &Tenant, root: &str, rows: &str, days: i32) {
    tenant
        .installation()
        .first_run_ended("object_store_collection")
        .await;
    let database = tenant.database();
    let root = root.parse::<RootId>().expect("a root identifier").uuid();
    let aged = sqlx::query(AssertSqlSafe(format!(
        "UPDATE {rows} SET created_at = now() - make_interval(days => $2) WHERE root_id = $1"
    )))
    .bind(root)
    .bind(days)
    .execute(&database)
    .await
    .expect("the rows are aged");
    assert_ne!(aged.rows_affected(), 0, "{rows}");
}

/// The roots a collection of this moment deletes.
async fn roots_collected(tenant: &Tenant) -> usize {
    let written_before = database_now(&tenant.database()).await - COLLECTION_AGE;
    tenant.installation().collect(written_before).await.roots
}

/// Creates the item `item`, without references, at the top of `root`.
async fn create_item(tenant: &Tenant, root: &str, item: &str) -> Checked {
    let document = documents::item(item, "Mars", None);
    tenant
        .client
        .create_content(root, &format!("{item}.xml"), &document, None)
        .await
}

/// Imports `files`, deletes the content imported, tests first, and returns
/// the root, 31 days old with its assets.
async fn root_of_deleted_content(tenant: &Tenant, files: &[(String, Vec<u8>)]) -> String {
    let import = tenant.client.import(files).await.json();
    for kind in ["tests", "sections", "items", "stimuli"] {
        for object in import[kind].as_array().expect("the objects of the kind") {
            let id = object["id"].as_str().expect("an identifier");
            let deleted = tenant.client.delete(&format!("/v1/content/{id}")).await;
            assert_eq!(deleted.status, StatusCode::NO_CONTENT, "{}", deleted.text());
        }
    }
    let root = import["root"].as_str().expect("a root").to_owned();
    age(tenant, &root, "content_roots", 31).await;
    age(tenant, &root, "assets", 31).await;
    root
}

/// kernel/content-repository#Root whose content was deleted
/// kernel/content-repository#Bytes another root holds
#[tokio::test]
async fn a_root_whose_content_was_deleted_goes_with_the_bytes_no_other_root_holds() {
    let tenant = Tenant::new(&CONTENT_SCOPES).await;
    let deleted = root_of_deleted_content(&tenant, &package_with_another_image()).await;
    let held = root_of_deleted_content(&tenant, &provatia_service_testing::content::files()).await;
    let kept = tenant
        .client
        .import(&provatia_service_testing::content::files())
        .await
        .json();
    let kept = kept["root"].as_str().expect("a root");

    let written_before = after_every_write(tenant.installation()).await;
    let collected = tenant.installation().collect(written_before).await;

    assert_eq!((collected.roots, collected.objects), (2, 1));
    for root in [&deleted, &held] {
        let refused = create_item(&tenant, root, "mars").await;
        assert_eq!(
            refused.status,
            StatusCode::UNPROCESSABLE_ENTITY,
            "{}",
            refused.text()
        );
        assert_eq!(refused.json()["errors"][0]["field"], "root");
    }
    let image = tenant.client.root_file(kept, "images/mars.png").await;
    assert_eq!(image.status, StatusCode::OK, "{}", image.text());
}

/// kernel/content-repository#Root in use or recent
#[tokio::test]
async fn a_root_that_holds_a_version_or_was_added_to_in_30_days_stays() {
    let tenant = Tenant::new(&CONTENT_SCOPES).await;
    let superseded = tenant.client.create_root().await;
    let created = create_item(&tenant, &superseded, "mars").await.created_id();
    let latest = tenant.client.create_root().await;
    let updated = tenant
        .client
        .create_version(
            &created,
            &latest,
            "mars.xml",
            &documents::item("mars", "Mars again", None),
            None,
        )
        .await;
    assert_eq!(updated.status, StatusCode::CREATED, "{}", updated.text());
    age(&tenant, &superseded, "content_roots", 31).await;

    let added_to = tenant.client.create_root().await;
    let uploaded = tenant
        .client
        .upload(&added_to, "mars.png", "image/png", b"a picture", None)
        .await;
    assert_eq!(uploaded.status, StatusCode::CREATED, "{}", uploaded.text());
    age(&tenant, &added_to, "content_roots", 31).await;
    age(&tenant, &added_to, "assets", 29).await;
    let recent = tenant.client.create_root().await;
    age(&tenant, &recent, "content_roots", 29).await;

    assert_eq!(roots_collected(&tenant).await, 0);

    age(&tenant, &added_to, "assets", 31).await;
    age(&tenant, &recent, "content_roots", 31).await;
    assert_eq!(roots_collected(&tenant).await, 2);
}

/// kernel/content-repository#Root of placed items alone
#[tokio::test]
async fn a_root_of_placed_items_alone_goes_and_the_root_that_stores_them_stays() {
    let tenant = Tenant::new(&CONTENT_SCOPES).await;
    let source = tenant.client.create_root().await;
    let mars = create_item(&tenant, &source, "mars").await.created_id();
    let request = json!({ "items": [{ "item": mars }] });
    let created = tenant.client.post_json("/v1/roots", &request, None).await;
    assert_eq!(created.status, StatusCode::CREATED, "{}", created.text());
    let placed = created.created_id();
    for root in [&source, &placed] {
        age(&tenant, root, "content_roots", 31).await;
    }

    assert_eq!(roots_collected(&tenant).await, 1);

    let gone = create_item(&tenant, &placed, "venus").await;
    assert_eq!(gone.json()["errors"][0]["field"], "root", "{}", gone.text());
    let kept = tenant.client.get(&format!("/v1/content/{mars}")).await;
    assert_eq!(kept.status, StatusCode::OK, "{}", kept.text());
}

/// Uploads the picture `bytes` as `mars.png` of `root`.
async fn upload(tenant: &Tenant, root: &str, bytes: &[u8]) -> Checked {
    tenant
        .client
        .upload(root, "mars.png", "image/png", bytes, Some("mars"))
        .await
}

/// The results of `first` and then of `second`, begun once `first` waits
/// for `table`, which is released once `second` waits too.
async fn one_behind_the_other<A, B>(
    tenant: &Tenant,
    table: &str,
    first: impl Future<Output = A>,
    second: impl Future<Output = B>,
) -> (A, B) {
    let database = tenant.database();
    let held = lock_table(&database, table).await;
    let second = async {
        wait_for_locks(&database, 1).await;
        second.await
    };
    let release = async {
        wait_for_locks(&database, 2).await;
        held.rollback().await.expect("the table is released");
    };
    let (first, second, ()) = tokio::join!(first, second, release);
    (first, second)
}

/// The deletion of a root and an upload to it wait for each other: the
/// second finds what the first did.
#[tokio::test]
async fn a_root_added_to_while_it_is_collected_stays_or_was_deleted_first() {
    let tenant = Tenant::new(&CONTENT_SCOPES).await;
    let root = tenant.client.create_root().await;
    age(&tenant, &root, "content_roots", 31).await;
    let (uploaded, collected) = Box::pin(one_behind_the_other(
        &tenant,
        "root_paths",
        upload(&tenant, &root, b"a picture"),
        roots_collected(&tenant),
    ))
    .await;
    assert_eq!(uploaded.status, StatusCode::CREATED, "{}", uploaded.text());
    assert_eq!(collected, 0);
    let image = tenant.client.root_file(&root, "mars.png").await;
    assert_eq!(image.body(), b"a picture");

    let root = tenant.client.create_root().await;
    age(&tenant, &root, "content_roots", 31).await;
    let (collected, refused) = Box::pin(one_behind_the_other(
        &tenant,
        "root_paths",
        roots_collected(&tenant),
        tenant
            .client
            .upload(&root, "mars.png", "image/png", b"another", None),
    ))
    .await;
    assert_eq!(collected, 1);
    assert_eq!(
        refused.status,
        StatusCode::UNPROCESSABLE_ENTITY,
        "{}",
        refused.text()
    );
    assert_eq!(refused.json()["errors"][0]["field"], "root");
}

/// kernel/content-repository#Bytes stored again while their root is deleted
#[tokio::test]
async fn an_asset_never_names_an_object_that_went_with_a_root() {
    let tenant = Tenant::new(&CONTENT_SCOPES).await;
    let files = provatia_service_testing::content::files();
    let bytes = provatia_service_testing::content::file("images/mars.png");
    let deleted = root_of_deleted_content(&tenant, &files).await;
    let root = tenant.client.create_root().await;

    // The upload has found the asset that holds its bytes, and waits before
    // it names the object of it.
    let database = tenant.database();
    let held = lock_table(&database, "idempotency_keys").await;
    let (refused, collected) = tokio::join!(upload(&tenant, &root, &bytes), async {
        wait_for_locks(&database, 1).await;
        let collected = tenant
            .installation()
            .collect(after_every_write(tenant.installation()).await)
            .await;
        held.rollback().await.expect("the keys are released");
        collected
    });
    assert_eq!((collected.roots, collected.objects), (1, 3), "{deleted}");
    assert_eq!(
        (
            refused.status,
            refused.code(),
            refused.header("retry-after")
        ),
        (
            StatusCode::SERVICE_UNAVAILABLE,
            json!("temporarily_unavailable"),
            "1"
        )
    );
    let repeated = upload(&tenant, &root, &bytes).await;
    assert_eq!(repeated.status, StatusCode::CREATED, "{}", repeated.text());
    let image = tenant.client.root_file(&root, "mars.png").await;
    assert_eq!(image.body(), bytes);

    // An import that has named the object is waited for.
    age(&tenant, &root, "content_roots", 31).await;
    age(&tenant, &root, "assets", 31).await;
    let (imported, collected) = Box::pin(one_behind_the_other(
        &tenant,
        "content_versions",
        tenant.client.import(&files),
        tenant
            .installation()
            .collect(after_every_write(tenant.installation()).await),
    ))
    .await;
    assert_eq!(imported.status, StatusCode::CREATED, "{}", imported.text());
    assert_eq!((collected.roots, collected.objects), (1, 0));
    let imported = imported.json();
    let kept = imported["root"].as_str().expect("a root");
    let image = tenant.client.root_file(kept, "images/mars.png").await;
    assert_eq!(image.body(), bytes);
}
