# Kernel testing for crates

`provatia-kernel-testing` holds the helpers of the Rust tests against a running kernel, as `tools/kernel-testing` does for the npm packages. It sends plain HTTP requests, so that `provatia-kernel-client`'s own tests can use it. The tests that use it run as [Suites against a kernel](../../docs/testing.md#suites-against-a-kernel) describes.

## Layout

| File | Holds |
|---|---|
| `src/lib.rs` | The kernel and API credential that `PROVATIA_URL` and `PROVATIA_CREDENTIAL` name; tenants, suspended and reinstated, and API credentials, issued and revoked, by the commands of the program that `PROVATIA_KERNEL_COMMAND` names; the planets package imported, delivered, and rescored; requests as a candidate |
| `src/recording.rs` | A proxy in front of the kernel that records each request a service sends it, holds one back, or refuses it |
| `src/answers.rs` | What the kernel answers, for a stand-in: the members that a test names, completed with those that the description says it always gives |
| `src/documented.rs` | The check that each request recorded is to an endpoint of `docs/kernel-api/openapi.json`, with its query and body, and the service's credential |
