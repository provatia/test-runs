# Operating

How to keep an [installed](installing.md) Provatia running: its commands and customers, what to watch, backups and upgrades, the keys, and what to do when a machine is lost.

## Commands

A command of a service is given to its image, from the root of the checkout that [installed](installing.md#on-one-machine) it:

```sh
installation/installation.sh compose run --rm --no-deps kernel tenant list
```

`compose` hands what follows to `docker compose`, with the installation's files, passwords, and keys.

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
| `replace-lost-key` | [Goes on without the secrets of a lost key](#losing-a-key) |
| `openapi`, of the kernel and the assessment platform | Prints the OpenAPI description of the HTTP API |
| `--version` | Prints the version of the release |

All but the last two refuse a database that does not fit the release, naming the migration. `migrate` applies what is lacking, and refuses a database that a later release has migrated:

| The database | Do |
|---|---|
| Lacks a migration | Run the service's `migrate` |
| Holds a migration of a later release that does not declare this one compatible | Install that release |
| Holds a migration as it stood before an edit | Restore the migration, or, in development, create the database anew |

### Of the kernel

No endpoint does what these do, so a program that signs customers up, or bills them, runs them too. Given again, `tenant create` and `credential issue` create another, and the others change nothing. When one of the two fails, `tenant list` or `credential list` tells whether it was carried out; revoke a credential whose secret nobody saw.

| Command | Does |
|---|---|
| `tenant create --name <name>` | Creates a tenant, and prints its identifier |
| `tenant list` | Prints each tenant |
| `tenant suspend --tenant <tenant>`, `tenant reinstate --tenant <tenant>` | [Suspends a tenant](kernel.md#suspending-a-tenant), whose requests every instance then refuses, or ends its suspension, and prints it |
| `tenant usage --tenant <tenant> --month <month>` | Prints how many attempts of a tenant started in a month, such as `2026-11`, and how many bytes it stores now ([What a tenant uses](kernel.md#what-a-tenant-uses)) |
| `tenant delete --tenant <tenant> [--even-if-open]` | [Deletes a tenant](kernel.md#deleting-a-tenant) with everything the kernel holds of it, and logs how much |
| `credential issue --tenant <tenant> --scope <scope>... [--expires-at <time>] [--even-if-another-starts-attempts]` | Issues an API credential, and prints its secret, which is shown only then. A second one with `attempts:write` is [refused](kernel.md#tenants), unless the last option says that it replaces the first |
| `credential list --tenant <tenant>` | Prints each API credential, without its secret |
| `credential revoke --tenant <tenant> --credential <credential>` | Revokes an API credential, and prints it |

### Of the assessment platform

| Command | Does |
|---|---|
| `organization create --name <name>` | Creates an [organisation](#organisations) bound to the tenant of the API credential given, and prints its identifier |
| `organization list` | Prints each organisation: its identifier, name, tenant, and `created_at` |
| `organization rename --organization <organization> --name <name>` | Gives the organisation another name, which candidates read once their access code is accepted, and score reports issued from then on hold; those issued keep the name they were issued with |
| `organization replace-credential --organization <organization>` | Replaces the organisation's API credential with the one given |
| `organization remove --organization <organization> [--even-if-published]` | [Removes the organisation](#removing-an-organisation) with everything the platform stores of it, and prints its tenant |
| `organization rotate-report-key --organization <organization>` | Stores a new report key of the organisation, published at once and signing from a minute after, and prints its identifier |
| `organization revoke-report-key --organization <organization> --key <key>` | Signs each issued report the earlier key signed again under the current one, keeping its number, and then removes the key from the key set and erases its private part. A report whose examination was deleted before is not signed again: its QR code verifies no more. It refuses the current key and one newer. Run again after an interruption, it goes on |
| `staff create-administrator --organization <organization> --email-address <address> --display-name <name>` | Creates an administrator, and prints their [invitation link](installing.md#the-first-organisation) |
| `staff reset --email-address <address>` | Resets a staff member's sign-in, and prints their [reset link](#recovering-a-staff-members-sign-in) |

### Of the LTI tool

| Command | Does |
|---|---|
| `platform register`, `list`, `update`, `remove` | [Manages the learning platforms](lti-tool.md#learning-platforms) |
| `platform export` | [Takes out](lti-tool.md#taking-data-out) the links and attempts of a learning platform, with their learners |
| `link bind` | [Binds a resource link to a delivery](lti-tool.md#resource-links) |
| `key rotate` | [Rotates the signing key](lti-tool.md#signing-keys), and prints the new one's identifier |

## Organisations

An organisation is bound to one tenant of the kernel, and a tenant to one organisation, through an API credential with the scopes that [its creation](installing.md#the-first-organisation) gives it:

| Command | Refuses, changing nothing | Then |
|---|---|---|
| `create` | A credential the kernel does not return or that lacks a scope, and a tenant that has an organisation, which it names | The credential is stored sealed |
| `replace-credential` | The same, and a credential of another tenant | The next request to the kernel carries the new one, issued with `--even-if-another-starts-attempts`, so the old one may be revoked |
| `remove` | An organisation with a published examination, which it names, unless given `--even-if-published` | Every row of the organisation is gone, its audit trail included; the kernel keeps the tenant's content, deliveries, attempts, and results |

### What an organisation uses

`tenant usage` tells [how many attempts started in a month, and how many bytes are stored](kernel.md#what-a-tenant-uses), of the tenant that `organization list` prints with each organisation. Nothing the platform itself holds is in those bytes, such as the photos of candidates.

### Suspending an organisation

To stop serving an organisation, as one that does not pay or does harm, [suspend its tenant](kernel.md#suspending-a-tenant) in the kernel, and reinstate it to go on. The platform has no suspension of its own:

| Meanwhile | Is |
|---|---|
| A request that needs the kernel | Refused with 403 and `organization_suspended`. Staff read that the service is suspended and to ask who runs the installation, and candidates to ask whoever gave them the access code; no candidate is told why |
| Any other request, such as a sign-in or a list of candidates | Served |
| An open attempt | Kept, and its time goes on: one whose time ends meanwhile is completed. The page holds the answers given meanwhile on the candidate's device, and sends them once the tenant is reinstated; one whose question's time has ended by then is refused |
| Time lost by an open attempt | Given back by an invigilator, who [grants time](staff-guide.md#the-whole-room) once the tenant is reinstated |
| [Work no request triggers](platform.md#queued-work), and the [kernel's events](platform.md#following-the-kernel) | Held back, with no failure counted and no lag reported, and carried out within 5 minutes of the reinstatement |

### Removing an organisation

An organisation whose service ends as agreed has its examinations closed by its staff, and [everything it holds taken out](platform-api/data-export.md#an-organisation), before it is removed. Both need the kernel, which refuses them for a suspended tenant, so a suspended organisation is removed without them, or reinstated for them. Then:

1. [Suspend the tenant](#suspending-an-organisation), if it is not suspended, so that no candidate goes on with an attempt nobody would see the result of.
2. Remove the organisation with `--even-if-published`. Its published examinations go with it.
3. Read [what the tenant used](#what-an-organisation-uses) for its last bill, and [delete it](kernel.md#deleting-a-tenant) in the kernel with `--even-if-open`, which deletes the content, deliveries, attempts, and results.

The removal and the deletion stay apart because each has a database of its own, and the platform reaches the kernel through its API alone; this order, which holds for every organisation, leaves nobody signed in to the platform and nothing following the tenant.

### Recovering a staff member's sign-in

An administrator resets the sign-in of a staff member who lost their authenticator or their password ([Reset a sign-in](staff-guide.md#reset-a-sign-in)). When no administrator of an organisation can sign in, the operator resets one's:

```sh
installation/installation.sh compose run --rm --no-deps platform staff reset --email-address rina@example.org
```

A reset removes the password and the two-step verification secret, and ends the staff sessions, the device cookies, and the counts of failed sign-ins, so that the staff member signs in again only through the reset link the command prints, usable once within 24 hours.

## Health

Two endpoints of each service take no credential:

| Endpoint | Answers | An orchestrator |
|---|---|---|
| `GET /health/live` | 200 while the process runs | Restarts an instance that does not answer |
| `GET /health/ready` | 200 once everything the service needs answers, and 503 when one of these does not within 10 seconds, and from a termination signal on | Sends requests only to an instance that answers 200 |

| Service | Needs |
|---|---|
| Kernel | Its database, and a [note](kernel.md#outages) of its own there that it serves, at most 15 seconds old, which a full disk prevents, and the [loss of the standbys](#when-answers-wait-for-a-standby) that answers wait for. While the object store does not answer, the requests that need it are refused with `temporarily_unavailable` |
| Assessment platform | Its database, and such a note of its own. Staff members still sign in while the kernel cannot be reached |
| LTI tool | Its database, and the signing key in it |

The log says why an instance is not ready:

| Record | Its `error` |
|---|---|
| `a dependency is not reachable`, with the name in `dependency` | Of a database, what its server says, or `pool timed out` where the server gives a connection, and the instance's own are all in use |
| `the instance did not note that it serves` | Why the note failed |

An instance of the kernel starts only once its database has answered it, and it has found the installation's object store, by an empty object `installations/<identifier>` that the first instance stored there. It ends with the reason otherwise, so that a wrong address, or a host whose shared directory is not mounted, stops at the first new instance. Where every object is lost, and no copy of them is left, store an empty object at the key that the reason names, and the kernel goes on without them.

An instance that hangs, having carried out nothing for 30 seconds, logs `the instance hangs, and ends to be started again` and ends with status 1. An instance whose database server falls silent as it starts says so and ends in the same way, within a minute. An installation by Compose starts it again, as it does whatever ends, and acts on no health.

### When a service is away

On [one machine](installing.md#on-one-machine), one command starts every service that is away, whatever stopped it, and interrupts none that runs:

```sh
installation/installation.sh start
```

Each service keeps the release and the settings that it had, so the command is right after an [upgrade](#an-installation-by-compose) that was cut off too, where `docker compose up` would stop a service that runs for the next one that stands beside it. It may be given while a backup is written. Only what a [restoration](#restoring-a-backup) that was cut off left is deleted instead.

Where an address does not answer a minute later, `installation/installation.sh check` says what else is wrong, `installation/installation.sh compose ps --all` which service is away or starts again and again, and `installation/installation.sh compose logs --tail 50 <service>` why. One that runs and does not answer is started anew by `installation/installation.sh compose restart <service>`.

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

An instance that does not listen yet, since it still waits for its database, exits at once.

Docker ends a container 10 s after its signal unless told otherwise, and with it the requests in progress: `installation/compose.yaml` grants 30 s, and `docker run` does with `--stop-timeout 30`.

A service that you stop by `installation/installation.sh compose stop` starts again with Docker or the machine. To keep it away, remove its container by `installation/installation.sh compose rm --stop <service>`, or all of them by `installation/installation.sh compose down`, which keep the databases and the files, and delete the logs. [One command](#when-a-service-is-away) starts it again.

## Backup

One command writes a backup while the services serve:

```sh
installation/installation.sh backup /var/backups/provatia
```

It copies the server of PostgreSQL, and with it every database, as of one moment, and the object store after it, into a new directory named by that moment, such as `2027-01-11T0215`, which its owner alone can open. The directory given must be there, so that a disk that is not mounted is noticed:

```mermaid
flowchart LR
  databases["Copy the server of PostgreSQL"] --> objects["Copy the object store"]
  objects --> restore["Restore both into an empty installation"]
  restore --> check["End again what was ended since, start the services, and read a result"]
```

- **One moment**, since each database names what another holds: an entry of the assessment platform names an attempt of the kernel. Dumps taken by `pg_dump` one after another, while candidates start, restore entries whose attempts the kernel does not have, and those candidates cannot go on.
- **The object store second**, because an object is written before the row that names it. The copy then holds every object the databases name, but for those of attempts removed meanwhile.
- A directory whose name ends in `.unfinished` is no backup: the command was cut off. The next one removes it.
- A backup needs all that PostgreSQL logged while it ran. `compose.yaml` has it keep the last 2 GB (`wal_keep_size`); a backup during which it logs more fails, saying that a segment "has already been removed". Take it at a quieter hour, or raise the setting.

### A plan for backups

| Plan | Because |
|---|---|
| One each night | What was done since the last one is lost with the machine |
| Those of the last 14 days are kept | When the newest is bad, the older ones are needed. Whoever was erased stays in a backup as long. Chosen, not measured |
| Each is encrypted, and copied to another machine | It holds what candidates answered, and who the learners are; and a fire takes the machine with all its disks |
| All of `/etc/provatia` is copied to a third place, and again when you have changed something in it | No backup opens without the [keys](data-protection.md#keys-and-secrets) of its time, and whoever has both reads every secret. When somebody has, [replace the keys](#replacing-a-key) and what they sealed |
| One is restored each quarter, on a spare machine | Only a restoration shows that a backup is whole, and how long it takes |

systemd writes one each night at 02:15. [restic](https://restic.net/) then encrypts it and copies it to another machine, and what is older than 14 days is removed there and here. A step that fails ends the night before anything is removed, so that nights which go on failing do not take the last whole one: room on a disk that they have filled is made by hand.

The other machine needs an SSH server, and an account that takes the SSH key of this one's `root`. Write its address and a password for the copies into a file, and have restic, which `apt install restic` brings, make their place there:

```sh
umask 077
cat >/etc/provatia/restic.env <<END
RESTIC_REPOSITORY=sftp:provatia@backup.example.org:provatia
RESTIC_PASSWORD=$(openssl rand -base64 32)
END
set -a; . /etc/provatia/restic.env
restic init
```

A bucket serves too, with its credential in the same file, as does [whatever else restic writes to](https://restic.readthedocs.io/en/stable/030_preparing_a_new_repo.html). `/etc/systemd/system/provatia-backup.service`:

```ini
[Unit]
After=docker.service

[Service]
Type=oneshot
User=root
EnvironmentFile=-/etc/provatia/restic.env
ExecStart=/opt/provatia/installation/installation.sh backup /var/backups/provatia
ExecStartPost=restic unlock
ExecStartPost=find /var/backups/provatia -mindepth 1 -maxdepth 1 -mtime -1 -exec restic backup {} +
ExecStartPost=restic forget --group-by= --keep-within 14d --prune
ExecStartPost=find /var/backups/provatia -mindepth 1 -maxdepth 1 -mtime +13 -exec rm -r {} +
```

`/etc/systemd/system/provatia-backup.timer`, which `systemctl enable --now provatia-backup.timer` starts:

```ini
[Timer]
OnCalendar=02:15
Persistent=true

[Install]
WantedBy=timers.target
```

### Restoring a backup

A machine that takes the place of a lost one has what [every installation needs](installing.md#what-it-needs), the domain's names included, a processor of the same architecture, a checkout of the release that was backed up or a later one, the copy of `/etc/provatia`, and restic, which reaches the copies of the backups as it did from the lost one. Where the names lead to another machine, as when you restore for practice, no [certificate](installing.md#the-certificate) is issued: if the one in the copy has expired, put that machine's there, or one of your own, as `certificates/fullchain.pem` and `certificates/privkey.pem`. Then fetch the newest backup from its place, and restore it:

```sh
set -a; . /etc/provatia/restic.env
restic restore latest --target /
installation/installation.sh restore /var/backups/provatia/2027-01-11T0215
```

An older one has its identifier, which `restic snapshots` lists, in the place of `latest`.

The last command refuses where the kernel holds a tenant. Otherwise it does this, in this order, as one does by hand on several machines:

1. It extracts the copy of the server into an empty volume. `pg_verifybackup` fails when a file is missing or damaged.
2. It moves the positions of the events on, in the databases of the kernel and of the assessment platform: `SELECT setval('events_sequence_seq', last_value + 4294967296) FROM events_sequence_seq`. Clients may have read events that were recorded after the backup and are gone. Those recorded from now on follow every position a client stored, so none is missed. In the database of the kernel it moves the versions of the open attempts on alike: `UPDATE attempts SET version = version + 1000000 WHERE state <> 'completed'`. A candidate's page that stayed open passes over whatever is older than it has seen, and would stand still.
3. It puts off the deletion of closed examinations and of photos, in the database of the assessment platform: `UPDATE organizations SET examination_retention_set_at = now() WHERE examination_retention_set_at IS NOT NULL`, and `UPDATE candidate_photos SET due_at = greatest(due_at, now() + interval '7 days')`. An instance that starts deletes each whose [retention](staff-guide.md#have-old-examinations-deleted) has passed, by the retention as it was at the backup, though an administrator took it away since. After this, nothing is deleted for 7 days, in which the administrators look at theirs.
4. It extracts the objects with their owner, the user 10001 of the image, and last, once they are all on the disk, the directory `installations`, without which the kernel does not start: where the command was cut off, no examination goes on without its files. An instance reads files of another owner, and stays ready, but answers every upload with 503, for the `Permission denied` that the log gives beside `the object store was unavailable`.
5. It gives the LTI tool a role and a database where the tool was added after the backup, runs `migrate` of each service, and waits. Once you have done what [the next section](#what-was-ended-since-a-backup) asks, press Enter, and the services start.

To look at what you restored for practice, give the names the address of that machine in the hosts file of your computer.

The time since the backup is an [outage](kernel.md#outages): an attempt that was open then goes on with the time it had, and without the answers saved since. Tell the candidates: a page that stayed open goes back to the question of then, and whoever has ended since has to enter again.

After a loss of power half-way, or a command that was cut off, the kernel does not start, since its store "lacks installations/…", or PostgreSQL does not. Delete what was restored with `installation/installation.sh compose down --volumes`, and give the command again.

A machine that goes on from here needs the units of the [nightly backup](#a-plan-for-backups) and the line of [`check`](#what-to-watch) again, which no copy holds.

### What was ended since a backup

Whatever was ended since the backup is in force again after the restoration, and whoever was shut out gets in. What you ended yourself, end again before the services start. Keep a record of it apart from the backup, since the log does not name it all:

| In | End again |
|---|---|
| The kernel, with its [commands](#of-the-kernel) | The tenants that were deleted or suspended, and the API credentials that were revoked. Once the services answer, an organisation or a learning platform whose credential this ended is given another, with `organization replace-credential` or `platform update` |
| The assessment platform | The organisations that were removed, the report keys that were revoked, and the sign-ins of administrators that were [reset](#recovering-a-staff-members-sign-in) |
| The LTI tool | The registrations that were removed, and the [signing key](lti-tool.md#signing-keys) that was rotated. Once the services answer, the learners that were [erased](lti-tool.md#erasing-a-learner) |

What others ended, they end again. Tell them the moment of the backup before you start the services, since examinations and attempts go on from then:

| Who | Ends again |
|---|---|
| The administrators of each organisation, first: what runs by itself | The examinations closed by hand, what was changed of others, such as their times, and the attempts suspended or terminated. Where a terminated attempt is not open again, it has ended by itself, with a score report and a rank, or is gone, and the access code starts another: that entry is [withdrawn](staff-guide.md#enter-its-candidates) |
| The same, then: who gets in | The staff members deactivated, the roles and assignments taken away, the email addresses changed, the sign-ins reset, the platform credentials revoked, the access codes replaced, and the entries withdrawn or moved. Whoever has joined since is reset too, since their invitation is good again, and whoever has changed their password since changes it again |
| The same, last: what is seen and kept | The score boards and score reports turned off, what candidates read of their results where it was narrowed, the examinations and content deleted, the candidate records erased, the photos removed, the names of those who left, and the days for which examinations and photos are kept. A candidate who cancelled a result cancels it again before the close, which keeps it otherwise |
| Each other client of the kernel | The deliveries it closed or deleted, the attempts it suspended or terminated, and the candidates it erased, with `POST /v1/erasures` |

The restored databases name none of it. It can still be read here:

| In | Stands |
|---|---|
| The [audit trail](platform-api/audit.md) of the installation that you replace, while it answers | All that staff did, with who did it and when. Let the administrators read it from the moment of the backup on before you delete that installation |
| The printed [report](staff-guide.md#closing-and-the-report) of an examination | Who was suspended, terminated, moved, or withdrawn |
| The log of the assessment platform, where you [send it on](#logs-and-telemetry) | When each request came, with its `route`, such as `/v1/examinations/{examination}/close`, and its `actor`, the staff member to ask |
| The [events](platform-api/events.md) that another system has read | Which examinations were closed, changed, or deleted, which entries withdrawn or moved, which attempts suspended, and which candidates erased. A termination reads as any completion |

Of a lost machine whose log and events nobody else has, paper is all that is left: the administrators ask their staff.

### Other servers

| Where PostgreSQL is | One moment for every database is |
|---|---|
| [On servers of your own](installing.md#setting-up-the-servers) | A base backup of the server with its archived log, restored to one `recovery_target_time` (PostgreSQL documentation, "25.3.5. Recovering Using a Continuous Archive Backup"), which may be just before a mistake |
| Managed by a provider | A snapshot of the server, or its restoration to a point in time |
| Several servers | Each restored to the same time |

A bucket is copied by its own tools, after the databases. A standby is no backup: it repeats a deletion at once.

An installation restored beside the one that goes on, as for practice, gets the copy of the object store, never the store itself: its nightly [collection](kernel.md#collection) would delete from it every object that was stored since the backup.

## Upgrades

The kernel is upgraded first, since a release [adds to its API and takes nothing from it](releasing.md#compatibility): the assessment platform and the LTI tool of the earlier release go on with a newer kernel, while newer ones may ask for what only the newer kernel has.

Instances of two consecutive releases serve the same database, so attempts stay open; go through the releases one by one. This is how a service on several machines is upgraded, here the kernel:

```mermaid
flowchart LR
  migrate["Run provatia-kernel migrate of the new release, while the old instances serve"] --> start["Start a new instance, and wait until it is ready"]
  start --> stop["Stop an old instance with SIGTERM"]
  stop -- "an old one is left" --> start
  stop -- "none is left" --> done["Every instance runs the new release"]
```

A release whose migrations do not declare the previous one compatible says so ([Migrations](../crates/provatia-kernel/migrations/README.md)): stop every instance of the service, migrate, and start the new ones.

No command undoes a migration, so [back up](#backup) before `migrate`. When an upgrade fails, or shows a fault later, start instances of the earlier release again. They serve the migrated database, with what was recorded since; where a new migration does not declare their release compatible, they refuse to start and name it, and the backup is restored, of every database.

### An installation by Compose

An installation [on one machine](installing.md#on-one-machine) is upgraded while attempts are open, by one command from a checkout of the new release. The command builds the images beside the services that serve, for which the machine needs [more than at any other time](installing.md#what-it-needs), and then has two kernels run at once. So that you can choose a quiet hour, the metric `provatia.attempts.in_progress` says how many candidates of every customer sit an examination now, and where nothing collects it, `installation/installation.sh compose exec postgres psql --username=postgres --dbname=provatia --command='SELECT provatia_attempts_in_progress()'`. Then:

```sh
installation/installation.sh upgrade
```

```mermaid
flowchart LR
  backup["Write a backup<br/>beside the last one"] --> build["Build the images,<br/>the longest step"] --> kernel["Replace the kernel:<br/>candidates go on"] --> migrate["Migrate the platform and the LTI tool<br/>while they serve"] --> try["Try both out<br/>beside the earlier ones"] --> start["Replace both: attempts go on; launches, entry,<br/>and the staff's pages are away for seconds"]
```

The command prints how long the platform was away. Until it has ended, delete no images, as `docker image prune --all` does: a failed upgrade goes back to those of the earlier release.

When a step fails, the command says why, with the end of the log of what did not start, puts back what the step changed, unless it is the last, and ends with status 1. Mend the cause, and give it again, as also after a loss of power half-way:

| What fails | What serves |
|---|---|
| The backup, the build, the kernel's `migrate`, or the start of the new kernel within 30 seconds | What served before the command: the earlier release, whole, or, where an upgrade that went no further had replaced the kernel, that kernel and the earlier two |
| `migrate` of the platform or the LTI tool, or the start of one within 60 seconds | The new kernel, and the earlier two, which go on until the new ones are ready. Had one of them stopped before, it is started again with the settings and the Compose files of now, and the command says if that fails too |
| The start of PostgreSQL or of the proxy, which a release may change | Nothing, until both run. The new release is in place, so end the cause, and give `installation/installation.sh compose up --detach` |

When a fault shows later, give `installation/installation.sh compose up --detach --no-deps --build lti-tool platform` in a checkout of the earlier release, without `lti-tool` where there is none. Nothing that was recorded since is lost.

A release that changes the image or the configuration of PostgreSQL or of the proxy starts it again once the new services are ready, which [serve with the earlier two until then](releasing.md#compatibility). Answers given in those seconds, which the command prints, wait on the candidates' devices.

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

On [one machine](installing.md#on-one-machine), the keys of the assessment platform and of the LTI tool stand in `/etc/provatia/installation.env`. The kernel's, and each second one, go into a [Compose file of your own](installing.md#configuration), and `installation/installation.sh compose up --detach` starts the service anew.

- Before step 1, copy the new key to where the [secrets are held](data-protection.md#keys-and-secrets), beside the old one: a [backup](#backup) taken from step 2 on needs it. Destroy the old one there once no backup from before the end of step 3 is kept, and everywhere else after step 4.
- A service that may stop for the change begins with step 2.
- `replace-key` seals again up to 100 secrets a transaction, passes over a row that a request holds, and comes back to it. A running `pg_dump` holds up that of the kernel. It has ended once it prints `left under the second key: 0`. Interrupted, it is run again and goes on.
- Until it has ended, the service refuses to start with the new key alone.
- When it prints `no key opens what is left`, a stored secret is damaged: replace it as one of a [lost key](#losing-a-key).
- The 24 hours are those in which a publication repeated with its `Idempotency-Key` is recognised by a digest under the old key.

### After a leak

Whoever has read both a key and the database, or a backup of it, knows the secrets themselves, which a new key does not change. [Replace the key](#replacing-a-key), then each secret that was sealed under it:

| Service | Secret | Replaced by |
|---|---|---|
| Kernel | A delivery's credentials of its CAT engines | The engine's owner, who gives a new secret, and the client or [you](#the-credentials-of-a-cat-engine), who give it to each delivery |
| LTI tool | A registration's API credential | You, who issue another, give it with `platform update --api-credential`, and [revoke](#of-the-kernel) the first |
| | The signing keys | `key rotate`: 10 minutes later the previous key is withdrawn |
| Assessment platform | An organisation's API credential | You, who issue another, give it with `organization replace-credential`, and [revoke](#of-the-kernel) the first |
| | An organisation's report key | `organization rotate-report-key`, and a minute later `organization revoke-report-key` with the earlier key, which `GET /v1/report-keys/{organization}` names. Until it is revoked, a report that somebody forged with it verifies |
| | The staff members' two-step verification secrets | `staff reset` for one administrator of each organisation, who resets the others |
| | The access codes | An invigilator, with [**Replace**](staff-guide.md#access-codes) for each candidate who has yet to take an examination |
| | The secret of a start code, and the quit password of a published examination | Nobody: they last as long as the examination. With a new access code for each candidate, neither lets anybody in |

The candidates' photos cannot be taken back. Whom you tell of the leak, and within what time, stands in [what you told your customers](data-protection.md#what-an-operator-tells-its-customers).

### Losing a key

A secret sealed under a lost key opens under no other. The service goes on without them: stop every instance, set its variable to a new key, record it, run its `replace-lost-key`, and start the instances. Then replace what was sealed:

| Service | Sealed under the lost key | Until it is replaced | Replaced by |
|---|---|---|---|
| Kernel | A delivery's credentials of its CAT engines | An attempt that needs the next stage of an adaptive section waits for it, its time standing still, and so does a result for the score of one left in the middle | The client that gave them, or [you](#the-credentials-of-a-cat-engine), for each engine that the command prints |
| LTI tool | A registration's API credential | Its launches fail, and its scores wait | The operator, who revokes it, issues another, and gives that with `platform update --api-credential` |
| | The signing keys | Nothing: the command deletes them | The tool, which makes one as it starts |
| Assessment platform | An organisation's API credential | Every request of the organisation to the kernel fails, a candidate's start included | The operator, who revokes it, issues another, and gives that with `organization replace-credential` |
| | A staff member's two-step verification secret | The staff member cannot sign in | The operator, with `staff reset` for one administrator of each organisation, who resets the others |
| | The access codes | Those handed out admit no one: the command draws each anew, and says how many | An invigilator, who [hands out](staff-guide.md#access-codes) the new ones |
| | An organisation's report key | No report of the organisation is issued; those issued still verify, since the key set holds public parts alone | The operator, with `organization rotate-report-key` |
| | The candidates' photos | Their records say that they hold none: the command deletes the photos | A staff member, who [stores](staff-guide.md#candidates) them again, up to 500 at once |
| | The secret of a start code | The code reads as not released, and no candidate starts with one | A coordinator, whose next [release](staff-guide.md#start-code) draws another |
| | The quit password of a draft taken in Safe Exam Browser | None is needed yet | The next read of it, or of the draft's [configuration](staff-guide.md#settings), draws another. Its publication then refuses the keys listed before, so staff open the configuration on the reference computer again, and list the keys it computes |
| | The quit password of a published examination | It cannot be read, and the browser is left by the quit link alone | Nothing, since the published configuration holds its SHA-256: an invigilator [moves](staff-guide.md#help-one-candidate) the entries to another examination |

Run while the recorded key is at hand, `replace-lost-key` leaves the same secrets unreadable and the access codes handed out void, and deletes the same photos: a key that is not lost is [replaced](#replacing-a-key).

### The credentials of a CAT engine

The assessment platform passes the credentials that an examination is published with to the kernel, and keeps none. When an engine's owner replaces the secret, or the kernel's key is lost, give them anew to each delivery on the engine, with [a change of the delivery](kernel-api/adaptive-tests.md#credentials-given-anew) and an API credential of its tenant:

1. After a lost key, `replace-lost-key` prints how many engines need them, and then each as a JSON object with its `tenant`, `delivery`, and `engine`. Run again, it prints those that are left. For a replaced secret, list the tenant's deliveries, and take those whose `cat_engines` name the engine.
2. Issue the credential with `credential issue --tenant <tenant> --scope deliveries:read --scope deliveries:write`, and revoke it afterwards.

An attempt that waits then goes on, and a result that waits for the engine's score takes it. An attempt whose engine has refused the kernel for 10 minutes has gone on without the rest of its section, so give a replaced secret within that time.

## Losing a machine

[An installation on one machine](installing.md#on-one-machine) is away until that machine is back, or its [backup](#backup) is restored on another. One [on several](installing.md#on-several-machines) goes on, and needs an operator only where the primary, or its last standby, is lost.

Once the services serve again, each candidate goes on with the time they had, less an absence [of up to 15 seconds](kernel.md#outages), and an examination that was to end during the outage, or within 24 hours after it, ends later, by as long as it was open meanwhile. Three things are left to the staff:

- An examination whose end fell into the outage is closed where no attempt was open in it, or where the platform alone was away and the kernel served. Whoever could not enter it takes [another](staff-guide.md#enter-candidates-in-another-examination).
- An attempt whose time was up, or that was ended, before the services were lost stays completed.
- While the kernel alone is away, nobody can start, and the hour after which nobody starts stays where it was. Where candidates still wait to start, staff [set it later](staff-guide.md#settings), as they can until the examination is closed.

A server that is switched off at night is away too: an examination open from Monday to Friday 15:00 then ends on Saturday at 05:00, after a night of 14 hours. Leave the server on for as long as an examination is open, or have the staff set its hours back on the last morning.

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

4. Only where nothing waits for a standby, move on the positions of the events and the versions of the open attempts, for clients and pages that read what is now missing ([Restoring a backup](#restoring-a-backup)). Where answers wait nothing is missing, and the commands would hang until the other standby follows:

   ```sh
   for database in provatia provatia_platform; do
     psql --dbname="$database" \
       --command="SELECT setval('events_sequence_seq', last_value + 4294967296) FROM events_sequence_seq"
   done
   psql --dbname=provatia \
     --command="UPDATE attempts SET version = version + 1000000 WHERE state <> 'completed'"
   ```

5. Move the address. The instances connect again by themselves, and the other standby follows the new primary. Until a second one is back, answers wait for that one alone.
6. Where nothing waited, tell the candidates who were answering what [may be lost](installing.md#how-much-is-lost-with-the-primary).

When the lost machine is back, empty its data directory and [make it a standby](installing.md#setting-up-the-servers). The servers are alike, so nothing moves back. Then take a new base backup into the archive, which may lack the last segment of the lost primary.

### When answers wait for a standby

With both standbys gone, no row of `pg_stat_replication` has the `state` `streaming`, and saves hang, or are refused with 503. The [notes](kernel.md#outages) of the kernel and of the assessment platform wait too: after 15 seconds readiness fails on every instance of both, and what lasts longer is an outage, which costs no candidate time. Readiness fails when the primary is gone too, but then this has no answer:

```sh
pg_isready --host="$address"
```

Bring a standby back, or stop the waiting on the primary:

```sh
echo "synchronous_standby_names = ''" >> "$PGDATA/postgresql.conf"
pg_ctl reload
```

- This needs no connection to the database. There may be none left, even for a superuser, since each instance of the kernel gives up the connections whose commits wait, and opens about 30 others a minute.
- The answers that waited are then stored, and 200 candidates all saved again within 15 seconds.
- Once a standby is back, and its `state` is `streaming`, delete the line and reload again. Until then the loss of the primary loses answers.
- Never end the waiting with `pg_cancel_backend`: PostgreSQL then reports the commit as done, with a warning alone, and a candidate sees an answer as saved that no standby has.

## Logs and telemetry

Each service writes one JSON object a line on standard output, which `installation/installation.sh compose logs <service>` shows:

| Member | Of | Holds |
|---|---|---|
| `time`, `level`, `message` | Every record | RFC 3339 in UTC; `info`, `warning`, or `error`; what happened |
| `version`, `address`, `otlp_endpoint` | `listening`, written once an instance starts, and the settings of the service beside them | The version of the release, the address listened on, and the collector |
| `trace_id`, `span_id` | A record written within a span | Its trace and span |
| `method`, `route`, `status`, `duration_milliseconds` | A request | The method is `_OTHER` for one that HTTP does not define. The route is a template, such as `/v1/content/{content}`, or null for a path that is no endpoint |
| `error` | A failure | What failed, and after each colon its cause |
| `error`, in place of `status` | A request dropped before its response | `aborted` |
| `code` | A refused request | The [code](kernel-api/conventions.md#errors) of its problem |
| `actor` | A request once authenticated | The identifier of its API credential; in the assessment platform, of the staff member, the platform credential, or the entry |
| `tenant`, `attempt` | The same, in the kernel | The tenant, and the attempt of a candidate session token |
| `queue`, `failures` | A queued row's failure, in the kernel, with its `tenant` and the `attempt` or `delivery` it concerns. A bulk job and a call to a CAT engine have a `row` in its place, an identifier that the database alone holds | [Queues](kernel.md#queues) |
| `engine`, `call`, `attempt` | A failed call to a CAT engine | The engine's URL, the call, and the attempt whose stage or last report it is |
| `delivery`, `engine_section`, `engine_session` | A last report or an ending call given up, beside its `engine`, `call`, `tenant`, and `attempt` | The delivery, and the engine's own identifiers of the section and, but for End Section, the session |
| `dependency` | What readiness finds not reachable | `database`, or `signing key` |
| `signal` | [Telemetry](#telemetry) that the collector does not take | `traces` or `metrics` |

An installation by Compose keeps at least the last 1.9 GB of each service's records, those of about 7 million requests, which whoever may use Docker on the machine can read. To keep them for longer, send them on.

No record, metric, or trace holds a request's path, a secret, a token, a candidate's name or identifier, responses, comments, files, or PNP document, or content.

Of any service, an `error` that ends with `Too many open files` means that its connections, each an open file, have reached the hard limit that its process was started with. Give its container a higher one, as `--ulimit nofile=65536` does for `docker run`, or [run another instance](#scaling).

Of the kernel, `a call to a CAT engine failed for its retry period, and is no longer sent` means, by its `call`:

| `call` | Means | Do |
|---|---|---|
| Submit Results | The engine never counted the last answers of `attempt`, whose result waits for the engine's score | Ask whoever runs the engine what it holds of the session `engine_session`. Staff [give the score](staff-guide.md#give-a-score-that-did-not-arrive), or go without it |
| End Session, End Section | The engine still holds the session `engine_session`, whose section others may still be in, or the section `engine_section`. No attempt uses it any more, and no result waits for it | Give what the record names to whoever runs the engine, who ends it there |

What some records of the assessment platform mean:

| Record | Means |
|---|---|
| `the kernel's events after those applied are deleted; its resources are read again` | The platform had not followed the kernel for 90 days ([Following the kernel](platform.md#following-the-kernel)) |
| `following the kernel failed` | An organisation's events are not applied: attempts do not complete, and nothing new is there to mark. It is tried again after 1 to 30 seconds and passes over no event, and the other organisations are followed meanwhile. End the cause that the `error` gives. Where a response `is too large` or `is not what was asked for`, the two releases do not fit, or something between the two answered in the kernel's place |
| `a queued row was not processed` | Work no request triggers failed, for the `organization` and the `kind` it names. It is tried again after 15 seconds to 4 minutes |
| `the kernel did not serve a request` | A request was answered with 503 and `kernel_unavailable` |
| `the kernel refused a request of the assessment platform` | The API credential was revoked or lacks a scope, or the two releases do not fit |
| `the database server does not answer, and a request was given up` | The server, its host, or the network to it failed without closing the connections |
| `an import named addresses of other organisations` | An import of staff members was refused for so many `rows`: an `actor` who causes it again and again, or with many rows, may be sounding out who works elsewhere |

A record at the level `info` says once that an organisation is [suspended](#suspending-an-organisation) and not followed until its tenant is reinstated.

Of the LTI tool, `the event log cannot be followed` says the same of the learning platform of a `registration`: its new scores are not published. It is tried again after 5 seconds to a minute.

### Telemetry

With its [`OTLP_ENDPOINT`](installing.md#of-every-service) set, a service exports traces and metrics over OTLP/HTTP, in protobuf, under its own name, such as `provatia-kernel`:

| Signal of every service | Name | Attributes |
|---|---|---|
| Span of a request | `<method> <route>` | `http.request.method`, `url.scheme`, `http.route`, `http.response.status_code` or `error.type`, and in the kernel `provatia.tenant`, `provatia.attempt` |
| Histogram of requests, in seconds | `http.server.request.duration` | Those of the span but for the tenant and the attempt |
| Gauge of the share of an instance's connections in use, from 0 to 1 | `provatia.db.client.connection.utilization` | None |
| Counter of requests to the kernel, by the assessment platform and the LTI tool | `provatia.kernel.requests` | `outcome`: `answered`, `refused`, or `failed` |
| Counter of failures of queued work, of the kernel and the assessment platform | `provatia.queue.failures` | `provatia.queue`: the kernel's queue or the assessment platform's kind of work, and `queued_work` for work of any kind that the platform cannot claim |

| Signal of the kernel | Name | Attributes |
|---|---|---|
| Span of a database transaction | `transaction` | `db.system.name`, `db.namespace`, `provatia.db.role`, `provatia.db.outcome`, `provatia.tenant` |
| Counter of test versions read into the cache | `provatia.test_content.builds` | None |
| Counter of stored data that could not be used | `provatia.stored_data.unusable` | `provatia.stored_data`, the kind of data, such as `attempt` or `content` |
| Gauge of attempts in progress | `provatia.attempts.in_progress` | None |
| Gauge of attempts whose deadline, such as the end of a maximum time or of a break, has passed and is not yet applied | `provatia.attempts.overdue` | None |
| Gauge of the failures in a row of the calls that wait for a CAT engine | `provatia.cat_engine.calls.failed` | None |
| Gauge of the seconds since the first event was recorded that a tenant's slowest reader has not read, 0 once it has read all; a suspended tenant reports nothing | `provatia.events.lag` | `provatia.tenant` |

| Signal of the assessment platform | Is |
|---|---|
| `provatia.platform.sign_ins` | Sign-ins, by `outcome`: `accepted`, `refused`, or `failed` |
| `provatia.platform.event_log.lag` | Seconds each `organization`'s follower is behind the kernel's event log; a quiet log reports up to the 55 s of a waiting read, and a suspended organisation nothing |

| Signal of the LTI tool | Is |
|---|---|
| `provatia.lti.launches` | Launches, by `provatia.lti.launch.outcome`: `accepted`, `state_mismatch` from a browser that kept no cookie of the login, `no_login` for a login that is over or used, or the check of the ID token that failed, such as `nonce_mismatch` |
| `provatia.lti.score.publications` | Attempts to publish a score, by `provatia.lti.publication.outcome`: `published`, `not_scored`, `refused`, `retried`, or `expired` |
| `provatia.lti.scores.pending.oldest_age` | The seconds that the oldest score has waited, 0 when none waits. Every instance reports the same value, read every 5 seconds |

- One instance of the kernel reads its gauges for the installation, but for the connections, which each reports of its own.
- A request's span continues the trace its `traceparent` header names, and a request of the service to another carries it on. The client's sampled flag decides whether the spans are recorded.
- The collector forwards what it receives with the authentication its backends need; a service sends it plain HTTP. `OTEL_EXPORTER_OTLP_ENDPOINT` is ignored, and the SDK's other variables apply, such as `OTEL_METRIC_EXPORT_INTERVAL`.
- A collector that refuses, or does not answer, is told once for each signal, as `telemetry cannot be exported` with the reason in `error`, and then as `telemetry is exported again`.

## What to watch

Thresholds to begin with, for the installation to adjust to what it sees.

[On one machine](installing.md#on-one-machine), a command prints what is wrong now, a line for each, and nothing while all is well:

```sh
installation/installation.sh check
```

It looks at all of the first table, at overdue attempts, at scores that wait, and at each failure that the log still tells of after 12 minutes, by when what passes is over. cron mails what a command prints, through the machine's `sendmail`. In `/etc/cron.d/provatia`:

```text
MAILTO=operator@example.org
*/10 * * * * root /opt/provatia/installation/installation.sh check
```

A machine that is away mails nothing, so have a program on another one ask what the first row names. The other measures need a collector, which a [Compose file of your own](installing.md#configuration) adds and names to the services.

Of the machine:

| Measure | Rises when | Alarm at, because | Do |
|---|---|---|---|
| Failed requests of `https://exams.<domain>/health/ready`, `https://kernel.<domain>/health/ready`, and, with the LTI tool, `https://lti.<domain>/health/ready` | Nobody can enter, or nobody can save: the machine, its network, its certificate, or a service is away | 2 in a row, a minute apart. An [upgrade](#an-installation-by-compose) takes each of them away for less | On one machine, give [the command that starts what is away](#when-a-service-is-away) first, and read then what it was. Elsewhere, see [Health](#health) |
| The age of the certificate of `exams.<domain>` | It is not renewed | 10 days before its end, when `openssl s_client -connect exams.<domain>:443 </dev/null \| openssl x509 -noout -checkend 864000` fails. One of 45 days, as Let's Encrypt [issues](https://letsencrypt.org/2025/12/02/from-90-to-45.html) from February 2028 on, is renewed 15 days before | Read `installation/installation.sh compose logs certificate`, end the cause that it names, and have it ask again with `installation/installation.sh compose restart certificate`. [One of your own](installing.md#the-certificate) is replaced by you |
| The disk used | Everything is written to it. Once it is full, saves are refused with `temporarily_unavailable`, readiness answers 503 within 15 seconds, and later PostgreSQL stops | Less free than twice what the day with the most candidates took, which the disk before it and after it tells. `check`, which does not know that day, tells of a disk more than 90 % full | Make room, or a larger disk, before the next examination. `docker builder prune` and `docker image prune` remove what the builds of the releases left, some GB each. The first does so on a full disk too. Where that is not enough, delete the oldest backups that lie on this disk and have their copy elsewhere, until `check` no longer names the disk, and where none is left, give the machine a larger one: PostgreSQL does not start without room. Then give [the command that starts what is away](#when-a-service-is-away), since Docker may have given PostgreSQL up. The time until then is [given back](kernel.md#outages), and no saved answer is lost: restore no backup, though the log of PostgreSQL speaks of it |
| Whether a time server sets the clock: `timedatectl show --property=NTPSynchronized --value` | None does any more, while examinations open, attempts end, and the codes of the staff's authenticators are checked by it | `no` for 10 minutes, since it says so right after a start too | Start the program that sets it, such as chrony, or let it reach its time servers: where the clock is more than 10 seconds behind, between examinations if that can wait, since the ends of those that are open [come later by it](installing.md#clocks) and staff have to set them back |
| The age of the newest [backup](#a-plan-for-backups), and of its copy: on the other machine, that of the newest file in `provatia/snapshots` | The nightly unit fails | Above 26 hours. `check` tells of the copy as soon as it failed | Read `journalctl --unit provatia-backup`, end the cause, and give `systemctl start provatia-backup`. Where the disk is full, remove the oldest, or give them a larger one: the nights to come do neither |

Of every service:

| Measure | Rises when | Alarm at, because | Do |
|---|---|---|---|
| `http.server.request.duration`, the count with a status of 500 or more | Candidates and clients are refused | Any in each of 5 minutes. The [budgets](../performance/README.md#checks) are met with none | Read the `code` and the errors in the log: `temporarily_unavailable` is the database, the object store, or a [limit](kernel.md#limits), `internal_error` a fault |
| `provatia.db.client.connection.utilization` of an instance | Its requests hold every connection: the database is slow, or the instance has too much to do | Above 0.9 for 1 minute. At 1 requests wait for a connection, and those that the instance cannot serve [are refused](kernel.md#limits) | Look at the load of the database server. While it has room, [run another instance](#scaling) |
| `provatia.kernel.requests` with the `outcome` `failed` | The kernel does not answer, and nobody can start | An increase in each of 2 minutes. The next try mends a single one | Look at the kernel's [health](#health) and the network to it |
| The records of the level `error` in the [log](#logs-and-telemetry), by their `message` | Something fails that no measure here counts, such as the deletion of expired records | The same one on 2 days in a row. The [rarest work](kernel.md#background-work) is tried once a day, and what passes, as a restart of PostgreSQL, is over by then | End the cause that its `error` names |

Of the kernel:

| Measure | Rises when | Alarm at, because | Do |
|---|---|---|---|
| `provatia.attempts.overdue` | The deadline worker fails, or the database is slow | Above 0 for 3 minutes, in which an instance completes the 4,500 attempts of its budget | Read the log for `a queued row was not processed` and `a deadline is still due` |
| `provatia.queue.failures` | Work in the background fails | An increase of one queue in each of 2 spans of 6 minutes. A row that keeps failing is tried again within that time, and a passing cause is over by the second | End the cause that the log names; the work follows by itself ([Queues](kernel.md#queues)) |
| `provatia.cat_engine.calls.failed` | An engine does not answer, or refuses | Above 0 for 2 minutes. After 10 the adaptive section ends with the items presented, and results wait for their score until the engine answers | Read the warnings that name the engine, and call whoever runs it. A secret that they have replaced is [given anew](#the-credentials-of-a-cat-engine) |
| `provatia.events.lag` of a tenant | Its reader stopped, or a transaction of the kernel that recorded an event stays open | Above 120 seconds. The assessment platform and the LTI tool read an event as it is recorded, and again within a minute of a failure | Look at the reader's log, then for the transaction ([Event visibility](kernel.md#event-visibility)) |
| `provatia.test_content.builds` | The instance serves more tests than its cache holds | Still rising 10 minutes after an examination began, by when each instance has read its test | Route the candidates of one delivery to the same instances |
| `provatia.stored_data.unusable` | The kernel cannot use what it stored. Of the kind `attempt`, a candidate gets a 500 for each item they open or answer, and a rescoring leaves the scores of an attempt that has ended | Any, since it does not pass by itself | Read the `reason` in the log's `stored attempt cannot be used`, and the `attempt` in the request's record. Staff move the candidate with "Move to another examination", which completes the attempt with the answers stored. A record that names an `item` as that happens is of an answer the kernel could not read, and no rescoring scores. An item that scores it awaits its score until staff annul the question. Where the test scores it in the item's place, the result stays open. What was stored of it stays in the column `unreadable` of the table `item_sessions` |

Of the assessment platform:

| Measure | Rises when | Alarm at, because | Do |
|---|---|---|---|
| `provatia.platform.event_log.lag` of an organisation | Its kernel events are not applied: attempts do not complete, and nothing new is there to mark | Above 120 seconds. A quiet log reports up to 55, and a read that failed is tried again after 30 at most | Read the log for `following the kernel failed`, which gives the cause |
| `provatia.queue.failures` | [Work no request triggers](platform.md#queued-work) fails: an examination does not close, a mark does not reach the kernel, or whatever else the kind names | An increase of one kind in each of 2 spans of 6 minutes. Work that keeps failing is tried again within that time, and a passing cause is over by the second | End the cause that the log names in `a queued row was not processed`, with the `organization`, in `the kernel did not do the work due on a resource`, with the `resource` too, or for `queued_work` in `the queue cannot be read`; the work follows by itself |
| `provatia.platform.sign_ins` with the `outcome` `refused` | Somebody guesses passwords, or many staff members mistype. Where nobody gets in, the [clock](installing.md#clocks) of PostgreSQL's machine is wrong | More refused than accepted over 15 minutes, which mistyping seldom gives | The proxy takes 2 a second of one address. It logs no address, so have [its configuration](installing.md#in-front-of-the-services) log `$remote_addr` for `/v1/sign-in` meanwhile, and refuse the one most come from |

Of the LTI tool:

| Measure | Rises when | Alarm at, because | Do |
|---|---|---|---|
| `provatia.lti.scores.pending.oldest_age` | A learning platform takes no scores, or the kernel gives no results, as while a tenant is suspended | Above 1 hour. Six tries have failed by then, and 7 days after the first failure the score is deleted | Read the log, which names the learning platform and the answer ([Scores](lti-tool.md#scores)) |
| `provatia.lti.score.publications` with the outcome `refused` or `expired` | A score is deleted, and the gradebook will not have it | Any, since nothing sends it again but a later revision | [Find the learner](lti-tool.md#the-learner-of-a-refused-score) of the attempt that the log names, and enter the score in the gradebook by hand |
| `provatia.lti.launches` with an outcome other than `accepted` | The browsers of a school keep no cookie of the tool, a learning platform changed its keys, its deployment, or its clock, or somebody forges launches | More than those `accepted` over 15 minutes. A reload or a slow login refuses single ones | `state_mismatch`: have the school allow the tool's cookie, or open the assessment in a tab of its own ([Launches](lti-tool.md#launches)). Another outcome names the check that failed: compare the [registration](lti-tool.md#learning-platforms) with the learning platform's settings |

Of a primary with [standbys](installing.md#on-several-machines), by a query:

| Query | Alarm at, because | Do |
|---|---|---|
| `SELECT count(*) FROM pg_stat_replication WHERE state = 'streaming'` | Fewer than the standbys there are, for 1 minute: one more loss stops the saves, or loses answers | Bring the standby back |
| `SELECT max(flush_lag) FROM pg_stat_replication` | Above 1 second for 1 minute, where nothing waits: as much is lost with the primary | Look at the network to the standby, and at its disk |
| `SELECT last_failed_time > coalesce(last_archived_time, '-infinity') FROM pg_stat_archiver` | True for 5 minutes. The primary keeps what is not archived, and stops once its disk is full | Make room in the archive, or mend its command |

A gauge that cannot be read reports nothing, so let its alarm sound for a missing value too, but for `provatia.events.lag` and `provatia.platform.event_log.lag`: a suspended tenant has neither, and one that nobody reads lacks the first. Where a service reports nothing at all, its log says why in `telemetry cannot be exported`.

## Scaling

Any number of instances of each service serves its database, behind a proxy that needs no session affinity:

```mermaid
flowchart LR
  more["More requests"] --> instances["Add instances of the service"]
  instances -- "PostgreSQL is the limit" --> server["Give its server more processors"]
```

[Capacity](kernel.md#capacity) says what a number of candidates takes of the processors, the metric `provatia.attempts.in_progress` how many candidates sit an examination now, and [Databases](installing.md#databases) how many connections each instance holds, which bound the instances that one server takes. Where no larger server is to be had, set up a second installation, and create the new tenants there.

### Content delivery network

Asset URLs are the same for every candidate of a delivery within an hour, and their responses may be cached until the URL expires ([Assets](kernel-api/assets.md#validity-and-caching)). A content delivery network that forwards `/v1/assets/` to the kernel therefore serves the repeats. Nothing else may be cached.
