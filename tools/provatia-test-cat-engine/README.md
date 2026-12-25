# Test CAT engine

`provatia-test-cat-engine` is the CAT engine against which the kernel's tests deliver adaptive sections. It implements the six operations of the CAT 1.0 REST binding, behind an OAuth 2.0 token endpoint that grants access tokens to one registered client by the client credentials grant, and answers each section's sessions with the stages the section's configuration scripts. It checks what it receives with code of its own, and refuses with the status and `imsx_StatusInfo` the binding gives: a request without a valid access token, Section Data without its configuration, a Session whose PNP document is not Base64, and Results that lack an item result's identifier, datestamp, or session status, or carry a session state other than the one last returned. Results that carry the session state of the last Submit Results again are answered as that one was, as an engine that derives each stage from the session state does.

## Commands

| Command | Does |
|---|---|
| `cargo run --package provatia-test-cat-engine [-- --listen <address>]` | Serves the engine on `127.0.0.1:7310`, or on the address `--listen` gives, prints its base URL, its token endpoint, and the client it has registered, and serves until interrupted. Given port 0, it listens on a port the system assigns, which the URLs it prints name |
| `cargo test --package provatia-test-cat-engine` | Runs its tests, which drive it as a client of the binding would |

## Layout

| Path | Holds |
|---|---|
| `src/lib.rs` | The re-exports |
| `src/main.rs` | The executable, which runs the engine in its own process |
| `src/engine.rs` | `TestCatEngine`, the client it has registered, and the requests it has received |
| `src/settings.rs` | `SectionSettings`, the engine's section configuration |
| `src/endpoints.rs` | The engine's endpoints |
| `tests/test_cat_engine/` | Its tests, driving it as a client of the binding would |

## In a Rust test

A Rust test runs the engine inside the test's process with `TestCatEngine::start`, names its base URL, `TestCatEngine::url`, as the `href` of a test's `qti-adaptive-engine-ref`, and supplies the client `CLIENT_ID`, the secret `CLIENT_SECRET`, and `TestCatEngine::token_url` as the delivery's CAT engine credentials. `TestCatEngine::received` lists every request the engine received, with its body, when it arrived, and the status of its answer, `TestCatEngine::received_until` those of an operation once a count of them has arrived, waiting 30 s at most, `TestCatEngine::running_sessions` the sessions created and not ended, `TestCatEngine::set_client_secret` replaces the secret it accepts, `TestCatEngine::forget_access_tokens` makes it refuse the access tokens it issued, and `TestCatEngine::set_token_lifetime` sets how long the access tokens it issues from then on are valid, 3600 s unless set.

## As a process

`scripts/test-with-kernel.sh` runs the command on port 0, so that runs at once each have an engine, and exports the base URL it prints as `PROVATIA_TEST_CAT_ENGINE_URL`. The documentation check and the tests against a kernel deliver the repository's adaptive package, which names the engine at the default address, with that URL in its place, and with `CLIENT_ID`, `CLIENT_SECRET`, and the token endpoint as its credentials.

## Injections

A test makes the engine answer a request otherwise than as scripted with an `Injection`. `TestCatEngine::inject` queues injections for the next requests of an operation, one each, and `TestCatEngine::inject_always` sets one for every request of the operation once none is queued, until `TestCatEngine::clear` removes them:

| Injection | The engine |
|---|---|
| `Status` | Answers with its status, changing nothing: with the error response of RFC 6749, section 5.2, for an access token, and otherwise with an `imsx_StatusInfo` whose code minor is the one the binding's section 2.4 gives the status, or, for the `400` and `503` it gives none, `invaliddata` and `server_busy` of its section 5.4 |
| `Answer` | Answers with its JSON body and the status of the operation's success, changing nothing, as with a stage naming an item outside the pool |
| `Lost` | Does what the request asks, and answers with its status as `Status` does, as when the answer is lost on its way |

`TestCatEngine::hold` makes the engine hold its answer to every later request of an operation, an injected answer included, once it has decided the answer and acted on it, as a session created or ended, and `TestCatEngine::release` lets one held answer of the operation go, or the next to be held when none is, so that a test decides when a call ends without a wait of a fixed length.

## Section configuration

The file a section's `qti-adaptive-settings-ref` names, whose Base64 a client sends as the `sectionConfiguration` of Create Section, is the JSON of a `SectionSettings`:

| Member | Holds |
|---|---|
| `pool` | The identifiers of the pool's items, which Get Section reports |
| `stages` | The identifiers of the items of each stage: the first answers Create Session, and each later one a Submit Results. A Submit Results after the last answers with no next items and no session state, which ends the session |
| `outcomes` | The outcome variables, in the binding's JSON form, that the test result of each Submit Results answer reports; none when absent or empty |
| `item_outcomes` | The outcome variables, in the same form, that the item results of each Submit Results answer report, by the identifier of the item; none when absent or empty |
| `held` | Whether the engine holds its answer to each Create Session and Submit Results of the section until a release, as an engine still selecting the stage would; false when absent |

## Endpoints

The binding's endpoints are served under the base URL followed by `/ims/cat/v1p0`, as the binding's section 2.2 requires of every path:

| Path | Serves |
|---|---|
| `POST /token` | The token endpoint: HTTP Basic credentials of the registered client, each part encoded as RFC 6749, section 2.3.1, requires, and `grant_type=client_credentials` |
| `POST /operations/<operation>/release` | Lets one held answer go, as `TestCatEngine::release` does, the operation named by its identifier in the binding's Table 2.1, such as `createSession`; not part of CAT 1.0 |
| `POST /operations/<operation>/injections` | Queues a `Status` injection for the next request of the operation, named as for a release, whose status the JSON body's `status` gives, such as `{"status": 503}`, which must be that of a client or server error; not part of CAT 1.0 |
| `POST /ims/cat/v1p0/sections` | Create Section |
| `GET /ims/cat/v1p0/sections/<section>` | Get Section |
| `DELETE /ims/cat/v1p0/sections/<section>` | End Section, which ends every session of the section |
| `POST /ims/cat/v1p0/sections/<section>/sessions` | Create Session |
| `DELETE /ims/cat/v1p0/sections/<section>/sessions/<session>` | End Session |
| `POST /ims/cat/v1p0/sections/<section>/sessions/<session>/results` | Submit Results |

A section or session that was never created, or has ended, is answered with `404` and the code minor `unknownobject`.
