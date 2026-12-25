# LTI tool

How to configure and operate `provatia-lti-tool`, which offers the kernel's deliveries to learning platforms over LTI 1.3 and returns the scores, and how it behaves when one of them fails. `specs/lti/tool` states what it promises.

```mermaid
flowchart LR
  browser["Browser"] -- "login, launch, the picker" --> tool["LTI tool"]
  browser -- "the player's requests,<br/>with a candidate session token" --> kernel["Kernel"]
  platform["Learning platform"] -- "ID tokens, through the browser" --> browser
  tool -- "key set, access token, scores" --> platform
  tool -- "deliveries, attempts, event log,<br/>with an API credential" --> kernel
  tool --- database[("Its own database")]
```

## Standards

The tool takes resource link launches and deep linking requests of LTI 1.3, and returns scores through Assignment and Grade Services. It leaves two recommendations unmet:

| Recommendation | Instead | Reason |
|---|---|---|
| The progress of an attempt before its completion (Assignment and Grade Services 2.0, section 3.4.7) | A score is sent once the attempt has a result | It would cost each learning platform a request for each start, and no buyer has asked for it |
| A key pair of its own for each system (Security Framework 1.0, section 7.2) | One key pair signs for every learning platform, and is [rotated](#signing-keys) | Each message names the client and the audience it is for |

## Configuration

A command reads the variables it uses, and stops with exit status 2 and the variable's name, having done nothing, when one is missing or invalid. A command that refuses what it is given or finds, such as a credential the kernel does not accept, changes nothing and exits with status 2 too; one that fails otherwise, such as at a kernel that does not answer, with 1. No address but the database's may hold a user name or a password, since the tool logs those it calls.

| Variable | Read by | Value |
|---|---|---|
| `PROVATIA_LTI_DATABASE_URL` | Every command | The `postgres://` URL of the tool's own database, of PostgreSQL 17 or later, whose user owns it and has `CREATEROLE`, since the migrations create [two roles](#registration-isolation). A database on another machine is given with `?sslmode=verify-full`, or with `?sslmode=disable` for plain text inside a private network: each command refuses to start, with exit status 2, on a URL that states neither, since the connection would go on unencrypted when the server offers no TLS, and trust any certificate |
| `PROVATIA_LTI_SECRET_KEY` | Every command but `migrate` | 32 random bytes in base64, as `openssl rand -base64 32` prints them: the key that seals the [API credentials](#learning-platforms) and the [signing keys](#signing-keys). A command refuses another key than the one the database was first used with, but `replace-lost-key` |
| `PROVATIA_LTI_SECOND_SECRET_KEY` | As the key before; `replace-key` needs it | A second key, which opens secrets and seals none, set while [one replaces the other](#replacing-the-key) |
| `PROVATIA_LTI_PUBLIC_URL` | `serve` | The base URL at which learning platforms and browsers reach the tool, such as `https://lti.example/`. A proxy that publishes it under a path removes the path |
| `PROVATIA_LTI_KERNEL_URL` | `serve`, `platform`, `link bind` | The base URL of the kernel, such as `https://kernel.example/`, as browsers reach it too: without a path, since the player asks for the kernel's paths at the root of its origin |
| `PROVATIA_LTI_PLAYER_DIRECTORY` | `serve` | The absolute path of the player bundle, which `pnpm build` writes to `packages/player/dist/bundle`. The release image sets it |
| `PROVATIA_LTI_LISTEN_ADDRESS` | `serve` | The address and port; `0.0.0.0:8081` when unset |
| `PROVATIA_LTI_OTLP_ENDPOINT` | `serve` | The `http://` base URL of an OpenTelemetry collector's OTLP/HTTP receiver; nothing is exported when unset |

Two dependencies read the environment as well: `sqlx` the libpq variables, such as `PGPASSWORD`, for what the database's URL leaves out, and `reqwest` the proxy that `HTTPS_PROXY`, `HTTP_PROXY`, or `ALL_PROXY` names, but for the hosts of `NO_PROXY`.

## Commands

Every command but `migrate` refuses, with exit status 2, a database that lacks a migration of its release, or holds one as it stood before an edit.

| Command | Does |
|---|---|
| `migrate` | Applies the migrations the database lacks |
| `serve` | Stores a signing key when there is none, and serves until `SIGINT` or `SIGTERM`, then [stops as the kernel does](kernel.md#stopping) |
| `platform register`, `update`, `remove` | [Manages the learning platforms](#learning-platforms) |
| `link bind` | [Binds a resource link to a delivery](#resource-links) |
| `key rotate` | [Rotates the signing key](#signing-keys), and prints the new one's identifier |
| `replace-key` | [Seals every secret under the new key](#replacing-the-key) |
| `replace-lost-key` | [Goes on without the secrets of a lost key](#losing-the-key) |
| `--version` | Prints the version of the release |

## Installing

The release image is built as the [kernel's](kernel.md#installation), with the target `lti-tool`. It holds the player bundle, listens on port 8081, and runs each command:

```sh
docker build --target lti-tool --tag provatia-lti-tool .
docker run --rm --env PROVATIA_LTI_DATABASE_URL provatia-lti-tool migrate
docker run --rm --interactive \
  --env PROVATIA_LTI_DATABASE_URL --env PROVATIA_LTI_SECRET_KEY --env PROVATIA_LTI_KERNEL_URL \
  provatia-lti-tool platform register --issuer https://platform.example --client-id provatia-tool \
  --deployment-id deployment-1 --key-set-url https://platform.example/jwks \
  --authorization-url https://platform.example/authorize --token-url https://platform.example/token < credential.txt
docker run --detach --publish 8081:8081 --stop-timeout 30 \
  --env PROVATIA_LTI_DATABASE_URL --env PROVATIA_LTI_SECRET_KEY \
  --env PROVATIA_LTI_PUBLIC_URL --env PROVATIA_LTI_KERNEL_URL provatia-lti-tool
```

`local-services/installation.yaml` installs the tool beside a kernel, and `pnpm test-installation` launches a learner through it.

An upgrade follows [the kernel's](kernel.md#upgrades): back up the database, stop every instance, run `migrate` of the new release, and start the new instances. Launches fail meanwhile, attempts under way go on in the kernel, and scores wait.

| Endpoint | Serves |
|---|---|
| `/login`, `/launch` | The login initiation; every launch and deep linking request |
| `/deep-linking/<session>` | The picker, and the choice made in it |
| `/configuration`, `/jwks` | The values a learning platform registers the tool with, and the tool's key set |
| `/player/`, `/pages.css`, `/submit.js`, `/platform-storage.js`, `/session-end.js` | The player bundle, and the files of the tool's own pages |
| `/health/live` | 200 while the process runs |
| `/health/ready` | 200 when the signing key is read from the database within 10 s; 503 otherwise, and from a termination signal on |

## Learning platforms

A registration binds a learning platform to one tenant of the kernel by an API credential, with the scopes `content:read`, `deliveries:read`, `deliveries:write`, `attempts:read`, `attempts:write`, `events:read`, and `results:read`. The command reads the credential from the first line of standard input, so that it enters neither the shell's history nor the process list, and asks the kernel for it: a credential that lacks one of these scopes is refused, with each it lacks named. The tool sends it with each request, and stores it sealed under `PROVATIA_LTI_SECRET_KEY` for that registration and tenant alone.

| Option of `platform register` | Value, which the learning platform's administrator gives |
|---|---|
| `--issuer`, `--client-id` | Who signs its messages, and what it calls the tool. The pair is registered once |
| `--deployment-id`, repeated | Each deployment the tool accepts messages for |
| `--key-set-url`, `--authorization-url`, `--token-url` | Its three endpoints, `https` URLs but on a loopback address |
| `--token-audience`, optional | The audience it expects in the client assertion that asks for an access token, where it names another than the token URL. An empty one, given to `platform update`, is the token URL again |

The administrator in turn registers the tool with the values of `GET /configuration`, named as in OpenID Connect Dynamic Client Registration 1.0, section 2:

```json
{ "initiate_login_uri": "https://lti.example/login", "redirect_uris": ["https://lti.example/launch"], "target_link_uri": "https://lti.example/launch", "jwks_uri": "https://lti.example/jwks" }
```

Every other command names a registration by `--issuer`, and by `--client-id` when the issuer has several.

| Command | Effect |
|---|---|
| `platform update` | Replaces each value given and keeps the others. A deployment left out goes with its links. `--api-credential` reads a new credential and checks its scopes as `register` does. It must be of the same tenant, since the links, the attempts, and the position in the event log are. It applies to the next launch, and within about a minute and a half to the scores |
| `platform remove` | Deletes everything the tool stores of the learning platform; scores that wait are never published. The kernel keeps its deliveries, attempts, and results, and the credential until `provatia-kernel credential revoke` |

### Moodle

| Field of "Configure a tool manually" ([Manual registration](https://docs.moodle.org/501/en/Publish_as_LTI_tool#Manual_registration)) | Value |
|---|---|
| LTI version, public key type | LTI 1.3, keyset URL |
| Tool URL, redirection URIs, content selection URL | `https://lti.example/launch` |
| Initiate login URL, public keyset ("Public keyset URL" in later versions) | `https://lti.example/login`, `https://lti.example/jwks` |
| Supports Deep Linking (Content-Item Message) | Enabled |
| Services ([External tools](https://docs.moodle.org/501/en/LTI_External_tools)) | IMS LTI Assignment and Grade Services: "Use this service for grade sync only", since the tool posts scores and changes no column |
| Privacy | Accept grades from the tool. Names and email addresses need not be shared, since the tool keeps neither |

"View configuration details" then gives the options of `platform register`: Platform ID is `--issuer`, Client ID `--client-id`, Deployment ID `--deployment-id`, Public keyset URL `--key-set-url`, Authentication request URL `--authorization-url`, and Access token URL `--token-url`.

### Canvas

An administrator [adds an LTI key](https://community.instructure.com/en/instructure/kb/articles/661475-how-do-i-configure-an-lti-key-for-an-account) by manual entry, and [installs it by its client ID](https://community.instructure.com/en/instructure/kb/articles/661478-how-do-i-configure-an-external-app-for-an-account-using-a-client-id), which gives the deployment ID in the app's settings:

| Field of the key | Value |
|---|---|
| Title, description | As instructors are to see the tool; Canvas requires both |
| Redirect URIs, target link URI | `https://lti.example/launch` |
| OpenID connect initiation URL, public JWK URL | `https://lti.example/login`, `https://lti.example/jwks` |
| LTI Advantage services | The one of the scope `https://purl.imsglobal.org/spec/lti-ags/scope/score` |
| Placements | Assignment Selection with `LtiDeepLinkingRequest`, so that the tool's line item sets the assignment's maximum ([Deep Linking](https://developerdocs.instructure.com/services/canvas/external-tools/lti/file.content_item)) |

Each environment has an issuer of its own, and so a registration ([LTI 1.3 Configuration](https://developerdocs.instructure.com/services/canvas/external-tools/lti/file.lti_dev_key_config)); the token URL is `/login/oauth2/token` of the institution's own domain ([OAuth2 Endpoints](https://developerdocs.instructure.com/services/canvas/oauth2/file.oauth_endpoints)):

| Environment | `--issuer` | `--authorization-url` | `--key-set-url` |
|---|---|---|---|
| Production | `https://canvas.instructure.com` | `https://sso.canvaslms.com/api/lti/authorize_redirect` | `https://sso.canvaslms.com/api/lti/security/jwks` |
| Beta | `https://canvas.beta.instructure.com` | `https://sso.beta.canvaslms.com/api/lti/authorize_redirect` | `https://sso.beta.canvaslms.com/api/lti/security/jwks` |
| Test | `https://canvas.test.instructure.com` | `https://sso.test.canvaslms.com/api/lti/authorize_redirect` | `https://sso.test.canvaslms.com/api/lti/security/jwks` |

The placement and its line item, the issuers with their URLs, and the token URL are checked against the former pages of Canvas's reference ([content items](https://canvas.instructure.com/doc/api/file.content_item.html), [configuration](https://canvas.instructure.com/doc/api/file.lti_dev_key_config.html), [endpoints](https://canvas.instructure.com/doc/api/file.oauth_endpoints.html)), which name the pages linked above as their successors.

## Resource links

A launch starts an attempt in the delivery its resource link is bound to, by deep linking or by the command, whichever is later. The picker and every other page call a delivery an assessment, the word a teacher knows:

```mermaid
flowchart TD
  picker["An instructor opens the picker"] --> what{"Chooses"}
  what -- "an open delivery" --> limit["Sets an attempt limit, or none"]
  what -- "a test and a review policy" --> create["The tool creates the delivery"] --> limit
  limit --> link["The learning platform creates a link that names the choice,<br/>with a line item when the test declares a maximum SCORE above 0"]
  link -- "its first launch, or that of a course's copy of it" --> bound["The link is bound"]
  command["provatia-lti-tool link bind"] --> bound
```

```sh
provatia-lti-tool link bind --issuer https://platform.example --deployment-id deployment-1 \
  --resource-link-id 200d101f-2c14-434a-a0f3-57c2a42369fd --delivery-id dlv_01m92q79rwft48nwwxbdjt2j29
```

- `--attempt-limit` sets how many attempts a learner may complete. Without it, a link bound before keeps its limit.
- A delivery of a test with adaptive sections needs the credentials of its CAT engine, so it is created through the [kernel's API](kernel-api/deliveries.md) and then chosen in the picker.
- The picker's URL holds a secret, valid for an hour, and takes one choice. One posted again, as by a second click, returns the first one's link. "Cancel" returns to the learning platform without a link.

## Launches

```mermaid
sequenceDiagram
  participant browser as Browser
  participant platform as Learning platform
  participant tool as LTI tool
  participant kernel as Kernel
  browser->>tool: /login, as the learning platform sent it
  tool-->>browser: the state, kept in the browser, and a redirect with it and a nonce
  browser->>platform: authorisation request
  platform-->>browser: a form with the ID token and the state
  browser->>tool: POST /launch, with the state the browser kept
  tool->>tool: take the login out, once, and validate the ID token
  tool->>tool: store the launch as under way
  tool->>kernel: a start, which returns the open attempt or a new one; first the learner's<br/>attempts, when the link has a limit
  tool->>tool: record the attempt in the launch's place
  tool-->>browser: the player, with the candidate session token
  browser->>kernel: the candidate's requests
```

| The launch is of | It shows |
|---|---|
| A learner with an open attempt | That attempt, where they left it |
| A learner who has completed as many as the link allows | The latest completed attempt, for review |
| Any other learner | A new attempt. The kernel keeps one open attempt for a candidate in a delivery, so two launches at once start one |
| A learner without a subject claim | That an anonymous launch cannot take the assessment |
| Anyone else, such as an instructor | The delivery's title and review policy, and the link's attempt limit |

Attempts are counted in the delivery, through whichever link they were launched. The kernel knows the learner by the SHA-256 digest of the issuer and the subject claim, which reveals neither.

**Where the state is kept.** A cookie holds it, over HTTPS named with `__Host-`, so that no other host of the domain can set it, and `SameSite=None; Secure; Partitioned`. A browser may refuse a framed tool's cookies, so a learning platform that names a frame in `lti_storage_target`, as Canvas does, keeps the state in that frame's postMessage storage as well. A launch without the cookie then shows a page of the tool that reads the state back and posts the launch a second time, which the tool takes from its own origin alone: a browser sends `Origin` with every `POST`, and no page can set it. The tool keeps the frame's name with the login, and refuses a name of more than 255 bytes.

**Language.** A page, the player and the picker included, is in the first of these that is English or Indonesian, and else in English: the language that the launch names in `locale` of its launch presentation claim, and the one the browser prefers in `Accept-Language`. Before the ID token is validated, the browser's alone is known. `src/pages/strings.rs` of the tool holds what the pages say.

| A launch is refused with | When |
|---|---|
| 400 | The login names no client identifier, and the issuer has several registrations; or a deep linking request accepts no resource link |
| 400, or 422 when posted | The parameters of a login or a launch cannot be read, such as the name of a storage frame of more than 255 bytes. The answer is plain text |
| 401 | The browser does not hold the state, no login waits for it, or the ID token is not valid. The page says no more; the log says why |
| 403 | The learning platform is not registered, the learner is anonymous, or a learner opens the picker |
| 404 | The link is bound to no delivery, or names a choice of the picker that the tool does not hold |
| 500 | The tool failed otherwise. The log says why |
| 502 | The learning platform's key set, or the kernel, cannot be reached, or the tenant is suspended. Launching again may succeed |
| 503 | 100,000 logins of the learning platform wait, or the tool's database does not answer. Launching again may succeed |

The page that runs the player holds a token, which is [valid for 12 hours](kernel-api/conventions.md#secrets-and-scopes). A learner who comes back to it later reads, in the player's place, to launch again: the browser keeps the answers it could not send, and the player of the next launch sends them. Nothing stores the page, and its content security policy lets it reach the tool and the kernel alone, with what [portable custom interactions](player.md#portable-custom-interactions) need.

## Scores

Each instance follows, for each learning platform, the event log of its tenant from the position stored, and publishes beside the reads, so that a learning platform that does not answer delays no read and no erasure. It publishes after each read, and when the wait of a score held back ends:

```mermaid
sequenceDiagram
  participant tool as LTI tool
  participant database as Tool's database
  participant kernel as Kernel
  participant platform as Learning platform
  tool->>kernel: the events after the stored position, waiting up to 55 s
  tool->>kernel: while a launch is under way: whose attempts those not recorded are
  tool->>database: in one transaction: record those attempts, delete the attempts erased, add or replace<br/>the score waiting for each line item and user, move the position
  loop each score that waits, the first alone and then 8 at once
    tool->>database: claim it for 7 minutes
    tool->>kernel: the result, and once for each delivery the test's maximum
    tool->>database: record the score's timestamp
    tool->>platform: the score, with an access token kept until a minute before it expires
    tool->>database: delete it, or hold it back
  end
```

- A score is published when a result is created, becomes final, or is revised, for each line item that a launch of the attempt gave with the score scope: `SCORE`, or 0 when it is negative, of the maximum the test declares, as `FullyGraded` or, while a mark is awaited, `PendingManual`. A test without a maximum above 0 has none.
- Of two instances that read the same events, one moves the position. A score sent by an instance that stopped before deleting it is sent again, 1 s later, since Assignment and Grade Services, section 3.4.9, requires the timestamps of a line item and user to increase, and Moodle compares them in whole seconds.
- The result of an attempt may be read before the launch that started it has recorded it, or the launch may never do so, as when the tool stops. The launch is stored before the kernel is asked for an attempt, so the read that finds a result of an attempt not recorded asks the kernel for its candidate, and records it as the launch would. A launch cut off is settled an hour after it began, longer than any can run: the tool asks the kernel once for the learner's attempts in the delivery, records those not recorded, and deletes the launch.
- A test placed twice, or an activity deleted and added again with the same delivery, shows a learner the same attempt. Its score reaches the new column of the gradebook once the learner has launched the new link, within about a minute, and a mark corrected later reaches every column. A column whose learner has not launched its link stays empty.
- Of a learner's attempts through one link, the gradebook holds the score of the one started last that has a result, as a score sent replaces the one before. A rescoring that changes an earlier attempt sends nothing for it.
- Each line item of an attempt keeps the last revision whose score was added, so that launching links in turn sends nothing again. A launch that gives an attempt another line item asks the kernel for the result, whose event was read before.
- Two registrations of one tenant share a learner's attempts, and a launch through one takes over an attempt of the other, with the line item it names.
- An access token is asked for the deployment of the attempt's last launch with the line item, which the client assertion names, since a learning platform may require it (LTI Core 1.3, section 6.2.1).
- The tool keeps the subject claim of an attempt until the kernel erases its candidate or the registration is removed, that of a launch without an attempt for about an hour, and no name or address.

| Failure | Then | Logged as |
|---|---|---|
| The kernel has no result of the attempt; the score service answers 4xx, but for 401, 403, 408, and 429 | The score is deleted | `warning` |
| The score service answers with a redirect, which the tool does not follow, or 401, 403, 408, 429, or 5xx; the kernel answers with an error but 401 and 403 | The score waits 1 minute, then twice as long each time, up to an hour | `warning`; `error` for a redirect, 401, or 403 of the score service, or a 4xx of the kernel |
| No answer from either; no access token; the assertion is not signed; the kernel answers 401 or 403 | Every score of the learning platform waits together, as long as one would. Then one is tried, another than the last | `warning`; `error` for a 4xx or an assertion not signed, which somebody has to correct |
| 7 days of any of these | The score is deleted | `error`, as not published |
| The kernel answers `tenant_suspended`, as while the operator has [suspended the tenant](kernel-api/operator.md#suspending-and-reinstating-a-tenant) | Every score waits, however long, and is published within 5 minutes of the reinstatement. None counts as failed, and what failed before is forgotten. Meanwhile the tool asks again after 5 s, then twice as long, up to a minute | `info`, once |
| The kernel has [deleted](kernel-api/events.md#how-long-events-are-kept) the events after the stored position, as after 90 days without a read | The tool asks for the result of each attempt it holds, and of those of launches cut off, 8 at once, publishes those revised since their score was last sent, deletes the attempts the kernel holds no more, and goes on from the log's end | `warning` |
| The event log or the database cannot be read | The follower reads again after 5 s, then twice as long, up to a minute | `error` |

## Registration isolation

Every row of a learning platform's data carries its registration, and every transaction takes one of two roles, so that a statement that forgets its registration reads nothing of another:

| Role | Reads and writes |
|---|---|
| `provatia_lti_registration` | The rows of the registration that the setting `provatia_lti.registration` names, which row-level security compares, and the attempts of its tenant with their line items, since two registrations of one tenant share a learner's attempts; without the setting, none |
| `provatia_lti_directory` | What is looked up before a registration is known: a registration by its issuer, without its endpoints or API credential, and the list of them, to which it adds a new one; a login by its state, a deep linking session by its identifier, the expired logins and sessions, the signing keys, and the count of the scores waiting |

Roles belong to the PostgreSQL cluster, so the tool's databases on one cluster share them.

## Signing keys

The tool signs with RSA keys of 3072 bits, kept in its database with their private parts sealed under `PROVATIA_LTI_SECRET_KEY`, which every instance reads for each signature:

```mermaid
timeline
  title A rotation at time 0
  0 : the new key is published beside the previous one
  1 minute : every instance signs with the new key
  10 minutes : the previous key is withdrawn
```

A learning platform may keep the key set for 30 s, so it has the new key before it is used. The previous key outlives the messages it signed, which expire after 5 minutes, and a few minutes of difference between the clocks, which the Security Framework, section 5.2.2, allows.

## Replacing the key

`PROVATIA_LTI_SECRET_KEY` is replaced while the tool serves. Every instance has taken a step before the next begins:

| Step | `PROVATIA_LTI_SECRET_KEY` | `PROVATIA_LTI_SECOND_SECRET_KEY` |
|---|---|---|
| 1. Restart the instances, which then read what either key sealed | Old | New |
| 2. Restart them again, to seal under the new key | New | Old |
| 3. Run `provatia-lti-tool replace-key` until it prints `left under the second key: 0` | New | Old |
| 4. Restart them without the old key | New | Unset |

- A tool that may stop for the change needs no step 1.
- The command waits for a registration or signing key that is being changed. After an interruption, run it again.
- Step 4 taken too early is refused: `serve` exits with status 2 while the replacement has not ended.
- When it prints `no key opens what is left`, a stored secret is damaged: give the registration a new credential, or [rotate the signing key](#signing-keys).
- Destroy the old key once no [backup](#backup) from before step 3 is kept.

Whoever has read both the old key and the database knows the secrets themselves, which a new key does not change: replace those too, as after [a backup was read](#backup).

## Losing the key

Without the key, no API credential and no signing key can be read, and the tool does not start. The registrations, links, and attempts are kept:

1. Stop every instance, and set `PROVATIA_LTI_SECRET_KEY` to a new key.
2. Run `provatia-lti-tool replace-lost-key`, which records the new key and deletes the signing keys it cannot read.
3. Start the tool, which makes a signing key.
4. Give each registration a new credential of its tenant with `platform update --api-credential`. Until then its launches fail, and its scores wait.

## Backup

The tool stores everything in its database, which is backed up with `pg_dump --format=custom` or continuous archiving, as the [kernel's](kernel.md#backup) are, and restored with the kernel's to one moment, as the [assessment platform's](platform.md#backup) is.

- **The key is kept apart.** A backup opens only with the `PROVATIA_LTI_SECRET_KEY` of its time, so keep a copy of that, elsewhere: whoever has both can sign as the tool, and act for each tenant with the scopes of its credential. When somebody has read both, [replace the key](#replacing-the-key), [rotate the key](#signing-keys), which withdraws the one read after 10 minutes, and give each registration a new credential with `platform update --api-credential`, then revoke the old one.
- **The backup is personal data.** It holds the learners' subject claims in clear. Encrypt it.
- **The roles come first.** A dump of the database leaves out the [two roles](#registration-isolation), which belong to the cluster. On a new server, create them with `pg_dumpall --roles-only`, or by running `provatia-lti-tool migrate` on an empty database.

| Restored to the earlier moment | After the restoration |
|---|---|
| The tool | It reads the events since again: it deletes the attempts erased since, and sends again the scores of the attempts it knows. The score of an attempt first launched since is published only when the learner launches it again before the tool reads its result, or the result is revised after that. Registrations, links, choices in the picker, new credentials, and rotations of the key made since are gone, and are made again; a registration removed since is back, and is removed again. A link whose choice was made since answers 404 until an instructor chooses again, or `link bind` binds it |
| The kernel | A link may name a delivery the kernel does not hold, and its launch answers 502; the score of an attempt the kernel does not hold is deleted. The tool misses the kernel's new events unless the sequence of the kernel's was [moved on](kernel.md#backup) |

The test `a_link_of_a_restored_tool_opens_what_was_chosen_for_it_or_is_refused` restores a backup and launches the links chosen before and after it.

## Logs and telemetry

Records, spans, and exports have the form of the [kernel's](kernel.md#logs-and-telemetry), under the service name `provatia-lti-tool`. None holds a token, an assertion, an API credential, or a claim about a person.

| Metric | Counts |
|---|---|
| `http.server.request.duration` | Requests, by method, route, and status |
| `provatia.lti.launches` | Launches whose ID token was looked at, by `provatia.lti.launch.outcome`: `accepted`, or the check that failed, such as `nonce_mismatch` |
| `provatia.lti.score.publications` | Attempts to publish a score, by `provatia.lti.publication.outcome`: `published`, `not_scored`, `refused`, `retried`, or `expired` |
| `provatia.lti.scores.pending`, `provatia.lti.scores.pending.oldest_age` | The scores that wait, and the seconds since the oldest one's result changed. Every instance reports the same values, read every 5 seconds |
| `provatia.db.client.connection.utilization` | The share of an instance's 10 connections in use, from 0 to 1, with the attribute `db.client.connection.pool.name` `main` |
| `provatia.kernel.requests` | Requests to the kernel, by `outcome`: `answered`, `refused`, or `failed` |

### What to watch

Thresholds to begin with, beside that of failed requests, which is the [kernel's](kernel.md#what-to-watch):

| Measure | Rises when | Alarm at, because | Do |
|---|---|---|---|
| `provatia.lti.scores.pending.oldest_age` | A learning platform takes no scores, or the kernel gives no results, as while a tenant is suspended | Above 1 hour. Six tries have failed by then, and 7 days after the first failure the score is deleted | Read the log, which names the learning platform and the answer ([Scores](#scores)) |
| `provatia.lti.score.publications` with the outcome `refused` or `expired` | A score is deleted, and the gradebook will not have it | Any, since nothing sends it again but a later revision | Find the attempt in the log, and enter its score in the gradebook by hand |
| `provatia.lti.launches` with an outcome other than `accepted` | A learning platform changed its keys, its deployment, or its clock, or somebody forges launches | More than those `accepted` over 15 minutes. A reload or a slow login refuses single ones | The outcome names the check that failed: compare the [registration](#learning-platforms) with the learning platform's settings |
| `provatia.kernel.requests` with the `outcome` `failed` | The kernel does not answer, and learners cannot start | An increase in each of 2 minutes. The next try mends a single one | Look at the kernel's [health](kernel.md#health) and the network to it |
| `provatia.db.client.connection.utilization` of an instance | Its requests hold every connection: the database is slow, or the instance has too much to do | Above 0.9 for 1 minute. At 1 a request waits for a connection, and is refused after 10 seconds | Look at the load of the database server. While it has room, run another instance |

## Limits

| Limit | Value |
|---|---|
| A request to the kernel or a learning platform | 10 seconds to connect and 30 in all, beyond the 55 a read of the event log waits |
| A connection to the database, a lock, a statement | 10, 10, and 30 seconds; then the request fails and may be repeated |
| A request, a follower, or a publication that holds a connection and hears nothing, the database server gone without closing it | 50 seconds, more than a lock and a statement may take; then the request is answered with 503 and the page that says to try again, the follower begins anew, and the score is tried again when its claim ends |
| Connections an instance holds to the database | 10, each for a statement or a short transaction |
| A request's head; its body | 30 seconds; 64 KiB, past which it is refused with 413 |
| A login; a deep linking session | 10 minutes; 1 hour |
| The header of an ID token, encoded | 2 KiB, past which the launch is refused before the header is read |
| A learning platform's key set | 64 KiB; kept for its `max-age`, from 30 seconds to a day, or 10 minutes without one; fetched at most every 30 seconds |
| An answer of the postMessage storage | 2 seconds |

### Growth

| Work | Statements | Requests |
|---|---|---|
| A login | Constant. One counts the logins that wait for the learning platform, at most 100,000 entries of an index, so that a flood fills no table: they take at most 60 MB, with the name of a storage frame of 255 bytes each | None |
| A launch | Constant | The learner's attempts in the delivery, 100 a page, and one more |
| A read of up to 100 events | Constant | 1; while a launch is under way, or for an hour after one was cut off, 1 for each attempt not recorded, and the attempts of each learner found |
| A score | Constant | The result and the score, and for each delivery 2 more |
| A learning platform with nothing to do | 5 each 55 seconds, on each instance, since each tenant has a log of its own | 1 waiting read |
| A learning platform that does not answer | Constant for each wait, of which the first marks every score that waits | Those of one score for each wait |
| A round of publication | Constant, but for the statement after it that reads when the next score may be tried: it reads every score of the learning platform that waits, 129 buffers for 10,000, since an index of that time would be written again at each claim | None |
| The gauges | 1 each 5 seconds, which reads the scores that wait | None |

## Sources

| Document | For |
|---|---|
| [LTI 1.3 Core](https://www.imsglobal.org/spec/lti/v1p3) | Messages, roles, deployments |
| [1EdTech Security Framework 1.0](https://www.imsglobal.org/spec/security/v1p0/) | The login, ID tokens, key sets, client assertions |
| [LTI Deep Linking 2.0](https://www.imsglobal.org/spec/lti-dl/v2p0) | The picker's request and response |
| [LTI Assignment and Grade Services 2.0](https://www.imsglobal.org/spec/lti-ags/v2p0) | Line items and scores |
| [LTI OIDC Login with LTI Client Side postMessages](https://www.imsglobal.org/spec/lti-cs-oidc/v0p1), [LTI postMessage Storage](https://www.imsglobal.org/spec/lti-pm-s/v0p1), drafts | The state kept in a frame |
| [Fetch Standard](https://fetch.spec.whatwg.org/) | The `Origin` header |
| [RFC 9110](https://www.rfc-editor.org/rfc/rfc9110#section-12.5.4), section 12.5.4; [BCP 47](https://www.rfc-editor.org/info/bcp47) | `Accept-Language`; language tags |
| [RFC 6749](https://www.rfc-editor.org/rfc/rfc6749), [RFC 7638](https://www.rfc-editor.org/rfc/rfc7638) | Access tokens; the identifiers of keys |
