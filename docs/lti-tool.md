# LTI tool

How `provatia-lti-tool` offers the kernel's deliveries to learning platforms over LTI 1.3 and returns the scores, how a learning platform is registered with it, and how it behaves when one fails. [Installing](installing.md) and [Operating](operating.md) say how it is run, and `specs/lti/` states what it promises.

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

It does not use the Names and Role Provisioning Services 2.0, by which a tool reads the members of a course: it knows a learner from their first launch on, and a teacher sees who has completed no attempt in the gradebook of the learning platform, where they have no score. The [certification guide of LTI Advantage](https://www.imsglobal.org/spec/lti/v1p3/cert/) asks a tool for "either one or two services" to be LTI Advantage Certified (section 2.1), with the reason for one left out (section 4.2.2), and for "all three services" to be LTI Advantage Complete (section 2.2).

## Endpoints

| Endpoint | Serves |
|---|---|
| `/login`, `/launch` | The login initiation; every launch and deep linking request |
| `/launch/<choice>` | What a learner who has completed an attempt chooses |
| `/deep-linking/<session>` | The picker, and the choice made in it |
| `/configuration`, `/jwks` | The values a learning platform registers the tool with, and the tool's key set |
| `/player/`, `/pages.css`, `/submit.js`, `/platform-storage.js`, `/session-end.js` | The player bundle, and the files of the tool's own pages |
| `/health/live`, `/health/ready` | Its [health](operating.md#health) |

## Learning platforms

Once the installation [has the tool](installing.md#the-lti-tool), its operator registers each learning platform:

```sh
installation/installation.sh compose run --rm --no-deps --no-TTY lti-tool platform register \
  --issuer https://platform.example --client-id provatia-tool --deployment-id deployment-1 \
  --key-set-url https://platform.example/jwks \
  --authorization-url https://platform.example/authorize --token-url https://platform.example/token < credential.txt
```

A registration binds a learning platform to one tenant of the kernel by an API credential, with the scopes `content:read`, `deliveries:read`, `deliveries:write`, `attempts:read`, `attempts:write`, `events:read`, and `results:read`. The command reads the credential from the first line of standard input, so that it enters neither the shell's history nor the process list, and asks the kernel for it: a credential that lacks one of these scopes is refused, with each it lacks named, and so is one with any other, which is another client's. The tool sends it with each request, and stores it sealed under `PROVATIA_LTI_SECRET_KEY` for that registration and tenant alone.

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

A command on one registration names it by `--issuer`, and by `--client-id` when the issuer has several.

| Command | Effect |
|---|---|
| `platform list` | Prints each registration as a JSON object on a line: the number by which the log names it, `registration`, the values above, its `tenant`, and its `deployments`, each with the number of `links` bound in it. It prints nothing of the API credential |
| `platform export` | Prints the links and attempts of the registration, with the learner of each attempt ([Taking data out](#taking-data-out)) |
| `platform update` | Replaces each value given and keeps the others. A deployment left out goes with its links, and the command prints how many; `platform list` says before which there are. `--api-credential` reads a new credential, issued with `--even-if-another-starts-attempts` while the old one is valid, and checks its scopes as `register` does. It must be of the same tenant, since the links, the attempts, and the position in the event log are. It applies to the next launch, and within about a minute and a half to the scores |
| `platform remove` | Deletes everything the tool stores of the learning platform, so [take out](#a-learning-platform-that-leaves) first what its owner is to have; scores that wait are never published. The kernel keeps its content, deliveries, attempts, and results until `provatia-kernel tenant delete`, and the credential until then or `provatia-kernel credential revoke` |

### An organisation that has the assessment platform too

The tool shows teachers every test and open delivery of its tenant, and starts an attempt for each learner they send, with no access code and no invigilator. So the tests of courses stand in a tenant of their own, beside the one that holds the examinations. The operator creates it, with a credential for the tool and one to store tests with:

```sh
courses=$(installation/installation.sh compose run --rm --no-deps kernel tenant create --name "Example School, courses")
installation/installation.sh compose run --rm --no-deps kernel credential issue --tenant "$courses" \
  --scope content:read --scope deliveries:read --scope deliveries:write --scope attempts:read \
  --scope attempts:write --scope events:read --scope results:read > credential.txt
installation/installation.sh compose run --rm --no-deps kernel credential issue --tenant "$courses" \
  --scope content:read --scope content:write --scope deliveries:read --scope deliveries:write > courses.txt
```

Then, for each test that courses are to have:

1. An author downloads it in the staff interface, by **More** › **Export**. The file holds the right answers: hand it over as an answer key is.
2. The operator stores it, and the picker shows it from then on:

   ```sh
   curl --fail-with-body "https://kernel.example.org/v1/packages" --header "Authorization: Bearer $(cat courses.txt)" \
     --header "Content-Type: application/zip" --data-binary @test.zip
   ```

3. After a correction, both do the same again, the operator with `?new_versions=true` behind the address, which stores a next version of the test and of each of its questions, for whoever chooses the test from then on. `GET /v1/deliveries?test=<test>` lists the deliveries made before: one `POST /v1/deliveries/<delivery>/rescoring` for each, with that version of the test, brings the new scores to the gradebooks.

### Moodle

| Field of "Configure a tool manually" ([Manual registration](https://docs.moodle.org/501/en/Publish_as_LTI_tool#Manual_registration)) | Value |
|---|---|
| LTI version, public key type | LTI 1.3, keyset URL |
| Tool URL, redirection URIs, content selection URL | `https://lti.example/launch` |
| Initiate login URL, public keyset ("Public keyset URL" in later versions) | `https://lti.example/login`, `https://lti.example/jwks`, which [Moodle fetches](#in-a-private-network) |
| Tool configuration usage | Show in activity chooser and as a preconfigured tool, by which a teacher finds it among the activities |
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
| OpenID connect initiation URL, public JWK URL | `https://lti.example/login`, `https://lti.example/jwks`, which [Canvas fetches](#in-a-private-network) |
| LTI Advantage services | "Can create and update submission results for assignments associated with the tool", the scope `https://purl.imsglobal.org/spec/lti-ags/scope/score` |
| Placements | Assignment Selection with `LtiDeepLinkingRequest`, so that the tool's line item sets the assignment's maximum ([Deep Linking](https://developerdocs.instructure.com/services/canvas/external-tools/lti/file.content_item)). Take away Account Navigation and Link Selection, with which the form begins: they open the tool without an assessment |

Each attempt is a submission in Canvas. An assignment that limits them allows at least as many as the link's attempt limit: the score of an attempt beyond is refused with 422, and deleted ([source](https://github.com/instructure/canvas-lms/blob/master/app/controllers/lti/ims/scores_controller.rb)).

Each environment has an issuer and an authorisation endpoint of its own ([LTI Launch Overview](https://developerdocs.instructure.com/services/canvas/external-tools/lti/file.lti_launch_overview)) and a key set of its own ([LTI 1.3 Configuration](https://developerdocs.instructure.com/services/canvas/external-tools/lti/file.lti_dev_key_config)), and so a registration; the token URL is `/login/oauth2/token` of the institution's own domain ([OAuth2 Endpoints](https://developerdocs.instructure.com/services/canvas/oauth2/file.oauth_endpoints)):

| Environment | `--issuer` | `--authorization-url` | `--key-set-url` |
|---|---|---|---|
| Production | `https://canvas.instructure.com` | `https://sso.canvaslms.com/api/lti/authorize_redirect` | `https://sso.canvaslms.com/api/lti/security/jwks` |
| Beta | `https://canvas.beta.instructure.com` | `https://sso.beta.canvaslms.com/api/lti/authorize_redirect` | `https://sso.beta.canvaslms.com/api/lti/security/jwks` |
| Test | `https://canvas.test.instructure.com` | `https://sso.test.canvaslms.com/api/lti/authorize_redirect` | `https://sso.test.canvaslms.com/api/lti/security/jwks` |
| On servers of the institution | `https://canvas.instructure.com`, or the `lti_iss` of its `config/security.yml` | `https://canvas.example/api/lti/authorize_redirect` | `https://canvas.example/api/lti/security/jwks` |

The placement and its line item, the issuers with their URLs, and the token URL are checked against the former pages of Canvas's reference ([content items](https://canvas.instructure.com/doc/api/file.content_item.html), [launches](https://canvas.instructure.com/doc/api/file.lti_launch_overview.html), [configuration](https://canvas.instructure.com/doc/api/file.lti_dev_key_config.html), [endpoints](https://canvas.instructure.com/doc/api/file.oauth_endpoints.html)), which name the pages linked above as their successors.

### In a private network

The learning platform's server itself fetches the tool's key set, to check each choice made in the picker and each request for the access token that sending a score takes. Moodle and Canvas fetch nothing from an address of a private network, so that a teacher's choice ends in an error, of which the tool's log holds nothing. The learning platform's administrator takes the range that holds the tool's address, `10.0.0.0/8`, `172.16.0.0/12`, or `192.168.0.0/16`, out of its list:

| Learning platform | What the teacher reads until then | Its list |
|---|---|---|
| Moodle ([source](https://github.com/moodle/moodle/blob/MOODLE_501_STABLE/public/admin/settings/security.php)) | `jwks_helper::fix_jwks_alg(): Argument #1 ($jwks) must be of type array, null given` | "cURL blocked hosts list", at Site administration › Security › HTTP security |
| Canvas on servers of the institution ([source](https://github.com/instructure/canvas-lms/blob/master/gems/canvas_http/lib/canvas_http.rb)) | `Fetching JWK from public_jwk_url failed` | Set by a file in `config/initializers/`, `CanvasHttp.blocked_ip_ranges -= ["10.0.0.0/8"]`, once Canvas is started again |

The other machines of the range are then open to what users have the learning platform fetch: put those that matter back into the list, each by its address. This prints each time the key set was fetched:

```sh
installation/installation.sh compose logs lti-tool | grep '"route":"/jwks"'
```

## Resource links

A launch leads to the delivery its resource link is bound to, by deep linking or by the command, whichever is later. The picker and every other page call a delivery an assessment, the word a teacher knows:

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
- A learner is shown the correct responses only of questions whose `show-solution` the test sets to true: QTI has it false where a test says nothing.
- A delivery of a test with adaptive sections needs the credentials of its CAT engine, so it is created through the [kernel's API](kernel-api/adaptive-tests.md) and then chosen in the picker.
- A test with an outcome that a person scores, as an essay's, stands in the picker with no choice, since nobody can mark it there. Who marks through the [kernel's API](kernel-api/scoring.md) creates its delivery there too, which can then be chosen in the picker.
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
  tool->>kernel: the learner's attempts, and a token for the open one, or a start of the first
  tool->>tool: record the attempt in the launch's place
  tool-->>browser: the player, with the candidate session token
  browser->>kernel: the candidate's requests
```

| The launch is of | It shows |
|---|---|
| A learner with an open attempt | That attempt, where they left it |
| A learner who has completed none | A new attempt. The kernel keeps one open attempt for a candidate in a delivery, so two launches at once start one |
| A learner who has completed one, and may complete another | How many they have completed and may still, what another does to their score in the gradebook, and the choice between another and the answers of the latest, where the delivery's review policy shows them |
| A learner who has completed as many as the link allows, or one of a closed delivery | The latest completed attempt, for review; or, where the review policy is `none`, how many they have completed, and that none is left or the assessment is closed |
| A learner without a subject claim | That an anonymous launch cannot take the assessment |
| Anyone else, such as an instructor | The delivery's title and review policy, and the link's attempt limit |

A launch after a completed attempt asks first, since an attempt started by a look at a finished quiz would run out empty, and its score replace the one the learner earned. A learner has 10 minutes to choose, and one choice starts one attempt, however often it is sent. Its page posts to an address that holds a secret and that no `GET` answers, so the history of a shared computer opens nobody's answers.

Attempts are counted in the delivery, through whichever link they were launched. The kernel knows the learner by the SHA-256 digest of the issuer and the subject claim, which holds neither.

**Where the state is kept.** A cookie holds it, over HTTPS named with `__Host-`, so that no other host of the domain can set it, and `SameSite=None; Secure; Partitioned`. A browser may refuse a framed tool's cookies, so a learning platform that names a frame in `lti_storage_target`, as Canvas does, keeps the state in that frame's postMessage storage as well. A launch without the cookie then shows a page of the tool that reads the state back and posts the launch a second time, which the tool takes from its own origin alone: a browser sends `Origin` with every `POST`, and no page can set it. The tool keeps the frame's name with the login, and refuses a name of more than 255 bytes.

**Language.** A page, the player and the picker included, is in the first of these that is English or Indonesian, and else in English: the language that the launch names in `locale` of its launch presentation claim, and the one the browser prefers in `Accept-Language`. Before the ID token is validated, the browser's alone is known. `src/pages/strings.rs` of the tool holds what the pages say.

| A launch is refused with | When |
|---|---|
| 400 | The login names no client identifier, and the issuer has several registrations; or a deep linking request accepts no resource link |
| 400, or 422 when posted | The parameters of a login or a launch cannot be read, such as the name of a storage frame of more than 255 bytes; or, with 400 always, anything of the request holds the character U+0000. The answer is plain text |
| 401 | The browser does not hold the state, no login waits for it, or the ID token is not valid. The page says no more; the log says why |
| 403 | The learning platform is not registered, the learner is anonymous, or a learner opens the picker |
| 404 | The link is bound to no delivery, names a choice of the picker that the tool does not hold, or leads to a delivery that the kernel does not hold; or a learner chose more than 10 minutes after the launch |
| 409 | The launch would start an attempt in a delivery that is closed, or of a test whose every part is one that candidates choose, which no launch does |
| 500 | The tool failed otherwise. The log says why |
| 502 | The learning platform's key set, or the kernel, cannot be reached, or the kernel stays overloaded for 30 s, and launching again may succeed; or the kernel refuses the registration's API credential, or its tenant is suspended, and the page says to tell the administrator |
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
  tool->>database: in one transaction: record those attempts, delete the attempts erased or deleted with their delivery,<br/>add or replace the score waiting for each line item and user, move the position
  loop each score that waits, one at a time until the platform answers one, and then 8 at once
    tool->>database: claim it for 7 minutes
    tool->>kernel: the result, and once for each version of a test that scores, its maximum
    tool->>database: record the score's timestamp
    tool->>platform: the score, with an access token kept until a minute before it expires
    tool->>database: delete it, or hold it back
  end
```

- A score is published when a result is created, becomes final, or is revised, for each line item that a launch of the attempt gave with the score scope: `SCORE`, or 0 when it is negative, of the maximum that the version of the test which scored it declares, as `FullyGraded` or, while a mark is awaited, `PendingManual`: again so once a rescoring lets a mark go, with the points of the other questions, until another is given. A test without a maximum above 0 has none; where a correction leaves it without, a score without points empties the column.
- Each score names when the attempt was completed, as `submission.submittedAt` (section 3.4.10.2). By it Canvas knows a mark given after the due date, and a corrected score, for scores of the same submission: without it, each would be a further one, made as it arrives ([Create a Score](https://canvas.instructure.com/doc/api/score.html)).
- Of two instances that read the same events, one moves the position. A score sent by an instance that stopped before deleting it is sent again once the claim ends, with a `timestamp` 1 s later, since Assignment and Grade Services, section 3.4.9, requires the timestamps of a line item and user to increase, and Moodle compares them in whole seconds.
- The result of an attempt may be read before the launch that started it has recorded it, or the launch may never do so, as when the tool stops. The launch is stored before the kernel is asked for an attempt, so the read that finds a result of an attempt not recorded asks the kernel for its candidate, and records it as the launch would. A launch cut off is settled an hour after it began, longer than any can run: the tool asks the kernel once for the learner's attempts in the delivery, records those not recorded, adds the scores of their results that were not added, and deletes the launch.
- A test placed twice, or an activity deleted and added again with the same delivery, shows a learner the same attempt. Its score reaches the new column of the gradebook once the learner has launched the new link, within about a minute, and a mark corrected later reaches every column. A column whose learner has not launched its link stays empty.
- Of a learner's attempts through one link, the gradebook holds the score of the one started last that has a result, as a score sent replaces the one before. A rescoring that changes an earlier attempt sends nothing for it.
- Each line item of an attempt keeps the last revision whose score was added, so that launching links in turn sends nothing again. A launch that gives a line item to an attempt it did not start itself asks the kernel for the result, whose event may have been read before.
- Two registrations of one tenant share a learner's attempts, and a launch through one takes over an attempt of the other, with the line item it names. Removing one leaves the other each attempt that it publishes a score of.
- An access token is asked for the deployment of the attempt's last launch with the line item, which the client assertion names, since a learning platform may require it (LTI Core 1.3, section 6.2.1).
- The tool keeps the subject claim of an attempt until the kernel erases its candidate or deletes its delivery, or the registration is removed, that of a launch without an attempt for about an hour, and no name or address.

| Failure | Then | Logged as |
|---|---|---|
| The kernel has no result of the attempt; the score service answers 4xx, but for 401, 403, 408, and 429 | The score is deleted | `warning` |
| The score service answers with a redirect, which the tool does not follow, or 401, 403, 408, 429, or 5xx; the kernel answers with an error but 401 and 403 | The score waits 1 minute, then twice as long each time, up to an hour | `warning` |
| The token endpoint answers 4xx, but for 408 and 429 | Every score of the deployment waits together, as long as one would. Then one is tried, another than the last | `warning` |
| No answer from either; no access token for another reason; the assertion is not signed; the kernel answers 401 or 403 | Every score of the learning platform waits so | `warning` |
| 7 days of any of these | The score is deleted | `warning`, as not published |
| The kernel answers `tenant_suspended`, as while the operator has [suspended the tenant](kernel.md#suspending-a-tenant) | Every score waits, however long, and is published within 5 minutes of the reinstatement. None counts as failed, and what failed before is forgotten. Meanwhile the tool asks again after 5 s, then twice as long, up to a minute | `info`, once |
| The kernel has [deleted](kernel-api/events.md#how-long-events-are-kept) the events after the stored position, as after 90 days without a read | The tool asks for the result of each attempt it holds, and of those of launches cut off, 8 at once, publishes those revised since their score was last sent, deletes the attempts the kernel holds no more, and goes on from the log's end | `warning` |
| The event log or the database cannot be read | The follower reads again after 5 s, then twice as long, up to a minute | `error` |

## Taking data out

`platform export` prints each link and each attempt of a registration as a JSON object on a line:

```sh
umask 077
installation/installation.sh compose run --rm --no-deps --no-TTY lti-tool platform export \
  --issuer https://platform.example --client-id provatia-tool > lti.jsonl
```

```json
{ "deployment_id": "deployment-1", "resource_link_id": "link-1", "delivery": "dlv_01m92q79rwft48nwwxbdjt2j29", "attempt_limit": 1, "bound_at": "2026-12-07T09:00:00Z" }
{ "attempt": "att_01m92qk88xekcvsskd1yrmwf1d", "candidate": "<64 hexadecimal digits>", "subject": "1734", "created_at": "2026-12-07T10:00:00Z", "line_items": ["https://platform.example/lineitems/7"] }
```

**The file is personal data.** The `subject` of an attempt is its learner's subject claim, and the `candidate` is the same learner in the kernel. Keep the file where nobody else reads it, and delete it once it has served. No log record holds a subject claim.

| Learning platform | The person of a subject claim | The subject claim of a person |
|---|---|---|
| Moodle ([source](https://github.com/moodle/moodle/blob/MOODLE_501_STABLE/public/mod/lti/locallib.php)) | The profile at `/user/profile.php?id=<subject>` | The `id` in the address of the profile |
| Canvas ([Object IDs](https://developerdocs.instructure.com/services/canvas/basics/file.object_ids)) | `GET /api/v1/users/lti_1_3_id:<subject>` | `lti_1_3_id` of `GET /api/v1/accounts/self/users?user_ids[]=<user>&include[]=lti_1_3_id` ([List users in account](https://developerdocs.instructure.com/services/canvas/resources/users#method.users.api_index)) |

The tests that instructors chose in the picker and no one has launched are left out.

### The learner of a refused score

A score that the learning platform refuses, or does not take for 7 days, is entered in the gradebook by hand:

1. The log says which `attempt` it is of, and of which `registration`:

   ```sh
   installation/installation.sh compose logs --no-log-prefix lti-tool | grep -E 'a score is (refused and )?not published'
   ```

2. `platform list` gives the `issuer`, `client_id`, and `tenant` of that `registration`. Its export gives the `subject` of the attempt, and the `line_items`, which are the columns of the gradebook:

   ```sh
   jq --arg attempt "$attempt" 'select(.attempt == $attempt)' lti.jsonl
   ```

3. The kernel gives the score to a credential of the `tenant`. It is `SCORE`, or 0 when that is negative, out of the maximum that the test declares:

   ```sh
   installation/installation.sh compose run --rm --no-deps kernel credential issue --tenant "$tenant" \
     --scope results:read --expires-at "$(date -u +%Y-%m-%dT23:59:59Z)" > results.txt
   curl --fail-with-body "https://kernel.example.org/v1/attempts/$attempt/result" \
     --header "Authorization: Bearer $(cat results.txt)" | jq .test_outcomes.SCORE
   ```

### Erasing a learner

The kernel erases a candidate, and the tool then deletes the learner's attempts by itself, within a minute. Every attempt of a `subject` has the same `candidate`:

```sh
candidate=$(jq --raw-output --arg subject "$subject" 'select(.subject == $subject) | .candidate' lti.jsonl | sort -u)
installation/installation.sh compose run --rm --no-deps kernel credential issue --tenant "$tenant" \
  --scope attempts:write --even-if-another-starts-attempts --expires-at "$(date -u +%Y-%m-%dT23:59:59Z)" > erasure.txt
curl --fail-with-body "https://kernel.example.org/v1/erasures" --header "Authorization: Bearer $(cat erasure.txt)" \
  --json "{\"candidate\": \"$candidate\"}"
```

The kernel's data is gone once its [event](kernel-api/events.md#event-types) `candidate.removed` says so. Keep the `candidate` as long as there is a backup from before, which [brings the learner back](operating.md#what-was-ended-since-a-backup).

### A learning platform that leaves

Its owner is given the export, the results with the files that learners uploaded, and the tests as QTI packages. A credential of the `tenant` with `--scope results:read --scope content:read`, issued [as that for one result](#the-learner-of-a-refused-score) and kept in `leaving.txt`, reads them. An attempt still open has no result:

```sh
of_kernel() {
  curl --fail --silent --show-error --header "Authorization: Bearer $(cat leaving.txt)" "https://kernel.example.org$@"
}
mkdir results tests
for attempt in $(jq --raw-output '.attempt // empty' lti.jsonl); do
  of_kernel "/v1/attempts/$attempt/result" --output "results/$attempt.json" || echo "$attempt has no result here"
done
for file in $(jq --raw-output '.items[].responses | .. | .file? // empty | .id' results/*.json); do
  of_kernel "/v1/files/$file" --output "results/$file"
done
cursor=
while [ "$cursor" != null ]; do
  page=$(of_kernel "/v1/content?kind=test&limit=100${cursor:+&cursor=$cursor}") || break
  jq --raw-output '.data[] | "\(.id) \(.version)"' <<<"$page" | while read -r test version; do
    of_kernel /v1/exports --json "{\"test\": \"$test\", \"test_version\": $version}" --output "tests/$test-$version.zip"
  done
  cursor=$(jq --raw-output '.next_cursor' <<<"$page")
done
```

Then `platform remove` deletes what the tool holds, and [`tenant delete`](kernel.md#deleting-a-tenant) what the kernel does, where no other client uses the tenant.

A learner who asks what is held about them is given the export, the results, and the files of the lines with their `subject`.

## Registration isolation

Every row of a learning platform's data carries its registration, and every transaction takes one of two roles, so that a statement that forgets its registration reads nothing of another:

| Role | Reads and writes |
|---|---|
| `provatia_lti_registration` | The rows of the registration that the setting `provatia_lti.registration` names, which row-level security compares, and the attempts of its tenant with their line items, since two registrations of one tenant share a learner's attempts; without the setting, none |
| `provatia_lti_directory` | What is looked up before a registration is known: a registration by its issuer, without its endpoints or API credential, and the list of them, to which it adds a new one; a login by its state, a deep linking session and a learner's choice by their identifiers, each of the three to delete once it has expired, the signing keys, the identifier of the key they are sealed under, and the count of the scores waiting |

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

## Limits

| Limit | Value |
|---|---|
| A request to the kernel or a learning platform | 10 seconds to connect and 30 in all, beyond the 55 a read of the event log waits; one to the kernel a minute with its repeats |
| A connection to the database, a lock, a statement | 10, 10, and 30 seconds; then the request fails and may be repeated. Under more load than an instance serves the first is shorter, [as at the kernel](kernel.md#limits). The statement that removes a registration has no limit, and takes 15 seconds at 1,000,000 attempts |
| A request, a follower, or a publication that holds a connection and hears nothing, the database server gone without closing it | 50 seconds, more than a lock and a statement may take; then the request is answered with 503 and the page that says to try again, the follower begins anew, and the score is tried again when its claim ends |
| A request's head; its body | 30 seconds; 64 KiB, past which it is refused with 413 |
| A login; a deep linking session | 10 minutes; 1 hour |
| The header of an ID token, encoded | 2 KiB, past which the launch is refused before the header is read |
| A learning platform's key set | 64 KiB; kept for its `max-age`, from 30 seconds to a day, or 10 minutes without one; fetched at most every 30 seconds |
| An answer of the postMessage storage | 2 seconds |

### Growth

| Work | Statements | Requests |
|---|---|---|
| A login | Constant. One counts the logins that wait for the learning platform, at most 100,000 entries of an index, so that a flood fills no table: they take at most 60 MB, with the name of a storage frame of 255 bytes each | None |
| A launch | Constant, however many deployments the registration has: the one of the launch is looked up by its key | The learner's attempts in the delivery, 100 a page, and at most 4 more |
| A read of up to 100 events | Constant | 1; while a launch is under way, or for an hour after one was cut off, 1 for each attempt not recorded, and the attempts of each learner found |
| A score | Constant | The result and the score, and for each delivery 2 more |
| A learning platform with nothing to do | 5 each 55 seconds, on each instance, since each tenant has a log of its own | 1 waiting read |
| A learning platform that does not answer | Constant for each wait, of which the first marks every score that waits | Those of one score for each wait |
| A round of publication | Constant, but for the statement after it that reads when the next score may be tried: it reads every score of the learning platform that waits, 129 buffers for 10,000, since an index of that time would be written again at each claim | None |
| An export | 1 for each 1,000 links, and 1 for each 1,000 attempts, whose identifiers it holds | None |
| The gauges, where a collector is set | 1 each 5 seconds, which reads the scores that wait | None |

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
