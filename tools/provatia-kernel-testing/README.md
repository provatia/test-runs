# Kernel testing for crates

`provatia-kernel-testing` holds the helpers of the Rust tests against a running kernel, as `tools/kernel-testing` does for the npm packages: the kernel and API credential `PROVATIA_URL` and `PROVATIA_CREDENTIAL` name, tenants and API credentials issued and revoked with the operator credential `PROVATIA_OPERATOR_CREDENTIAL` names, the planets package imported, delivered, and rescored with a new answer key, requests as a candidate, and a proxy in front of the kernel that records each request a service sends it, for the check that each is to an endpoint `docs/kernel-api/openapi.json` documents, with the service's credential. It sends plain HTTP requests, so that `provatia-kernel-client`'s own tests can use it. The tests that use it run as [Suites against a kernel](../../docs/testing.md#suites-against-a-kernel) describes.

## Layout

| File | Holds |
|---|---|
| `src/lib.rs` | `kernel_url` and `credential`; `IssuedCredential`, which the operator credential issues; `planets_test`, `deliver_planets`, and `rescore_planets`; `send_as_candidate`, `post_as_candidate`, `candidate_status`, `move_to_item`, and `upload_as_candidate` |
| `src/recording.rs` | `RecordingProxy`, and its `Recorded` requests |
| `src/documented.rs` | `check_documented`, which checks each request's endpoint, query, body, and credential against the kernel's API description |
