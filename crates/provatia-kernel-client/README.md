# provatia-kernel-client

The Rust client of the kernel's management endpoints that the LTI tool and the assessment platform use.

## Use

```rust,no_run
use provatia_kernel_client::{ApiCredential, CandidateId, Client, DeliveryId, KernelUrl, StartAttempt};
use reqwest::Url;

/// Starts an attempt of `delivery` for a candidate, with the API credential
/// in `PROVATIA_CREDENTIAL`.
async fn start(delivery: &DeliveryId) -> Result<(), Box<dyn std::error::Error>> {
    let credential = ApiCredential::new(std::env::var("PROVATIA_CREDENTIAL")?)?;
    let client = Client::new(KernelUrl::new(Url::parse("http://127.0.0.1:8080")?)?, credential);
    let candidate = CandidateId::from("candidate-7f3a".to_owned());
    let started = client.start_attempt(delivery, &StartAttempt::of(&candidate)).await?;
    println!("attempt {}", started.attempt.id);
    Ok(())
}
```

## Exports

| Export | Holds |
|---|---|
| `Client` | One method for each endpoint it covers |
| `HttpClient` | The HTTP client a `Client` sends through, with its timeouts, which other requests may share |
| `KernelUrl`, `ApiCredential` | A kernel's base URL and an API credential, each checked when made |
| `ContentQuery`, `AttemptQuery`, and the other `…Query` types | What a list or a read of the event log asks for |
| `RequestError`, `Problem`, `ProblemCode` | Why a request did not succeed: the kernel's refusal, or the failure to reach it or to read its answer |
| `StartAttempt`, `Delivery`, `AttemptResult`, and the other messages | Each schema of the API that a management endpoint names, under its name |

## How it works

- The build writes the types of the messages from [the description of the API](../../docs/kernel-api/openapi.json), which the kernel's handlers generate, and they are not committed, so a change of the API that a caller does not follow fails to compile. The tables of `build.rs` name what a type takes otherwise than the description has it, such as an attempt without its candidate's PNP document, which no caller reads.
- Every request has 10 s to connect and 30 s in all, and a read of the event log the time it waits besides. The import of a package and the storing of a file have 10 minutes, as long as the kernel gives either to arrive. A `Download`, a file or a package that the caller passes on as it arrives, has 30 s for its head and 30 s for each part. Every request carries the current trace context, and is counted by `provatia.kernel.requests`, by outcome.
- An `HttpClient` made `repeating`, as those of the assessment platform and the LTI tool are, sends a request again whose repeat has the effect of one request: a read, a deletion, a change of a delivery or an attempt's review policy, a request with an `Idempotency-Key`, the start of an attempt, and the issue of a candidate session token that revokes the earlier ones. It does so after a 503 of the kernel or a proxy, and once after an answer lost on its way: the connection broke, or a proxy answered with 502 or 504 in the kernel's place. It waits the answer's `Retry-After`, then a pause drawn from above half a ceiling up to it, from 1 s doubling to 8 s, and sends again only while the repeat begins within 30 s of the first send.
- A request for which no connection comes about is not sent again. `RequestError::is_not_carried_out` tells it, and one that the kernel refused, from one that the kernel may have carried out.
- A result read without its responses, a description of content, and the answer to an import are read as they arrive, and what is passed over is never held. Each is refused past a bound longer than any answer of the kernel: 151 MB for an import, 300 MB for a description, and 1 GiB for a result, so that a kernel answering without end is stopped before the time of its request.
- Any other body is read up to a bound, so a kernel that answers without end exhausts no memory: 1 MiB, or what the largest page of attempts or of events, result, or document takes. Those longer than 1 MiB that one `HttpClient` reads at once take 64 MiB together, and another waits until they leave it room.
- A member that a type does not name is ignored, and a scope, a problem's code, or a kind of a trail's entry that its enumeration does not name is `Other`, so a later kernel may add them.

## Tests

| Command | Runs |
|---|---|
| `cargo test --package provatia-kernel-client` | The requests it builds and the answers it reads, with a stand-in kernel |
| `cargo test --package provatia-kernel-client --test against_kernel` | Its methods [against a kernel](../../docs/testing.md#suites-against-a-kernel) |
