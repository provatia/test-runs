//! The client of the kernel under test, the planets test it delivers, and
//! the examination package, whose essay and upload markers score.

use provatia_kernel_client::{
    ApiCredential, CandidateId, Client, CreateDelivery, DeliveryId, Import, KernelUrl,
    ReviewPolicy, TestId,
};

/// A client of the kernel under test.
pub(crate) fn client() -> Client {
    Client::new(
        KernelUrl::new(provatia_kernel_testing::kernel_url()).expect("a kernel's URL"),
        ApiCredential::new(provatia_kernel_testing::credential()).expect("an API credential"),
    )
}

/// The planets test the tenant holds.
pub(crate) async fn planets_test() -> TestId {
    TestId::from(provatia_kernel_testing::planets_test().await)
}

/// A new delivery of the planets test's latest version.
pub(crate) async fn deliver_planets() -> DeliveryId {
    DeliveryId::from(provatia_kernel_testing::deliver_planets().await)
}

/// A candidate identifier no other test run uses.
pub(crate) fn candidate(name: &str) -> CandidateId {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("a time after the epoch")
        .as_nanos();
    CandidateId::from(format!("{name}-{nanos}"))
}

/// The examination package, `content/examination`, imported with
/// `idempotency_key`.
pub(crate) async fn import_examination(client: &Client, idempotency_key: &str) -> Import {
    let archive = provatia_service_testing::content::archive(
        &provatia_service_testing::content::package_files("examination"),
    );
    client
        .import_package(archive, idempotency_key)
        .await
        .expect("the examination package is imported")
}

/// A new delivery of the test of the examination package.
pub(crate) async fn deliver_examination(client: &Client) -> DeliveryId {
    let import = import_examination(client, candidate("import").as_str()).await;
    let test = &import.tests[0];
    let request = CreateDelivery {
        test: &test.id,
        test_version: test.version,
        title: None,
        review_policy: ReviewPolicy::Responses,
        ends_at: None,
        end_waits_for_answers: false,
        answers_final_when_chosen: false,
        exposure_limit_percent: None,
        break_seconds: None,
        part_schedule: &[],
        time_warning_minutes: None,
        safe_exam_browser: None,
        cat_engine_credentials: &[],
    };
    client
        .create_delivery(&request, candidate("delivery").as_str())
        .await
        .expect("a delivery of the examination")
        .id
}
