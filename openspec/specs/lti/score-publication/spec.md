# lti/score-publication Specification

## Purpose

Defines how results of the kernel reach the grade book of a learning platform through Assignment and Grade Services 2.0: which score, to which line item, in which order, and what happens while either side fails.

## Requirements

### Requirement: Score publication
For an attempt whose test declares a `SCORE` maximum above 0, the tool SHALL publish a score each time its result is created awaiting external scoring, finalised, or revised, to each line item of its launches: the `lineitem` of a launch's claim of Assignment and Grade Services 2.0 (section 3.1), when the claim carries the scope `https://purl.imsglobal.org/spec/lti-ags/scope/score`. For any other it SHALL publish none, but one without points after one sent before, to clear that (section 3.4.4).

#### Scenario: Machine-scored attempt completes
- **WHEN** the result of a learner's attempt is finalised with a score of 8 out of 10
- **THEN** the learning platform receives a score of 8 with a maximum of 10 marked `FullyGraded`

#### Scenario: Result revised after rescoring
- **WHEN** rescoring changes a learner's result from 8 to 9
- **THEN** the learning platform receives a score of 9

#### Scenario: Link without a line item
- **WHEN** an attempt is completed whose launch carried an Assignment and Grade Services claim with no `lineitem`
- **THEN** the tool publishes no score

#### Scenario: Claim without the score scope
- **WHEN** an attempt is completed whose launch carried an Assignment and Grade Services claim with `lineitem` `https://platform.example/lineitems/7/lineitem` and only the scope `https://purl.imsglobal.org/spec/lti-ags/scope/lineitem`
- **THEN** the tool publishes no score, keeps none waiting, and logs nothing about it

#### Scenario: Maximum taken away by a correction
- **WHEN** a line item has received a learner's score of 8 out of 10, and the delivery is rescored with a version of its test that declares no maximum for `SCORE`
- **THEN** the learning platform receives a score without `scoreGiven`

#### Scenario: Read past events of other types
- **WHEN** the tool's read of the event log returns no event and a position past events of types the tool does not publish
- **THEN** the tool stores that position, and its next read starts after it

### Requirement: Published score
A published score SHALL state the test's `SCORE` as the score given, or 0 when `SCORE` is negative, since Assignment and Grade Services 2.0 section 3.4.4 requires every `scoreGiven` to be a "positive number (including 0)"; the maximum that the version of the test which scored the result declares for `SCORE` as the score maximum; the activity progress `Completed`; and the grading progress `FullyGraded` for a final result or `PendingManual` for a result awaiting external scoring.

#### Scenario: Result awaiting external scoring
- **WHEN** an attempt containing an externally scored item is completed
- **THEN** the learning platform receives the test's `SCORE` marked `PendingManual`

#### Scenario: Negative test score
- **WHEN** the result of a learner's attempt is finalised with a `SCORE` of -2 and the test declares a maximum of 10
- **THEN** the learning platform receives a score given of 0 with a maximum of 10

#### Scenario: Corrected maximum
- **WHEN** a delivery is rescored with a version of its test that declares a maximum of 12 for `SCORE` where the version delivered declares 10, and a learner's result changes from 8 to 9
- **THEN** the learning platform receives a score of 9 with a maximum of 12

### Requirement: Several line items of one attempt
Links of one delivery show a learner the same attempt, as when a teacher places a test twice, or deletes an activity and adds it again. A launch that gives an attempt a line item it had not SHALL add the score of the result the attempt has, whether the tool held the attempt before or not, and the tool SHALL send no line item the score of one revision again because of a later launch. A line item that the learning platform refuses SHALL hold back no score of another.

#### Scenario: Completed attempt launched through a new link
- **WHEN** an attempt whose score went to the line item of a first link is launched through a second link with another line item
- **THEN** the second line item receives the score, and the first none again

#### Scenario: Completed attempt that the tool does not hold
- **WHEN** an operator removes the learning platform's registration and registers it again, and a learner who completed an attempt before launches its link, with a line item
- **THEN** the line item receives the score of that attempt

#### Scenario: Result refused to a launch
- **WHEN** a launch gives a completed attempt another line item, and the kernel refuses it the result, since the tenant was suspended at that moment
- **THEN** the line item receives the score once the launch is settled, as one cut off is

#### Scenario: Launches through two links in turn
- **WHEN** the learner then launches the first link, the second, and the first again
- **THEN** neither line item receives a further score

#### Scenario: Result revised after launches through two links
- **WHEN** a mark is then corrected
- **THEN** both line items receive the revised score

#### Scenario: One of two line items deleted
- **WHEN** a result is revised, and the learning platform answers 404 for the first of its attempt's two line items
- **THEN** the second receives the revised score

### Requirement: Score of the latest attempt
Of a user's attempts whose launches declared one line item, the one the kernel started last that has a result SHALL give the line item its score: once a score of it is added, the tool SHALL send none of an earlier attempt, and a waiting one is replaced.

#### Scenario: Earlier attempt rescored after a later one was scored
- **WHEN** a line item has received a score of 1 for a learner's first attempt and one of 2 for their second, and rescoring changes the result of the first to 3
- **THEN** the learning platform receives no further score, and its gradebook keeps the 2

#### Scenario: Both attempts rescored
- **WHEN** rescoring then changes the result of the second attempt to 1, and after it that of the first again
- **THEN** the learning platform receives the score of 1 of the second attempt alone

### Requirement: Score order
The tool SHALL send the scores of one line item and user one at a time, in the order the kernel recorded the changes of the result they publish, and SHALL replace a waiting score with a later one of the same line item and user, since Assignment and Grade Services 2.0 section 3.4.9 requires the timestamps a platform receives to be "strictly increasing" in the order they were sent.

#### Scenario: Later score while one waits
- **WHEN** a score of 8 whose change the kernel recorded at `2026-12-07T10:00:00.000Z` waits for a retry after a 503, and rescoring records a score of 9 at `2026-12-07T10:01:00.000Z`
- **THEN** the tool deletes the waiting score of 8, and the learning platform receives only the score of 9, with the timestamp `2026-12-07T10:01:00.000Z`

### Requirement: Score timestamps
The tool SHALL give each score it sends a `timestamp`, with millisecond precision, at least 1 second later than every timestamp it has sent for the score's line item and user: the time the kernel recorded the result's change, or 1 second after the latest sent when that is later, since Assignment and Grade Services 2.0 section 3.4.9 requires it to "always be strictly increasing", and a learning platform that keeps whole seconds, as Moodle does, refuses a second score within one.

#### Scenario: Score sent again after a failure
- **WHEN** a score sent with the timestamp `2026-12-07T10:00:00.000Z` is answered 503 and sent again 1 minute later
- **THEN** the second send carries the timestamp `2026-12-07T10:00:01.000Z`

#### Scenario: Result revised within a second
- **WHEN** a score is sent with the timestamp `2026-12-07T10:00:00.000Z`, and the kernel records a revision of its result at `2026-12-07T10:00:00.400Z`
- **THEN** the score of the revision carries the timestamp `2026-12-07T10:00:01.000Z`

#### Scenario: Score sent again after a stop
- **WHEN** the learning platform accepts a score with the timestamp `2026-12-07T10:00:00.000Z`, and the tool stops before deleting the score and sends it again after it restarts
- **THEN** the send after the restart carries the timestamp `2026-12-07T10:00:01.000Z`

### Requirement: Time of submission
Each score SHALL name when its attempt was completed as its `submission.submittedAt`, with millisecond precision, since Assignment and Grade Services 2.0 section 3.4.10.2 has the tool "include the submittedAt in subsequent score updates". Canvas takes a score that names another time, or none, for a further submission made as it arrives: late after the due date, and refused beyond the attempts that the assignment allows.

#### Scenario: Score of a result revised later
- **WHEN** an attempt was completed at `2026-12-07T09:40:00Z`, and the kernel records a revision of its result at `2026-12-07T10:00:00Z`
- **THEN** the score of the revision carries the `timestamp` `2026-12-07T10:00:00.000Z` and the `submittedAt` `2026-12-07T09:40:00.000Z`

### Requirement: Scores of launches not recorded
The tool SHALL publish the score of an attempt the kernel started for a launch, once for each change of its result, whether it reads the result's event before or after it has recorded the attempt, or never records it because it stopped or the kernel's answer did not arrive. It SHALL store what a launch's scores need before its first request to the kernel for the learner, and SHALL wait for no launch while it reads events. A launch SHALL be recorded though the learner's browser has left.

#### Scenario: Result read before its launch is recorded
- **WHEN** an attempt is completed, and the tool reads the event of its result while the launch that started it still waits for the kernel's answer
- **THEN** the learning platform receives the attempt's score before the launch ends, and no second score once it has ended

#### Scenario: Tool stopped before a launch is recorded
- **WHEN** the tool is killed after the kernel started a launch's attempt and before the tool recorded it, and the attempt is completed
- **THEN** the learning platform receives the attempt's score once the tool runs again

#### Scenario: Events of a launch cut off deleted
- **WHEN** the tool is killed as in the scenario before, and the kernel has deleted the event of the attempt's result when the tool runs again
- **THEN** the learning platform receives the attempt's score

#### Scenario: No launch under way
- **WHEN** the tool reads the event of a result of another client's attempt while no launch is under way or was cut off
- **THEN** it asks the kernel nothing about the attempt

### Requirement: Launches cut off
The tool SHALL settle a launch that has not ended an hour after it began, longer than any launch can run: it SHALL ask the kernel for the learner's attempts in the delivery, record those the launch would have, add the scores of their results that were not added, and delete the launch. It SHALL look for such launches when it starts and before each read of the event log.

#### Scenario: Launch cut off an hour ago
- **WHEN** a launch was cut off 61 minutes ago, after the kernel started its attempt
- **THEN** the tool, once it runs, records the attempt and no longer holds the launch, and the learning platform receives one score when the attempt is completed

### Requirement: Scores of an attempt taken over
When a launch through one registration takes over an attempt launched before through another of the same tenant, the tool SHALL publish the score of each change of the attempt's result once to each line item, through the registration that last launched the attempt with it, whichever of their reads of the event comes first, and though both come before or after the launch.

#### Scenario: Attempt taken over between two reads
- **WHEN** two registrations of one issuer act for one tenant, an attempt of the first is completed, and a launch through the second takes it over after one registration has read the event of the result and before the other has
- **THEN** the learning platform receives one score of the attempt

#### Scenario: One of two registrations removed
- **WHEN** an attempt was launched with a line item through each of two registrations, last through the first, and an operator removes the first
- **THEN** the tool still holds the attempt, and publishes its score to the line item of the second

#### Scenario: Takeover cut off
- **WHEN** the tool is stopped after a launch took such an attempt over and before it asked the kernel for the result
- **THEN** the learning platform receives one score of the attempt once the launch is settled

### Requirement: Access tokens reused
The client assertion for an access token SHALL name the deployment of the attempt's latest launch with the line item (LTI Core 1.3 section 6.2.1). The token SHALL serve every score of that deployment until 60 seconds before its stated expiry (1EdTech Security Framework 1.0 section 4.1). A score answered 401 with a token granted for an earlier one SHALL go with a new one. An instance SHALL request one token of a deployment at a time, and its answer, a failure too, serves each score that waits.

#### Scenario: Access token reused
- **WHEN** the tool publishes three scores of one deployment to a learning platform within an hour of a token granted for an hour
- **THEN** it requests one access token

#### Scenario: Scores of two deployments
- **WHEN** the tool publishes a score of the deployment `deployment-1`, and one of `deployment-2` of the same learning platform
- **THEN** it requests an access token for each, with a client assertion whose `https://purl.imsglobal.org/spec/lti/claim/deployment_id` names the deployment

#### Scenario: Scores of several deployments at once
- **WHEN** 24 scores wait for one learning platform, 8 of each of three deployments
- **THEN** the tool requests three access tokens, and the learning platform records every score

#### Scenario: Token endpoint that fails while several scores need a token
- **WHEN** the tool publishes three scores of one deployment at once, and the token endpoint answers the first request with 503
- **THEN** it requests one access token, and none of the three is sent

#### Scenario: Access token near its expiry
- **WHEN** the tool publishes two scores with a token granted for 60 seconds, and two with one granted for 90 seconds, each at once after the other
- **THEN** it requests a token for each of the first two, and one token for the others

#### Scenario: Access token expired
- **WHEN** the score service refuses a kept access token with 401 for each of three scores sent at once
- **THEN** the tool requests one new token, and the three scores are recorded

### Requirement: Publication of several scores
The tool SHALL publish at most 8 scores of one learning platform at once on an instance, a number that is chosen, and one at a time until it answers one, so that one that does not answer is asked once. It SHALL read the delivery and the test of the scores it publishes together once for each delivery. Publishing SHALL NOT delay the reading of the event log.

#### Scenario: Several scores at once
- **WHEN** 17 scores of one delivery wait for a learning platform that answers the first, and then answers only once 8 scores wait for its answer
- **THEN** every score is published, at most 8 at once, with one access token and one read of the delivery and of its test

#### Scenario: Candidate erased while the learning platform does not answer
- **WHEN** the tool is sending a score to a learning platform that takes the connection and does not answer, and the kernel records the `candidate.erased` event of another attempt
- **THEN** the tool deletes the attempt erased while the score is still being sent

### Requirement: Scores held together
A failure that scores share SHALL hold them for one wait on the schedule of "Retrying a score": those of a deployment, when the token endpoint refuses it with a 4xx status but 408 and 429; all of the learning platform, when that or the kernel does not answer, no access token comes otherwise, or the kernel answers 401 or 403. The tool SHALL then try one, not the last tried while others wait, and all once the platform answers one. The failure SHALL count as the first of each held that had none.

#### Scenario: Learning platform that does not answer
- **WHEN** 20 scores wait for a learning platform at whose address nothing accepts a connection
- **THEN** the tool tries one of them, and one again 1, 2, 4, and 8 minutes after each failure, and logs each failure once

#### Scenario: Score not sent before others
- **WHEN** a learning platform has not answered five times, and 20 scores wait for it, of which the first is of a test without a maximum and clears none
- **THEN** the tool deletes the first, tries one of the others, and one again 32 minutes after that fails

#### Scenario: Access token refused to one deployment
- **WHEN** 20 scores of a deployment wait and then one of another, and the token endpoint refuses an access token to the first deployment alone
- **THEN** the tool tries one of the 20, and the learning platform receives the score of the other deployment without a wait

#### Scenario: Access token refused
- **WHEN** the learning platform's token endpoint answers 401 to the tool's request for an access token
- **THEN** the score stays waiting and is retried on the schedule, and the tool logs a warning naming the learning platform

### Requirement: Retrying a score
The tool SHALL retry a score whose publication failed for any cause other than those for which "Discarding a waiting score" deletes it, such as an unreachable kernel or learning platform, a timeout, or a 5xx status. It SHALL wait 1 minute before the first retry, so that a brief outage delays a score by about a minute, and twice the previous wait before each next, up to 1 hour. It SHALL hold a score back alone, unless "Scores held together" applies.

#### Scenario: Learning platform temporarily unavailable
- **WHEN** the learning platform's score service answers 503 to a score four times and then accepts it
- **THEN** the tool sends the score again 1, 2, 4, and 8 minutes after each failure, and the learning platform records it

#### Scenario: Score service that takes no access token
- **WHEN** the learning platform's score service answers 403 to a score sent with a token just granted, as while an administrator has the tool switched off
- **THEN** the score stays waiting and is retried on the schedule, and the tool logs a warning naming the learning platform

#### Scenario: Kernel temporarily unavailable
- **WHEN** the kernel answers 503 when the tool reads a finalised result, and answers normally a minute later
- **THEN** the score stays waiting, and the learning platform receives it after the retry

#### Scenario: API credential revoked
- **WHEN** the kernel answers 401 when the tool reads a finalised result, because the tenant's API credential the tool uses was revoked
- **THEN** the score stays waiting and is retried on the schedule, and the tool logs a warning naming the learning platform

### Requirement: Discarding a waiting score
The tool SHALL delete a waiting score only: once it is published, found to be none that "Score publication" sends, or replaced by a later one, as "Score order" states; once the score service answers it with a 4xx status other than 401, 403, 408, and 429, or the kernel answers 404 for its result or attempt, logging a `warning`; 7 days after its first failure, logging a `warning` that it was not published; and with its attempt, as "Attempts erased or deleted" in `specs/lti/personal-data` states.

#### Scenario: Score refused by the learning platform
- **WHEN** the learning platform's score service answers 400 to a score
- **THEN** the tool deletes the score and logs the refusal as a warning

#### Scenario: Attempt erased before publication
- **WHEN** the candidate of an attempt whose score is waiting is erased, and the kernel answers that the attempt's result does not exist
- **THEN** the tool deletes the score and logs the refusal as a warning

#### Scenario: Learning platform down for a week
- **WHEN** the learning platform's score service fails every request for 7 days after a score's first failure
- **THEN** the tool deletes the score and logs a warning stating that it was not published

### Requirement: Scores of a suspended tenant
While the kernel refuses the requests of a learning platform's tenant as suspended (`specs/kernel/access` "Tenant suspension"), the tool SHALL keep every waiting score, and SHALL publish it within 5 minutes of the reinstatement, unless an earlier failure still holds it back. The suspension SHALL count as no failure of a score, and those before it SHALL count no more, so that the 7 days of "Discarding a waiting score" begin anew. While it waits, the tool SHALL log the suspension once, as `info`.

#### Scenario: Score that waits through a suspension
- **WHEN** the tenant of a waiting score, whose publication failed before, is suspended for 8 days and then reinstated
- **THEN** the learning platform receives the score within 5 minutes of the reinstatement

#### Scenario: No alarm for a suspended tenant
- **WHEN** a tenant with a waiting score stays suspended while the tool asks the kernel for its events twice
- **THEN** the tool has logged the suspension once, and no warning or error

### Requirement: Stored position no longer held
When the kernel refuses the tool's stored position because events after it are deleted (`specs/kernel/events` "Events kept for 90 days"), the tool SHALL ask the kernel for each attempt launched through the learning platform: it SHALL publish to each line item the score of a result revised since that line item's was last sent or deleted, send no other again, and delete each attempt the kernel holds no more; and SHALL then follow the log from the position the refusal gives.

#### Scenario: Events deleted before they are read
- **WHEN** the events after the stored position are deleted, and of five attempts one has a result whose score was never sent, one a result sent as it is, one a result revised since, one no result yet, and one was erased
- **THEN** the learning platform receives a score of the first and of the third alone, and the tool holds nothing of the fifth

### Requirement: Scores through a database failure
The tool SHALL read each event log again, and try each score again, though the database server went while it did either.

#### Scenario: Database server gone while scores are followed
- **WHEN** the host of the database server is replaced while a follower reads its position
- **THEN** the tool reads the learning platform's event log again within 1 minute
