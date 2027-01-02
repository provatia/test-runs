# kernel/attempts Specification

## Purpose

Defines the attempt, one candidate's taking of a delivery's test, as a resource that clients start, observe, intervene in, complete, and erase.

## Requirements

### Requirement: Attempt states
An attempt SHALL be in exactly one of the states `in_progress`, `suspended`, or `completed`, and SHALL change state only as shown. An attempt that is `in_progress` or `suspended` is open. A completed attempt SHALL never become open again.

```mermaid
stateDiagram-v2
  [*] --> in_progress: started
  in_progress --> suspended: suspended by a client, by a request from outside Safe Exam Browser, or by its candidate for a break
  suspended --> in_progress: resumed by a client, or a break ended by its candidate or its limit
  in_progress --> completed: ended by the candidate, test ended, terminated by a client, or the delivery's ends_at reached
  suspended --> completed: terminated by a client, or the delivery's ends_at reached
```

#### Scenario: Resuming a completed attempt
- **WHEN** a client asks to resume a completed attempt
- **THEN** the kernel refuses

#### Scenario: Resuming an attempt the delivery's end completed
- **WHEN** a client asks to resume an attempt that was suspended at its delivery's `ends_at`, 2 minutes after it
- **THEN** the kernel refuses, and the attempt is completed

#### Scenario: Suspended by a request from another browser
- **WHEN** a candidate session token of an attempt in progress of a delivery that requires Safe Exam Browser saves a response from an ordinary browser (`specs/kernel/safe-exam-browser` "Attempt suspended on a failed check")
- **THEN** the attempt is `suspended` until a client resumes it

### Requirement: Starting an attempt
The kernel SHALL start an attempt in an open delivery for a candidate identifier the client supplies, returning the attempt and a candidate session token. A candidate SHALL have at most one open attempt in a delivery: for a candidate who has one, in an open or a closed delivery, the kernel SHALL return that attempt in its current state with a new candidate session token. It SHALL then check the request as it would the start of that attempt, and take nothing from it but the candidate.

#### Scenario: New attempt
- **WHEN** a client starts an attempt for a candidate with no open attempt in an open delivery
- **THEN** the kernel returns a new attempt in progress and a candidate session token

#### Scenario: Existing suspended attempt
- **WHEN** a client starts an attempt for a candidate who has a suspended attempt in the same delivery
- **THEN** the kernel returns that attempt, still suspended, with a candidate session token

#### Scenario: Returning to an open attempt after close
- **WHEN** a client starts an attempt in a closed delivery for a candidate who has an open attempt there
- **THEN** the kernel returns that attempt

#### Scenario: Different PNP document for an open attempt
- **WHEN** a candidate's open attempt was started without a PNP document and a client starts an attempt for the candidate in the same delivery with a PNP document that activates `magnification`
- **THEN** the kernel returns the open attempt without a PNP document

#### Scenario: Start repeated after a rescoring
- **WHEN** a candidate's open attempt was started with a value of the context variable `COHORT`, a rescoring puts in the place of the item that declares it a version that does not, and a client sends the start again
- **THEN** the kernel returns the open attempt

#### Scenario: Two starts at once
- **WHEN** two clients start an attempt for the same candidate in the same delivery at the same moment
- **THEN** both receive the same attempt, each with its own candidate session token

### Requirement: Start of an attempt that would present nothing
The kernel SHALL refuse with 409 and `nothing_presented`, and SHALL record nothing of, a start of an attempt that would present no item, since the pre-conditions of its test, with the context values given, pass over every test part that has not closed.

#### Scenario: Candidate who has chosen no part
- **WHEN** a client starts an attempt of a test whose parts `physics` and `chemistry` are each presented where the context variable `SUBJECTS` holds their identifier, first with no value for it, and then with `chemistry`
- **THEN** the kernel refuses the first start with 409 and `nothing_presented`, starting no attempt, and the second starts one at the first item of `chemistry`

#### Scenario: Chosen part that closed before the start
- **WHEN** a client starts an attempt for a candidate who chose `physics` alone, 30 seconds after `physics` closed and while `chemistry` is open
- **THEN** the kernel refuses with 409 and `nothing_presented`

### Requirement: Admission
The kernel SHALL NOT decide who may attempt a delivery, when, or how many times: a start request for an open delivery SHALL be accepted whatever attempts the candidate has made before.

#### Scenario: Second attempt by the same candidate
- **WHEN** a client starts an attempt for a candidate who has already completed one in the same delivery
- **THEN** the kernel starts a new attempt

### Requirement: Candidates are opaque identifiers
The kernel SHALL identify a candidate only by an opaque identifier chosen by the client and SHALL NOT require or store a candidate's name, email address, or anything else that says who the identifier stands for.

#### Scenario: Unknown candidate identifier
- **WHEN** a client starts an attempt with a candidate identifier the kernel has never seen
- **THEN** the attempt starts without any candidate registration step

### Requirement: Context for the attempt
The kernel SHALL accept, with the request that starts an attempt, an environment identifier and values for the context variables the test or its items declare, and SHALL make them, with the test's QTI identifier and the candidate identifier, the context of every item session of the attempt. It SHALL refuse with 422, naming each, a value that not every declaration of its variable takes, one of a variable without a declaration, and one of `QTI_CONTEXT`.

#### Scenario: Environment identifier
- **WHEN** an attempt is started with the environment identifier `lab-3` and an item's response processing reads `QTI_CONTEXT.environmentIdentifier`
- **THEN** it obtains `lab-3`

#### Scenario: Declared context variable
- **WHEN** an attempt is started with the value `"B2"` for the context variable `COHORT` that an item declares, and the item's response processing reads `COHORT`
- **THEN** it obtains `"B2"`

#### Scenario: Context values that no declaration takes
- **WHEN** a client starts an attempt with an integer for `COHORT`, which an item declares as a string, a value of `QTI_CONTEXT`, and one of `REGION`, which nothing declares, for a candidate without an open attempt, and again once the candidate has one
- **THEN** the kernel refuses both requests, naming the three, and starts no attempt

### Requirement: Issuing candidate session tokens
The kernel SHALL issue a new candidate session token for any attempt, open or completed, at a client's request. A candidate session token issued earlier for the attempt SHALL stay valid until it expires, unless the request asks the kernel to revoke the earlier ones, in which case the new candidate session token SHALL be the only one of the attempt the kernel accepts.

#### Scenario: Candidate session token for review
- **WHEN** a client requests a candidate session token for a completed attempt
- **THEN** the kernel issues one with which the candidate can review that attempt as the review policy allows

#### Scenario: Candidate session token expired mid-attempt
- **WHEN** a client requests a candidate session token for an attempt in progress whose earlier one has expired
- **THEN** the kernel issues one and the candidate continues the same attempt

#### Scenario: Earlier candidate session token after a new one
- **WHEN** a client issues a second candidate session token for an attempt in progress, and the candidate then saves a response with the first
- **THEN** the kernel records the response

#### Scenario: Earlier candidate session token after a new one that revokes
- **WHEN** a client issues a second candidate session token for an attempt in progress, asking the kernel to revoke the earlier ones, and the candidate then saves a response with the first and another with the second
- **THEN** the kernel refuses the first save as unauthenticated, changing nothing of the attempt, and records the second

#### Scenario: Two new candidate session tokens at once
- **WHEN** a client asks at once for two candidate session tokens of one attempt, each revoking the earlier ones
- **THEN** the kernel issues both, and accepts only the one issued last

### Requirement: Preview attempts
The kernel SHALL start a preview attempt when the client asks for one. A preview attempt SHALL behave for the candidate as any other attempt and SHALL be marked as a preview on the attempt and on its result; its events carry the mark that `specs/kernel/events` "Event log" states.

#### Scenario: Preview of a test by an author
- **WHEN** a client starts a preview attempt and completes it
- **THEN** the attempt's result holds the same outcomes an unmarked attempt with the same responses would, and the attempt, its result, and its events are marked as preview

### Requirement: Observing attempts
The kernel SHALL return to a client the state of an attempt, its current position, the time remaining in each active timed unit, as `specs/kernel/candidate-session` "Kernel-enforced time" defines it, and the number of items presented and responded to, and SHALL list the attempts of a delivery, filterable by candidate identifier and state.

#### Scenario: Monitoring an examination
- **WHEN** a client lists the attempts in progress of a delivery
- **THEN** each is returned with its current position and remaining time, and without its PNP document

### Requirement: Attempt that is not heard of
The kernel SHALL return with an attempt in progress, or suspended but for a break, since when it has heard nothing of the candidate, once that is more than 90 seconds: since their last request, or 30 seconds after one that the kernel was too busy to serve, or since the attempt was started or last resumed, or an outage ended that met them connected, if that is later. It SHALL return it no longer within 20 seconds of their next request. No request of a candidate SHALL write or wait for it.

#### Scenario: Network gone for nine minutes
- **WHEN** a candidate's last request comes at 09:12:00, a client lists the attempts of the delivery at 09:21:00, the candidate's next request comes then, and the client lists them again 20 seconds later
- **THEN** the first list says that nothing has been heard of the attempt since 09:12:00, and the second does not

#### Scenario: Page that asks for nothing new
- **WHEN** a candidate reads one question for 10 minutes, and their page asks each 55 seconds whether anything has changed
- **THEN** no list says that nothing is heard of the attempt

#### Scenario: Candidate whom a busy instance refuses
- **WHEN** nothing is heard of a candidate for 9 minutes, and their next request is refused with 503, since the instance has no connection to the database for it
- **THEN** 20 seconds after the instance has one again, no list says that nothing is heard of the attempt, and its trail records a reconnection at that request

#### Scenario: Page that waits as a busy instance asks
- **WHEN** a candidate's request is refused so after it has waited for a change, and their page asks again 90 seconds later
- **THEN** no list says meanwhile that nothing is heard of the attempt

#### Scenario: Outage while a candidate is connected
- **WHEN** an outage of the kernel lasts from 09:12:00 to 09:22:00, and nothing is heard of a candidate until 09:24:00
- **THEN** a client that lists the attempts at 09:24:00 reads that nothing has been heard since 09:22:00

#### Scenario: Database server that crashed
- **WHEN** the kernel's database server crashes and starts again while a candidate's page is closed
- **THEN** no list says that nothing is heard of the attempt until the candidate has sent another request

### Requirement: Suspending and resuming
The kernel SHALL suspend an attempt in progress and resume a suspended attempt at a client's request, an attempt that awaits a stage of an adaptive section included. While suspended, the attempt SHALL accept no candidate request but reading its state, the repeat of a save it recorded before, which changes nothing (`specs/kernel/candidate-session` "Repeated saves are applied once"), and what "Changes given before a suspension" states; its time stops.

#### Scenario: Incident during an examination
- **WHEN** a client suspends an attempt with 30 minutes remaining and resumes it an hour later
- **THEN** the candidate continues with 30 minutes remaining

#### Scenario: Candidate save while suspended
- **WHEN** a candidate saves a response to an attempt that a client suspended more than 90 seconds before
- **THEN** the kernel refuses and reports that the attempt is suspended

#### Scenario: Suspension while a stage is awaited
- **WHEN** a client suspends an attempt that awaits a stage of an adaptive section, the stage arrives while the attempt is suspended, and the client resumes it
- **THEN** the attempt is suspended until resumed, and the candidate then continues at the first item of the stage

### Requirement: Order of suspensions and resumptions
A request that suspends or resumes an attempt MAY state its `order`, a number higher than that of each such request its client asked for before. Of those that state one, the kernel SHALL let the highest decide, in whichever order they arrive: it SHALL refuse one lower than the highest taken with 409 and `stale_order`, and change nothing. One that it refuses since the attempt stands so already SHALL count as taken. A request without an `order` SHALL be carried out as it arrives.

#### Scenario: Three requests in every order of arrival
- **WHEN** a client asks for a suspension with the order 1, a resumption with 2, and a suspension with 3, or for any other three, and they reach the kernel in any order
- **THEN** the attempt stands as the request with the order 3 asked, and each that arrives after one with a higher order is refused with `stale_order`

#### Scenario: Request taken though it changes nothing
- **WHEN** an attempt is suspended with the order 2, its suspension with the order 4 is refused with `attempt_suspended`, and its resumption with the order 3 arrives
- **THEN** the resumption is refused with `stale_order`, and the trail holds the first suspension alone

#### Scenario: Request without an order
- **WHEN** an attempt was resumed with the order 4, and a client suspends it without an order
- **THEN** it is suspended

#### Scenario: Request repeated after a later one
- **WHEN** a suspension with the order 1 was carried out, and a resumption with 2, and the suspension is repeated with its idempotency key
- **THEN** the kernel returns the attempt in progress

#### Scenario: Suspension and resumption at once
- **WHEN** a resumption with the order 1 and a suspension with the order 2 arrive at once
- **THEN** the attempt is suspended

### Requirement: Changes given before a suspension
For 90 seconds after a client has suspended an attempt without a reason, the kernel SHALL record a change to an item, a save, an upload, a comment, or a play, as it does while the attempt is in progress, since what the candidate gave before the suspension may arrive after it. The attempt SHALL stay suspended, with no time passing. The kernel SHALL record none in a break, after a suspension of its own, or while the attempt awaits a stage or a test part.

#### Scenario: Answer on its way at a pause
- **WHEN** a client suspends an attempt, and the save of an answer that the candidate gave before arrives 80 seconds later
- **THEN** the kernel records the answer, the attempt stays suspended, and it goes on with the time that was left at the suspension

#### Scenario: Suspended for a request from outside Safe Exam Browser
- **WHEN** a client suspends an attempt with the reason `safe_exam_browser_required`, and the save of an answer arrives a second later
- **THEN** the kernel refuses it and reports that the attempt is suspended, as after its own suspension for that reason

#### Scenario: Recording on its way at a pause
- **WHEN** a client suspends an attempt while a recording is being uploaded, whose last byte arrives 80 seconds later, or 91
- **THEN** the kernel records the first, and refuses the second and reports that the attempt is suspended

#### Scenario: Submission as the examination is paused
- **WHEN** a submission, a move, the end, or a request for the item arrives 80 seconds after a client suspended the attempt
- **THEN** the kernel refuses it, reports that the attempt is suspended, and changes nothing

#### Scenario: Two windows at a pause
- **WHEN** a candidate answers a question in one window and later in another, a client suspends the attempt once the kernel has the later answer, and the earlier one arrives
- **THEN** the kernel refuses the earlier one as based on an earlier revision, and the later one stays

#### Scenario: At another computer within the pause
- **WHEN** a client suspends an attempt, and issues a candidate session token for another computer that revokes the earlier ones, and an answer arrives from the first computer and then one from the other
- **THEN** the kernel refuses the first, and records the second

### Requirement: Granting time
The kernel SHALL add time to the maximum time of one timed unit of an open attempt, as `specs/kernel/candidate-session` "Kernel-enforced time" defines it, at a client's request naming the unit by its QTI identifier. The kernel SHALL refuse a grant of more than 86,400 seconds, so that a mistyped number cannot extend an examination by years, and a grant after which the time remaining in the unit would end past the latest moment the kernel's clock represents; grants to one unit add up.

#### Scenario: Extra time for one candidate
- **WHEN** a client grants 10 minutes to the timed unit `algebra-1`, the test of an attempt
- **THEN** the attempt's remaining test time increases by 10 minutes

#### Scenario: Grant past the clock's range
- **WHEN** a client grants time to a timed unit until its remaining time would end past the latest moment the kernel's clock represents
- **THEN** the kernel refuses that grant and the remaining time stays as it was

### Requirement: Time granted to a unit that has ended
The kernel SHALL refuse, with 409 and the code `timed_unit_ended`, a grant of time to a test part, a section, or an item reference that has ended, that the candidate has left and cannot return to, or that the attempt does not present, since it would give the candidate no time.

#### Scenario: Grant to a section that has ended
- **WHEN** a client grants 600 seconds to a section whose maximum time has ended it
- **THEN** the kernel refuses with 409 and the code `timed_unit_ended`, and the attempt stays as it was

### Requirement: Completing an attempt
The kernel SHALL complete an attempt when the candidate ends it, when the test ends, when a client terminates it, or at its delivery's `ends_at` (`specs/kernel/deliveries` "End of a delivery"). A completed attempt SHALL accept no further response.

#### Scenario: Candidate ends the attempt
- **WHEN** a candidate ends an attempt
- **THEN** the attempt is completed and a result is produced

#### Scenario: Termination by a client
- **WHEN** a client terminates an open attempt
- **THEN** the attempt is completed with the responses recorded so far

#### Scenario: End of the delivery
- **WHEN** a delivery's `ends_at` passes while an attempt of it is in progress
- **THEN** the attempt is completed with the responses recorded before `ends_at`, and a result is produced

#### Scenario: End moved later as it passes
- **WHEN** a client changes a delivery's `ends_at` from 12:30:00 to 12:45:00 in the moment before 12:30:00, and a candidate saves a response in the moment after it, while the change is still being made
- **THEN** the kernel accepts both, and the attempt is in progress

#### Scenario: Change under way at the end
- **WHEN** a client suspends one attempt with a time limit and grants time to another in the moment before their delivery's `ends_at`, the end is applied while both changes are still being made, and nobody asks for the attempts again
- **THEN** both attempts are completed, each with a result

### Requirement: Attempt that cannot continue
An attempt whose stored order of items or position is not one its test can give, or a part of whose test session the kernel cannot read, SHALL still be returned to a client that reads it, and SHALL be completed, with the responses it can read, when a client terminates it and at its delivery's `ends_at`. The kernel SHALL answer every other request that needs the attempt's test session with 500 and the code `internal_error`, and count it (`specs/kernel/operations` "Operational metrics").

#### Scenario: Termination of an attempt that cannot continue
- **WHEN** the stored order of an open attempt places the item of its second test part before those of its first, and a client reads the attempt, suspends it, and terminates it
- **THEN** the reading returns the attempt, the suspension is answered with 500, and the attempt is completed with a result that scores the responses recorded

#### Scenario: End of a delivery with an attempt that cannot continue
- **WHEN** a delivery's `ends_at` passes, and the stored order of an open attempt of it places the item of its second test part before those of its first
- **THEN** the attempt is completed with a result that scores the responses recorded before `ends_at`

### Requirement: Part of an attempt that cannot be read
Where the kernel completes an attempt an item session of which it cannot read, the result SHALL give the item without a response and, if it scores one, its response processing as stopped, and where it cannot read what the test session holds beside its items, the test's outcome processing as stopped (`specs/kernel/results` "Processing that stopped"). The kernel SHALL keep in the attempt what it could not read, and SHALL log each such part as an error, with the attempt and the item.

#### Scenario: Termination of an attempt with an item that cannot be read
- **WHEN** a candidate has answered two items right, the kernel cannot read the session of the first, and a client terminates the attempt
- **THEN** the attempt is completed with a result of the status `pending_external_scoring`, which scores the second item and gives the first with its response processing stopped, and the log names the attempt and the first item

#### Scenario: End of a delivery with an item that cannot be read
- **WHEN** the `ends_at` of that attempt's delivery passes in place of the termination
- **THEN** the attempt is completed with the same result

#### Scenario: End of a delivery with a test session that cannot be read
- **WHEN** a candidate has answered two items right, the kernel can read each item's session and not the rest of the test session, and the delivery's `ends_at` passes
- **THEN** the attempt is completed with a result of the status `pending_external_scoring`, which scores both items and says that outcome processing stopped

### Requirement: Score of an item that could not be read
An item whose session the kernel could not read as the attempt ended SHALL await its score until it is annulled or, where its processing scores no response, until a scorer has given each of its external scores (`specs/qti/test-processing` "Item whose responses are lost"). One that scores no response and declares no external score SHALL await nothing, but the result SHALL NOT be `final` while an outcome of the test reads its response, or what only a CAT engine may have given it.

#### Scenario: Score given beside an answer that could not be read
- **WHEN** the `SCORE` of an item adds the points of a choice to the `ESSAY` that a person gives, that of another is the `ESSAY` alone, the kernel can read neither session as their attempts end, and a scorer gives each `ESSAY` 3
- **THEN** the first result stays `pending_external_scoring`, with the item's response processing as stopped and its `SCORE` not settled, and annulling that item is refused, naming `ESSAY`; the second is `final` with a `SCORE` of 3

#### Scenario: Unread answer that the test scores itself
- **WHEN** a test of two choices without response processing gives a point for each that is right, a candidate answers both right, and the kernel cannot read the session of the first as the attempt ends
- **THEN** the result is `pending_external_scoring` and names the test's `SCORE` as not settled and no processing that stopped, and the kernel says that the item cannot be annulled, since it does not say how many points it gives

#### Scenario: Unread answer that nothing scores
- **WHEN** no outcome of that test reads an answer
- **THEN** the result is `final`

#### Scenario: Page of instructions that could not be read
- **WHEN** a candidate answers right the one question of a test that begins with a page of instructions, and the kernel cannot read the session of the page as the attempt ends
- **THEN** the result is `final` with the points of the question, and names no processing of the page that stopped

### Requirement: Concurrent interventions
Suspension, resumption, granting time, and termination SHALL take effect whatever the candidate is doing, and SHALL NOT lose a response already acknowledged to the candidate.

#### Scenario: Suspension during a save
- **WHEN** a client suspends an attempt at the moment the candidate saves a response
- **THEN** the attempt is suspended, and the response is recorded, whichever of the two the kernel takes first

### Requirement: Activity trail
The kernel SHALL record, with the kernel time at which it occurred, every entry of this list, and only these, and SHALL return an attempt's trail in order: item viewed, response saved, item submitted, navigation, suspension, resumption, time granted, time limit elapsed, reconnection, adaptive stage received, CAT engine failure, termination, the delivery's end, and completion. The entry of a client's request SHALL name its `Idempotency-Key`.

#### Scenario: Request found in the trail
- **WHEN** a client suspends an attempt with the idempotency key `k1`, and resumes it without a key
- **THEN** the attempt's trail holds the suspension with the key `k1`, and the resumption without one

#### Scenario: Reconstructing an attempt
- **WHEN** a client retrieves the activity trail of a completed attempt
- **THEN** the kernel returns every action and intervention in the order it occurred with its time

#### Scenario: Item submitted by a move
- **WHEN** a candidate in a linear test part with individual submission saves a response to an item and moves to the next item
- **THEN** the attempt's trail holds the response saved, then the item submitted at the item's next revision, then the navigation

#### Scenario: Time limit of a unit that allows late submission
- **WHEN** the test's maximum time elapses while the candidate is in a section whose maximum time elapsed before, and which allows late submission
- **THEN** the attempt's trail records the elapsed time limit of the test, and none of the section, which was not ended

#### Scenario: Time limits applied late
- **WHEN** a section's maximum time elapses 1 minute into an attempt and the test's 10 minutes into it, and the kernel, which serves all along, comes to both only 15 minutes into the attempt
- **THEN** the attempt's trail records the section's elapsed time limit at 1 minute, and the test's, with the completion, at 10

#### Scenario: Adaptive stage in the trail
- **WHEN** a CAT engine fails one Submit Results call of an attempt and answers the retry with a stage of three items
- **THEN** the attempt's trail holds the engine failure followed by the received stage, each with its time

### Requirement: Silences in the activity trail
Once a candidate of whom nothing was heard (Attempt that is not heard of) is heard again, the kernel SHALL record a reconnection at the time of their request, which gives since when nothing had been. Where a suspension or the completion comes before that is recorded, its entry SHALL give it instead. The `attempt.completed` event SHALL list these times, the 100 longest where there are more, each with whether the candidate's own request ended it.

#### Scenario: Connected again after nine minutes
- **WHEN** nothing is heard of a candidate from 09:12:00 until their next request at 09:21:00
- **THEN** the attempt's trail records within 20 seconds a reconnection of the candidate at 09:21:00, with nothing heard since 09:12:00

#### Scenario: Silence that an outage follows
- **WHEN** nothing is heard of a candidate from 09:12:00 on, an outage lasts from 09:20:00 to 09:22:00, and their next request comes at 09:23:00
- **THEN** the trail records a reconnection at 09:23:00, with nothing heard since 09:12:00

#### Scenario: Suspended and ended while cut off
- **WHEN** nothing is heard of a candidate from 09:12 on, a client suspends the attempt at 09:17, resumes it at 09:27, and terminates it at 09:29
- **THEN** the trail gives with the suspension that nothing had been heard since 09:12, with the completion since 09:27, and records no reconnection, and the `attempt.completed` event lists both times

#### Scenario: Break longer than a silence
- **WHEN** a candidate starts a break, their page is closed, and a client suspends the attempt 10 minutes later and terminates it
- **THEN** no entry of the trail says that nothing had been heard

### Requirement: Erasing a candidate
The kernel SHALL erase, on request, every attempt of a candidate identifier within the tenant, open or completed, with its responses, candidate files, activity trail, PNP document, and results. The attempts SHALL cease to be retrievable when the request is accepted, and from then on the kernel SHALL begin no call to a CAT engine for them but those that end their sessions. The removal of their data SHALL complete in the background.

#### Scenario: Erasure request
- **WHEN** a client erases a candidate identifier that has attempts in three deliveries
- **THEN** none of those attempts, their files, or their results is retrievable afterwards, and other candidates' data is unchanged

#### Scenario: Answers that wait for a CAT engine
- **WHEN** a CAT engine refuses a candidate's answers for an expired access token, and a client erases the candidate while the kernel waits for another to send them again
- **THEN** the engine receives none of the answers again, and is told that the session has ended

#### Scenario: Request waiting at an erasure
- **WHEN** a candidate's request waits for the attempt's state, and a client erases the candidate
- **THEN** the request returns at once, refused as not found

### Requirement: Completion of an erasure
The kernel SHALL answer an erasure request with the identifier of the erasure, and SHALL record a `candidate.removed` event naming it when the removal of its data completes. Once it completes, no row and no stored object SHALL hold the candidate identifier, a value derived from it or from the PNP document of one of its attempts, or the candidate's files, so the idempotency keys of the erasure and of the requests that started its attempts are forgotten.

#### Scenario: Erasure completed
- **WHEN** a client erases a candidate identifier that has two attempts
- **THEN** once their data is removed, the log holds a `candidate.removed` event naming the erasure the answer identified and the two attempts

#### Scenario: Nothing of the candidate left
- **WHEN** a candidate who uploaded a file to an attempt started with a PNP document and an idempotency key is erased, and the removal completes
- **THEN** no row of the database and no object of the object store holds the candidate identifier, a digest of it, the PNP document, the start's idempotency key, or the file

#### Scenario: Erasure while the directory of the files is not mounted
- **WHEN** a candidate who uploaded a file is erased while the directory of the object store is unmounted, and it is then mounted again
- **THEN** no `candidate.removed` event is recorded before, and once it is, no object holds the file

#### Scenario: Upload under way at an erasure
- **WHEN** a candidate is erased while a file they upload is still arriving, and the rest of it arrives once the removal has completed
- **THEN** the kernel refuses the upload as not found, and no object of the object store holds the file

### Requirement: Revoking candidate session tokens
The kernel SHALL revoke, at a client's request, every candidate session token of an attempt, open or completed, and SHALL refuse as unauthenticated every request made with a revoked candidate session token after the revocation is answered. Revoking SHALL change nothing else of the attempt, and SHALL succeed for an attempt that has no candidate session token left.

#### Scenario: Request after revocation
- **WHEN** a client revokes the candidate session tokens of an attempt in progress, and the candidate then retrieves an item with a candidate session token issued 10 minutes earlier
- **THEN** the kernel refuses the request as unauthenticated, and the attempt is still in progress at the same position with the same time remaining

#### Scenario: Request waiting at the revocation
- **WHEN** a candidate's request waits 55 seconds for the attempt's state, a client revokes the attempt's candidate session tokens 5 seconds later, and the candidate makes a second request when the first returns
- **THEN** the first request returns no later than its wait elapses, and the kernel refuses the second as unauthenticated

#### Scenario: Review held back
- **WHEN** a client revokes the candidate session tokens of a completed attempt in a delivery whose review policy is `responses`
- **THEN** a request for a review made with a candidate session token issued before the revocation is refused as unauthenticated

#### Scenario: Revocation repeated
- **WHEN** a client revokes the candidate session tokens of an attempt twice
- **THEN** both requests succeed

#### Scenario: Candidate session token issued after a revocation
- **WHEN** a client revokes the candidate session tokens of an attempt and then issues a new one
- **THEN** the kernel accepts requests made with the new candidate session token
