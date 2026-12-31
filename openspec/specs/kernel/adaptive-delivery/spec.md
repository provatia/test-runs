# kernel/adaptive-delivery Specification

## Purpose

Defines delivery of sections whose items a CAT engine selects through CAT 1.0: the kernel's calls to the engine, and what the candidate experiences when the engine fails.

## Requirements

### Requirement: CAT engine credentials
For a test with adaptive sections, the kernel SHALL require, when the delivery is created, CAT engine credentials for each CAT engine the test references: an OAuth 2.0 client identifier, its secret, and the token endpoint that issues access tokens for them, and SHALL refuse credentials for an engine no adaptive section of the test references, a test without adaptive sections included. The API SHALL never return CAT engine credentials.

#### Scenario: Missing CAT engine credentials
- **WHEN** a client creates a delivery from a test with an adaptive section and supplies no CAT engine credentials for its engine
- **THEN** the kernel refuses the delivery and names the engine reference

#### Scenario: Credentials for a test without adaptive sections
- **WHEN** a client creates a delivery from a test without adaptive sections and supplies CAT engine credentials
- **THEN** the kernel refuses the delivery, naming the credentials' engine

#### Scenario: Retrieved delivery with CAT engine credentials
- **WHEN** a client retrieves a delivery that was created with CAT engine credentials
- **THEN** the delivery names its engines and contains no credential

### Requirement: CAT engine credentials given anew
The kernel SHALL let a client give the CAT engine credentials of a delivery, open or closed, anew for all its CAT engines at once, as when an engine's owner replaces a secret. It SHALL store them only once the token endpoint of each has granted an access token for them, and SHALL then repeat at once the calls that failed with the earlier ones, so that an attempt that waits goes on.

#### Scenario: Secret replaced during an attempt
- **WHEN** a delivery is closed while a candidate is at the first stage of its adaptive section, the token endpoint of the engine then accepts another secret alone, the candidate submits the stage and waits, and a client gives the delivery the credentials with the new secret
- **THEN** the candidate receives the next stage

#### Scenario: Credentials anew that grant no access token
- **WHEN** a client gives a delivery credentials anew whose secret the token endpoint of the engine refuses
- **THEN** the kernel refuses with `cat_engine_failed`, naming the token endpoint of the engine, and keeps the earlier credentials

#### Scenario: Credentials anew for one engine of two
- **WHEN** a client gives a delivery on two CAT engines credentials anew for one of them
- **THEN** the kernel refuses with 422, naming the engine that lacks them, and asks no token endpoint

#### Scenario: Credentials anew from two clients at once
- **WHEN** two clients read a delivery, and each gives it credentials anew with the `If-Match` of the `ETag` read, the second before the token endpoint has answered the first
- **THEN** the kernel stores the credentials of one, and refuses the other with 412 and `precondition_failed`

### Requirement: CAT engine credentials at rest
The kernel SHALL store CAT engine credentials only encrypted, under the key of `PROVATIA_CAT_CREDENTIAL_KEY`, 32 bytes written in base64, and SHALL refuse with the code `content_not_deliverable` a delivery of a test with adaptive sections while it has no key.

#### Scenario: Copy of the database with CAT engine credentials
- **WHEN** someone holds a copy of a database with a delivery that was created with CAT engine credentials
- **THEN** no row holds the client's secret

#### Scenario: Adaptive test without a key
- **WHEN** a client creates a delivery of a test with an adaptive section on a kernel whose `PROVATIA_CAT_CREDENTIAL_KEY` is not set
- **THEN** the kernel refuses, saying that it holds no key, and creates no section on the engine

### Requirement: CAT engines of a delivery
The kernel SHALL take the CAT engine credentials of at most 16 CAT engines with a delivery, one entry for each, with an engine reference and a token endpoint of at most 2,048 bytes in UTF-8 and a secret of at most 1,024 characters, and SHALL refuse with the code `content_not_deliverable` a test whose CAT engine reference is no URL or whose adaptive section's metadata file is no JSON object, which CAT 1.0 sends to the engine as one.

#### Scenario: Credentials for 17 CAT engines
- **WHEN** a client creates a delivery with CAT engine credentials for 17 engines
- **THEN** the kernel refuses with 422, naming `/cat_engine_credentials`

#### Scenario: Engine reference of more than 2,048 bytes
- **WHEN** a client creates a delivery whose test and CAT engine credentials name an engine by a reference of 2,000 characters of 3 bytes each
- **THEN** the kernel refuses with 422, naming the `engine` of the entry, and creates no section on the engine

#### Scenario: Adaptive section a CAT engine cannot be sent
- **WHEN** a client creates a delivery of a test whose CAT engine reference is `engine-a`, and one of a test whose adaptive section names a metadata file that holds `[]`
- **THEN** the kernel refuses each, naming the section, and creates no section on an engine

### Requirement: Sections created on the CAT engine
On creating a delivery, the kernel SHALL create each adaptive section on its CAT engine as CAT 1.0 defines, with an access token granted for this delivery, and SHALL refuse the delivery, ending any section already created, if an engine cannot be reached or does not accept its section. The refusal SHALL name the party that failed: the engine, or the token endpoint of its credentials.

#### Scenario: Adaptive section registered
- **WHEN** a client creates a delivery from a test with one adaptive section and supplies valid CAT engine credentials for its engine
- **THEN** the kernel sends the section's settings to the engine's Create Section endpoint and the delivery is created

#### Scenario: Delivery refused after its section was created
- **WHEN** a client creates a delivery from a test with two adaptive sections, Create Section succeeds for the first, and the engine answers Create Section for the second with an error
- **THEN** the kernel refuses the delivery and calls End Section for the first section

#### Scenario: Token endpoint refusing the client
- **WHEN** a client creates a delivery whose CAT engine credentials name a token endpoint that answers the token request with 401
- **THEN** the kernel refuses the delivery with `cat_engine_failed`, naming the token endpoint of the engine, and calls no engine

#### Scenario: Secret replaced since the last delivery
- **WHEN** a client creates a delivery, the token endpoint then accepts another secret alone, and the client creates a delivery with the earlier one while the access token granted for it is valid
- **THEN** the kernel refuses the second delivery with `cat_engine_failed`, naming the token endpoint of the engine

#### Scenario: Engine started again since the last delivery
- **WHEN** a client creates a delivery, its engine is started again and refuses the access tokens granted before, and the client creates another
- **THEN** the second delivery is created

### Requirement: Adaptive deliveries created at once
An instance SHALL hold at most 48 MiB of the files of adaptive sections it is creating on their CAT engines, as many as one section may have. A section beyond them SHALL wait up to 10 seconds before its files are read, and its delivery SHALL then be refused with 503, the code `temporarily_unavailable`, and `Retry-After`, ending any section already created.

#### Scenario: Adaptive deliveries created at once
- **WHEN** clients create four deliveries at once, each of a test whose adaptive section names three files of 16 MiB
- **THEN** each is created, and the instance has taken no more memory for them than the kernel's guide states

### Requirement: Item pool verification
On creating a delivery, the kernel SHALL compare the item pool the engine reports for each adaptive section with the items the section references and SHALL refuse the delivery when they differ.

#### Scenario: Pool mismatch
- **WHEN** the engine's Get Section response lists an item the section does not reference
- **THEN** the kernel refuses the delivery and identifies the item

### Requirement: CAT engine targets are restricted
Unless the operator has configured the kernel to allow insecure and internal engine addresses, the kernel SHALL refuse an engine or token endpoint URL that does not use HTTPS or that resolves to an address the IANA IPv4 and IPv6 Special-Purpose Address Registries mark not globally reachable, or a multicast address. It SHALL resolve and check both URLs' hosts before sending any request of a call, the token request included.

#### Scenario: Engine on an internal address
- **WHEN** a test's engine reference resolves to the private network address `10.0.0.5`
- **THEN** the kernel refuses the delivery without sending a request

#### Scenario: Engine name on an internal address with a public token endpoint
- **WHEN** a test's engine reference is a host name that resolves to a loopback address, and its credentials name a token endpoint on a public address
- **THEN** the kernel refuses the delivery without sending the token request

#### Scenario: Engine on a benchmarking address
- **WHEN** a test's engine reference resolves to `198.18.0.10`, of the benchmarking block the IPv4 registry marks not globally reachable
- **THEN** the kernel refuses the delivery without sending a request

#### Scenario: Engine without HTTPS
- **WHEN** a test's engine reference uses the `http` scheme and the operator has not allowed it
- **THEN** the kernel refuses the delivery

### Requirement: No way around the checked address of a CAT engine
The kernel SHALL follow no redirect of an engine or token endpoint, and use no proxy that its environment names, since either could lead a call to an address that the kernel has not checked.

#### Scenario: Token endpoint that redirects
- **WHEN** the token endpoint of a test's engine answers the token request with a redirect
- **THEN** the kernel refuses the delivery and sends no request to where the redirect leads

#### Scenario: Proxy in the environment
- **WHEN** the environment of the kernel names a proxy in `HTTP_PROXY`, and a client creates a delivery whose engine the kernel reaches over HTTP
- **THEN** the kernel calls the engine itself, and the proxy receives nothing

### Requirement: CAT engine URLs
In every configuration the kernel SHALL refuse an engine or token endpoint URL whose scheme is neither HTTPS nor HTTP, or that carries a user name or password, which a log of the URL would show.

#### Scenario: Engine or token endpoint URL with a password
- **WHEN** a client creates a delivery whose credentials name a token endpoint URL that carries a user name and password
- **THEN** the kernel refuses the delivery with `invalid_request` and sends no request

### Requirement: Bounded engine calls
The kernel SHALL look up the host of a CAT engine or token endpoint for at most 10 seconds, and a request to it SHALL fail when no connection is made within 10 seconds, time for a connection request retransmitted at 1, 3, and 7 seconds (RFC 6298, sections 2.1 and 5.5), or when its answer is not read within 30 seconds of the connection. A failed call is retried as "Engine failures" or "Failed ending calls" states; during delivery creation it refuses the delivery.

#### Scenario: Name server that does not answer
- **WHEN** no name server answers the lookup of the host of an engine
- **THEN** the kernel gives the lookup up after 10 seconds, and the call fails as one to a host that cannot be reached

#### Scenario: Engine that never answers
- **WHEN** the engine accepts the connection for a Submit Results call and never answers
- **THEN** the kernel treats the call as failed 30 seconds after the connection and retries it

#### Scenario: Engine that accepts no connection
- **WHEN** a client creates a delivery whose engine accepts no connection
- **THEN** the kernel refuses the delivery 10 seconds after it began to connect

### Requirement: Bounded engine answers
A request the kernel makes to a CAT engine or its token endpoint SHALL fail when its answer holds more than 1 MiB, or 16 KiB from a token endpoint, or, when it gives a stage, more than 2,000 values counted as those of a request's JSON body. A failed call is retried as "Engine failures" or "Failed ending calls" states; during delivery creation it refuses the delivery.

#### Scenario: Engine answer over 1 MiB
- **WHEN** a client creates a delivery whose engine answers Create Section with a body of more than 1 MiB
- **THEN** the kernel refuses the delivery with 502 and the code `cat_engine_failed`, and creates no delivery

#### Scenario: Stage of very many values
- **WHEN** the engine answers Submit Results with 1,000 outcome variables of 3 values each
- **THEN** the kernel treats the call as failed, before it reads the outcome variables as values

### Requirement: Calls to one engine delay no other
The kernel SHALL send at most 8 calls at once to a CAT engine from an instance, so that an engine that does not answer delays no call to another, and of the calls to one engine first those that a candidate waits for.

#### Scenario: Two engines, one silent
- **WHEN** 9 attempts wait for an engine that accepts calls and never answers, and an attempt enters an adaptive section of another engine
- **THEN** the silent engine has received 8 calls, and the other attempt is presented its first item

#### Scenario: Room that ends beside one that starts
- **WHEN** the attempts of 9 candidates end in the middle of a stage, their engine has received the last reports of 8 and answers none, and another attempt enters an adaptive section of that engine
- **THEN** the engine receives Create Session for that attempt before the ninth report

### Requirement: Results reported to a CAT engine
Submit Results SHALL report the items that `specs/qti/test-processing` "Item results for a CAT engine", or of a last report "Last report to a CAT engine", states. It SHALL carry no item the candidate has not been presented, no variable of the test, and no `context`, whether the candidate's identifier or the attempt's (`conformance/interpretations.md` INT-115).

#### Scenario: Second stage reported
- **WHEN** a candidate has answered the only item of the second stage of an adaptive section of 5 items in a linear test part
- **THEN** the engine receives a report of that item alone, with neither `testResult` nor `context`

#### Scenario: Answer reported before its submission
- **WHEN** a candidate in a nonlinear test part with individual submission answers the only item of a stage correctly and moves on without submitting it
- **THEN** the engine receives the item's result with the status `final` and a `SCORE` of 1, and the candidate can go back to the item and change the answer

### Requirement: Engine sessions during an attempt
When an attempt enters an adaptive section, the kernel SHALL create a session on the CAT engine, sending the attempt's PNP document when it has one. When a stage is exhausted, the kernel SHALL submit the stage's item results in the JSON form CAT 1.0 prescribes, with the session state the engine last returned, and SHALL present the stage the engine returns. It SHALL send either call as soon as the attempt awaits the stage.

#### Scenario: Next stage from the engine
- **WHEN** a candidate submits the last item of the current stage
- **THEN** the kernel submits the stage's results to the engine and presents the first item of the stage it returns

#### Scenario: Stages of one item each
- **WHEN** a candidate answers the items of four stages of one item each, one after the other, and the engine answers each call at once
- **THEN** the kernel presents the four stages that follow within 2 seconds in all

#### Scenario: PNP document sent to the engine
- **WHEN** an attempt with a PNP document enters an adaptive section
- **THEN** the Create Session request carries the PNP document

### Requirement: Outcomes from an engine
The kernel SHALL merge the outcome variables of the test result and of the item results an engine returns, those `specs/qti/test-processing` lets a CAT engine set, and the attempt's result SHALL hold them, declared or not. A review SHALL show its candidate none that the item does not declare. The kernel SHALL read them by their own identifiers, and not by the optional mapping of `variable-identifier-ref`.

#### Scenario: Outcome of an item in the result
- **WHEN** an engine returns `EXPOSURE` with the value 0.2 in the item result of an answered item, whose item does not declare it, and the attempt is completed
- **THEN** the item's outcomes in the result hold `EXPOSURE` with the value 0.2, and those in the candidate's review do not hold it

### Requirement: Engine calls repeated after a stop
The kernel SHALL send a call to a CAT engine again when the kernel instance that sent it stopped before recording the answer. A repeated Submit Results SHALL carry the same session state and item results, and the attempt SHALL apply the answer once. An unused engine session whose identifier the kernel holds SHALL be ended with End Session; any other is ended by its section's End Section (CAT 1.0 REST binding, Table 7.4.2b).

#### Scenario: Stop after Submit Results
- **WHEN** the kernel instance stops after sending Submit Results and before recording the answer
- **THEN** the call is sent again with the same session state and item results, and the attempt presents the returned stage once

#### Scenario: Stop after Create Session
- **WHEN** the kernel instance stops after sending Create Session and before recording the answer
- **THEN** the call is sent again, the attempt continues with the engine session the second call created, and the first session is ended by the End Section of its section

#### Scenario: Claim lost while Create Session is in flight
- **WHEN** another kernel instance sends Create Session again once the first instance's claim on the call has ended, and the first instance's answer arrives after the second was recorded
- **THEN** the attempt continues with the engine session the second call created, and the kernel calls End Session for the first

### Requirement: Engine failures
While an engine is unreachable, returns an error, or returns an answer the section cannot accept, the kernel SHALL report to the candidate that the next item is not yet available and SHALL retry the call 1 second after the first failure, then after twice the previous wait, up to 30 seconds. The attempt SHALL tell clients since when the engine fails. The wait is excluded from time, as `specs/kernel/candidate-session` "Kernel-enforced time" states.

#### Scenario: Engine outage
- **WHEN** the engine fails to answer for 2 minutes and then recovers
- **THEN** the candidate sees a waiting state for those 2 minutes, in which a client that lists the attempts reads since when the engine fails, the attempt then continues, and the section's elapsed time excludes them

#### Scenario: Item outside the pool from the engine
- **WHEN** the engine returns an item identifier the section does not reference
- **THEN** the kernel presents no item, treats the answer as a failure, and retries

#### Scenario: Retries during an outage
- **WHEN** the engine fails the first six calls of a stage
- **THEN** the kernel sends the call again 1, 2, 4, 8, 16, and 30 seconds after each failure

### Requirement: Engine that does not recover
When a CAT engine is still failing at the end of the retry period, the kernel SHALL end the adaptive section with the items already presented, continue the attempt with what follows the section, and record the engine failure on the attempt and its result. The retry period is 10 minutes, starts at the first failed call for the stage, and leaves out each outage (`specs/kernel/outages`).

#### Scenario: Engine down for the whole retry period
- **WHEN** the engine fails every call for the 10 minutes after the first failed call for a stage
- **THEN** the section ends, the attempt continues, and the result states that the section was cut short by an engine failure

### Requirement: Last report of an adaptive section
When an attempt leaves an adaptive section and owes its engine a last report (`specs/qti/test-processing` "Last report to a CAT engine"), the kernel SHALL send it by Submit Results, or as the call that the attempt awaited a stage from. Its answer SHALL set the outcomes of the attempt, or of its result, which until then awaits those declared `externalMachine`, and present no item. The attempt SHALL go on meanwhile. Of an attempt erased, or whose delivery is deleted, no report SHALL be sent.

#### Scenario: Attempt ended in the middle of a stage
- **WHEN** a candidate has answered the first of the two items of a second stage and not opened the other, and the attempt ends: by the candidate, by a client, by its time, or with its delivery
- **THEN** the engine is told of the first item alone, and until it answers, the result is `pending_external_scoring`, holds the ability the engine gave with the stage, and names it as awaited; the answer, though it names an item, makes the result `final` with the ability it gives

#### Scenario: Section left while the attempt goes on
- **WHEN** the maximum time of an adaptive section elapses in the middle of a stage, and a section of another engine follows
- **THEN** the candidate is presented an item of that section, and the result at the end of the attempt is `final` and holds the ability the first engine answered to the last report

#### Scenario: Engine that only chooses the items
- **WHEN** the attempt of a test that declares no outcome `externalMachine` is terminated in the middle of a stage
- **THEN** its result is `final` at once, and the engine is told of the item answered

#### Scenario: Candidate erased while a last report waits
- **WHEN** a client erases the candidate of an attempt whose last report the engine has refused
- **THEN** the report is not sent again, and the kernel ends the engine session

#### Scenario: Delivery deleted while a last report waits
- **WHEN** a client deletes the delivery of an attempt whose last report the engine has refused
- **THEN** the report is not sent again, and the kernel ends the section on its engine

### Requirement: No last report of a lost answer
Where the last report of an adaptive section would hold an item whose answer the kernel could not read (`specs/kernel/attempts`), of which the engine would count that nothing was answered, the kernel SHALL send none and end the engine session, and only a scorer SHALL give what the result awaits of the engine. It SHALL send one written while it could read the answer, until a rescoring reaches the attempt.

#### Scenario: Last answer that could not be read
- **WHEN** a candidate has answered the first of the two items of a second stage, neither of which has response processing, the kernel cannot read that answer, and a client terminates the attempt
- **THEN** the engine is told nothing of the item, its session is ended, and the result is `pending_external_scoring`, holds the ability the engine gave with the stage, and names it as awaited

#### Scenario: Rescoring beside a last answer that could not be read
- **WHEN** a candidate has answered a stage, whose report the engine refuses, the kernel cannot read the answer as the delivery ends with the attempt, and the delivery is then rescored with a version of the item
- **THEN** the report is not sent again, the kernel ends the engine session and the section, and the result awaits the ability still

### Requirement: Rescoring while a last report waits
Where a rescoring changes the results that a last report holds before its engine has answered, the kernel SHALL send the report with the results as they become, and SHALL NOT take the answer to the earlier ones.

#### Scenario: Key corrected while a last report waits
- **WHEN** an engine refuses the last report of an answer that scored 1, the delivery is rescored with a key by which it scores 0, and the engine then answers
- **THEN** the engine is told that the answer scores 0, and the result holds the ability it answers, is `final`, and names no outcome as outdated

### Requirement: Failed last reports
The kernel SHALL send a last report that fails again with the waits of "Engine failures", but of up to 15 minutes, or of 30 seconds where the engine refuses it, until the engine takes it or the kernel gives it up. The trail SHALL hold none of its failures.

#### Scenario: Engine down as a delivery ends
- **WHEN** a CAT engine refuses every call as a delivery ends with an attempt in the middle of a stage, and later recovers
- **THEN** the result awaits the engine's outcome until the engine has answered the last report, and only then does the kernel end the section on its engine

#### Scenario: Engine that recovers after its section was cut short
- **WHEN** a CAT engine fails for the 10 minutes after a candidate has answered a stage, and then answers
- **THEN** the result names the section as cut short and awaits the engine's outcome, and once the engine has answered the last report it holds the outcome, is `final`, and names the section still

### Requirement: Last reports given up
The kernel SHALL give a last report up 7 days after its first failure, or, where that is sooner, once the engine has refused it for 10 minutes, with 400 or 404 (CAT 1.0 REST binding, section 2.4) and no other failure between. Both periods leave out each outage (`specs/kernel/outages`). It SHALL log an `error` that names the call, the engine, what failed, the delivery, the attempt, and the engine's section and session. A client can still give the score.

#### Scenario: Engine that refuses a last report as it comes back
- **WHEN** a CAT engine answers a last report with 503 for an hour, then with 404 for less than 10 minutes, and then takes it
- **THEN** the result holds the engine's outcome and is `final`

#### Scenario: Engine that never takes a last report
- **WHEN** a CAT engine answers one last report with 503 for 7 days, another with 404 for 10 minutes, and a third with 503 and 404 in turn for 7 days
- **THEN** the kernel sends none of them any more, ends their engine sessions, and logs an `error` for each, and the results still await the engine's outcome

### Requirement: Ending engine sessions
The kernel SHALL call the CAT engine's End Session endpoint when an engine session will receive no further results: when the attempt has left its section and owes no last report, when that report is given up or its answer names further items, or when the attempt is erased, unless the engine ended the session itself by answering with no further items, after which no request names the session (CAT 1.0 implementation guide, section 4.2).

#### Scenario: Section ended by the engine
- **WHEN** the engine returns no further items and the attempt moves on
- **THEN** the kernel calls no End Session for that attempt's engine session

#### Scenario: Attempt terminated inside a section
- **WHEN** a client terminates an attempt whose candidate has opened an item of an adaptive section
- **THEN** the kernel sends the last report of the section, and then calls End Session for that attempt's engine session

#### Scenario: Attempt whose test session cannot be read
- **WHEN** a client terminates an attempt that is in the second adaptive section of its test, of which the kernel can read the item sessions and not the rest of the test session
- **THEN** the kernel calls End Session for the attempt's engine session in that section

### Requirement: Ending engine sections
The kernel SHALL call the CAT engine's End Section endpoint once for each adaptive section of a delivery: when the delivery is closed, has no open attempt left, and owes no engine a last report, or when it is deleted, whichever comes first. The deletion of a tenant ("Tenant deletion" in `specs/kernel/access`) SHALL call none for its deliveries, and SHALL drop the calls to engines not yet sent.

#### Scenario: Delivery closed
- **WHEN** a delivery with an adaptive section is closed and its last open attempt completes
- **THEN** the kernel calls End Section for that section

#### Scenario: Last attempts completed at once
- **WHEN** a delivery with an adaptive section is closed, and its last two open attempts complete at the same moment
- **THEN** the kernel calls End Section for that section once

#### Scenario: Delivery deleted without being closed
- **WHEN** a delivery with an adaptive section and no open attempts is deleted
- **THEN** the kernel calls End Section for that section

#### Scenario: Closed delivery deleted
- **WHEN** a delivery with an adaptive section is closed, its last open attempt completes, and the delivery is then deleted
- **THEN** the kernel calls End Section for that section once

#### Scenario: Tenant with an adaptive delivery deleted
- **WHEN** the operator deletes a tenant with an open delivery of an adaptive section, and the command says that what is open is deleted too
- **THEN** the kernel calls no End Section for that section

### Requirement: Failed ending calls
When an End Session or End Section call fails, the kernel SHALL send it again with the waits of "Engine failures" until it succeeds or the retry period of "Engine that does not recover" has passed, and SHALL then log an `error` naming the call, the engine, what failed, the delivery, and the engine's identifiers of the section and any session it was to end. A call whose credentials do not open under the kernel's key fails so too. A failed ending call SHALL change no attempt, result, or delivery.

#### Scenario: Engine that refuses End Section
- **WHEN** a delivery with an adaptive section is closed, its last open attempt completes, and the engine answers every End Section call for the section with an error for 15 minutes
- **THEN** the kernel sends End Section again 1, 2, 4, 8, 16, and 30 seconds after the successive failures and every 30 seconds after that, sends none once 10 minutes have passed since the first failure, and logs an `error` naming the engine reference, End Section, the delivery, the engine's identifier of the section, and the status of the last answer

#### Scenario: Ending call sealed under a lost key
- **WHEN** an operator who has lost the key records another, and a client closes a delivery with an adaptive section, whose credentials it does not give anew
- **THEN** the kernel gives End Section up once 10 minutes have passed since its first failure, and logs an `error` naming the engine reference and End Section

#### Scenario: End Session failing once
- **WHEN** a client terminates an attempt inside an adaptive section and the engine answers the first End Session call with an error and the second with success
- **THEN** the kernel sends End Session again 1 second after the failure, the attempt is completed, and nothing is logged as an `error`

### Requirement: Creation that outlasts its client
The kernel SHALL carry the creation of a delivery to its end though its client leaves, since each call to a CAT engine may take 30 seconds and a test may hold several adaptive sections, so that a repeat with the same idempotency key is answered with the delivery.

#### Scenario: Client that leaves while an engine is at work
- **WHEN** a client creates a delivery with an adaptive section, leaves before the engine has reported the section, and sends the request again with the same idempotency key once the engine has
- **THEN** the repeat is answered with the one delivery created, and the engine has created one section

### Requirement: Section of a delivery never stored
The kernel SHALL end on its engine a section it created for a delivery that a stop of the instance kept it from storing, within 2 minutes of the stop while another instance serves, and one it created for a request that repeats another still at work. A section whose identifier had not reached the kernel is not known to it, and stays on the engine.

#### Scenario: Stop between Create Section and the delivery
- **WHEN** a kernel instance is killed while it reads the item pool of a section that an engine has created for a delivery being created
- **THEN** no delivery is stored, and another instance sends End Section for the section

#### Scenario: Creation repeated while the first is at work
- **WHEN** a client creates a delivery with an adaptive section, and repeats the request with the same idempotency key before the engine has reported the section of the first
- **THEN** both requests return the one delivery created, and the kernel calls End Section for the section that it does not use
