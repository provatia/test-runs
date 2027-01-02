# Assessment platform

How the assessment platform works, the binary `provatia-platform`, and why, for whoever changes it, who finds its code from the [crate's README](../crates/provatia-platform/README.md) on. [Installing](installing.md) and [Operating](operating.md) say how it is run, the [API guide](platform-api/README.md) covers its HTTP API, and the specs `platform/` what it does.

```mermaid
flowchart LR
  staff["Staff member's browser"] -- "pages, /v1" --> platform
  candidate["Candidate's browser"] -- "/candidate, /v1/entry" --> platform
  service["Proctoring service, scoring engine"] -- "/v1, platform credential" --> platform
  platform["Assessment platform<br/>any number of instances"] --> db[("PostgreSQL of its own")]
  platform -- "API credential of each organisation" --> kernel["Kernel"]
  candidate -- "the attempt, candidate session token" --> kernel
```

## Pages

| Path | Served |
|---|---|
| `/v1`, `/health` | The API and the health endpoints |
| `/candidate/` | The candidate interface; at `/candidate/#` and an [access code](staff-guide.md#access-codes), as a printed QR code gives it, the same, entered with that code; at `/candidate/board.html` the score board; and at `/candidate/quit.html` the page that Safe Exam Browser leaves at, which says that the examination is over |
| `/reports/` | The lookup page of score reports, into which a number is typed, and under it at a report's number, from the candidate interface's bundle |
| Every other | The staff interface, whose page shows the screen of the path |

The files under `assets/` are named after their content and kept by a browser for a year; any other is asked for again before each use. Each page has a content security policy that names the platform's origin and the kernel's, as the [player guide](player.md#portable-custom-interactions) requires of a host page, with the hashes of the frame scripts of portable custom interactions from the bundle's `frame-script-hashes.json`; `serve` refuses a bundle without that file. No other site may frame a page, and none, the kernel included, is told the address of the page a request comes from.

## Instances

Any number of instances serves one database. Each event of the kernel and each queued row takes effect once, and a change of an entry's state wakes the requests that wait for it on every instance, through the channel `provatia_entry`. An instance that [stops](operating.md#stopping) answers each waiting request with the state it reads, and notifies the others of the changes its last requests made.

## The life of an examination

`specs/platform/examinations` "Examination states" draws the states of an examination, `specs/platform/admission` "Entry states" those of an entry, and `specs/platform/marking` "Responses to mark" those of a response to mark, each with what moves it. The reasons behind them:

| Decision | Reason |
|---|---|
| The platform never acts on `ends_at`; it closes the examination when the kernel's event log says that the delivery is closed | The kernel completes the attempts by its own clock, so a platform whose clock runs ahead ends none early |
| An examination may admit each entry as its access code is accepted, with no invigilator | A simulation is taken when its candidate chooses; the [threat model](threat-model.md#limits) says what that gives up |
| An admission asks nothing of the kernel; the candidate's Start has it start the attempt | The time runs from when the candidate has read their details and the examination, and an invigilator admits a room of any size in one transaction |
| The entries that wait, or are admitted with no open attempt, are refused 10 seconds after `closes_at`, and no attempt is started from `closes_at` on | A start asked of the kernel just before is recorded first |
| After an [outage](kernel.md#outages) of its own, which it finds by notes as the kernel does, the platform moves `closes_at` and `ends_at` of each examination and room it met, by as long as that was open meanwhile, and has the kernel move the end of the delivery; until then it refuses what those hours decide | Candidates who could not enter meanwhile enter after it, and have the time of those who had, but for a test part with hours of its own, which stay |
| A close on request terminates every attempt the kernel holds open, one no entry names included | A start whose commit failed, or whose entry was refused meanwhile, leaves such an attempt, with which the delivery could not be deleted |
| No attempt starts while every attempt of the examination is suspended | A candidate who presses Start during a fire alarm would otherwise begin as the others stop; a start that passed the check as the suspension began suspends its own attempt |
| Meanwhile no admission ends that had not before, until 24 hours after its `closes_at` or the `ends_at`, and the resumption moves each `closes_at` as an [outage](kernel.md#outages) of that length would | Whoever had not started at a fire alarm would otherwise be shut out by it. The bound closes an examination that nobody resumes, since its candidates go on in another. A suspension of one room moves nothing: in the others candidates start |
| Each suspension is kept with whom it suspended the attempt with: alone, its room, or the examination. Of those asked for since it was last resumed, the one with the fewest holds it, but that of a room which was resumed since. A resumption of more leaves it, unless nothing was suspended so widely and the request does not ask with `leave_narrower` that it stays | Whoever is held for a cause of their own, such as a telephone, would otherwise go on with the rest after a fire alarm, or as a second invigilator resumes everyone once more. Of 28 suspended one by one, a resumption of the examination means each |
| Of two requests that suspend or resume an attempt, the later decides. Each is stored under the entry's lock with a number higher than those before it, which the kernel is told as its [order](kernel-api/conventions.md#order-of-suspensions-and-resumptions). An examination keeps when it, and each of its rooms, was last suspended and resumed, where a request over many looks, under the same lock, for a later one of the opposite kind before it asks the kernel for anything | At a fire alarm the first candidate has to stop at once, and not once 10,000 have gone on. The kernel carries requests out as they arrive, and one on its way for long would undo what was asked for after it |
| An entry token that a refusal, a withdrawal, a completion, or a later one ended says so until it expires, to any later request too | A phone sleeps and a connection drops. Refused with 401, as one that has expired is, the candidate of an attempt left open overnight would be told that somebody else entered their code |
| From when a close is asked for, the examination takes no change that a closed one does not | A delivery once closed stays closed, so a window moved later would admit nobody |
| An access code is stored sealed, and as a digest keyed by the secret key, by which the entry is found | It has 60 bits: a digest without a key would give every code back to who tries all 2^60. What is sealed can be read back, so an invigilator who lost the printed list prints it again, during an examination too, and replaces no code |
| A release reads no result from the kernel | Results are final once each completion is applied and each response settled |

## Requests to the kernel

The kernel carries out a request in a transaction the platform does not share. When its answer, or the platform's commit, is lost, the request is answered with a failure, and the platform must still end up knowing what the kernel did:

```mermaid
sequenceDiagram
  participant client as Client
  participant platform as Assessment platform
  participant kernel as Kernel
  participant queue as Queue
  client->>platform: request
  platform->>platform: 1. store what is asked, and who asks
  platform->>kernel: 2. ask, under an idempotency key
  kernel-->>platform: answer
  platform->>platform: 3. one transaction: the change, its audit record and events, the stored row settled
  platform-->>client: answer
  Note over platform,queue: when it is not known what came of 2, or 3 fails, the row stays
  queue->>kernel: 2 minutes later: was it carried out?
  queue->>platform: yes: record it, for who asked. No: drop it
```

- A request repeated by its client has the effect of one: the kernel answers it as it answered the first.
- The queue waits 2 minutes, `SETTLING_TIME`, since a request to the kernel is given up within 1: it is sent again after a 503, and once after an answer lost on its way, while the repeat begins within 30 seconds. An import may take [10 minutes](#limits), and the queue waits 12, `IMPORT_SETTLING_TIME`.
- The audit record that the queue writes for a request holds the time of the request, and stands at that time in the [audit trail](platform-api/audit.md), before what was recorded since. The deletion of an examination whose retention has passed, which the queue itself asks for until the kernel answers, holds the time at which it was made.
- The queue asks for nothing that was not carried out, since an attempt suspended minutes after its request failed would surprise the room, but for what stands without the kernel's answer: a refusal outside Safe Exam Browser, a start in a suspension of its examination, a move, and the deletion of an examination whose retention has passed.

| What is asked | Stored in | The kernel carried it out when |
|---|---|---|
| A new `ends_at` or `part_schedule`, or new `browser_exam_keys` | `kernel_requests` | The delivery has it. Of two changes at once neither request knows which came last, so each one recorded counts in `end_changes`, and a request that finds the count moved asks again. One lost before the examination closed is recorded after it, since candidates may have been cut off by it |
| A close, or a deletion, of an examination | `kernel_requests` | The delivery is closed, or gone |
| A publication | `publications` | The kernel holds a delivery titled with the examination's identifier that the examination does not name. It is deleted 25 hours later, when the idempotency key that gives it to a repeat has ended |
| A suspension, a resumption, time, or a termination | `interventions` | The attempt's activity trail names the request's idempotency key |
| The suspension of an attempt outside Safe Exam Browser, or of one started in a suspension of its examination, and the completion of a moved entry's | `interventions` | It answers so: the queue asks again until it does |
| A rescoring | `rescorings` | The delivery lists the request's idempotency key among the rescorings it accepted. Its place among them is recorded: the rescoring has ended once as many have |
| The deletion of a content object | `content_deletions` | The kernel holds it no more |
| The erasure of a candidate | `erasures` | Its event log names, as removed, an erasure asked for 2 minutes after the deletion or later, which covers an attempt that a start under way at the deletion started. A [retention](staff-guide.md#have-old-examinations-deleted) that leaves a record without an entry and in no group has the queue alone ask |
| The import of a package, an assembly, a test made from a template, a question, a passage, a question set, an exchange of questions, and an outcome given where a CAT engine left it out | `unconfirmed_records` | The platform cannot tell: nothing the kernel lists names the request that made it. Its audit record, written before the kernel is asked, enters the trail as an [`_unconfirmed`](platform-api/audit.md#what-is-recorded) one, and the cohort scores of the attempt given an outcome are due again |
| What a preview creates | `previews` | The kernel holds a test, an item, or a delivery named `preview-<identifier>`, which is deleted |

A start stores nothing before the kernel is asked: asked to start an attempt of a candidate who has one open, the kernel returns that one. An import or a test whose outcome is not known leaves no event either, though its content may be in the item bank; repeated with the same `Idempotency-Key`, it is recorded and has its events.

## Following the kernel

Every instance reads the event log of each organisation's tenant after the position stored for it, waiting up to 55 seconds for an event. A page of up to 100 events is applied in two steps, `following/effects.rs` and `following/applying.rs`:

```mermaid
flowchart LR
  read["Read after<br/>the stored position"] --> ask["Ask the kernel what the events need:<br/>revoke tokens, read results"]
  ask --> apply["One transaction: apply them,<br/>and move the position from where it was read"]
  apply -- "moved" --> read
  apply -- "another instance moved it first:<br/>nothing is applied" --> read
```

| Event | Effect |
|---|---|
| `attempt.completed` | Its entry is completed, and each item that awaits a score becomes a response to mark, with [what else follows a completion](#a-completed-attempt) |
| `result.finalized`, `result.revised` | The result's numeric test outcomes are kept, with whether a rescoring left a score in it (`specs/platform/rescoring` "Scores a rescoring left"), and [what rests on them](#a-changed-result) follows; a response awaits a mark again where the version that scores it gives an outcome another range than its marks were given in, and the kernel is sent its scores again once a version gives theirs (`specs/platform/marking` "Marks in another range", "Marks that count again"); in an examination whose results are released at completion, a result has its abilities written once no response of it awaits a mark, and again when its scores change; an entry that holds another score from elsewhere (`specs/platform/entries` "Score from elsewhere") than its result gives the kernel its own again |
| `delivery.closed`, `delivery.deleted` | The examination is closed, unless a close of it is at work, and of one deleted each rescoring ends; one whose candidates read solutions and that released a result at completion has its delivery show them from then on |
| `delivery.rescored` | The version of the test that now scores the examination is kept, with how many rescorings have ended, after the last of which its results count again; `examination.rescored` is recorded, the ranks are computed, what the rescoring changed is compared with the scores and ranks copied when it was asked for, once the cohort scores, which are due again, are computed, the count of right answers is due again, and, where that version is another, each score report is checked again |
| `delivery.updated` by the kernel itself | The end it moved after an outage becomes the examination's, unless the examination's is later, which the delivery is then given |
| `outage.ended` | The outage is kept for the staff, who read it with each examination that was open then |
| `candidate.removed` | The erasure it names completes |

An event of an attempt whose examination is [deleted](#queued-work) changes nothing, also while rows of the examination are left.

When the kernel has deleted the events after the stored position, which takes 90 days, `following/recovery.rs` does what the [kernel's guide](kernel-api/events.md#how-long-events-are-kept) says, and logs a warning.

When the kernel fails for an event, those before it are applied. An event of what another client has had erased or deleted in the kernel holds up none after it: such an attempt completes its entry, with nothing to mark, and such a delivery closes its examination. An attempt may be completed before the request that started it has recorded it: the follower then asks the kernel whose attempt it is and records the start itself, as that of the candidate's admitted entry, and the request finds it recorded. An event of an attempt no entry names is passed over only when the candidate has no admitted entry in the examination, or from when a close of it is asked for, after which no start is recorded.

### A completed attempt

The kernel is asked, in this order,

1. to revoke the attempt's candidate session tokens;
2. in an examination whose results are released at completion, to give the delivery the review policy of its first release, and the attempt its own where solutions are shown at completion;
3. to take the scores from elsewhere that the entry holds;
4. for the result, and to take its abilities where the examination releases it at once and no item awaits a mark;
5. for the breaks the candidate took, where they are granted any.

The transaction then completes the entry, keeps who completed the attempt, for its candidate, the result's numeric test outcomes, and the breaks, creates the responses to mark, releases the entry, and makes the ranks of the examination due again. Where candidates may cancel a result, it is released as they keep it instead.

### A changed result

Whoever has the kernel take a score, of a mark, from elsewhere, or of the cohort, keeps the outcomes it answers with, and the follower keeps those it reads after an event, whichever is first: never an earlier revision over a later one. The same transaction has what rests on them follow: the [events of the result](platform-api/events.md#following-results), by where it stands beside what the log last said of it, the check of its score reports, and the ranks. While its examination is rescored or its cohort scores are computed that waits, and the transaction that ends the last of these does it for every result.

## Queued work

Work no request triggers has a row in `queued_work` for each organisation and kind, which the transaction that creates the work inserts, so an organisation without work costs one run in 90 days:

```mermaid
flowchart LR
  create["The transaction that creates the work<br/>queues its kind, due when the work is"] --> claim
  claim["The worker claims, for 60 s, the row due earliest<br/>among those it has a place for"] --> process["Process it in transactions of its organisation"]
  process -- "some is left" --> again["Due again when the next is,<br/>and no sooner than the interval"] --> claim
  process -- "none is left" --> gone["Delete the row"]
  process -- "failed, or the organisation is suspended" --> back["Held back 15 s, doubled each time in a row, up to 4 minutes"] --> claim
```

| Kind | Work | First due | Interval |
|---|---|---|---|
| `expired_records` | Deletes expired entry tokens, sign-in links, device cookies, staff sessions, idempotency keys, and events, the last 1,000 a transaction. Its row always stays queued | When the first expires, or after the 90 days that an event recorded from now on is kept | 15 minutes |
| `previews` | Removes what the kernel holds for a [preview](staff-guide.md#preview) | When it is ended, or 23 hours after it began | 1 minute |
| `erasures` | Asks the kernel to erase the attempts of an erased candidate record again | 1 minute after it began, and then after as long as has passed since | 1 minute |
| `closes` | Ends the admission of an examination, closes it once no attempt is open, and settles the closes [asked of the kernel](#requests-to-the-kernel) | 10 seconds after `closes_at`, and when an attempt completes after it; 2 minutes after a request | 15 seconds |
| `publications` | Deletes the deliveries that no examination names | 25 hours after the publication | 15 seconds |
| `unconfirmed_records` | Moves into the audit trail what was [asked of the kernel](#requests-to-the-kernel) and whose outcome is not known | 2 minutes after it was asked, and an import 12 | 15 seconds |
| `cohort_scores` | Computes the cohort scores of an examination, once the end of every attempt is known, no response awaits a mark, and no score from elsewhere is on its way to the kernel, and writes each its results do not hold; after a rescoring it then compares what that changed. Once a result is released, a changed entry has its own computed alone, by the scale that stands | At the close, the completion of an attempt after it, a response that settles or awaits a mark again, the end of a rescoring, a corrected score, one from elsewhere as an entry is given it and as the kernel has taken it, a change of its cohort scores after the close, a termination lifted, a request, and, while they are awaited, a withdrawal, a reinstatement, and an erasure | 15 seconds |
| `reports` | Checks the score reports of each entry queued against its results: issues those due, and withdraws those whose values changed or whose result is final no more, 100 entries a transaction, none of an examination while it is rescored or its cohort scores are computed | At a release, a [change of a result](#a-changed-result), a choice, a close that ends one, a change of a name or a reference, a withdrawal, a reinstatement, a move, a termination the kernel refused, and a change of the examination's title, outcomes read, or `score_reports` | 15 seconds |
| `ranks` | Computes the ranks of each examination in which something they depend on changed | At a change, and no sooner than 15 seconds after the last computation | 15 seconds |
| `right_answers` | Counts how often each question of an examination was answered right, and which keys the answers put in doubt, 100 candidates a request, for 10 seconds at a time. Each count begins with the first result again, so that an examination of 50,000 candidates that stays open asks the kernel 500 times a day | At the close, at the end of a rescoring, and, while an examination releases results at completion or lets candidates cancel theirs, a day after an attempt ended | 15 seconds |
| `photos` | Erases each photo of a candidate whose retention has passed since the later of its storage and the close of its record's last examination, the first 1,000 a transaction; a draft counts as closed at its `closes_at`. A photo whose record has a published examination is looked at again after the retention from then, and one whose entry or draft is deleted, or whose draft is changed, at once | When the first may be due: the retention after its storage, or after it was last looked at | 15 minutes |
| `given_scores` | Gives the kernel the scores from elsewhere that the results of completed attempts do not hold yet, 100 entries a time | 30 seconds after a change, whose request gives them itself, and at once when a result is read that holds another | 15 seconds |
| `marks` | Gives the kernel the scores that the marks and the corrections of a response give, which its result does not hold yet | 30 seconds after the mark or the correction, whose request gives them itself | 15 seconds |
| `releases` | Releases the results of an examination that releases them at completion where no completion does: those kept without a choice by its close, and those of a reinstated entry, once the kernel has given its delivery the review policy of a first release | At the close, a completion after it, or a reinstatement | 15 seconds |
| `deletions` | Deletes the closed examinations whose [retention](staff-guide.md#have-old-examinations-deleted) has passed, the first 10 closed, settles the deletions [asked of the kernel](#requests-to-the-kernel), and removes the rows left of each examination deleted, 1,000 entries a transaction, for 5 seconds at a time | When the first retention passes, as each close and each change of the retention finds it; 2 minutes after a request; at once while rows are left | 15 seconds |
| `ends`, `interventions`, `rescorings`, `content_deletions` | Settles what was [asked of the kernel](#requests-to-the-kernel) | 2 minutes after it was asked, and at once after an outage | 15 seconds; 1 minute for content |

The worker of an instance processes two rows of any kind at once, a third of `closes`, `ends`, `interventions`, or `ranks` alone, and beside them one computation of cohort scores that has taken more than 30 seconds, which leaves its place then. Of one organisation it processes at most one row of these four kinds and one of the others beside its cohort scores, so work that runs long delays no close and no rank beyond the 15 seconds the worker waits between looks; only closes that run long themselves, in every place, make another wait.

A row whose instance stops is claimed again by any other, so each kind is written to be repeated. Processing that has not ended after 50 seconds is cut off as a failure, before the claim ends. A computation of cohort scores, which begins anew each time, renews its claim instead, every 30 seconds for 30 minutes at most, and is cut off once no renewal has come through for 50. Meanwhile the cohort scores of the organisation's other examinations wait, and only where three organisations have such computations at once on one instance does the other work of all wait for the first to end.

## Locks

Two transactions that change the same rows wait for each other, and the database ends one of two that each hold what the other waits for. A transaction therefore locks in this order what it changes, and rows of one kind in the order of their identifiers:

| Order | What | Locked by, among others |
|---|---|---|
| 1 | The examination | Its change, its close, a release, an outage, an entry added, removed, moved, or given a room, a suspension or a resumption of many as it begins, the [follower](#following-the-kernel) for each result its events name, and, beside others like it, each score the kernel has taken, and each suspension and resumption of an attempt |
| 2 | The entry, and after it its entry tokens | An access code entered, an admission, the recording of a start, a suspension or a resumption before the kernel is asked, a move, a withdrawal, a termination lifted, the same two for each [result they change](#a-changed-result), an erasure |
| 3 | The candidate record | A change of a name, a list of candidates, a move, an erasure |
| 4 | The attempt of the entry | Its completion, a candidate's choice |
| 5 | The response to mark | A mark, a change of one, a correction, the [follower](#following-the-kernel) where a rescoring gives an outcome another range, or the one of an earlier mark |
| 6 | The computation of the cohort scores | Each change after which they count no more, and the computation as it begins and ends |
| 7 | The queued checks of reports | Each change of a result or a name, and the queue as it takes them |
| 8 | The report keys | A revocation, and the queue as it issues reports |
| 9 | The score reports | The same |
| 10 | The ranks of the examination | Each change of what they depend on, beside other such changes, and their computation, alone |
| 11 | The organisation | A close, beside other closes, and a change of a retention, alone |

Two requests leave this order. A list of candidates that gives an examination its first room, and an erasure that takes away its last, lock the candidate records of its other entries after their own. One that the database ends for it is answered with `503`, and its repeat finds nothing done. The removal of a deleted examination's rows locks the candidate records before the entries, which only the erasure of a record still reaches, in that order.

The transaction that checks the scope of a reading takes no lock. It only reads, and each of its statements sees the database as the first one did, so that what they read is of one moment. What a reading asks the kernel, and what it reads after that, is of a later one.

## Organisation isolation

Every row of an organisation's data carries its identifier, and every transaction takes one of two roles, so that a statement that forgets its organisation reads nothing of another:

| Role | Reads and writes |
|---|---|
| `provatia_platform_organization` | The rows of the organisation the setting `provatia_platform.organization` names, which row-level security compares; without it, none |
| `provatia_platform_directory` | What a request looks up before its organisation is known: the organisation directory, the organisation of an email address, of an access code's digest, of a score board, and of a score report's number; and the due rows of the queue |

Roles belong to the PostgreSQL cluster, so the platform's databases on one cluster share them.

## Growth

"Constant" is as many for one element as for a hundred. The test modules `growth` count each row, and `plans` shows that each query reads what it returns through an index. A page of the audit trail filtered by two members at once reads the records of the rarer one until it is full, 100,000 in 0.2 seconds: an index for each pair would be written with every act. A candidate's request checks its entry token in the transaction that does its work, and a request that asks the kernel reads the organisation's API credential in a transaction it reads in, that of its authorisation where it reads nothing else; one that needs only a test's description the instance keeps does not read it.

| Request | Statements | Requests to the kernel |
|---|---|---|
| Any, before its own | 5, which authenticate it and read its scopes | None |
| A page of a list, members added to a group, the markers of an examination chosen, candidate records or staff members imported, what there is to mark, the marks one gave | Constant | None |
| Candidate records entered | Constant | None, or 1 for the test version's description, as below, where they take along what the entries of an examination of another test state |
| A publication | Constant | 1 for the delivery, 1 for the test version's description, 1 for the versions of its items, and, the first time an instance reads them, 1 for the description of each. Where a cohort score is an ability, 1 for the document of each item, and 1 for the test's where the score names `items_of`; and once it is published, for 1 second, those of what was corrected since an examination |
| A change of an entry's settings, or of an examination's context or test | Constant | 1 for the test version's description, the first time an instance reads it, which it keeps, and 1 where the kernel did not answer the entry's start |
| The additional times of a candidate record | Constant | 1 for the description of each test version its examinations with an `ends_at` offer, 8 at a time, for 1 second in all, the first time an instance reads it, which it keeps |
| An examination read alone | Constant, one of which, until the close of one with an `ends_at`, reads each of its entries | 1 for the test version's description, the first time an instance reads it, which it keeps; of a draft, those that tell what became of its content, for 1 second; and once it was rescored, 1 for its delivery, and 1 for each question annulled by its last rescoring |
| An observation of an examination, or its counts | Constant | Its open attempts, 100 a request, for all the observations of 2 seconds |
| An access code | Constant | None |
| A candidate's read of their entry | Constant, in one transaction | None |
| A candidate's waiting request for their entry, which the end page of a terminated attempt sends to learn who ended it | Constant as it begins, in one transaction, none while it waits, and as many again each time it is woken and when its wait elapses | None |
| An admission of every waiting entry | Constant | None |
| A release or a read of a start code, and a start that checks one | Constant | None, but the start's own |
| A report of an examination, or a signature of it | Constant, and its rows grow with the entries and what happened | None |
| A move of an entry | Constant | 1 to complete its open attempt, if any, and 1 for the description of the other test version, as above, where the entry states something of its own |
| A suspension, a resumption, or time for every attempt | As many for each attempt | 1 for each attempt |
| A close | Constant | 1 for each open attempt, and the list of them |
| A page of the tests an examination may offer | Constant | 1, and, the first time a list shows a test version, 1 for its outline, which is kept |
| A page of results of an examination | Constant | 1 for each 100 completed attempts the page shows |
| A result | Constant | 1 for the result, 1 for its answers, 1 for each of its revisions but the last, 8 at a time, and, the first time an instance reads them, 1 for the test's description and 1 for that of each version of the test or of a question that a rescoring put in place; and, of each question whose options have no labels, 1 for the document of the version delivered, and 1 for that of the version that scored it, where that is another |
| A page of results of a candidate record | Constant | 1 for each examination the page shows |
| An export of results | Constant | The results of the examination, 100 attempts a request |
| An export of the answers | Constant | 2 for each attempt, 8 attempts at a time, and 1 for each version of an item they hold |
| The export of what is held about a candidate | As many more for each entry, whose record it holds as that record is read alone: few candidates ask, and seldom | 1 for each attempt it holds |
| The erasure of a candidate record | Constant | 1 |
| A candidate's results | Constant | 1 for each 100 of the entry's completed attempts, and, of each result that gained a revision since its release, 1 for each of its revisions, 8 at a time, and, the first time an instance reads it, 1 for the description of each version of the test that scored one |
| Any of these while a cohort score that a result holds is to be computed again | As above | 1 more for the test's document, the first time an instance reads it, which it keeps |
| A release | Constant | 2, and 1 for each attempt whose completion the follower has yet to apply, the first time |
| A page of a score board | Constant, once in 5 seconds for all its pages, whoever asks, and they read every released entry | 1 for the 100 completed attempts the page shows, once in 5 seconds, and, the first time, 1 for the test's description |
| A lookup of a score report, a download of its document, or a key set | Constant | None |
| The document of an examination's score reports | Constant, and 1 for each 100 of its entries | None |
| The items of an assembly, or of a question set | Constant | 1 for each item and each question set, once |
| A page of the item bank, by kind and topic too, or of the topics | Constant | 1 |
| The tests and examinations that hold a content object, or the examinations that hold a question or a passage, or offer a test | Constant, however many they are | 1 |
| What was corrected since an examination | Constant, one of which reads the marks of its settled responses | 1, and those that tell of questions annulled elsewhere, below; and once it has a settled response, 1 for what its test holds, and 1 for each version corrected, the first time an instance reads it, whose description it keeps |
| The count of a release | Constant, and one that reads the entries with an attempt | None; and of a closed examination with a result to release, 1 for what was corrected, and those that tell of questions annulled elsewhere, for 1 second |
| What became of the content of a draft | Constant | 1 for the latest version of its test, 1 for each 100 questions, passages, and question sets that it holds in an earlier version than there is, and those that tell of questions annulled elsewhere, below |
| Which questions of an examination are annulled in another | Constant | 1 for what its test holds; and for each such question, 1 for each 100 of its deliveries, the latest first, until those of the examinations concerned are met, and 1 for its description, the first time an instance reads it |
| Whom annulling a question reaches | Constant | 1 |
| A rescoring | Constant, one of which copies the score and the rank of each completed attempt | 1; and where a cohort score is an ability, 1 for the delivery and, but for an annulment, those by which a publication reads its items |
| A page of what a rescoring changed | Constant | 1 for the test version's description, as above |
| A question or a passage read | Constant | 1 for its document, 1 for its version, and, of a question about a passage, 1 for the passage |
| A question or a passage created | Constant | 1 for its root where it brings none, 1 for its document, 1 for the module where it is spoken, and 1 for the passage it is about |
| A question or a passage changed | Constant | 2 to read the latest version, 2 more to read the one it changes where that is another, 1 for its document, and 1 for the module where it is spoken; and where an import stored the latest in another root, 2 for each file that its texts name, to compare those of both roots, and at most 2 more to store it |
| A file of a question stored, or read | Constant | 1, and 1 more for a root where it is the first |
| A question set created or changed | Constant | 1 for the root of its items, 1 for each version of an item whose description is not kept, and 1 for its document |
| The questions of a test, read to exchange them | Constant | 1 for the test, 1 for its document, 1 for each 100 questions, passages, and question sets that it holds in an earlier version than there is, and, the first time an instance reads them, 1 for the test's description and 1 for that of each item version |
| Questions of a test exchanged | Constant | As the read of the test and its document, where no question or question set is named what that read asks of later versions, 1 for the root, 1 for the test, 2 to answer with its latest version, and, the first time an instance reads them, 1 for the description of the version exchanged from and 1 for that of each item version exchanged |
| A test assembled, revised, or made from a template | Constant | 1 for the root, 1 for the test, 2 to answer with its latest version, 1 for each item version whose description the instance does not keep, and, where candidates read the score of each topic, 1 for each item; for one made from a template that has a page of instructions, 1 to find the page, and 2 to store it for the organisation's first |

| Work | Statements | Requests to the kernel |
|---|---|---|
| An instance with nothing to do | Constant, however many organisations: their list every 10 seconds, and the queue every 15; 34 a minute, counted with 1 organisation and with 20 | 1 waiting read of up to 55 seconds for each organisation, since each tenant has a log of its own |
| A read of up to 100 events | Constant for each examination it concerns | 2 for each attempt completed, 1 more for each completed before the first release of an examination that releases at completion, 1 for each page of the activity trail of an attempt completed whose candidate is granted breaks, and 1 for each result finalized or revised whose attempt the read does not complete |
| The record of an outage | As many for each organisation, and for each examination it met | None, and then those of each end moved |
| A queued row | As many for each thing due | As many for each thing due |
| A check of the score reports of up to 100 queued entries | Constant for each examination they enter | 1 for the test's description and 1 for each 100 completed attempts, for each examination |
| A computation of the ranks of an examination | Constant, and they read every attempt of it | None |
| A computation of cohort scores, or of the abilities of one attempt as it is completed or its scores change | Constant, and after a rescoring 2 more for each 20 attempts | 1 for each page of results, of up to 20 attempts, twice after a rescoring; 1 for the test's description, and 1 for its document where a score names `items_of`; for an ability, the first time an instance reads them, 1 for the description of each item version, and 1 for the versions of the test's items where one is annulled; and 1 for each attempt written to, or for each 100 scores of one |
| A count of the right answers of an examination | 2 for each 100 candidates, and constant beside them | 1 for each 100 candidates, 2 for the test's description and its document, 1 for the description of each question, and 1 for the document of each that 30 candidates opened and the platform scores |

## Memory

The memory of an instance adds up from its bounds:

| For | Memory |
|---|---|
| The process, with nothing to do | 20 MiB |
| Its caches of what the kernel holds of tests and items | 21 MiB |
| Its pages of score boards, each kept for 5 seconds | 16 MiB |
| The rows of the score boards read in the last 5 seconds | 64 bytes each: 6 MiB for a board of 100,000 |
| Candidates who wait for a change | 52 kB each, of which the HTTP library's two buffers are two fifths: 496 MiB for 10,000 |
| Passwords being hashed | 19 MiB for each CPU |
| The fonts of score reports, read as it starts | 10 MiB |
| Documents of score reports being written | 0.7 MiB for each CPU, measured for a report in three scripts |
| Packages being imported, and files of questions and photos being stored | 128 MiB |
| The picture being made, of a question or of a candidate | 150 MiB, measured with three of the most pixels taken sent at once, of which an instance makes one at a time; a decoder holds 96 MiB at most |
| Results being read with their responses | [64 MiB](#limits) together, as the kernel sends them |
| Cohort scores being computed | 20 MiB for each of the two computations that run at once, measured with results of 160 items with 4 outcomes each, for 100 attempts and for 1,000 |
| **An instance with 2 CPUs, 10,000 waiting, that board, an import, a picture, the most of results, and two computations** | **990 MiB** |

A list of results, an export, and a completion pass over the responses as they arrive, and hold none; an export of the table reads and writes 100 entries at a time, and holds of the others an identifier, the release, and whether each is withdrawn, and where the examination ranks, the rank and which attempts are terminated or cancelled. The document of an examination's score reports holds a page, and where each part of those before it stands: under 1 MiB for 300 reports. Give its container 1 GiB, as `installation/compose.yaml` does: the result of one attempt, shown with its responses, is held twice besides, as values and as the answer. Exported packages, and the files of candidates, are [passed on](#limits) and add nothing.

The process of the release image took at most, in a container of 1 GiB with 2 CPUs, one step after the other:

| At work | At most | After it |
|---|---|---|
| Nothing | 19 MiB | 13 MiB |
| 10,000 waiting candidates, who stay for the steps below | 516 MiB | 495 MiB |
| 50 sign-ins at once | 535 MiB | 496 MiB |
| The import of a package of 126 MiB | 623 MiB | 497 MiB |
| Four exports of 128 MiB at once, to clients that read slowly | 509 MiB | 492 MiB |

Eight pages at once, each of 20 results with 55 MiB of essays, took 15 MiB more than an instance with nothing to do.

## Files of candidates

A question may ask for a file, such as a document or a drawing, which the [kernel](kernel.md#object-store) stores and a marker or a reviewer downloads. **Nothing scans it for viruses or other harmful code**, neither the kernel nor the platform:

| Whoever | Meets |
|---|---|
| The candidate's and the staff's browsers | No risk of running it: it is only ever a download, and a recording is played, not run |
| A marker or a reviewer who saves the file and opens it | What the file holds, or does where its extension is that of a program, such as `.exe`, as with an attachment of a stranger's email. The button that saves it names the extension |

An operator who needs the files scanned does it in one of two places:

| Place | What it catches | What to know |
|---|---|---|
| The computers of the staff who mark and review | A file as it is saved or opened | The malware protection of the computer does it, with nothing to set up at the platform |
| The object store, on each new object under `tenants/<tenant>/attempts/<attempt>/files/` | A file before anybody downloads it, when the scan is faster than the marker | The scanner may delete an object and never changes one. The response keeps naming a file so deleted, its download then fails without a reason, and the kernel logs `object store error` |

## Limits

The bounds that no spec states.

| Limit | Value |
|---|---|
| A waiting request for an entry's state, and the kernel's waiting reads | 55 seconds, 5 less than the 60 after which a proxy closes an idle connection by default |
| A request to the kernel | 10 seconds to connect and 30 seconds in all, a minute with its repeats, beyond the wait of a waiting read; for a package or a file read, 30 seconds for its head, and for one sent, 10 minutes in all, as long as the kernel gives it to [arrive](kernel.md#limits); then the request it serves is answered with 503 and `kernel_unavailable` |
| Attempts of an examination that staff suspend or resume at once | None: one follows another, and 10,000 take some 16 seconds |
| Requests to the kernel that one request, or one queued row, makes at once | 8, a quarter of the connections a kernel instance holds to its database by default |
| The result of one attempt with its responses, or an item of it | 64 MiB; a longer one is not shown, and ends an export of the answers early, while its scores are read, listed, and exported from an answer of up to 1 GiB, of which the responses are passed over |
| The answer to an import, and a description of content | 151 MB and 300 MB, more than the kernel writes for the 65,535 files of a package, and for a test that takes the most it [may](kernel.md#limits) |
| Answers of the kernel of more than 1 MiB that an instance holds while it reads them | 64 MiB together; another waits for room within the 30 seconds of its request |
| Descriptions of content, and the numbers of the items of tests, that an instance keeps | 16 MiB, and 4 MiB |
| A connection, a lock, a statement | 10, 10, and 30 seconds; then the request fails and may be repeated. A connection is waited for less long while an instance is [asked for more than it serves](kernel.md#limits). The statement that removes an organisation has no limit: it takes 9 seconds at 100,000 entries, and 59 at 400,000 |
| A request that holds a transaction and hears nothing, its database server gone without closing the connection | 50 seconds, more than a lock and a statement may take; then it is answered with 503 and `temporarily_unavailable`, its transaction rolled back. The server ends a transaction whose client is gone after as long |
| A JSON body | 2 MiB, and 30,000 values, as for the [kernel](kernel-api/conventions.md#representation); 16 KiB for signing in, a sign-in link, and the candidate endpoints, an access code and the document of a score report among them, which take one from anybody |
| A connection that lay idle | 500 milliseconds to answer, before another is opened in its place |
| Packages an instance holds while they are imported, and files of questions and photos while they are stored | 128 MiB together, by the length each request declares; one beyond them waits 30 seconds for room, and is then refused with 503, `temporarily_unavailable`, and `Retry-After: 30` |
| Exported packages and candidates' files an instance holds | None: each is sent on as the kernel sends it, for as long as no more than 30 seconds pass between two parts |
| Passwords hashed at once by an instance | One for each CPU; a request waits 10 seconds for its turn, and is then refused with 503, `temporarily_unavailable`, and `Retry-After: 10` |
| Pages of score reports drawn at once by an instance | One for each CPU, likewise; a document of many asks for each page anew, so that a candidate's own waits for one page of it at most |
| Lists of results, exports of them, and documents of an examination's score reports, that an instance answers at once | 4, and 2 of one organisation, each until its last byte is taken, likewise (`specs/platform/results` "Turns of reading results") |
| The time zone of a request for a document of a score report | 64 characters, twice the longest name of the time zone database |
| Pictures of questions, and photos of candidates, made at once by an instance | One, since it takes the most memory of all requests; another waits 10 seconds for its turn, as for passwords, and counts meanwhile with the files being stored |
| Access needs changed after a candidate started | How many entries the end of an examination may cut short (`specs/platform/attempt-settings` "Time that does not fit before the end") goes by the needs as they are now, not by those the attempt keeps from its start |
| The scores by which a rank [still counts](staff-guide.md#candidates) a candidate who was erased | They stay as they were: a rescoring, or cohort scores computed again, changes those of everyone else alone. A candidate erased while their mark is being changed, or a score of theirs is on its way, has no rank, and is counted no more. Where the rank is changed to compare another score, before the first release, whoever was erased before is counted by those of its scores that it compared then, and not at all without the first |
| The rank that an entry had before another was withdrawn, reinstated, cleared of misconduct, or given another score | Not kept, nor whether it was within the cut: its result says when the rank last changed, and what moved it stands with the result of the other |
| Versions of one question that rescorings put in place before the first of them reached a result | How the result came about names the last alone, the only one that scored it |
| A resumption of the examination that the kernel does not answer, or that stops half-way, and is asked for again without `leave_narrower` | The examination is no longer suspended by then, so where nobody else is left suspended with it, whoever was suspended by themselves goes on too. The observation says so, and a suspension holds them again |
| A release, an annulment, the reinstatement of a candidate, or the deletion of a draft, confirmed as a colleague changes what its dialog said | The staff interface reads that once more just before it asks, and then asks for nothing (`specs/platform/staff-interface/actions` "What a confirmation told still holds"). What changes between that reading and the request goes unseen: the request does not say what its sender was told |
| A closed examination read after a release and before the score reports of its results are issued, and then deleted | `score_reports_issued` counts those that are, so its reader was told too few |
| Two rescorings of one question, or a rescoring and an annulment, asked for in the same moment | Both are carried out, the later over the earlier, and the page of what the last rescoring changed names both. A request does not say what it expects to replace: its client reads the corrected content again just before it, as the staff interface does (`specs/platform/staff-interface/results` "Rescoring is of what the list said") |
