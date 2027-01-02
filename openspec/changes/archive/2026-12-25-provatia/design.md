# Design

Why Provatia is built as it is, where neither a spec, nor a guide, nor the code beside it says so. A requirement is cited as `<spec>` "Title", with the path of the spec under `specs/`.

## Context

| Fact | What follows |
|---|---|
| The source is public, and Provatia is no member of 1EdTech | A fact about a standard comes from a public document ([Public sources](../../../../conformance/README.md#public-sources), [Sources](../../../../docs/lti-tool.md#sources)) |
| No institution stated its requirements. The assessment platform assumes an examination whose outcome matters to its candidates | Its rules of admission, marking, and release are the plainest that serve one held in a supervised room or under a proctoring service |
| Most organisations bring no QTI content, and their authors are teachers who have never heard of it | Questions are written without a word of QTI on a screen |
| Most candidates of an examination start at once, and end at once | Each request of a candidate has a budget, met in a stated environment |
| QTI states in the content most of what a testing programme asks: time limits, a score for each option, branch rules, tables | What a programme adds lies around the content: how an attempt starts, what a candidate reads of a result and when, the tools of the question screen |

## Decisions

### Architecture

#### Three services, joined by public APIs alone

The LTI tool and the assessment platform are clients of the kernel, each a process with a database of its own. A process that holds only an API credential cannot reach past the API, so what these two need, every client has. No registration, password, or name enters the kernel's schema. An assessment platform that stops interrupts no attempt, since the candidate's browser calls the kernel.

*Alternative: the LTI endpoints, the staff, and the examinations inside the kernel.* Names, passwords, and marks would stand beside the scoring, and whoever needs delivery alone would carry them.

#### The candidate's browser calls the kernel at an origin of the kernel's own

No file that a package brings runs beside a staff session, and no cookie of the assessment platform reaches the kernel.

*Alternative: the candidate endpoints under a prefix of the page's origin.* It saves a connection, and the permission asked of another origin at each new address. Once an attempt, the first question would come 0.22 s sooner at 50 ms a round trip and 0.61 s at 150 ms, and the first Next 0.05 and 0.15 s (three browser engines against a stand-in, without lost packets). A proxy would have one more route that stops examinations when wrong.

#### The kernel holds what needs its transaction, its secrets, or its clock

| In the kernel | Because |
|---|---|
| Content versions, import, export, and the description of a test | One transaction fixes what an attempt is made of, and no client has to parse QTI to learn the range of a score |
| Running QTI, the candidate's view, time, and the activity trail | They decide what a candidate sees, and the score |
| Candidate session tokens, suspensions, added time, and the end of a delivery | A client acts only as often as it looks, and while it runs |
| Rescoring, and what was corrected since a delivery | An item whose greatest score changed is refused to every client without the test that counts it, so that none reads "4 of 2" |
| The calls to a CAT engine | The clock of the attempt stands still while the engine is waited for |

Who may start and how often, webhooks, statistics, quotas, and billing are left to its clients.

*Alternative: windows and attempt limits on deliveries.* Cohorts, retakes, and paid retries differ from client to client. A policy in the kernel would be too simple for most, or grow into a rules engine.

#### The types of a client are written from the description of the API

The handlers of a service generate its OpenAPI description, and the clients in Rust and in TypeScript generate their types from that as they are built. A message changed in a handler alone compiles nowhere else.

*Alternative: a crate of types that a service and its client share.* The clients in TypeScript, and those that others write, would still be made from the description, which nothing would hold to that crate.

#### Rust in the services and the libraries, TypeScript in the browser

The runtime interprets expression trees and state machines, where exhaustive matching makes a missing case a compile error, and each service ships as one static executable. The browser is given the candidate's view of an item, and the kernel alone scores.

*Alternative: TypeScript throughout, or the runtime in the browser through WebAssembly.* One language, or feedback without a request. Both gain most from a runtime that the browser shares, which would bring the answer key to the candidate's device.

#### QTI is read, run, and drawn by code of this repository

One reading of QTI holds throughout, and a wrong one is mended in one place. Any other need takes a dependency where one serves it ([Dependencies](../../../../docs/dependencies.md)).

*Alternative: an open-source QTI 3 player or model.* It would put a second reading of QTI at the centre of the product, and its components would settle how the player can be changed.

### QTI

#### All of QTI 3.0.1 runs, but what it leaves to vendors

`qti-custom-interaction`, `qti-custom-operator`, and a selection or an ordering that a vendor extends (interpretation INT-132) are kept whole and not delivered. Every other construct of a test, a section, and an item runs, and `provatia-conformance check` fails on an element or an attribute of the XSD that no fixture holds, unless `conformance/coverage-exclusions.tsv` says why.

*Alternative: what the certification guide asks at the Advanced level.* Valid content would be refused at its delivery, and what is supported would follow whichever client is in view.

#### A document holds all of its content itself

An `xi:include` is refused, and an import writes the rules of a package's own response processing template into each item that names it.

*Alternative: read both from files beside the document, each time.* What a candidate is shown, and how an answer is scored, would hang on files that no version names, and whoever reads a stored document would have to find them.

#### Reading a document validates it

The types of `provatia-qti` follow the XSD, so a document that was read is valid but for what `specs/qti/content-model` "What reading leaves to a validator" names, and each fault has its line and column. The XSD serves the tests alone.

*Alternative: validation against the XSD at run time.* `libxml2` would be a C dependency of everyone who uses the library.

*Alternative: `serde`.* It stops at the first fault of a document, and its errors name no line.

#### Outcome processing runs where something reads the outcomes

QTI runs it at each submission, over every item (QTI 3.0.1 information model, section 2.9). Each run starts from the defaults, so the last alone decides the result. Where nothing reads the outcomes before the test part ends, a submission restores its own item alone, and they are processed at that end. A rule that draws a random number counts as a reader, and so does a run that may exceed its bound of work (interpretation INT-054).

*Alternative: outcomes computed from the change of one item.* Each of QTI's expressions would need a second evaluation that agrees with the first.

### Services

#### An instance asked for too much serves some, and has the rest come later

Whoever wants a connection waits for a turn, of which there is one for each. Once a line has stood for 10 seconds, a request gives up after a quarter of a second, and a candidate's is asked to come again after 30 to 60 seconds (`specs/services/operations` "More requests than an instance serves"). One instance on half a processor answered 378 and 400 of the 400 saves and moves a second of 12,000 candidates, and 403 and 375 of the 533 of 16,000; on a slower machine 174 and 181, and 175 and 157. Given up: whoever is refused waits half a minute, though a place may be free sooner.

*Alternative: have them come again after a second.* The refusals alone then took the processor: of 16,000 candidates' 267 saves a second, the instance answered 13 in the first minutes, and then 2.

*Alternative: have them come again after 20 to 35 seconds.* It did as well but for 16,000 on the slower machine, of whose 533 it answered 96 and 122, and fewer from minute to minute.

#### An installation is PostgreSQL and an object store

The queues of work and the event logs stand beside the data, so a change commits together with its event and with the work it leaves. `LISTEN` and `NOTIFY` wake the requests that wait for one.

*Alternative: a message broker and a cache.* Two more services to run, and a change could commit without its event.

#### A service has one database

What a tenant's requests read, and what goes on across tenants, stands in one place, and grows with the processors of its server. An installation that outgrows the largest server is followed by a second one, with tenants of its own.

*Alternative: tenants on several databases of one installation.* Each command, worker, gauge, and backup would go through all of them, and a tenant's state would stand in two, which can differ.

#### A script keeps an installation on one machine

`installation/installation.sh` types what an operator would have to, since on the worst day nothing tells of a step left out. It is read before it is run, and continued by hand where it stops.

*Alternative: an executable that does the same.* It would need Docker's socket, a build, and a release before the first installation.

#### A candidate session token is a row

The kernel keeps its digest and its expiry. Deleting the row revokes it for the next request, since each reads the row in the transaction that reads the attempt. A window whose token another window's has replaced takes the attempt again, however often, since whichever window gave way might hold an answer that the kernel has not.

*Alternative: signed tokens that hold their own claims.* They would save that one lookup, need a key to manage, and could not be revoked before they expire.

#### A candidate follows the attempt through a waiting request

The kernel answers it as soon as a suspension, an elapsed limit, or a stage changes the attempt, and holds no database connection for it meanwhile. Each answer is the whole state, so an answer that is lost or an instance that stops costs one request more.

*Alternative: server-sent events or a WebSocket.* They would save a request at each change, of which an attempt sees few. After a broken connection the state would have to be asked for all the same.

*Alternative: polling.* A suspension would come late by up to the interval.

#### Work that no request triggers is a queue of the organisation

The queue holds what is left to do ([Queued work](../../../../docs/platform.md#queued-work)), so the statements of an idle instance do not grow with its organisations. The interval between two looks is chosen: it closes an examination within the 60 seconds that `specs/platform/examinations` "Closing" allows.

*Alternative: a row for each resource.* An organisation's thousands of erasures would be as many rows.

*Alternative: a transaction held open for each run, in the place of a lease.* It would keep a connection, and hold back what a vacuum may remove.

#### An act asked of the kernel is found again by the key of its request

The kernel may carry out an act of which the platform hears nothing more. The client sends the request once more under the same key. Where that fails too, the platform finds the act by the key, which the activity trail and a delivery's rescorings name for as long as they last.

*Alternative: find it by what was done, and when.* Two people who ask for the same, or another client of the kernel, are taken for one another.

*Alternative: ask the kernel what became of a key.* It forgets a key after 24 hours, and with it what a platform switched off for a weekend had left open.

#### Events and audit records are two tables of rows that nothing changes

An event tells a client that a state changed. An audit record tells an administrator who asked for what, refusals and sign-ins included. Both name people by identifier alone, so an erasure leaves each row as it was, and nothing that says whose identifier it held. A change of an examination, or of a candidate's additional time, names its fields, and tells the times, numbers, and choices among them, since who moved an end is asked with from when to when. A text is named alone, as a title may hold a person's name.

*Alternative: one table.* Every client that reads events would read who signed in, and what was refused.

#### A reader of events stops at the lowest number held

A transaction may take a place in the log and commit after one with a later place. Each holds its number as an advisory lock until it ends, and a reader stops before the lowest held ([Event visibility](../../../../docs/kernel.md#event-visibility)).

*Alternative: the oldest transaction in flight as the horizon.* It needs no lock. One that any application on the server has written in and left open would hold back the events of every tenant.

### Kernel

#### Attempt state is stored in three kinds of row

| Row | Holds | Written |
|---|---|---|
| Plan | Each item selected, in order, with its pinned version and its seed | At the start, and as an adaptive stage arrives |
| Attempt record | The state, the position, the timers, and the test's own session, which does not grow with the test | At every change |
| Item session | The variables and the state of one item | When the item is first presented, and when it changes |

*Alternative: one session for each attempt, rewritten at each save.* The bytes of a save would grow with the test.

*Alternative: plans, item sessions, and the activity trail partitioned by a hash of the attempt.* With eight partitions of each table every request of a candidate, the removal of attempts, and vacuum took more CPU. They were ahead only where 8 connections stored starts without pause, 2,450 a second against 1,850, which the starts budgeted for 25 instances reach.

#### An assembled test has a root that places items of other roots

A reference of QTI resolves within a root, and each import has a root of its own. The root of an assembled test is therefore created holding the versions it takes from others (`specs/kernel/content-repository` "Items placed in a root"). An item stays one content object, and a test takes two requests, however many items it places.

*Alternative: export the items, and import them into the root of the test.* Each assembly would add a version to each of its items, and the versions would not tell what an author changed.

#### A title is looked for in order, without an index

PostgreSQL applies a condition before the policy of row-level security only where its function is `LEAKPROOF` (PostgreSQL 17, "Row Security Policies"). Those that search a text are not, so an index would go unused. [Growth](../../../../docs/kernel.md#growth) counts what a search reads.

*Alternative: a trigram index, read by a function under a role of its own.* It takes two extensions and a role that reads every tenant's content, and helps no text of one or two letters.

#### What is read for attempts shares a stated memory

When an instance begins anew, the candidates of many tests come back together. [Capacity](../../../../docs/kernel.md#capacity) says how they are let in.

*Alternative: each test read as it is asked for.* 32 tests at the limit were read within 3.4 s on 4 CPUs, where they take 14 s one after the other, and took 3,381 MiB. The system ends an instance that has what Capacity adds up, and it begins anew before the same candidates.

#### The kernel serves the files of a package, at addresses it signs

The address of a stylesheet or a module goes on with the path that the file has in its package, so a relative reference in it resolves to the file it names ([Asset URLs](../../../../docs/kernel-api/assets.md#asset-urls)). Each address is signed for its file alone, and tells its name only where a browser needs it.

*Alternative: one signature for all files of a delivery.* Whoever is shown one picture could open those of the questions to come, and the model answers, by their names.

*Alternative: addresses that the object store signs, one for each file.* The kernel would stream nothing. A relative reference would not resolve, and a directory used as the object store would need another way.

#### Rules of an examination are settings of the delivery

One package then serves examinations that differ in them. QTI comes near each rule, and holds none whole:

| Rule | In the QTI 3.0.1 information model | What that leaves open |
|---|---|---|
| The end waits until every question is answered | `allow-skipping`, in such a part too (7.19.6) | The candidate can end the part while questions are neither submitted nor answered |
| A test part opens and closes at a time of day | Time limits, which count how long a part takes (7.40) | When it begins |

*Alternative: attributes of Provatia's own in the package.* Each examination that differs in a rule would need a package of its own.

*Alternative: an examination for each subtest.* It closes each at its time, costs a candidate an access code for each, and gives no result across them.

#### Forms are drawn from one test

A selection draws each item as likely as any other, so an author who wants fewer candidates to see an item writes more of them.

*Alternative: a limit on the share of attempts that may draw an item.* Where each of 1,000 candidates draws 4 of 10 items, no limit can go below 40 per cent, and without one the item drawn most reached 42.6 on average in 200 simulated deliveries. It would count every item, and each start would wait for the one before it.

#### Time stands still while the kernel does not serve

Each instance notes in the database every 5 seconds that it serves, and the first note after a gap records it (`specs/kernel/outages`). The database holds the last note, so that a restored backup tells how long it was away. The assessment platform keeps notes of its own (`specs/platform/outages`): while it alone is away, attempts go on, and those it would have let in lose the time.

*Alternative: staff give everyone more time.* They cannot give it to whoever's time was up meanwhile, whose attempt the first instance to come back completes.

*Alternative: an instance that served all along tells by its own clock that the database's was set forward, and leaves the ends.* Where the step is the mistake, they come early by it and complete attempts that nobody can open again, while an end that moved can be set back.

#### A break is a suspension that its candidate starts and ends

A suspension, which every client knows, already stops the clocks and keeps the answers. AccessForAll PNP 3.0 grants breaks without a number or a length, so the delivery limits their sum, and the questions leave the page meanwhile. The delivery's end stays where it is: moved for one candidate, it would hold the room, the results, and the score board for all.

*Alternative: a limit on their number.* It forbids the third short break, and leaves one of an hour.

*Alternative: a fourth state, `on_break`.* Every client that knows three would have to learn it, to treat it as `suspended`.

#### The kernel notices that a page is silent

Whoever contests a score, grants time, or signs a report needs to know how long a candidate was cut off. A connected page asks at least once a minute, so each instance keeps in memory whom it heard, one it refused for want of a connection by their token and for the 30 seconds longer that it asks them to wait at least, and writes it for all together every 20 seconds (`specs/kernel/attempts` "Attempt that is not heard of"). The table is unlogged: some 1,500 rows a second for 30,000 candidates cost no write-ahead log, and a server that crashed learns them again within a minute.

*Alternative: the page reports its own silence.* A closed page and a dead computer report nothing, and the invigilator would learn of it afterwards, on the candidate's word.

*Alternative: a column of the attempt.* Each write would make a version of the whole row, and wait for the lock that a save holds.

#### A PNP document comes with each attempt

A client sends it as it starts the attempt, and the kernel keeps it with that attempt alone.

*Alternative: a record of each candidate's needs in the kernel.* It would hold what may tell of a disability, also of candidates who take nothing, and would need the management of identities that its clients have.

#### A rescoring records an override, and scores by what the candidate was shown

The delivery records which version scores an item, and what a candidate was shown stays. Where the new version draws other template values, it scores with those the candidate had. Where it would have shown something else, the item keeps its score.

*Alternative: replace the pinned version in every plan.* An open attempt would see its question change, and what a completed one answered could not be shown again.

*Alternative: an essay's score cut to the new greatest score.* Essays given 10 and 8 of 10 would both have 8 of 8, which no marker said.

#### A faulty item is annulled without a version of it

Whoever was given it has its points, opened or not. The kernel derives them from the version in force, so the item bank holds none that gives points for nothing. An essay, and an item that does not say its greatest score, cannot be annulled: any number would be a guess.

*Alternative: a version that gives its points to any answer.* Somebody who knows QTI would have to write it, it would reward those whom a branch led past the item too, and the next test would take it.

#### A corrected test gives its scoring alone

Its outcome declarations, outcome processing, weights, variable mappings, and categories score the attempts. Whatever a candidate is shown stays that of the version delivered, and a version that differs in anything else is refused.

*Alternative: deliver the corrected version from then on.* A picture replaced under the same path would change for whoever starts later.

### Player

#### The player is layered packages, changeable at four depths

A host restyles it, rearranges its parts, replaces a component, or builds an interface of its own on the attempt controller ([Changing the player](../../../../docs/player.md#changing-the-player)). `<provatia-player>` is built from public components alone, so whatever it needs, a host can use.

*Alternative: one player with options.* Each need that its options did not foresee becomes a request for another option.

#### The player draws the mathematics that browsers leave out

QTI content holds MathML 3, of which browsers draw the part that MathML Core names. The player draws the rest with what every browser has (`specs/player/rendering` "Mathematics that browsers do not draw").

*Alternative: a library that typesets formulas, such as MathJax.* It would draw by code of its own what every browser draws already, and bring that code and its fonts to every candidate whose test holds a formula.

#### A review shows a question once

A choice says beneath its choices which the candidate gave and which is right. Any other question comes a second time, with its solution, only where the two differ.

*Alternative: each question as it was answered, and again as it is solved.* The review of a test of 110 questions would fill 220 screens, and say the same twice wherever the answer was right.

#### Highlights and notes stay on the device

A computer that fails during an attempt takes them with it (`specs/player/attempt-controller` "Highlights and notes held with the attempt"). The answers saved, which alone are scored, go on at another computer.

*Alternative: the kernel keeps them with the attempt, for its candidate alone.* One attempt of many would gain by it. It takes an endpoint, a table, and an erasure, and the threat model and the guide to data protection would answer for one more personal text.

### Assessment platform

#### Staff sign in with a password and a one-time password

An installation then needs neither an identity provider nor a mail server: an administrator hands on the link of an invitation or of a reset.

*Alternative: an institution's identity provider alone.* No password would be stored. An institution without one could not sign in.

#### Scopes part what different holders do

The role that releases results changes no score. The credential of a [shop](../../../../docs/platform-api/selling.md), whose server faces the internet, enters and withdraws candidates, and changes, closes, and deletes no examination.

*Alternative: a credential for each examination.* A stolen one would reach that examination alone. A shop would need a new secret with each tryout it begins to sell.

#### No name or reference starts as a formula does

The characters by which a spreadsheet knows a formula are refused where a name, a reference, a group, or a room enters, since OWASP's ["CSV Injection"](https://owasp.org/www-community/attacks/CSV_Injection) states that no escaping is safe for every program.

*Alternative: a quote before them in each export.* It becomes data for a program that imports the file, and Excel can remove it on a save.

#### The QTI document is the question

A question is written as an item and read back from it, with nothing kept beside it, so an item that is exported, imported, or replaced cannot disagree with its question.

*Alternative: a question stored beside its document.* It would be a second truth, and an imported item would have none.

*Alternative: QTI written in the browser.* Every other client of the API would need the same rules again.

#### An item is changed here when nothing would be lost

An item is read as a question, written again, and compared. Where the two are equal, the editor opens it, whoever wrote it. Where they differ, its page says what stands in the way.

*Alternative: open what can be opened, and keep the rest aside.* An author would change a text whose template rule or style sheet they cannot see, and learn of it from a candidate.

*Alternative: open only what was written here.* An organisation that arrives with a package of plain questions could correct none of them.

#### A save is a version, and there are no drafts on the server

What is unsent stays in the author's browser. A saved question has passed every check, so the picker of a test holds nothing unready.

*Alternative: drafts on the server.* A table, a lock or a merge, a rule for who sees them, and their removal, to save an author one thing: going on at another computer.

#### Many questions are pasted

Teachers have them in documents and spreadsheets, and the page shows each as it was read. A wrong key reads as a right one, so the page asks about a line that may be read in two ways, such as "A or C". Keys at the end of a document are matched by number: by order, one question that was not read would give each after it the key of another.

*Alternative: a template to fill and upload.* It moves the work into a file whose headings must not change, and shows a fault by the number of its row.

#### What is pasted is read from its HTML, and named where it is not certain

A paste becomes a text that its author can change, and that text alone is read. It is made from the HTML, which holds rows and cells whatever program wrote it: the plain text differs between programs, and loses powers.

A table is one of statements by its shape, in any language, and a sheet is read by its headings, and not without them: a topic in a column of its own reads as a question, and the letter of a package as its key. Anything more in a table, a letter that may be an initial, and a tick beside an option are named, not read.

*Alternative: take the likelier reading.* Fewer lines to mend, and now and then a wrong key that looks like a right one.

#### A question that will not work is imported, and its author is told

QTI lets a key name an option that the question does not have, and an item ask for a calculator that the candidate interface does not show. The answer to an import names each such item.

*Alternative: refuse the package.* Such a document is valid QTI, the package may come whole from elsewhere, and the rest of it is wanted.

#### An import stores no version of what did not change

A package holds a whole test, and is imported again for one corrected question. A version for each document would name every question corrected, and each examination would be offered them all. A document that is as the latest version is, with all it refers to, therefore gains none, and the import's root holds at its path what the path of that version holds, so that a passage corrected afterwards reaches the questions of both imports. An older package still stores what differs, and the answer names what it put back.

*Alternative: refuse a package that would bring an earlier document back.* Whoever wants the earlier question again could not import it.

#### A question has one topic, held by the kernel

A content package has a place for it, so the topic survives an export, and the kernel narrows its pages by it.

*Alternative: topics in a table of the assessment platform.* No work for the kernel. They would be lost with each export, and could not narrow the kernel's pages.

#### A preview is a preview attempt of the kernel

An author sees exactly what a candidate will.

*Alternative: draw the question in the browser as it is typed.* Nothing would have to be stored and removed. The runtime does not run in the browser, so a second renderer would show something else than the candidate's view.

#### An assembly states a class test, a template a testing programme's

An assembly has sections, each with its time, its rules, and its least score, and sums their points. Tables of scores, weights, routes, and the time of one question come with a programme's template, which is part of the release because its scoring is checked with the programme's scripts.

*Alternative: an assembly that states everything.* Ten more things would meet every author of a class test.

*Alternative: an editor of outcome processing.* Authors would write QTI's expressions.

#### Scores out of 100, scores by topic, and the pass mark are outcomes of the test

Results, ranks, reports, exports, and rescoring read them as they read any other, and an exported test keeps them.

*Alternative: computed as a result is read.* Each of these would have to choose between two numbers.

*Alternative: a pass mark as a setting of the examination.* It could change after candidates have read their results.

#### The editor and the assembly write what the Advanced level requires

The [QTI 3 Conformance Certification Guide](https://www.imsglobal.org/spec/qti/v3p0/conf), Final Release 2.0 of 2023-06-01, can be read in two ways. Section 3.1.1 says that "Advanced systems need to support the required and optional elements and attributes for interactions". Section 2.2 asks of a product that authors "content that aligns with QTI features, which could include any of the required features of the certification levels". By the second, the measure here, each required feature can be written, and these attributes cannot:

| Attribute | Of |
|---|---|
| `base`, `format`, `pattern-mask`, `placeholder-text`, `string-identifier` | Text entry and extended text |
| `max-strings`, `min-strings` | Extended text |
| `min-associations` | Gap match and graphic gap match |
| `match-group`, `match-min` | A word or a picture put in a gap, a place on a picture, a statement, and a column; `match-group` of a gap too |
| `min-choices`, `required` | Inline choice; `required` of a gap too |
| `left`, `object-label`, `top` | A picture put in a gap |
| `orientation` | Choice, whose options a class of the shared vocabulary puts in columns |
| The classes and `data-` attributes of the shared vocabulary, such as `data-prompt` | A list and a field in a text |

An item in which one of them says something is imported, previewed, and delivered, and is not opened as a question. An assessor who holds the editor to section 3.1.1 finds them missing.

*Alternative: a member for each.* Every author would meet them, and no demand of a testing programme needs one.

#### An import without groups leaves them

The import of candidate records takes a file without the column `groups`, and then changes no membership.

*Alternative: read a missing column as an empty one.* It would take everyone in the file out of all their groups.

### Examinations

#### An examination is one delivery, whatever its subjects, rooms, and sessions

Subjects are parts of its test, which an entry chooses, and a session is a room with hours of its own. All of them share one rank, one cohort, and one release, and each candidate holds one access code.

*Alternative: an examination for each subject or session.* It needs nothing new for windows and reports. A rank and a score over the cohort would hold within one alone, and a candidate who changes session would need another code.

#### Staff of a room are bound within one organisation

An assignment binds them to an examination, or to one room of it. So a programme held in hundreds of schools keeps one item bank and one set of results, and the staff of one room read nothing of another's candidates.

*Alternative: an organisation for each school.* The examinations, the items, and the results of one programme would be split across hundreds of organisations.

#### An examination names rooms, and an entry may state any other

A room that entries alone state is answered after those named, for as long as one does. A room is renamed in the change that gives the rooms, and its entries and assignments follow in the same transaction. Candidates are divided by how many each room is given, in the order of the list; where fewer are left, nobody is given one, so that of two who divide at once one is refused.

*Alternative: a table of rooms, to which entries refer.* A list would be refused for a room that nobody named before, or would leave each one typed wrongly behind.

#### An incident is of one entry, of a room, or of the whole examination

A fire alarm or a power cut happens to everybody at once. Written at one candidate, the report ties it to a person it does not concern.

An incident therefore names an entry, or a room, or neither, and is one row whichever it is; the report and the record of each entry read those that concern it. The close of an examination is likewise one event with who asked for it, and each attempt it cut off is told by it, while an end for misconduct stays an end of its own.

An incident of a room is erased with its examination alone. What staff write in it about one candidate outlives that candidate's record, so that the form asks for such words at the candidate.

*Alternative: one press that writes the same incident at each entry of the room.* The report would tell a power cut thirty times, and a word to correct it would need thirty more.

#### Access codes are read by the reference, and no answer to a list holds them

A shop enters each buyer by a reference of its own, and reads the code by it. Both requests may be repeated, so it keeps no code. Whoever was withdrawn stays so: a list cannot tell a returning buyer from one withdrawn for fraud.

*Alternative: the codes in the answer to the list.* One lost answer would lose them, and a list of 1,000 would disclose 1,000 codes to whoever corrects a room.

*Alternative: a reference without its case, as searches read it.* A shop whose `aB3` and `AB3` are two customers would show one the link of the other.

#### A locked browser is Safe Exam Browser, checked by the assessment platform and by the kernel

The player calls the kernel itself, so the kernel checks its requests as the assessment platform checks those of the entry.

*Alternative: a browser of Provatia's own.* It would be built for every system a school runs, where Safe Exam Browser is open and already installed.

*Alternative: the check at the assessment platform alone.* A candidate session token copied out of the browser would save answers from any other.

*Alternative: one configuration of the browser for all examinations of an organisation.* What it allows differs between them, such as the microphone or the choice of a file, and so does the password that leaves it. The Browser Exam Keys are computed from it, and those of a past examination would admit to the next.

#### The photos of a class are stored one by one, made small first

The browser names each file by the reference it is called, makes a copy of 400 pixels, and sends that with the operation that stores one photo. What fails is told for each, and sending all again changes nothing. A class whose photos have 4 MB each would take an hour on a line of 3 Mbit/s.

*Alternative: an archive in one request.* A lost connection would begin a gigabyte again, and its faults would need a report of their own.

### Marking and results

#### Marking is blind, by item, with one or two marks

A marker receives a response chosen at random, which names no candidate. An examination asks for one mark or for two, as IELTS does: "A minimum of two examiners will mark your Writing test, and sometimes even up to three or four" ([IDP](https://ielts.idp.com/thailand/results/how-ielts-is-marked)). The examination's tolerance settles two that lie close, and a third marker decides the rest.

*Alternative: every difference to a third marker.* On a scale of 0 to 10, marks a point apart would send much of an examination there.

#### What was decided on a mark fixes it

Until then its marker changes it: the new mark is a row of its own, and the one it replaces stays and counts no more, so that a contested score is explained by what was given, and when. A mark stands once somebody may have acted on it: a candidate, by a result it adds to; an administrator, by a correction; a third marker, who has seen both marks.

*Alternative: a time limit, such as ten minutes.* A marker who sees after forty essays that they began too strictly would need an administrator for each.

#### No answer tells a marker whether two marks agree

A marker who learned it could try one value after another until theirs does. A mark is therefore answered without where its response stands, and one that awaits an adjudicator counts as marked to those who gave its two marks. A third marker who takes the response is the one exception: neither mark can be changed any more, so its marker may conclude that the two differ, and has no other value to try.

*Alternative: say the state once the response is settled.* That it is not said would tell the same.

#### A response may await adjudication again after it was settled

Where a changed mark leaves two that give no score, the kernel still holds the score of before and calls the result final. The response keeps in `scored` that it does, and wherever the platform reads such a result, it takes it for one that awaits marking.

*Alternative: refuse such a change.* It would tell the marker how their colleague marked.

#### The markers of an examination are asked for at each request

An administrator chooses staff members and platform credentials, and while there is none, every marker marks. A choice acts at once, also on whoever is marking, and what somebody holds who marks no more is free for the others. Who leaves stays chosen, so that the examination does not open to everybody unseen, and administrators can always mark.

*Alternative: `staff_assignments`.* Its rows name a room, and none means nobody, while here none means everybody.

#### A result may be released when the attempt ends

An examination states whether its results wait for staff or are released as each attempt ends, as a practice test needs. A release changes the kernel first, by calls that a repeat does not double, and records the release last, so no candidate reads a result that is not recorded as released.

*Alternative: the score in the test's feedback at its end.* QTI allows it. The assessment platform could not hold it back, rank it, or show it again later.

#### A CAT engine's score waits for the last answers, and outlives a corrected key

An engine hears of a stage once all of it is answered, so an attempt that ends within one would keep the ability from before it. Its result waits instead, up to 7 days, for the engine to answer [a last report](../../../../docs/kernel-api/adaptive-tests.md#the-last-report). Once its session has ended, CAT 1.0 has no call that takes a corrected answer. A rescoring therefore leaves the engine's score, and the result calls it outdated until someone gives it.

*Alternative: a new session with the engine.* It would choose questions anew, and the candidate has answered others.

#### An ability counts every question given, by the parameters the items state

`specs/platform/cohort-scoring` "Ability from a two-parameter logistic model" says how one is estimated.

*Alternative: leave out what was never opened, as what a rule passed over is left out.* The rule is the same for every candidate. Here each would choose, and do best to open no question they cannot answer: the score of a candidate of TKA who opened one of 30, and answered it rightly, was 510.83 from that one alone, and 235.55 with the other 29.

*Alternative: parameters fitted from the cohort.* They need a cohort far larger than a simulation has, and the owners do not publish how they fit theirs.

*Alternative: an annulled question counts as answered right.* Its points are lifted alike for everyone, but an ability is not: it rises the more, the harder the question and the weaker the candidate, on an answer that says nothing of either.

*Alternative: a part of the points counts as wrong, or as right.* Either makes one answer of two that the author valued apart. A model of partial credit has other parameters, which no owner of a simulated programme names.

#### A cohort score counts only with the computation of everybody's

A score over the cohort compares with the scores of the same computation and with no other. So from the moment another is due, as after a corrected key, none of those written before counts, though the kernel still holds them (`specs/platform/cohort-scoring` "Cohort scores that count no more"). What the test makes of one counts no more either, which the platform reads from the rules in the test's document: the kernel names what rests on a score that is awaited, and does not know that one it holds is due again.

*Alternative: take the scores back in the kernel.* An external score can be replaced there and not taken back, and a request for each attempt, which may fail half-way, would say what one row says of the examination.

#### A cancelled result is kept after all once its score is another

A candidate cancels on the score they read. A wrong key makes that score wrong, and the correction may come after the close. The platform keeps the scores a result was cancelled on beside it, and compares them with those it holds: no deadline, no flag that a rescoring would have to set, and nothing to offer where a further rescoring takes the change back.

*Alternative: the choice opens again by itself, and the close keeps a result not chosen.* A result that its candidate cancelled would be released to them, and to whoever reads the examination, without their asking.

*Alternative: staff put it back.* They would decide on a result that is the candidate's to withhold.

#### The scale of the first release stands

Once a result is released, a score that staff correct or give changes the cohort score of its own candidate alone, by the means and spreads of the last computation, which the examination keeps (`specs/platform/cohort-scoring` "Scale of the first release"). One interview put right would otherwise move the score, the rank, and the report of everybody by an amount that says nothing of them. A rescoring changes the points of many for one reason, and computes a new scale. Whoever then lacks the score that it is computed from, is not released, and has no cohort score yet waits alone: to have everybody wait would take released scores back, and withdraw their reports, for one interview that is missing. Where the last scale counted the one who lacks it, a scale without them would move everybody else's score as surely, so a new one is refused until staff give the score or withdraw the entry.

*Alternative: a new scale with each change.* Two reports of one candidate would differ though nothing of theirs was put right, and each change would hold back the results of all until it is computed.

#### A score that decides is read by its candidate

Where a section has a least score of its own, its candidates read that section's score, whatever else the author shows them, and each score with a least one says it, before the test and beside the result (`specs/platform/test-assembly` "Least score that candidates read"). "75 of 100, Passed: No" beside another's "60 of 100, Passed: Yes" reads as an error otherwise, and nobody whom the candidate asks could explain it.

*Alternative: name the section that failed the test, and no score of it.* The candidate would learn that a mark was missed, and neither which nor by how much.

#### A correction is told from the revisions of the result

Whether a released result was corrected, and when, is read from the kernel's revisions as its candidate reads it, and only where the last is later than the release: a mark, a score given, a rescoring, and a cohort score each end in one. The lookup of a withdrawn score report says that a newer one is issued, not its number, since whoever holds the first may be nobody the candidate would show the second.

*Alternative: each of these changes stores that it corrected a released result.* Each would have to know which outcomes candidates read, and one that forgot would leave a candidate with the score they read first.

#### A correction is offered to the next examination, and never taken by itself

A draft names each question, passage, and question set that its test holds in an earlier version than there is, and its page gives it a version of the test that holds the latest (`specs/platform/staff-interface/examinations` "Corrected content before the publication"). An assembled test then takes the latest version of each question for which none was chosen, as every change of it does. One that was changed without correcting anything is named too, since nothing in a version says why it was stored: whoever publishes decides, and may publish without it. Another examination like one begins with the latest version of the test, and says so.

*Alternative: a draft offers the latest version of its test, whichever that is, until its publication.* A coordinator who read the paper through would publish another than the one they had read.

*Alternative: name only what a rescoring put in force in another examination.* A question mended before anybody sat would be given to the candidates unmended, and nobody told.

*Alternative: refuse the publication of a version with a question corrected since.* An examination that is to be the same as another's, as a make-up under the same rules, could not be held.

#### No result counts while its examination is rescored

From the request until the rescoring has ended, each result awaits it and shows no score, one that was released before included (`specs/platform/rescoring` "Results while a rescoring goes on"). Staff have just found the scores wrong, and until the last is given again no two of them compare.

*Alternative: every result as it was until the end.* Nobody would read of a released score that it is in question: a candidate would cancel a result, or show it to a school, by a score that staff know to be wrong.

#### What a rescoring changed is compared once, as it ends

The score and the rank of each result are copied with the request, before the kernel is asked, and compared once the rescoring has ended and the cohort scores and the ranks are computed. The kernel announces one end for rescorings of which one began before another had ended, so these are compared as one.

Whether a row has changed again since is read with it, from the scores and the rank that stand now, so that a mark and a computation have nothing to write here. A withdrawal and an erasure delete the row, and count it: the numbers of the rescoring stay as it ended, and the page says how many of them it no longer lists.

*Alternative: the revisions that the kernel keeps.* A list of 500 results would take 500 requests, and would miss whoever kept a score and lost a place to another.

#### A score from elsewhere is held with the entry

SKB CPNS weighs the score of SKD, which its candidates took months before (`specs/platform/entries` "Score from elsewhere").

*Alternative: a context value of the entry.* An attempt reads its context as it starts, so a score that came late or was mistyped could not be put right, and a candidate without one would count as having 0.

#### A rank is computed apart from the results that change it

One result can move every rank, so a computation reads every attempt of the examination: 0.2 seconds in the database at 10,000 entries, and 1.4 to 2.2 at 100,000, measured with 100 new results before each. The results of an interval, which is chosen, therefore share one ([Queued work](../../../../docs/platform.md#queued-work)), and what publishes a rank computes at once what is due (`specs/platform/ranks` "Ranks computed at once").

*Alternative: a computation with every page of events.* The results of 100,000 entries come in 1,000 pages, each of which would hold the organisation's other events until every rank is computed.

#### A wrong key is found by who answered right

A key is in doubt where a wrong option leads, and those who were right have the smaller share of the other points, or are fewer than 5. The queue counts it from the results, a page at a time, and keeps no candidate's answers. Each candidate counts by their first attempt, whether or not they cancelled its result: whoever has read the solutions chooses what a wrong key names, and whoever a wrong key hurts is the likeliest to cancel.

In simulated tests of 40 questions with four options, two of which the key gets wrong by an option drawn at random, with abilities and difficulties drawn from one normal distribution and guesses right 1 time in 5, it names 91 % of the wrong keys with 30 candidates and 92 % with 100, beside 2 % and 0.5 % of the right ones. With difficulties one standard deviation higher it names 78 % and 77 % beside 8 % and 3 %, and one lower 98 % and 97 % beside 0.3 % and 0.1 %.

*Limits.* A CAT engine gives whoever is right harder questions, and so a smaller share: 55 % of the right keys of questions without options were in doubt by it with 200 candidates, for which nobody being right alone counts there. A test of two stages, 1.8 standard deviations easier and harder than the first, does so as well: 11 % of such keys of its first stage are in doubt with 100 candidates, and 3 % with 1,000. Where every key is wrong, those who are right are the weaker ones in each question, and few keys are in doubt with many candidates. A wrong option then leads in more than three quarters of the questions, as in none of the simulated hard tests with right keys, and the results say so.

*Alternative: a coefficient of discrimination, with a bound.* A teacher would read a number whose error at 30 candidates is as large as itself.

#### Reading many results takes turns

2,000 exports of 1,000 results at once took more than the 256 MiB of an instance within 2 seconds, while 2,000 of any other list were answered within 123 MiB. The 4 that an instance answers at once (`specs/platform/results` "Turns of reading results") come from readings without a pause beside 500 saves a second of another organisation, budgeted at 30 ms, within the limits of the reference environment on a machine of GitHub's:

| At once, half of them exports | Answered in a minute | 99th percentile of the saves |
|---|---|---|
| None | | 5.6 ms |
| 2 | 5,752 | 14.2 ms |
| 4 | 7,487 | 22.9 ms |
| 6 | 7,526 | 25.7 ms |
| 8 | 7,308 | 36.8 ms |

*Alternative: a pool of connections for each organisation.* Connections to PostgreSQL would grow with the organisations of an installation.

### Interfaces and testing programmes

#### The browser makes and reads the workbooks of a list

A school's list is an Excel file, and Excel in Indonesian writes CSV with semicolons. The staff interface turns both into what the API takes from any program, so no file of a person's is unpacked on a server. In Chromium on a MacBook, on 2026-12-25, 5,000 rows of 200 columns were read in 2.1 s.

*Alternative: on the server, with `rust_xlsxwriter` 0.107.0 and `calamine` 0.41.0.* It reads that list in 0.2 s, takes 71 MB for each file at once of an instance's 256 MiB, and needs an endpoint for people beside the one for programs.

#### A list is read by the headings that schools give it

Schools call the same columns by a few names, which the interface holds in both languages. A list of a school also holds the gender, the date of birth, or the address, which Provatia does not keep. The page before the entry shows what each column was taken for, and names each that it left out, so that a misspelt heading is seen before anything is entered.

*Alternative: ask what each column holds, or refuse a list with another.* It is a step more for everyone, with every list, for what the heading says.

#### The first sheet of a workbook alone is read

A workbook of a school may hold a sheet for each class, and also last year's, or one that sums them up. The page names each that it did not read, and whoever wants it moves it to the first place.

*Alternative: read every sheet that has the columns.* Whoever means one class would enter the whole school.

#### The number that a school gives comes first, as the spreadsheet shows it

Of several numbers in a list, the school's own is read before the national one, and both before that of one examination, which is another at the next. One that counts the lines is read last. Excel holds a national number typed as `0051234567` as 51234567, and shows its zeros where the format is made of them; it is read as it is shown.

*Alternative: the first number in the file, and every number as its format shows it.* Two lists of one class whose columns stand otherwise would register everyone twice, and rounded scores would be entered as such.

#### The staff interface goes by the `Date` of the answers it reads

The clock of a computer in a lab may be hours off, and by it a room would be over before anybody has come. An origin server with a clock states the time with each answer (RFC 9110, section 6.6.1), and [Installing](../../../../docs/installing.md#clocks) asks for the instances and PostgreSQL to keep one time.

*Alternative: a field with PostgreSQL's time in each answer that states times.* Every screen would have to hand it on to what compares, for a difference that a time server keeps below a second.

#### The same behaviour, not the same look

A journey sheet states what a candidate can do, and never how a screen looks. Where the owner's behaviour would shut out whoever uses a keyboard or a screen reader, take time or an answer from a candidate, tell whether an answer is right, or publish a name, `programmes/demands.json` states an exception with its reason.

*Alternative: screens that copy the owner's.* They would take its design and marks, and change whenever it does.

*Alternative: an end held while a question is flagged.* The flags, which the candidate's device alone keeps, would become part of the attempt, for one programme.

#### What Provatia leaves out, and why

Each of these is recorded `outside` in `programmes/demands.json`, which names its row here:

| Left out | Because |
|---|---|
| Delivery without a connection to the installation | The answer key and the clock would sit on a machine in the room, where whoever takes or watches the examination can read and change them |
| Fingerprints, faces, and a birth date typed at the start | An invigilator checks who sits against the photo the organisation holds |
| Recordings of the candidate's camera or screen | A programme that proctors at home links a proctoring service of its own |
| A practical test or an interview that a person holds, in a room or by video | Its score enters as a score from elsewhere (decision "A score from elsewhere is held with the entry"). The simulations of IELTS hold no Speaking, which is such an interview; an answer spoken to a prompt, as in TOEFL iBT, is recorded |
| A test of colour vision | Its result holds only on a screen known to show colours true, and Provatia knows nothing of a candidate's |
| A clock that stands still until the candidate's browser has opened a question | Whoever holds the browser could hold the time. An invigilator gives more time to a candidate whose connection failed |
| Registration, a catalogue, booking, payment, documents, and who may register again | They stay in the portal or the shop of whoever holds the examination, which enters the candidates from a file or through the API |

*Alternative: leave them out of `demands.json`.* The coverage matrix would show a programme whole while its owner asks for more.

#### A reference simulation is written from its format sheet when it is taken

The repository holds the sheets alone, and whatever takes a simulation has a command write it first.

*Alternative: the simulations in the repository.* They are files that nobody edits, to write again whenever a sheet or the writer changes, and one left behind would be older than its sheet.

### Verification

#### Budgets are chosen before they are measured, and measured from the first item on

What a test counts is then held at the count measured, with a margin stated beside it ([Budgets](../../../../performance/README.md#budgets)). The budgets stand in the `performance` spec of each part. Where it does not say what one comes from:

| Budget | Source |
|---|---|
| Kernel latencies | The 100 ms in which a person perceives a response as immediate (Jakob Nielsen, *Usability Engineering*, 1993, chapter 5), but starting and completing, which happen once an attempt and do the most work |
| Kernel rates | The proportion in which an attempt makes each request: a save for each move, submitting less often, starting and completing once; and what half a CPU of a server's processor carries with room to spare, since an instance at its limit makes every candidate wait |
| A waiting read of the event log, 1 second | The limit within which a person's flow of thought is not interrupted (Nielsen, as above) |
| Access codes accepted, 75 a second for 60 seconds | The rate at which an instance starts attempts, so that entry is not the narrower step; the 99th percentile of 50 ms is a navigation's, a request of like work |
| 1,000 entries admitted, each shown the start page within 15 seconds, and their starts, made within 10 seconds, each answered within 5 | Two kernel instances start 150 attempts a second, more than 1,000 starts within 10 seconds ask; 15 and 5 seconds are chosen |
| The same room finished together, each end page and each entry within 60 seconds | The 60 seconds in which `specs/kernel/performance` "Simultaneous end" completes the attempts, to which the assessment platform adds no wait that a person would notice |
| First item shown in 2.5 s; next paint within 200 ms | What Core Web Vitals rates good for Largest Contentful Paint and Interaction to Next Paint |
| Code loaded first, and each later part | Chosen at 60 kB and 20 kB, 0.3 s and 0.1 s at the device's 1.6 Mbit/s |

*Alternative: measure after the features are complete.* A storage design that fails its budget would be found after everything was built on it.

*Alternative: a machine of a cloud provider, in the place of the container limits of the reference environment.* Whoever repeats a measurement would need an account with that provider, and pay for each run.
