# Data protection

What Provatia keeps that somebody could misuse, how each kind is protected and for how long it is kept, and how the keys and secrets of an installation are held and replaced. It is for whoever operates an installation or reviews its security; [`threat-model.md`](threat-model.md) has the threats, each with its requirement and its test.

## Levels

Data has the level of the most sensitive thing it holds:

| Level | Is | At rest | In a log or a trace | Over a network |
|---|---|---|---|---|
| Secret | Whatever lets its holder act as somebody | A digest when it is only compared; sealed with AES-256-GCM for its row when it is read back; [exceptions](#secrets-kept-as-they-are) | Never | TLS |
| Personal | Whatever tells of a candidate or a staff member | In the rows of one tenant, organisation, or registration, under row-level security, a photo sealed too; the files of candidates in the object store | An identifier of Provatia's own at most | TLS |
| Confidential | Content, right answers included, and the settings of an examination | In the rows of one tenant or organisation, under row-level security; the pictures and recordings of questions in the object store | An identifier at most | TLS |
| Public | Key sets, API descriptions, the files of the interfaces | As it is | As it is | TLS |

Row-level security keeps tenants apart. In the object store the kernel alone does, whose credential opens the files of every tenant. Neither keeps out whoever reads the disk: encrypt the volumes of the databases, of the object store, and of their backups, which Provatia leaves to the operator, since it is the same work for every program on them.

## What is kept

| Data | Level | Kept by | Until |
|---|---|---|---|
| Responses, uploaded files, the activity trail, results | Personal | Kernel | The candidate is erased or the delivery deleted ([What is kept](kernel.md#what-is-kept)) |
| A candidate's identifier and PNP document, which may tell of a disability | Personal | Kernel | The same |
| What a CAT engine is sent: the PNP document of an attempt, and the results of the items its section presented | Personal | The engine | As agreed with whoever runs it |
| What a [marking program](#a-marking-program) fetches: the answers to mark, the recording of a voice among them | Personal | The program, and each service it calls | As the organisation agrees with whoever runs them |
| Name, reference, PNP document, and groups of a candidate | Personal | Assessment platform | The [candidate is erased](staff-guide.md#candidates), or the last examination of a candidate in no group is deleted by its [retention](staff-guide.md#have-old-examinations-deleted) |
| The identifier an erased candidate has in the kernel | Personal | Assessment platform | The kernel reports its data removed |
| A candidate's photo | Personal | Assessment platform | The candidate is erased, a staff member [removes or replaces it](staff-guide.md#candidates), the [days the organisation sets](staff-guide.md#other-settings) have passed, or an administrator presses **Stop holding photos** there, which erases every photo |
| Entries, with their rooms, context values, additional time, times, each score from elsewhere with who gave it and why, scores copied to rank them, ranks, the final ranks last told, the scores and the ranks before the last rescoring, and breaks | Personal | Assessment platform | The candidate is erased, the entry deleted, or the examination deleted, by a staff member or once the retention the organisation gives closed examinations has passed |
| The scores that an examination ranks by, of each candidate erased while ranked, and whether they could be within the cut, so that [nobody else's rank moves](staff-guide.md#candidates). They stand without a name, an identifier, or a time, yet whoever knows that one candidate alone was erased knows whose they are | Personal | Assessment platform | The examination is deleted, or ranks no more |
| Incidents, interventions, and the reason of a termination, its lifting, a move, a withdrawal, or a reinstatement, which may tell of an illness or a fraud | Personal | Assessment platform | The same |
| Marks, comments, which a candidate reads where the examination shows them, and the reason of a correction | Personal | Assessment platform, and the kernel as external scores without the comment, those of a correction with the reason | The same |
| Score reports, each with the name, the reference, and the scores it shows | Personal | Assessment platform | The same, or the report is withdrawn, which leaves its number and its times |
| Email address and name of a staff member | Personal | Assessment platform | An administrator [removes them](staff-guide.md#remove-the-name-of-someone-who-left) after the staff member left, or the [organisation is removed](operating.md#commands) |
| The roles and the language of a staff member, and the examinations and rooms they are assigned to or chosen to mark | Personal | Assessment platform | The organisation is removed, or the examination deleted |
| The name in a signature of an [examination's report](staff-guide.md#closing-and-the-report) | Personal | Assessment platform | The examination is deleted, or the organisation removed |
| The browser a staff member signed in with, and when they last used it | Personal | Assessment platform | The staff session ends, or within 1 hour of its expiry |
| How many sign-ins of a staff member failed in a row, counted for each browser they signed in with and once for all others | Personal | Assessment platform | A sign-in succeeds or is reset, or 90 days have passed since that browser signed in |
| The audit trail, which names staff members and candidate records by identifier | Personal | Assessment platform | The organisation is removed |
| Events, which name the same by identifier | Personal | Kernel and assessment platform | 90 days have passed |
| The subject claim of a learner | Personal | LTI tool | The kernel erases the candidate or deletes the delivery, or the registration is removed ([Scores](lti-tool.md#scores)) |
| Tests, items, stimuli, recordings | Confidential | Kernel | The content is deleted |
| Responses not yet acknowledged, notes, flags, the supports a candidate turned on, a mark or a question begun | Personal or confidential | The browser | [Limits](threat-model.md#limits) of the threat model |
| Passwords, sessions, credentials, codes, keys | Secret | Each service | [Keys and secrets](#keys-and-secrets) |

A retention spares no examination: to keep one for longer, an administrator raises the retention for all, or exports the results first, and the export is then theirs to delete.

A staff member who leaves is deactivated, and stays named in what they did until an administrator removes their name and address, which nothing brings back. The audit trail, marks, and interventions then name them by their identifier alone, which still tells one person from another. Three things are left as they were:

| Left | Because | Until |
|---|---|---|
| The name in the signature of a report, beside the identifier, so that whoever reads the report learns whose identifier it is | The report shows who vouched for the examination | The examination is deleted |
| A name that somebody typed, as in an incident or a comment | Only a person can tell that it is one | What holds it is erased or deleted |
| A backup from before the removal | It is a copy of the database as it was | The operator destroys it; after a restoration, [the names are removed again](operating.md#what-was-ended-since-a-backup) |

The reason of a [withdrawal](staff-guide.md#withdraw-a-result) or a reinstatement often accuses a candidate, who may dispute it, as that of a termination always does, and that of [clearing them](staff-guide.md#clear-a-candidate-of-misconduct) may accuse whoever ended the attempt. It is kept with the entry, and goes with it:

| Who | Learns the reason |
|---|---|
| Staff and credentials with `results:read` | That of a withdrawal or a reinstatement, in the [result of the attempt](staff-guide.md#read-one-result) |
| Those with `invigilation:read` | In [everything that happened](staff-guide.md#help-one-candidate) to the candidate, and in the [report](staff-guide.md#closing-and-the-report) of the examination |
| The candidate | When they ask for [what is held of them](platform-api/data-export.md#one-candidate). Their code says that they are no longer registered, and not why |
| Whoever looks up a score report | Not at all: it says that the report was withdrawn |
| Whoever reads the exported results, the audit trail, or the events | Not at all: each says that the entry was withdrawn, and not why |

The reason of a correction, and a marker's comment that [no result shows](staff-guide.md#settings), reach the candidate in the same way: when they ask for what is held of them.

The kernel keeps an answer as it was last saved, and, where a question takes several attempts, as it was last submitted. The activity trail tells when each was saved, and not what it was, so a dispute over an earlier answer cannot be settled from the record. To keep every answer would store more of a candidate's data than their score and review need.

## Keys and secrets

NIST SP 800-57 Part 1 Revision 5, table 1, suggests that a private key which signs is used for one to three years, and a key which encrypts data or authenticates for two at most. Replace each after two years at the latest, and at once when somebody who should not has read it, or somebody who had it leaves:

| Key or secret | Held by | Replaced with |
|---|---|---|
| `PROVATIA_PLATFORM_SECRET_KEY` | The assessment platform's instances, and one copy kept apart from the backups | [`provatia-platform replace-key`](operating.md#replacing-a-key) |
| `PROVATIA_CAT_CREDENTIAL_KEY` | The kernel's instances, and one copy kept apart from the backups | [`provatia-kernel replace-key`](operating.md#replacing-a-key) |
| `PROVATIA_LTI_SECRET_KEY` | The LTI tool's instances, and one copy kept apart from the backups | [`provatia-lti-tool replace-key`](operating.md#replacing-a-key) |
| The LTI tool's signing keys | The tool's database, sealed | [`provatia-lti-tool key rotate`](lti-tool.md#signing-keys) |
| An organisation's report key | The assessment platform's database, sealed | [`organization rotate-report-key`](operating.md#commands), and, where somebody has read it, [`organization revoke-report-key`](operating.md#after-a-leak) of the earlier one |
| An API credential | The one client it was issued to | A second one, issued with an expiry time; then the first is [revoked](operating.md#of-the-kernel) |
| A platform credential | The one client it was issued to | A second one, and the first is [revoked](staff-guide.md#other-settings) |
| The passwords of the database users, the credential of the bucket | The service that connects | The database's and the store's own commands, and a start of each instance |
| The password of the [copies of the backups](operating.md#a-plan-for-backups) | The machine, in `/etc/provatia/restic.env`, and one copy kept apart from them | Another place for the copies, made as the first was, which is deleted 14 days later. `restic key passwd` leaves the key that seals them as it is |
| The key of the [certificate](installing.md#the-certificate) | The proxy, from `/etc/provatia/certificates` | Each renewal, which makes another. At once with `installation/installation.sh compose exec certificate certbot renew --force-renewal` |

- The first three seal with AES-256-GCM, and the platform's also gives the digest of an access code, with HMAC-SHA-256. The LTI tool signs with RSA keys of 3,072 bits, and an organisation with Ed25519. Of an API credential and a platform credential, the service that compares it keeps the SHA-256 digest.
- A key is of one installation: a test installation has its own.
- Whoever can start an instance can read its environment. Give that to as few people as can take turns. On several machines, have the secrets put there by the secret store of the platform the services run on, such as that of the orchestrator or a vault. On [one machine](installing.md#on-one-machine) they stand in `/etc/provatia`, which its owner alone can open, as they could be read from Docker there. Keep the copy of that directory in a vault.
- A key is made by a machine, by the commands the guides name, and never typed or sent by mail.
- A replaced key is destroyed once no backup from before its replacement is kept.

### Secrets kept as they are

| Secret | In | Because |
|---|---|---|
| The key that signs a tenant's asset URLs with HMAC-SHA-256, and the key that hides its event positions | The kernel's database | Whoever reads them there reads the questions and the events beside them. The first also opens the pictures and recordings of those questions, which the object store holds, and no file of a candidate |

A position of the event log is one block of AES-256, equal for equal positions, since a client compares it. It hides from a tenant how many events the others record, and is no secret.

## Between the services

Each service speaks HTTP and leaves TLS to the [proxy in front of it](installing.md#in-front-of-the-services):

| Connection | Protected by |
|---|---|
| Browser, client, or learning platform to a service | TLS of the proxy |
| Proxy to a service | A network of one machine, as that of `installation/compose.proxy.yaml`. Between machines, a network that encrypts and lets only its members in, such as WireGuard or a service mesh: a service cannot tell that nothing does |
| LTI tool or assessment platform to the kernel | TLS, when the kernel's URL is its public `https` address, whose certificate they verify |
| A service to its database | TLS with `sslmode=verify-full`, without which a service refuses to start for a database on another machine, unless `sslmode=disable` says that the network is private |
| Kernel to the object store | TLS, when `PROVATIA_S3_ENDPOINT` is an `https` address |
| Kernel to a CAT engine, LTI tool to a learning platform | TLS always, whose certificate they verify |
| A service to its collector | Nothing: the collector runs on the same machine, and forwards over TLS |

### A marking program

An organisation may let a program mark, with a platform credential of `marks:write` ([Marking by a program](platform-api/marking.md)). Provatia neither names such a program nor sends it anything: whoever holds the credential fetches what a marker is shown, of each examination that the program is [chosen](staff-guide.md#choose-who-marks-an-examination) for and of each for which nobody is. An administrator who chooses who marks an examination keeps its answers from every other program.

| It reads | It does not read |
|---|---|
| Each answer that awaits a mark, and each it marked while it may change the mark, with the files and recordings in it, and its question, with the rubric | The candidate's name, reference, and groups |
| The two marks that an adjudication decides between, with their comments | Who gave them |
| The title of the examination, and how many answers of it are marked | The attempt, and its result |

An answer may still tell whose it is, by what it says or by the voice that says it. The organisation chose the program and each service it calls, so it answers for them:

- it has an agreement with whoever runs them, which says for how long they keep an answer and that they use it for nothing else;
- it tells its candidates, before they answer, that a program marks them and who receives their answers;
- it has their copies deleted when a [candidate is erased](staff-guide.md#candidates) or an examination deleted, by a staff member or by its [retention](staff-guide.md#have-old-examinations-deleted), since neither reaches a copy outside Provatia;
- it has a person judge the answer again when a candidate objects to a score that a program alone gave: an administrator, whose role holds `results:write`, opens the candidate's result, before its release as well as after, and [corrects the score](staff-guide.md#correct-a-score) with a reason where the program was wrong. Provatia records a correction, and not that a score was looked at and found right, so the organisation notes that itself.

## What an operator tells its customers

An organisation that buys a hosted Provatia asks these questions. The last column is the operator's to fill in:

| Asked | What Provatia does | The operator states |
|---|---|---|
| In which country is our data, and with whom? | It stays in the installation's databases and object store, but for what goes to a CAT engine, a learning platform, or a collector ([Between the services](#between-the-services)), and what a [marking program](#a-marking-program) of yours fetches | Country: …<br>Provider: … |
| Who answers for the data, and by which agreement? | Lists the data for such an agreement ([What is kept](#what-is-kept)) | Roles and agreement: … |
| Who else can read it? | One organisation never reads another's ([Threat model](threat-model.md)). Whoever administers PostgreSQL or the host reads all of it, and can change the audit trail | People with that access: … |
| How soon are we told of a leak? | Records who signed in and what they changed, in the [audit trail](platform-api/audit.md) | Within: …<br>By: … |
| When may the service be away, and where do we look? | Says that it is away in the page's place, and answers `/health/ready` with 200 while it serves | Hours a month: …<br>Address: … |
| Do your updates meet our examinations? | Attempts go on during an [update](operating.md#an-installation-by-compose); entering, launching, and the staff's pages are away for seconds, while their services are replaced | Told in advance by: …<br>Never at: … |
| How much is lost with a server, and when is it back? | Depends on [how it is installed](installing.md#how-much-is-lost-with-the-primary): with two standbys, no answer that a candidate saw as saved; with one, what it lacked; on one machine, everything since the last [backup](operating.md#backup). With a standby, candidates saved again within 11 seconds of the operator's command in a trial. Answers not yet acknowledged wait on the candidates' devices | Standbys: …<br>Backed up every: …<br>Back within: … |
| How long do people we erased stay in backups? | Erases them from the databases and the object store, not from backups, and says how to [erase them again](operating.md#what-was-ended-since-a-backup) after one is restored | Backups are kept for: … |
| How many candidates at once? | Says what each takes of the machines ([Capacity](kernel.md#capacity)) | On this installation: … |
| What do we get when we leave? | Writes everything to files, the questions as QTI packages ([Taking data out](platform-api/data-export.md#an-organisation)), and [deletes the rest](operating.md#removing-an-organisation). For a learning platform, the operator [writes the tests, the attempts, and their results to files, and deletes the rest](lti-tool.md#a-learning-platform-that-leaves) | Given within: …<br>Deleted within: …, and from backups within: … |
| What are we billed for? | Tells the operator [the attempts started in a month, and the bytes stored](operating.md#what-an-organisation-uses). The organisation finds the attempts in the [results it downloads](staff-guide.md#download-the-results) | Counted: … |
| Which phones and browsers? | Those of [Player](player.md) | |
| Who helps us on the evening of a test? | Has a [guide for staff](staff-guide.md) in English and [Indonesian](staff-guide.id.md) | Hours: …<br>Reached at: … |
| Whose name do our candidates see? | The organisation's, on the page and on score reports | Address of the page: … |
| Whose are the questions we write? | Gives them out at any time as [QTI packages](staff-guide.md#export-or-delete) | Owner: … |
| May we name a test after a testing programme? | Leaves the title to the organisation | Names allowed: … |
