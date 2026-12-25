# Operating

How to keep an [installed](installing.md) Provatia running: its commands and customers, what to watch, backups and upgrades, the keys, and what to do when a machine is lost.

## Commands

A command of a service is given to its image, with `installation`, the passwords, and the keys of [On one machine](installing.md#on-one-machine):

```sh
installation run --rm --no-deps kernel tenant list
```

| Exit status | Means |
|---|---|
| 0 | It is done |
| 2 | It is refused for the configuration, for what it was given, or for what it found, such as an identifier the service does not have. Nothing has changed, and the same command is refused again |
| 1 | It failed otherwise, as at a database that does not answer |

A command that takes a secret reads it from the first line of standard input, where it enters neither the shell's history nor the process list. What a command lists or reads it prints as JSON, an object on a line for each.

Every service has these:

| Command | Does |
|---|---|
| `serve` | Serves until `SIGINT` or `SIGTERM`, and does the work that no request triggers. It stops before it serves when its database cannot be reached |
| `migrate` | Applies the migrations that the database lacks. Given again, it changes nothing |
| `replace-key` | [Seals every secret under the new key](#replacing-a-key), and prints how many |
| `openapi`, of the kernel and the assessment platform | Prints the OpenAPI description of the HTTP API |
| `--version` | Prints the version of the release |

All but the last two and `migrate` refuse a database that does not fit the release, naming the migration:

| The database | Do |
|---|---|
| Lacks a migration | Run the service's `migrate` |
| Holds a migration of a later release that does not declare the kernel compatible | Install that release |
| Holds a migration as it stood before an edit | Restore the migration, or, in development, create the database anew |

### Of the kernel

Each can be repeated. But for `tenant delete`, which has no endpoint, they act as the [operator endpoints](kernel-api/operator.md) of the same names, without the operator credential.

| Command | Does |
|---|---|
| `tenant create --name <name> [--database <database>]` | Creates a tenant on a configured database, `main` by default, and prints its identifier |
| `tenant list`, `tenant get --tenant <tenant>` | Prints each tenant, or one |
| `tenant suspend --tenant <tenant>`, `tenant reinstate --tenant <tenant>` | Suspends a tenant, whose requests every instance then refuses within 5 seconds, or ends its suspension, and prints it |
| `tenant usage --tenant <tenant> --month <month>` | Prints how many attempts of a tenant started in a month, such as `2026-11`, and how many bytes it stores now ([Reading the use of a tenant](kernel-api/operator.md#reading-the-use-of-a-tenant)) |
| `tenant delete --tenant <tenant> [--even-if-open]` | [Deletes a tenant](kernel.md#deleting-a-tenant) with everything the kernel holds of it, and logs how much |
| `credential issue --tenant <tenant> --scope <scope>... [--expires-at <time>] [--even-if-another-starts-attempts]` | Issues an API credential, and prints its secret, which is shown only then. A second one with `attempts:write` is [refused](kernel-api/operator.md#issuing-an-api-credential), unless the last option says that it replaces the first |
| `credential list --tenant <tenant>`, `credential get --tenant <tenant> --credential <credential>` | Prints each API credential, or one, without its secret |
| `credential revoke --tenant <tenant> --credential <credential>` | Revokes an API credential, and prints it |

### Of the assessment platform

| Command | Does |
|---|---|
| `organization create --name <name>` | Creates an [organisation](#organisations) bound to the tenant of the API credential given, and prints its identifier |
| `organization list` | Prints each organisation: its identifier, name, tenant, and `created_at` |
| `organization rename --organization <organization> --name <name>` | Gives the organisation another name, which candidates read once their access code is accepted, and score reports issued from then on hold; those issued keep the name they were issued with |
| `organization replace-credential --organization <organization>` | Replaces the organisation's API credential with the one given |
| `organization remove --organization <organization> [--even-if-published]` | [Removes the organisation](#removing-an-organisation) with everything the platform stores of it, and prints its tenant |
| `organization rotate-report-key --organization <organization>` | Stores a new [report key](platform-api/results.md#score-reports) of the organisation, published at once and signing from a minute after, and prints its identifier |
| `organization revoke-report-key --organization <organization> --key <key>` | Signs each issued report the earlier key signed again under the current one, keeping its number, and then removes the key from the key set and erases its private part. It refuses the current key and one newer. Run again after an interruption, it goes on |
| `staff create-administrator --organization <organization> --email-address <address> --display-name <name>` | Creates an administrator, and prints their [invitation link](installing.md#the-first-organisation) |
| `staff reset --email-address <address>` | Resets a staff member's sign-in, and prints their [reset link](#recovering-a-staff-members-sign-in) |
| `replace-lost-key` | [Goes on without the secrets of a lost key](#losing-a-key) |

### Of the LTI tool

| Command | Does |
|---|---|
| `platform register`, `update`, `remove` | [Manages the learning platforms](lti-tool.md#learning-platforms) |
| `link bind` | [Binds a resource link to a delivery](lti-tool.md#resource-links) |
| `key rotate` | [Rotates the signing key](lti-tool.md#signing-keys), and prints the new one's identifier |
| `replace-lost-key` | [Goes on without the secrets of a lost key](#losing-a-key) |

## Organisations

An organisation is bound to one tenant of the kernel, and a tenant to one organisation, through an API credential with the scopes that [its creation](installing.md#the-first-organisation) gives it:

| Command | Refuses, changing nothing | Then |
|---|---|---|
| `create` | A credential the kernel does not return or that lacks a scope, and a tenant that has an organisation, which it names | The credential is stored sealed |
| `replace-credential` | The same, and a credential of another tenant | The next request to the kernel carries the new one, issued with `--even-if-another-starts-attempts`, so the old one may be revoked |
| `remove` | An organisation with a published examination, which it names, unless given `--even-if-published` | Every row of the organisation is gone, its audit trail included; the kernel keeps the tenant's content, deliveries, attempts, and results |

### What an organisation uses

`tenant usage` tells [how many attempts started in a month, and how many bytes are stored](kernel-api/operator.md#reading-the-use-of-a-tenant), of the tenant that `organization list` prints with each organisation. Nothing the platform itself holds is in those bytes, such as the photos of candidates.

### Suspending an organisation

To stop serving an organisation, as one that does not pay or does harm, [suspend its tenant](kernel-api/operator.md#suspending-and-reinstating-a-tenant) in the kernel, and reinstate it to go on. The platform has no suspension of its own:

| Meanwhile | Is |
|---|---|
| A request that needs the kernel | Refused with 403 and `organization_suspended`. Staff read that the service is suspended and to ask who runs the installation, and candidates to ask whoever gave them the access code; no candidate is told why |
| Any other request, such as a sign-in or a list of candidates | Served |
| An open attempt | Kept, and its time goes on: one whose time ends meanwhile is completed. The page holds the answers given meanwhile on the candidate's device, and sends them once the tenant is reinstated; one whose question's time has ended by then is refused |
| Time lost by an open attempt | Given back by an invigilator, who [grants time](platform-api/invigilation.md#granting-time) once the tenant is reinstated |
| [Work no request triggers](platform.md#queued-work), and the [kernel's events](platform.md#following-the-kernel) | Held back, with no failure counted and no lag reported, and carried out within 5 minutes of the reinstatement |

### Removing an organisation

An organisation whose service ends as agreed has its examinations closed by its staff, and [everything it holds taken out](platform-api/data-export.md#an-organisation), before it is removed. Both need the kernel, which refuses them for a suspended tenant, so a suspended organisation is removed without them, or reinstated for them:

1. Leave the tenant suspended, so that no candidate goes on with an attempt nobody would see the result of.
2. Remove the organisation with `--even-if-published`. Its published examinations go with it.
3. Read [what the tenant used](#what-an-organisation-uses) for its last bill, and [delete it](kernel.md#deleting-a-tenant) in the kernel with `--even-if-open`, which deletes the content, deliveries, attempts, and results.

The removal and the deletion stay apart because each has a database of its own, and the platform reaches the kernel through its API alone; this order, which holds for every organisation, leaves nobody signed in to the platform and nothing following the tenant.

### Recovering a staff member's sign-in

An administrator resets the sign-in of a staff member who lost their authenticator or their password ([Staff members](platform-api/staff.md#staff-members)). When no administrator of an organisation can sign in, the operator resets one's:

```sh
installation run --rm --no-deps platform staff reset --email-address rina@example.org
```

A reset removes the password and the two-step verification secret, and ends the staff sessions, the device cookies, and the counts of failed sign-ins, so that the staff member signs in again only through the reset link the command prints, usable once within 24 hours.

## Health

Two endpoints of each service take no credential:

| Endpoint | Answers | An orchestrator |
|---|---|---|
| `GET /health/live` | 200 while the process runs | Restarts an instance that does not answer |
| `GET /health/ready` | 200 when what the service needs answers within 10 seconds, and 503 otherwise, and from a termination signal on. The log then holds `a dependency is not reachable`, with its name in `dependency` | Sends requests only to an instance that answers 200 |

| Service | Needs |
|---|---|
| Kernel | Every database, the object store, and to know which tenants are suspended |
| Assessment platform | Its database. Staff members still sign in while the kernel cannot be reached |
| LTI tool | Its database, and the signing key in it |

## Stopping

`SIGINT` or `SIGTERM` stops an instance of any service, within the 30 seconds Kubernetes grants a pod by default:

```mermaid
flowchart LR
  signal["SIGINT or SIGTERM"] --> unready["Readiness answers 503, and no worker claims a row"]
  unready --> delay["Connections are accepted for 5 s more, while proxies learn of it, and each closes with its answer"]
  delay --> waits["Waiting requests return, and a request that arrives within 1 s on an open connection is answered"]
  waits --> progress["Requests in progress finish, within 20 s, that second included; one still running is dropped, which is logged"]
  progress --> release["Workers release the rows they hold, for another instance to claim"]
  release --> telemetry["The remaining telemetry is exported"]
  telemetry --> exit["The process exits"]
```

Docker ends a container 10 s after its signal unless told otherwise, and with it the requests in progress: `installation/compose.yaml` grants 30 s, and `docker run` does with `--stop-timeout 30`.

## Backup

One command copies the server of PostgreSQL, and with it every database, as of one moment; another copies the object store after it. The services serve meanwhile:

```mermaid
flowchart LR
  databases["Copy the server of PostgreSQL"] --> objects["Copy the object store"]
  objects --> restore["Restore both into an empty installation"]
  restore --> check["End again what was ended since, start the services, and read a result"]
```

```sh
installation exec --no-TTY postgres pg_basebackup --username=postgres --pgdata=- --format=tar \
  --wal-method=fetch --checkpoint=fast --compress=gzip > databases.tar.gz &&
  installation cp kernel:/var/lib/provatia/. - > objects.tar
```

- **One moment**, since each database names what another holds: an entry of the assessment platform names an attempt of the kernel. Dumps taken by `pg_dump` one after another, while candidates start, restore entries whose attempts the kernel does not have, and those candidates cannot go on.
- **The object store second**, because an object is written before the row that names it. The copy then holds every object the databases name, but for those of attempts removed meanwhile.
- A backup needs all that PostgreSQL logged while it ran. `compose.yaml` has it keep the last 2 GB (`wal_keep_size`); a backup during which it logs more fails, saying that a segment "has already been removed". Take it at a quieter hour, or raise the setting.
- **Encrypt both files**: they hold what candidates answered, and who the learners are. Keep [the keys](data-protection.md#keys-and-secrets) elsewhere, since they open only with those of their time, and whoever has both reads every secret too: when somebody has, [replace the keys](#replacing-a-key) and what they sealed.

Both files go into an installation whose volumes are empty, as on a new machine, of the release that was backed up, on a processor of the same architecture, with the passwords and the keys as they were:

```sh
installation run --rm --no-deps --no-TTY postgres tar --extract --gzip --directory=/var/lib/postgresql/data \
  < databases.tar.gz &&
  installation run --rm --no-deps --no-TTY postgres pg_verifybackup /var/lib/postgresql/data &&
  installation up --detach --wait postgres &&
  installation exec --no-TTY postgres psql --username=postgres --set=ON_ERROR_STOP=1 \
    --command='\connect provatia' \
    --command="SELECT setval('events_sequence_seq', last_value + 4294967296) FROM events_sequence_seq" \
    --command='\connect provatia_platform' \
    --command="SELECT setval('events_sequence_seq', last_value + 4294967296) FROM events_sequence_seq" &&
  installation create kernel &&
  installation cp --archive - kernel:/var/lib/provatia < objects.tar
```

- `pg_verifybackup` fails when a file of the copy is missing or damaged.
- `setval` moves the positions of the events on. Clients may have read events that were recorded after the backup and are gone; those recorded from now on follow every position a client stored, so none is missed.
- `cp --archive` keeps the owner of the objects, the user 10001 of the image. An instance reads files of another owner, and stays ready, but answers 500 to every upload.

### What was ended since a backup

It is back after the restoration, so end it again. Keep a record of these acts apart from the backup, since the log names the deleted tenants alone:

| When | End again |
|---|---|
| Before `installation up --detach` | In the kernel, with its [commands](#of-the-kernel): delete, suspend, and revoke each tenant and API credential that was |
| | In the assessment platform: remove the organisations, and revoke the report keys, that were |
| | In its database, as the superuser: `UPDATE organizations SET examination_retention_set_at = now() WHERE examination_retention_set_at IS NOT NULL`. An instance that starts deletes each closed examination whose [retention](platform-api/examinations.md#retention-of-closed-examinations) has passed, by the retention as it was at the backup, though an administrator took it away since; after this, nothing is deleted for 7 days, in which the administrators look at theirs |
| After it | In the assessment platform: erase the candidate records, deactivate the staff members, remove the names of those who left, revoke the platform credentials, and remove the photos |
| | Of other clients of the kernel: have each [erase again](kernel-api/attempts.md#erasing-a-candidate) the candidates it erased |
| | In the LTI tool: remove the registrations that were |

### One database alone

A database restored to an earlier moment than the others, as after an [upgrade](#an-installation-by-compose) that failed, lacks what they name:

| Restored alone | After the restoration |
|---|---|
| That of the assessment platform | The kernel holds attempts that no entry names, which no one can mark, release, or find by a name |
| That of the LTI tool | It reads the events since again: it deletes the attempts erased since, and sends again the scores of the attempts it knows. The score of an attempt first launched since is published only when the learner launches it again before the tool reads its result, or the result is revised after that. Registrations, links, choices in the picker, new credentials, and rotations of the key made since are gone, and are made again. A link whose choice was made since answers 404 until an instructor chooses again, or `link bind` binds it |
| That of the kernel | Entries and links name attempts and deliveries the kernel does not hold: a launch of such a link answers 404, and the score of such an attempt is deleted. Both services miss the kernel's new events unless its positions were moved on, as above |

### Other servers

| Where PostgreSQL is | One moment for every database is |
|---|---|
| [On servers of your own](installing.md#setting-up-the-servers) | A base backup of the server with its archived log, restored to one `recovery_target_time` (PostgreSQL documentation, "25.3.5. Recovering Using a Continuous Archive Backup"), which may be just before a mistake |
| Managed by a provider | A snapshot of the server, or its restoration to a point in time |
| Several servers | Each restored to the same time |

A bucket is copied by its own tools, after the databases. A standby is no backup: it repeats a deletion at once.

## Upgrades

The kernel is upgraded first, since a release [adds to its API and takes nothing from it](releasing.md#compatibility): the assessment platform and the LTI tool of the earlier release go on with a newer kernel, while newer ones may ask for what only the newer kernel has.

Instances of the kernel of two consecutive releases serve the same databases, so attempts stay open:

```mermaid
flowchart LR
  migrate["Run provatia-kernel migrate of the new release, while the old instances serve"] --> start["Start a new instance, and wait until it is ready"]
  start --> stop["Stop an old instance with SIGTERM"]
  stop -- "an old one is left" --> start
  stop -- "none is left" --> done["Every instance runs the new release"]
```

A release whose migrations do not declare the previous one compatible says so ([Migrations](../crates/provatia-kernel/migrations/README.md)): stop every instance, migrate, and start the new ones. So do the two others always. Meanwhile the attempts go on in the kernel; the staff's pages and candidates' entries are away, launches fail, and scores wait.

No command undoes a migration, so [back up](#backup) before `migrate`. When an upgrade fails, start instances of the earlier release again: those of the kernel serve the migrated databases if every new migration declares that release compatible, and otherwise refuse to start; then, and for the two others always, restore the backup.

### An installation by Compose

An installation that [its proxy publishes](installing.md#on-one-machine) is upgraded while attempts are open:

```mermaid
flowchart LR
  kernel["Replace the kernel:<br/>candidates go on"] --> stop["Stop the LTI tool and the platform:<br/>attempts go on; launches, entry,<br/>and the staff's pages are away"] --> start["Migrate both, and start them"]
```

[Back up](#backup) first. Then, from a checkout of the new release, with `installation`, the passwords, and the keys as they were:

```sh
pnpm install
pnpm build
installation build
```

The kernel, for which the host needs the 1,830 MB of a second one:

```sh
old=$(installation ps --quiet kernel)
installation run --rm --no-deps kernel migrate &&
  installation up --detach --no-deps --no-recreate --scale kernel=2 kernel &&
  new=$(installation ps --quiet kernel | grep --invert-match "$old") &&
  installation exec --no-TTY proxy curl --silent --fail --output /dev/null \
    --retry 30 --retry-delay 1 --retry-all-errors "http://${new:0:12}:8080/health/ready" &&
  docker stop "$old" && docker rm "$old"
```

The two others, once that has succeeded:

```sh
installation stop lti-tool platform &&
  installation exec --no-TTY postgres pg_dump --username=postgres --format=custom provatia_lti > provatia_lti.dump &&
  installation exec --no-TTY postgres pg_dump --username=postgres --format=custom provatia_platform \
    > provatia_platform.dump &&
  installation run --rm --no-deps lti-tool migrate &&
  installation run --rm --no-deps platform migrate &&
  installation up --detach &&
  installation exec proxy nginx -s reload
```

| What fails | Meanwhile | Do |
|---|---|---|
| `kernel migrate` | The earlier kernel serves | Mend the cause, and give the commands again |
| The new kernel is not ready within 30 seconds | The earlier kernel serves | Read `docker logs "$new"`, then `docker rm --force "$new"` |
| `pg_dump` | Attempts go on | Give `installation start lti-tool platform`, which starts the earlier two again |
| `lti-tool migrate` or `platform migrate` | Attempts go on | Restore both databases, as below, and give `installation start lti-tool platform` |
| The new LTI tool or platform, once started | Attempts go on | Give `installation stop lti-tool platform`, and restore both databases, as below. Both then lack [what they recorded since](#one-database-alone). Then, in a checkout of the earlier release, give `pnpm install`, `pnpm build`, `installation build lti-tool platform`, and `installation up --detach --no-deps lti-tool platform` |

```sh
for database in provatia_lti provatia_platform; do
  installation exec --no-TTY postgres pg_restore --username=postgres --exit-on-error --clean --create \
    --dbname=postgres < "$database.dump"
done
installation exec --no-TTY postgres psql --username=postgres --dbname=provatia_platform \
  --command="SELECT setval('events_sequence_seq', last_value + 4294967296) FROM events_sequence_seq"
```

- A release that changes the image of PostgreSQL or of the proxy starts it again with the last `up`. Answers given in those seconds wait on the candidates' devices.
- On the [host's network](installing.md#on-one-machine) a second kernel finds its port taken. There, while no examination is held, stop all three services, back up, run the three `migrate`, and give `installation up --detach`.

## Keys

### Replacing a key

A key that too many people have read, or that is due for a change, is replaced without the loss of a secret, while the instances serve:

| Service | The key | Its second |
|---|---|---|
| Kernel | `PROVATIA_CAT_CREDENTIAL_KEY` | `PROVATIA_SECOND_CAT_CREDENTIAL_KEY` |
| Assessment platform | `PROVATIA_PLATFORM_SECRET_KEY` | `PROVATIA_PLATFORM_SECOND_SECRET_KEY` |
| LTI tool | `PROVATIA_LTI_SECRET_KEY` | `PROVATIA_LTI_SECOND_SECRET_KEY` |

Each step waits until the one before has reached every instance of the service:

| Step | The key | Its second | Instances |
|---|---|---|---|
| 1. Start each instance anew | The old key | The new key | Seal under the old, read both |
| 2. Start each instance anew | The new key | The old key | Seal under the new, read both |
| 3. Run `replace-key` of the service | The new key | The old key | Go on serving |
| 4. Start each instance anew, those of the assessment platform after 24 hours | The new key | Unset | Read the new alone |

- A service that may stop for the change begins with step 2.
- `replace-key` seals again 100 secrets a transaction, passes over a row that a request holds, and comes back to it. A running `pg_dump` holds up that of the kernel. It has ended once it prints `left under the second key: 0`. Interrupted, it is run again and goes on.
- Until it has ended, the assessment platform and the LTI tool refuse to start with the new key alone.
- When it prints `no key opens what is left`, a stored secret is damaged: replace it as one of a [lost key](#losing-a-key).
- The 24 hours are those in which a publication repeated with its `Idempotency-Key` is recognised by a digest under the old key.
- Destroy the old key after step 4, but for a copy while a [backup](#backup) from before step 3 is kept.

Whoever has read both the old key and the database knows the secrets themselves, which a new key does not change. Replace them too, by the table that follows, and the signing key with `key rotate`; then revoke the API credentials.

### Losing a key

A secret sealed under a lost key opens under no other. The service goes on without them: stop every instance, set its variable to a new key, record it, and run its `replace-lost-key`; the kernel, which has no such command, is started with the new key. Then replace what was sealed:

| Service | Sealed under the lost key | Until it is replaced | Replaced by |
|---|---|---|---|
| Kernel | A delivery's credentials of its CAT engines | An attempt that needs the next stage of an adaptive section waits for it without end, its time standing still | The client, which ends the attempts that wait, and creates another delivery |
| LTI tool | A registration's API credential | Its launches fail, and its scores wait | The operator, who revokes it, issues another, and gives that with `platform update --api-credential` |
| | The signing keys | Nothing: the command deletes them | The tool, which makes one as it starts |
| Assessment platform | An organisation's API credential | Every request of the organisation to the kernel fails, a candidate's start included | The operator, who revokes it, issues another, and gives that with `organization replace-credential` |
| | A staff member's two-step verification secret | The staff member cannot sign in | The operator, with `staff reset` for one administrator of each organisation, who resets the others |
| | An entry's access code | The code admits no one, and cannot be shown | An invigilator, who [replaces](platform-api/examinations.md#access-codes) it |
| | An organisation's report key | No report of the organisation is issued; those issued still verify, since the key set holds public parts alone | The operator, with `organization rotate-report-key` |
| | A candidate's photo | The record is shown without it | A staff member, who [stores](platform-api/candidates.md#photos) it again |
| | The secret of a start code | The code reads as not released, and no candidate starts with one | A coordinator, whose next [release](platform-api/admission.md#start-codes) draws another |
| | The quit password of a draft taken in Safe Exam Browser | None is needed yet | The next read of it, or of the draft's [configuration](platform-api/examinations.md#safe-exam-browser), draws another, so staff open the configuration on the reference computer again, and list the keys it computes |
| | The quit password of a published examination | It cannot be read, and the browser is left by the quit link alone | Nothing, since the published configuration holds its SHA-256: an invigilator [moves](platform-api/examinations.md#moving-an-entry) the entries to another examination |

Run while the recorded key is at hand, `replace-lost-key` leaves the same secrets unreadable: a key that is not lost is [replaced](#replacing-a-key).

## Losing a machine

[An installation on one machine](installing.md#on-one-machine) is away until that machine is back, or its [backup](#backup) is restored on another. One [on several](installing.md#on-several-machines) goes on, and needs an operator only where the primary, or its last standby, is lost.

### Promoting a standby

```mermaid
flowchart LR
  off["Keep the lost primary off"] --> compare["Ask each standby how much it holds"]
  compare --> promote["Promote the one that holds more"]
  promote --> move["Move the address to it"]
  move --> copy["Later: make the lost machine a standby"]
```

1. Switch the lost primary off, or cut its network. Two primaries would each take answers, and those of one are lost.
2. Ask each standby how much of the log it holds. An answer that waited is on one of the two, so promote the one with the higher position:

   ```sh
   psql --tuples-only --no-align --command="SELECT greatest(pg_last_wal_receive_lsn(), pg_last_wal_replay_lsn())"
   ```

3. Promote it:

   ```sh
   psql --command="SELECT pg_promote()"
   ```

4. Only where nothing waits for a standby, move the positions of the events on, for clients that read events now missing ([Backup](#backup)). Where answers wait nothing is missing, and the command would hang until the other standby follows:

   ```sh
   for database in provatia provatia_platform; do
     psql --dbname="$database" \
       --command="SELECT setval('events_sequence_seq', last_value + 4294967296) FROM events_sequence_seq"
   done
   ```

5. Move the address. The instances connect again by themselves, and the other standby follows the new primary. Until a second one is back, answers wait for that one alone.
6. Where nothing waited, tell the candidates who were answering what [may be lost](installing.md#how-much-is-lost-with-the-primary).

When the lost machine is back, empty its data directory and [make it a standby](installing.md#setting-up-the-servers). The servers are alike, so nothing moves back. Then take a new base backup into the archive, which may lack the last segment of the lost primary.

### When answers wait for a standby

With both standbys gone, saves are refused with 503, and after about 10 seconds readiness fails on every instance. It does so when the primary is gone too, but then this has no answer:

```sh
pg_isready --host="$address"
```

Bring a standby back, or stop the waiting on the primary:

```sh
echo "synchronous_standby_names = ''" >> "$PGDATA/postgresql.conf"
pg_ctl reload
```

- This needs no connection to the database. There may be none left, even for a superuser, since each instance of the kernel gives up the connections whose commits wait, and opens about 30 others a minute.
- The answers that waited are then stored, and 200 candidates all saved again within 15 seconds. Until a standby is back and the line is, the loss of the primary loses answers.
- Never end the waiting with `pg_cancel_backend`: PostgreSQL then reports the commit as done, with a warning alone, and a candidate sees an answer as saved that no standby has.

## Logs and telemetry

Each service writes one JSON object a line on standard output, which `installation logs <service>` shows:

| Member | Of | Holds |
|---|---|---|
| `time`, `level`, `message` | Every record | RFC 3339 in UTC; `info`, `warning`, or `error`; what happened |
| `version`, `address`, `otlp_endpoint` | `listening`, written once an instance starts, and the settings of the service beside them | The version of the release, the address listened on, and the collector |
| `trace_id`, `span_id` | A record written within a span | Its trace and span |
| `method`, `route`, `status`, `duration_milliseconds` | A request | The method is `_OTHER` for one that HTTP does not define. The route is a template, such as `/v1/content/{content}`, or null for a path that is no endpoint |
| `error` | A request dropped before its response, in place of `status` | `aborted` |
| `code` | A refused request | The [code](kernel-api/conventions.md#errors) of its problem |
| `actor` | A request once authenticated | The identifier of its API credential; in the assessment platform, of the staff member, the platform credential, or the entry |
| `tenant`, `attempt` | The same, in the kernel | The tenant, and the attempt of a candidate session token |
| `queue`, `row`, `failures` | A queued row's failure, in the kernel, with its `tenant` | [Queues](kernel.md#queues) |
| `engine`, `call`, `attempt` | A failed call to a CAT engine | The engine's URL, the call, and the attempt that waits |
| `dependency` | What readiness finds not reachable | `database <name>`, `object store`, `tenant directory`, or `signing key` |

No record, metric, or trace holds a request's path, a secret, a token, a candidate's name or identifier, responses, comments, files, or PNP document, or content.

These the assessment platform alone writes:

| Record | Means |
|---|---|
| `the kernel's events after those applied are deleted; its resources are read again` | The platform had not followed the kernel for 90 days ([Following the kernel](platform.md#following-the-kernel)) |
| `following the kernel failed` | An organisation's events are not applied: attempts do not complete, and nothing new is there to mark. It is tried again after 1 to 30 seconds |
| `a queued row was not processed` | Work no request triggers failed, for the `organization` and the `kind` it names. It is tried again after 15 seconds to 4 minutes |
| `the kernel did not serve a request` | A request was answered with 503 and `kernel_unavailable` |
| `the kernel refused a request of the assessment platform` | The API credential was revoked or lacks a scope, or the two releases do not fit |
| `the database cannot be read` | Readiness answers 503 |
| `the database server does not answer, and a request was given up` | The server, its host, or the network to it failed without closing the connections |
| `an import named addresses of other organisations` | An import of staff members was refused for so many `rows`: an `actor` who causes it again and again, or with many rows, may be sounding out who works elsewhere |

A record at the level `info` says once that an organisation is [suspended](#suspending-an-organisation) and not followed until its tenant is reinstated.

### Telemetry

With its [`OTLP_ENDPOINT`](installing.md#of-every-service) set, a service exports traces and metrics over OTLP/HTTP, in protobuf, under its own name, such as `provatia-kernel`:

| Signal of every service | Name | Attributes |
|---|---|---|
| Span of a request | `<method> <route>` | `http.request.method`, `url.scheme`, `http.route`, `http.response.status_code` or `error.type`, and in the kernel `provatia.tenant`, `provatia.attempt` |
| Histogram of requests, in seconds | `http.server.request.duration` | Those of the span but for the tenant and the attempt |
| Gauge of the share of an instance's connections in use, from 0 to 1 | `provatia.db.client.connection.utilization` | `db.client.connection.pool.name`, the configured name of the database, such as `main` |
| Counter of requests to the kernel, by the assessment platform and the LTI tool | `provatia.kernel.requests` | `outcome`: `answered`, `refused`, or `failed` |
| Counter of failures of queued rows, of the kernel and the assessment platform | `provatia.queue.failures` | `provatia.queue`, the kind of work |

| Signal of the kernel | Name | Attributes |
|---|---|---|
| Span of a database transaction | `transaction` | `db.system.name`, `db.namespace`, `provatia.db.role`, `provatia.db.outcome`, `provatia.tenant` |
| Histogram of transactions, in seconds | `provatia.db.transaction.duration` | `db.namespace`, `provatia.db.role`, `provatia.db.outcome` |
| Counter of test versions read into the cache | `provatia.test_content.builds` | None |
| Gauge of attempts in progress | `provatia.attempts.in_progress` | `db.client.connection.pool.name`, `db.namespace` |
| Gauge of attempts whose time limit has passed and is not applied | `provatia.attempts.overdue` | The same |
| Gauges of calls to CAT engines queued, and of their failures in a row | `provatia.cat_engine.calls.pending`, `provatia.cat_engine.calls.failed` | The same |
| Gauge of the events behind which a tenant's slowest reader is, up to 100,000 | `provatia.events.lag` | `provatia.tenant` |

| Signal of the assessment platform | Is |
|---|---|
| `provatia.platform.sign_ins` | Sign-ins, by `outcome`: `accepted`, `refused`, or `failed` |
| `provatia.platform.entries.waiting` | The entries waiting, over every organisation, read every 5 seconds by each instance |
| `provatia.platform.event_log.lag` | Seconds each `organization`'s follower is behind the kernel's event log; a quiet log reports up to the 55 s of a waiting read, and a suspended organisation nothing |

| Signal of the LTI tool | Is |
|---|---|
| `provatia.lti.launches` | Launches whose ID token was looked at, by `provatia.lti.launch.outcome`: `accepted`, or the check that failed, such as `nonce_mismatch` |
| `provatia.lti.score.publications` | Attempts to publish a score, by `provatia.lti.publication.outcome`: `published`, `not_scored`, `refused`, `retried`, or `expired` |
| `provatia.lti.scores.pending`, `provatia.lti.scores.pending.oldest_age` | The scores that wait, and the seconds since the oldest one's result changed. Every instance reports the same values, read every 5 seconds |

- One instance of the kernel reads its gauges for the installation, but for the connections, which each reports of its own.
- A request's span continues the trace its `traceparent` header names, and a request of the service to another carries it on. The client's sampled flag decides whether the spans are recorded.
- The collector forwards what it receives with the authentication its backends need; a service sends it plain HTTP. `OTEL_EXPORTER_OTLP_ENDPOINT` is ignored, and the SDK's other variables apply, such as `OTEL_METRIC_EXPORT_INTERVAL`.

## What to watch

Thresholds to begin with, for the installation to adjust to what it sees. Of every service:

| Measure | Rises when | Alarm at, because | Do |
|---|---|---|---|
| `http.server.request.duration`, the count with a status of 500 or more | Candidates and clients are refused | Any in each of 5 minutes. The [budgets](../performance/README.md#checks) are met with none | Read the `code` and the errors in the log: `temporarily_unavailable` is the database or a [limit](kernel.md#limits), `internal_error` a fault or the object store |
| `provatia.db.client.connection.utilization` of an instance | Its requests hold every connection: the database is slow, or the instance has too much to do | Above 0.9 for 1 minute. At 1 a request waits for a connection, and is refused after 10 seconds | Look at the load of the database server. While it has room, [run another instance](#scaling) |
| `provatia.kernel.requests` with the `outcome` `failed` | The kernel does not answer, and nobody can start | An increase in each of 2 minutes. The next try mends a single one | Look at the kernel's [health](#health) and the network to it |

Of the kernel:

| Measure | Rises when | Alarm at, because | Do |
|---|---|---|---|
| `provatia.attempts.overdue` | The deadline worker fails, or a database is slow | Above 0 for 3 minutes, in which an instance completes the 4,500 attempts of its budget | Read the log for `a queued row was not processed` and `a deadline is still due` |
| `provatia.queue.failures` | Work in the background fails | An increase in each of 5 minutes. A failed row is tried again within 16 seconds, so a passing cause is over by then | End the cause that the log names; the work follows by itself ([Queues](kernel.md#queues)) |
| `provatia.cat_engine.calls.failed` | An engine does not answer, or refuses, and `provatia.cat_engine.calls.pending` grows with it | Above 0 for 2 minutes. After 10 the adaptive section ends with the items presented | Read the warnings that name the engine, and call whoever runs it |
| `provatia.events.lag` of a tenant | Its reader stopped, or a transaction of the kernel that recorded an event stays open | Above 0 and never lower for 5 minutes. The assessment platform and the LTI tool read again within a minute of a failure | Look at the reader's log, then for the transaction ([Event visibility](kernel.md#event-visibility)) |
| `provatia.test_content.builds` | The instance serves more tests than its cache holds | Still rising 10 minutes after an examination began, by when each instance has read its test | Route the candidates of one delivery to the same instances |

Of the assessment platform, whose `provatia.platform.entries.waiting` needs no alarm, since candidates wait until an invigilator admits them:

| Measure | Rises when | Alarm at, because | Do |
|---|---|---|---|
| `provatia.platform.event_log.lag` of an organisation | Its kernel events are not applied: attempts do not complete, and nothing new is there to mark | Above 120 seconds. A quiet log reports up to 55, and a read that failed is tried again after 30 at most | Read the log for `following the kernel failed`, which gives the cause |
| `provatia.queue.failures` | [Work no request triggers](platform.md#queued-work) fails: an examination does not close, a mark does not reach the kernel, or whatever else the kind names | An increase of one kind in each of 2 spans of 6 minutes. Work that keeps failing is tried again within that time, and a passing cause is over by the second | End the cause that the log names in `a queued row was not processed`, with the `organization`; the work follows by itself |
| `provatia.platform.sign_ins` with the `outcome` `refused` | Somebody guesses passwords, or many staff members mistype | More refused than accepted over 15 minutes, which mistyping seldom gives | The proxy takes 2 a second of one address. It logs no address, so have it log `$remote_addr` for `/v1/sign-in` meanwhile, and refuse the one most come from |

Of the LTI tool:

| Measure | Rises when | Alarm at, because | Do |
|---|---|---|---|
| `provatia.lti.scores.pending.oldest_age` | A learning platform takes no scores, or the kernel gives no results, as while a tenant is suspended | Above 1 hour. Six tries have failed by then, and 7 days after the first failure the score is deleted | Read the log, which names the learning platform and the answer ([Scores](lti-tool.md#scores)) |
| `provatia.lti.score.publications` with the outcome `refused` or `expired` | A score is deleted, and the gradebook will not have it | Any, since nothing sends it again but a later revision | Find the attempt in the log, and enter its score in the gradebook by hand |
| `provatia.lti.launches` with an outcome other than `accepted` | A learning platform changed its keys, its deployment, or its clock, or somebody forges launches | More than those `accepted` over 15 minutes. A reload or a slow login refuses single ones | The outcome names the check that failed: compare the [registration](lti-tool.md#learning-platforms) with the learning platform's settings |

Of a primary with [standbys](installing.md#on-several-machines), by a query:

| Query | Alarm at, because | Do |
|---|---|---|
| `SELECT count(*) FROM pg_stat_replication WHERE state = 'streaming'` | Fewer than the standbys there are, for 1 minute: one more loss stops the saves, or loses answers | Bring the standby back |
| `SELECT max(flush_lag) FROM pg_stat_replication` | Above 1 second for 1 minute, where nothing waits: as much is lost with the primary | Look at the network to the standby, and at its disk |
| `SELECT last_failed_time > coalesce(last_archived_time, '-infinity') FROM pg_stat_archiver` | True for 5 minutes. The primary keeps what is not archived, and stops once its disk is full | Make room in the archive, or mend its command |

A gauge that cannot be read reports nothing, so let its alarm sound for a missing value too, but for `provatia.events.lag`, which a tenant nobody reads lacks.

## Scaling

Any number of instances of each service serves its database, behind a proxy that needs no session affinity:

```mermaid
flowchart LR
  more["More requests"] --> instances["Add instances of the service"]
  instances -- "a database of the kernel is the limit" --> databases["Add a database, and create new tenants on it"]
```

[Capacity](kernel.md#capacity) says how much one instance of the kernel serves, and [Databases](installing.md#databases) how many connections each instance holds, which bound the instances that one server takes. A single tenant that needs more than one database is beyond this design.

Connections waiting to be accepted are bounded by the host's `net.core.somaxconn`, up to 4,096. Raise a lower one before an examination's start, since a connection beyond it waits for its client to try again.

### Content delivery network

Asset URLs are the same for every candidate of a delivery within a validity window, and their responses may be cached until the URL expires ([Assets](kernel-api/assets.md#validity-and-caching)). A content delivery network that forwards `/v1/assets/` to the kernel therefore serves the repeats. Nothing else may be cached.
