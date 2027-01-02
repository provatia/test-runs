# platform/admission Specification

## Purpose

Defines how a candidate comes to take an examination: entry by access code, waiting for admission, admission and refusal by an invigilator or a platform credential, readmission, and the one browser in which an attempt can be taken.

## Requirements

### Requirement: Entry states
An entry SHALL be in exactly one of the states `absent`, `waiting`, `admitted`, `refused`, `completed`, or `withdrawn`, and SHALL change state only as shown. An `admitted` entry has an open attempt, or none until its candidate starts one ("Starting the attempt"). A waiting entry whose open attempt is completed while it waits SHALL become `completed`, which ends the entry token it waited with.

```mermaid
stateDiagram-v2
  [*] --> absent: entry added
  absent --> waiting: access code accepted
  absent --> admitted: access code accepted, in an examination that admits automatically
  waiting --> admitted: admitted
  waiting --> refused: refused, with no attempt made
  refused --> waiting: access code accepted
  admitted --> waiting: access code accepted in another browser
  admitted --> admitted: access code accepted in another browser, in an examination that admits automatically
  waiting --> admitted: refused or access code replaced, with an attempt open
  waiting --> completed: attempt completed while the entry waits
  admitted --> completed: attempt completed
  admitted --> absent: admission ended or access code replaced, with no attempt made
  admitted --> completed: admission ended or access code replaced, with every attempt completed
  waiting --> absent: access code replaced, with no attempt made
  completed --> waiting: access code accepted, with attempts left
  completed --> admitted: access code accepted, with attempts left, in an examination that admits automatically
  waiting --> completed: refused or access code replaced, with every attempt completed
  absent --> withdrawn: withdrawn
  refused --> withdrawn: withdrawn
  admitted --> withdrawn: withdrawn, with no attempt open
  admitted --> withdrawn: moved, with an attempt open, which is completed
  completed --> withdrawn: withdrawn
  withdrawn --> absent: reinstated, with no attempt made
  withdrawn --> completed: reinstated, after an attempt
```

#### Scenario: Time runs out while waiting for a readmission
- **WHEN** an entry waits on a second computer while its attempt is open, and the attempt's time ends before an invigilator admits it
- **THEN** the entry is `completed`, and the second computer's waiting request reports it

#### Scenario: Refused before any attempt
- **WHEN** an invigilator refuses a waiting entry that has made no attempt
- **THEN** the entry is `refused`

#### Scenario: Admitted after a refusal
- **WHEN** the candidate of a `refused` entry returns with their identity card, enters the access code again, and is admitted
- **THEN** the entry is `admitted`, and its record holds the refusal and the admission

#### Scenario: Admitted and never started
- **WHEN** an entry admitted at 11:50 has made no attempt when admission ends at 12:00:00
- **THEN** by 12:01:00 the entry is `absent`, and its entry token starts no attempt

### Requirement: Entry by access code
The assessment platform SHALL accept an access code when its entry is not withdrawn, its examination is published, and either it has an open attempt, or it may make another ("Further attempts") and the time is from its `opens_at` to its `closes_at` ("Hours of a room"). It SHALL then make the entry `waiting`, or `admitted` as "Automatic admission" states, and return an entry token, and SHALL end the entry token with which the entry was already waiting, or admitted with no open attempt, if any.

#### Scenario: Code accepted
- **WHEN** a candidate enters the access code of an `absent` entry at 08:01 in an examination open from 08:00 to 12:00
- **THEN** the entry is `waiting` and the candidate receives an entry token

#### Scenario: Code entered again while waiting
- **WHEN** a candidate whose entry waits in one tab enters the access code in a second tab
- **THEN** the entry waits under the second tab's entry token, and the first tab's is refused from then

#### Scenario: Code entered again before the start
- **WHEN** a candidate whose entry is `admitted` with no attempt in one tab enters the access code in a second tab
- **THEN** the entry waits under the second tab's entry token, and the first tab's is refused, so that it starts no attempt

### Requirement: What a candidate reads of their entry
An accepted access code, and an entry token, SHALL read of the entry its state, number, organisation, and candidate's name and reference, and of the examination its title, whether it is suspended, and what it lets its candidates do. Once its attempt is completed, the entry token SHALL also read what ended the last one: the candidate, its time, a termination, the CAT engine of its last section, by giving no more items or by a failure, or the examination, by its end, a close, or a move.

#### Scenario: Time that elapses while the page asks nothing
- **WHEN** the maximum time of an attempt elapses at 09:30 while the candidate's phone sleeps, and its page asks for the entry at 09:45
- **THEN** the answer says that the attempt is completed and that its time elapsed

#### Scenario: Test that its CAT engine ends
- **WHEN** a CAT engine gives no more items after the third question of a test of 30 minutes, 5 minutes after its start
- **THEN** the answer says that the engine ended the attempt, and not that its time elapsed

#### Scenario: Termination while the page asks nothing
- **WHEN** an invigilator terminates an attempt while the candidate's phone sleeps, and its page asks for the entry 5 minutes later
- **THEN** the answer says that the attempt was terminated

#### Scenario: Organisation of the examination
- **WHEN** a candidate enters the access code of an entry of the organisation "Northfield Examinations Board"
- **THEN** the answer names "Northfield Examinations Board" as the organisation of the entry

#### Scenario: Examination suspended before the start
- **WHEN** an invigilator suspends an examination that a candidate is admitted to and has not started, and later resumes it
- **THEN** the entry token reads that the examination is suspended, and from its resumption that it is not

### Requirement: Hours of a room
A room of an examination MAY state an `opens_at` and a `closes_at`, both or neither, within the examination's own two. The `opens_at` and `closes_at` of an entry SHALL be those of its room, or else the examination's: its access code is accepted from the one, and after the other it starts no attempt and, within 60 seconds of it or of being given the room, neither waits nor is admitted, as `specs/platform/examinations` "End of admission" has it for every entry.

#### Scenario: Room that opens later
- **WHEN** candidates of the rooms "Lab 2", whose hours are 13:00 to 13:30, and "Lab 3", which has none of its own, enter their access codes at 08:05, in an examination from 08:00 to 17:00
- **THEN** the first is refused with `examination_not_open`, 13:00, and "Lab 2", and the second waits

#### Scenario: End of a room's hours
- **WHEN** the hours of "Lab 2" end at 13:30 while one of its entries waits, one is admitted and has not started, and one takes its attempt, and an entry of "Lab 3" waits
- **THEN** by 13:31 the first is `refused` and the second `absent`, the third takes its attempt until its own time is over, the fourth waits, and the examination admits it

#### Scenario: Room whose hours are over
- **WHEN** at 14:00 staff give an entry that waits in "Lab 3" the room "Lab 2", whose hours ended at 13:30
- **THEN** by 14:01 the entry is `refused`

#### Scenario: End of a room's hours beside another close
- **WHEN** the hours of "Lab 2" end at 13:30 while one of its entries waits and the assessment platform is closing another examination of the organisation
- **THEN** by 13:31 the entry is `refused`

#### Scenario: Hours moved
- **WHEN** staff change the hours of "Lab 2" in a published examination from 13:00 to 15:00, and at 13:05 an access code of the room is entered, and a candidate admitted at 13:00 presses Start
- **THEN** both are refused with `examination_not_open`, 15:00, and "Lab 2"

#### Scenario: Hours outside the examination's
- **WHEN** a request gives a room hours until 17:30 in an examination whose `closes_at` is 17:00, or changes that `closes_at` to 13:00 where a room has hours until 13:30
- **THEN** the assessment platform refuses with 422, naming `/rooms/0/closes_at`

#### Scenario: One time of a room without the other
- **WHEN** a request gives a room an `opens_at` and no `closes_at`
- **THEN** the assessment platform refuses with 422, naming `/rooms/0/closes_at`

#### Scenario: Second room after an attempt
- **WHEN** an entry that made the 1 attempt its examination allows in "Lab 2" is given the room "Lab 3", whose hours are later, and its access code is entered within them
- **THEN** it is refused with `attempt_limit_reached`

### Requirement: What an attempt allows
The entry SHALL also read, for its candidate, its room, until when it may start an attempt, when every attempt ends, the times of its test parts, how many attempts it has made and may make, and which of them a rank counts; and, where the kernel describes the test within 1 second, the maximum time with the candidate's additional time, or, where a test part without one leaves the whole without a limit, that of the other parts together, and the number of questions where every attempt has as many.

#### Scenario: Time of a candidate with additional time
- **WHEN** a candidate whose entry adds 1,500 seconds to a test of 50 minutes and 2 questions enters the access code
- **THEN** the answer reads 4,500 seconds and 2 questions

#### Scenario: Time beside a part without a limit
- **WHEN** a test has parts of 60 and 40 minutes and one without a time limit, and a candidate with twice the time enters the access code
- **THEN** the answer reads no maximum time, and 200 minutes for the parts that have one

#### Scenario: Questions that attempts are given as many of
- **WHEN** a test shuffles one section of 11 questions, and draws one of two items of a question each in another
- **THEN** its entries read 12 questions

#### Scenario: Questions that attempts differ in
- **WHEN** a test draws one of an item of 10 questions and an item of one, or passes over an item by a precondition
- **THEN** its entries read no number of questions

#### Scenario: Kernel that does not describe the test
- **WHEN** a candidate enters an access code while the kernel does not answer
- **THEN** the entry waits, and reads until when it may start, that the test is not described, and neither a time nor a number of questions

### Requirement: What a wrong answer costs
Where a wrong answer in its attempt, or a question left unanswered, takes points away, or may (`specs/qti/content-inspection` "Wrong answers that cost points"), by the rules of the question or of the test, an entry SHALL read, for its candidate, what each of the two takes: points, nothing, or that it is not shown. It SHALL read so where the kernel describes the test within 1 second.

#### Scenario: Points taken everywhere
- **WHEN** each question of a test takes a point for a wrong answer
- **THEN** the entry reads that a wrong answer takes points away, and names no part

#### Scenario: Points that may be taken in another section
- **WHEN** a part has the sections "Words", whose question takes a point for a wrong answer, and "Passages", whose question subtracts one by a rule that is not read
- **THEN** the entry reads that it is not shown what a wrong answer takes, and names no section

#### Scenario: Points that the test itself takes
- **WHEN** a test gives the sum of its scores less a quarter of the number of wrong answers, and an attempt opens its two questions and leaves both unanswered
- **THEN** the entry read, without a place, that a wrong answer may take points away, and that a question left unanswered does, and the attempt has -0.5

#### Scenario: Points taken for no answer alone
- **WHEN** a question of a test takes a point where it is left unanswered, and none for a wrong answer
- **THEN** the entry reads that a question left unanswered takes points away, and that a wrong answer takes nothing

### Requirement: Cost by the version that gives the results
An entry SHALL read these costs by the version of the test whose scoring gives the results, with the questions that this version holds. What a rescoring by a corrected question alone changes of them, it SHALL NOT read.

#### Scenario: Cost corrected before another candidate enters
- **WHEN** a version of a test is stored that takes a quarter of a point for each wrong answer, which the version offered does not, the examination is rescored by it, and another candidate enters
- **THEN** their entry reads that a wrong answer may take points away

### Requirement: Where a wrong answer costs points
Where every question with such a cost shows it, and others of the attempt take no points, that entry SHALL name each test part whose questions all take them for a wrong answer, and the sections of others with such a question: each by the outermost section around it that candidates see, or the part where they see none, and by the title that this has, with that of its part where another section has the same. Where no title that candidates see tells one from the others, it SHALL name none.

#### Scenario: Sections of one title in two parts
- **WHEN** the parts "Mathematics" and "Physics" each have the sections "Choices" and "Essays", and a wrong answer takes a point in "Choices" of "Mathematics" alone
- **THEN** the entry reads "Choices (Mathematics)"

#### Scenario: Points taken in two of three parts
- **WHEN** a test of the parts "Verbal" and "Logic", whose questions take a point for a wrong answer and none for no answer, and "English", whose questions take none, is entered
- **THEN** the entry reads "Verbal" and "Logic", and that a question without an answer takes no points

#### Scenario: Points taken in one section of a part
- **WHEN** a part has the sections "Words", whose questions take a point for a wrong answer, and "Passages", whose questions take none
- **THEN** the entry reads "Words"

#### Scenario: Points taken in a question set
- **WHEN** the section "Drawn" of a part, beside one whose questions take no points, draws from the question set "Set of 2024", whose questions take a point for a wrong answer
- **THEN** the entry reads "Drawn"

#### Scenario: Points taken in a section that candidates are not to see
- **WHEN** a part "Verbal" has the section "Words", whose question takes no points, and "On trial", which is not visible and whose question takes one for a wrong answer
- **THEN** the entry reads "Verbal"

### Requirement: Test parts that a candidate takes
The time and the times of test parts that an entry reads SHALL be those of the parts its attempt is presented: of the parts that a context variable chooses (`specs/qti/content-inspection` "Parts a candidate chooses"), those that the value in force for the entry names (`specs/platform/entries` "Context of an entry"), or, where the variable has no value for it, those that its default in the test names.

#### Scenario: Subjects that an entry or its examination names
- **WHEN** a test has the parts `physics`, of 60 minutes, and `biology`, of 40, which candidates choose, and `core`, of 30, each at its hours; its examination names `biology`, and one entry `physics`
- **THEN** the candidate of that entry reads 90 minutes and the hours of `physics` and `core`, and any other 70 minutes and the hours of `biology` and `core`

#### Scenario: Candidate who chose nothing
- **WHEN** neither gives the variable a value, and it has no default in the test
- **THEN** the candidate reads 30 minutes, 130 where its default names `physics` and `biology`, and 30 beside that default where the entry's value names no part

### Requirement: Longest attempt that staff read
The longest that an attempt runs, which an examination gives staff without additional time, SHALL be that of the entry whose test parts last longest, and before it has entries, that of an entry without values of its own.

#### Scenario: Longest of three entries
- **WHEN** of the entries of that examination one takes `physics` and `core`, one `biology` and `core`, and one `core` alone
- **THEN** staff read 90 minutes

### Requirement: Refused access codes
The assessment platform SHALL refuse an access code with the code `unknown_access_code` when no entry of an examination published or closed has it, `examination_not_open` with the entry's `opens_at` and room before it, and `attempt_limit_reached` when, until its `closes_at`, the entry has no open attempt, has made as many attempts as the limit allows, and has neither a result to read nor a result to keep or cancel (`specs/platform/results-release`). A refused access code SHALL change nothing.

#### Scenario: Before the opening
- **WHEN** a candidate enters a valid access code at 07:40 for an examination that opens at 08:00
- **THEN** the assessment platform refuses with `examination_not_open` and states the opening time 08:00

#### Scenario: Attempt limit reached
- **WHEN** a candidate whose entry has completed 1 attempt enters the access code in an examination with an attempt limit of 1, before its `closes_at`, whose results are released by staff
- **THEN** the assessment platform refuses with `attempt_limit_reached`

#### Scenario: Replaced code
- **WHEN** a candidate enters an access code that an invigilator replaced 5 minutes earlier
- **THEN** the assessment platform refuses with `unknown_access_code`

### Requirement: Access code after the close
An access code entered after the examination is closed, or after the entry's `closes_at` while it has no open attempt, SHALL leave the entry's state as it is and SHALL return an entry token with which the candidate reads what `specs/platform/results-release` "What a candidate reads" allows.

#### Scenario: Candidate arrives late
- **WHEN** a candidate whose entry is `absent` enters the access code at 12:05 for an examination whose `closes_at` was 12:00
- **THEN** the entry is still `absent`, and the candidate is answered that the examination is closed and that no result is released

### Requirement: Entry tokens
An entry token SHALL authorise only, for the entry it was issued for, reading the entry's state, starting its attempt after admission, obtaining a candidate session token for its open attempt, keeping or cancelling a result as `specs/platform/results-release` "Cancelling a result" allows, reading the result its candidate may read, and downloading the reports issued for the entry (`specs/platform/score-reports` "Report downloaded by its candidate"). It SHALL expire 12 hours after it is issued.

#### Scenario: Entry token on a staff endpoint
- **WHEN** an entry token is used to list the entries of its examination
- **THEN** the assessment platform refuses the request

#### Scenario: Expired entry token
- **WHEN** an entry token is used 12 hours and 1 second after it was issued
- **THEN** the assessment platform refuses the request as unauthenticated

### Requirement: Waiting for admission
The assessment platform SHALL answer a request for an entry's state at once unless it asks to wait, and SHALL then answer when the entry's state changes, when its examination is closed and no attempt of the entry is open, when the kernel has described the test that the request says was not described, or when the requested wait elapses. It SHALL refuse a wait longer than 55 seconds.

#### Scenario: Admission during the wait
- **WHEN** a candidate's request waits 55 seconds for the state of a waiting entry and an invigilator admits the entry 10 seconds later
- **THEN** the request returns at that moment, reporting the entry as `admitted`

#### Scenario: Close during the wait
- **WHEN** a candidate's request waits 55 seconds for the state of an entry whose attempt is completed, and an invigilator closes the examination 10 seconds later
- **THEN** the request returns at that moment, reporting the examination closed

#### Scenario: Close before the end of the attempt is learnt
- **WHEN** a candidate's request waits for the state of an admitted entry whose attempt the close of the examination terminates, and the assessment platform records the close 2 seconds before it learns of the completion
- **THEN** the request returns once it has learnt of it, reporting the entry as `completed` and how the attempt ended

#### Scenario: Test described while a candidate waits
- **WHEN** a candidate has entered while the kernel did not describe the test, and their request waits 55 seconds as the kernel describes it
- **THEN** the request returns within some seconds, with what an attempt allows

#### Scenario: Wait longer than allowed
- **WHEN** a candidate requests the entry's state with a wait of 56 seconds
- **THEN** the assessment platform refuses the request

### Requirement: Admission by an invigilator or automatic
An examination SHALL state who admits its entries, `admitted_by`: `invigilator`, by which an invigilator admits each waiting entry ("Admission"), or `automatic`, by which an entry is admitted as its access code is accepted ("Automatic admission"). It SHALL be `invigilator` unless the request states another.

#### Scenario: Examination that admits automatically
- **WHEN** an administrator creates an examination with `admitted_by` `automatic`, publishes it, and a candidate enters an access code of it within its window
- **THEN** the entry is `admitted` without having been `waiting`

#### Scenario: Admission not stated
- **WHEN** an invigilator creates an examination without stating its `admitted_by`
- **THEN** the examination is returned with `admitted_by` `invigilator`

### Requirement: Admission
A request with `admission:write` SHALL admit a waiting entry, making it `admitted`. The assessment platform SHALL start no attempt at an admission: the candidate starts it ("Starting the attempt"), and an entry whose attempt is open goes on with that attempt. It SHALL refuse to admit an entry that is not waiting and, after its `closes_at`, one that has no open attempt.

#### Scenario: First admission
- **WHEN** an invigilator admits a waiting entry that has made no attempt
- **THEN** the entry is `admitted`, names no attempt, and has made 0 attempts until its candidate presses Start

#### Scenario: Entry not waiting
- **WHEN** a platform credential admits an entry that is `absent`
- **THEN** the assessment platform refuses with 409 and the code `entry_not_waiting`

#### Scenario: Admission after the end of admission
- **WHEN** an invigilator admits, at 12:00:30, an entry that has made no attempt and has waited since 11:59, in an examination whose `closes_at` is 12:00:00
- **THEN** the assessment platform refuses with 409 and the code `admission_closed`, and the entry is not admitted

### Requirement: Admitting every waiting entry
A request with `admission:write` SHALL be able to admit at once every waiting entry of an examination that has no open attempt, or every such entry of one room the request names (`specs/platform/entries` "Room of an entry"), and SHALL be answered with the number admitted and each waiting entry it did not admit, with its reason. An entry that waits while its attempt is open SHALL be admitted only by a request of its own.

#### Scenario: Start of an examination
- **WHEN** 200 entries of an examination are waiting and an invigilator admits every waiting entry
- **THEN** 200 entries are `admitted`, and none has an attempt until its candidate presses Start

#### Scenario: Every waiting entry of one room
- **WHEN** 20 entries of the room "Lab 2" and 20 of "Lab 3" wait, and the invigilator of Lab 2 admits every waiting entry of "Lab 2"
- **THEN** the 20 entries of "Lab 2" are `admitted`, and the 20 of "Lab 3" still wait

#### Scenario: Entry waiting with an attempt open
- **WHEN** 3 entries are waiting, one of them with an attempt in progress in another browser, and an invigilator admits every waiting entry
- **THEN** 2 entries are admitted, the third is still `waiting` and is named in the answer with the reason `attempt_open`, and the browser admitted earlier continues its attempt

### Requirement: Admitting the entries named
A request to admit waiting entries at once that names entries, as those an invigilator sees waiting, SHALL admit those alone, in whatever room each is by then, and its answer SHALL also name each of them that is not waiting, or that the assignments do not cover (`specs/platform/assignments` "Operations within the assignments"), with that reason. It SHALL be refused with 422 when it names a room as well.

#### Scenario: Candidate who comes as everyone is admitted
- **WHEN** an invigilator admits the 2 entries they see waiting, by name, as a third begins to wait
- **THEN** the 2 are admitted and the third is still `waiting`

#### Scenario: Candidate moved to another room meanwhile
- **WHEN** an administrator admits by name the 2 entries they see waiting in the room "Lab 2", one of which a colleague has just given the room "Lab 3"
- **THEN** both are admitted

### Requirement: Refusing a waiting entry
A request with `admission:write` SHALL refuse a waiting entry, which ends the entry token it waited with. The candidate SHALL be able to enter the access code again.

#### Scenario: Identity not confirmed
- **WHEN** an invigilator refuses a waiting entry, and the candidate's waiting request returns
- **THEN** the request reports that the entry was refused, the entry token does nothing from then but say so ("How an entry token ended"), and the access code is accepted again

### Requirement: How an entry token ended
An entry token that ended by a refusal, a withdrawal, the end of admission, the completion of its attempt, a new access code, or a later entry token in its place, as after a readmission, SHALL read, until it expires, how it ended, whether or not a request waited at that moment. It SHALL read no more than the page that says so shows, and neither the candidate's name nor their reference. Every other request with it SHALL be refused.

#### Scenario: Refused while the page asks nothing
- **WHEN** an invigilator refuses a waiting entry while the candidate's phone sleeps, and its page asks for the entry 5 minutes later
- **THEN** the answer says that the entry was refused, and holds neither the candidate's name nor their reference

#### Scenario: End of admission while the page asks nothing
- **WHEN** an entry waits as admission ends at 12:00:00, and its page asks for the entry only at 12:30
- **THEN** the answer says that the entry was refused and that admission is over

#### Scenario: Code entered on another device while the page asks nothing
- **WHEN** a waiting candidate whose tablet sleeps enters the access code on a second device, and the tablet's page asks for the entry 5 minutes later
- **THEN** the answer says that another entry token replaced it, and holds neither the candidate's name nor their reference

#### Scenario: Any other request with an entry token that ended
- **WHEN** an entry token whose entry was refused starts an attempt, or asks for a candidate session token, a result, or a report
- **THEN** the assessment platform refuses each request as unauthenticated

### Requirement: Candidate session token after admission
The assessment platform SHALL return to the entry token with which an admitted entry was admitted, on each request for it while the entry's attempt is open, the kernel's address, the attempt's identifier, and a new candidate session token, issued so that the kernel revokes the earlier ones of the attempt. It SHALL refuse the request of an admitted entry with no open attempt with 409 and the code `attempt_not_started`.

#### Scenario: Page reloaded
- **WHEN** an admitted candidate reloads the page during the attempt and its entry token obtains a candidate session token a second time
- **THEN** the candidate continues the attempt with the second candidate session token, and the kernel refuses the first

#### Scenario: Before the start
- **WHEN** the entry token of an entry admitted with no attempt requests a candidate session token
- **THEN** the assessment platform refuses with 409 and the code `attempt_not_started`

### Requirement: Readmission
An access code accepted for an entry whose attempt is open SHALL make the entry `waiting` under a new entry token while the browser admitted earlier continues the attempt, or `admitted` at once as "Automatic admission" states. Admitting it SHALL end the earlier entry token and leave the new one the only means of obtaining a candidate session token for the attempt, which goes on without a start.

#### Scenario: Candidate moves to another computer
- **WHEN** a candidate whose attempt is in progress with 50 minutes remaining enters the access code on a second computer, and an invigilator admits the entry 2 minutes later
- **THEN** the second computer continues the same attempt with 48 minutes remaining, and the first computer's next save is refused by the kernel as unauthenticated

#### Scenario: Computer fails after the end of admission
- **WHEN** a candidate whose attempt is in progress at 12:05, in an examination whose `closes_at` was 12:00, enters the access code on a second computer and is admitted
- **THEN** the second computer continues the attempt

#### Scenario: Code used by someone else
- **WHEN** another person enters the access code of an entry whose attempt is in progress, and the invigilator refuses the waiting entry
- **THEN** the entry is `admitted` again, and the candidate's attempt was never interrupted

#### Scenario: Earlier entry token after a readmission
- **WHEN** an entry is readmitted and the entry token admitted before requests a candidate session token
- **THEN** the assessment platform refuses the request as unauthenticated

### Requirement: Further attempts
An entry whose attempts are all completed, number fewer than the attempt limit, and did not last end by a request that terminated one (`specs/platform/invigilation` "Terminating an attempt") SHALL be admitted again as "Entry by access code" and "Admission" state, and SHALL start a new attempt as "Starting the attempt" states; each start of a new attempt SHALL add 1 to the attempts the entry has made.

#### Scenario: Second attempt of two
- **WHEN** an entry with 1 completed attempt, in an examination with an attempt limit of 2, enters the access code, is admitted, and its candidate presses Start
- **THEN** a second attempt starts and the entry has made 2 attempts

### Requirement: No attempt after a termination
From an entry's `opens_at` to its `closes_at`, the assessment platform SHALL refuse with 409 and the code `attempt_terminated`, whoever admits, its access code when a request terminated its last attempt, unless its candidate has a result to read or to choose. Whoever was terminated by mistake is moved to another examination, which gives an attempt anew (`specs/platform/entries` "Moving an entry to another examination"), or cleared (`specs/platform/invigilation` "Lifting a termination").

#### Scenario: Code entered again after a termination
- **WHEN** an invigilator terminates the first attempt of an entry, for a second telephone, in an examination with an attempt limit of 2, and the candidate enters the access code again
- **THEN** the assessment platform refuses with `attempt_terminated`, and the entry is `completed` with 1 attempt

#### Scenario: Code entered again under automatic admission
- **WHEN** the same happens in an examination that admits automatically
- **THEN** the assessment platform refuses with `attempt_terminated`, and no attempt starts

#### Scenario: Terminated by mistake
- **WHEN** an invigilator moves that entry to the make-up examination, and the candidate enters the access code of the entry added there
- **THEN** the entry added is `waiting`

### Requirement: Completion
When an attempt of an entry is completed, the assessment platform SHALL make the entry `completed` and SHALL have the kernel revoke the attempt's candidate session tokens, within 10 seconds of the kernel recording the completion, whether or not it has recorded the attempt's start by then.

#### Scenario: Candidate ends the attempt
- **WHEN** a candidate ends the attempt at 10:15:00
- **THEN** by 10:15:10 the entry is `completed`, and a request made with the candidate session token is refused by the kernel as unauthenticated

#### Scenario: Attempt completed before its start is recorded
- **WHEN** the kernel starts an attempt and completes it at 10:15:00, and the assessment platform has not recorded the start when it reads of the completion, or records it at that moment
- **THEN** by 10:15:10 the entry is `completed` with that attempt, started, completed, and final once each in the organisation's event log, and a start answered after that is refused with `entry_not_admitted`

### Requirement: Start not recorded before the close
An attempt that the kernel started, and whose start the assessment platform has not recorded when a close of the examination is asked for, or when it reads that the kernel closed the delivery at its `ends_at`, SHALL NOT be an attempt of the entry, whether the assessment platform reads of its completion before or after it records the close.

#### Scenario: Close after a start that failed
- **WHEN** the kernel starts the second attempt of an entry, the assessment platform fails to record the start, an invigilator closes the examination, and the assessment platform reads that the second attempt is completed before it records the close
- **THEN** the entry is `completed` with 1 attempt, and its results hold the first attempt alone

#### Scenario: Close asked for during a start
- **WHEN** an invigilator closes an examination after the kernel started the only attempt of an entry and before the assessment platform records the start
- **THEN** the start is refused with 409 and the code `admission_closed`, and the entry is `absent`

#### Scenario: End of the delivery after a start that failed
- **WHEN** the kernel starts the only attempt of an entry, the assessment platform fails to record the start, and it then reads at once that the delivery closed at its `ends_at` and that the attempt is completed
- **THEN** the examination is `closed`, and the entry is `absent`

### Requirement: Automatic admission
In an examination that admits automatically ("Admission by an invigilator or automatic"), an access code that "Entry by access code" accepts SHALL make the entry `admitted` at once, without waiting, under a new entry token, and SHALL end the entry token the entry was admitted or waited with before.

#### Scenario: Examination taken when the candidate chooses
- **WHEN** a candidate enters the access code of an `absent` entry at 21:14 in an examination that admits automatically, open from 2027-01-04 to 2027-01-31
- **THEN** the entry is `admitted` with no attempt, and no request of an invigilator was needed

#### Scenario: Candidate moves to another computer in an examination that admits automatically
- **WHEN** a candidate whose attempt is in progress with 50 minutes remaining enters the access code on a second computer, in an examination that admits automatically
- **THEN** the second computer continues the same attempt with 50 minutes remaining, no invigilator having been asked, and the first computer stops at its next request and says that the attempt continues in another browser (`specs/platform/candidate-interface` "Attempt continued in another browser")

### Requirement: Device check setting
An examination SHALL state as `device_check` what its candidates check before Start (`specs/platform/candidate-interface` "Device check before Start"): `none`, `sound`, or `sound_and_microphone`, `none` unless the request states another.

#### Scenario: Check of a test with spoken answers
- **WHEN** an administrator creates an examination with `device_check` `sound_and_microphone`
- **THEN** the examination is returned with that check

### Requirement: Device check that fits a test
Each test that is listed or read by who creates an examination (`specs/platform/access` "Tests named without their content") SHALL say which device check fits it: `sound_and_microphone` where a question of it records a spoken answer, `sound` where it plays a sound (`specs/kernel/content-repository` "Sounds in a test's description") and records none, and `none` otherwise.

#### Scenario: Checks that fit four tests
- **WHEN** an invigilator lists a test with a spoken question and a recording, one with a spoken question alone, one that plays a recording, and one of texts
- **THEN** they say `sound_and_microphone`, `sound_and_microphone`, `sound`, and `none`

### Requirement: Starting the attempt
An entry token of an `admitted` entry with no open attempt SHALL start an attempt: the assessment platform SHALL have the kernel start one for the entry's candidate identifier in the examination's delivery, with the PNP document and the context that `specs/platform/attempt-settings` "Supports offered to every candidate" and "Context of the attempts" state, SHALL count it for the entry, and SHALL answer with the kernel's address, the attempt's identifier, and a candidate session token.

#### Scenario: Time starts at the press
- **WHEN** a candidate is admitted at 08:00 to an examination whose test has a time limit of 90 minutes, and presses Start at 08:04
- **THEN** the attempt is in progress at 08:04 with 90 minutes remaining, and the entry has made 1 attempt

### Requirement: Start repeated
A start of an entry whose attempt is open, or that arrives while another start of the entry is being made, SHALL start no other attempt, SHALL add nothing to the attempts the entry has made, and SHALL be answered with the attempt the other start opens.

#### Scenario: Answer of the start lost
- **WHEN** the kernel starts the attempt of a candidate's first press of Start, the answer is lost, and the candidate presses Start again
- **THEN** the candidate continues the attempt the first press started, and the entry has made 1 attempt

#### Scenario: Two presses at once
- **WHEN** two starts of one entry, from a double press or from two tabs, reach the assessment platform at once
- **THEN** both are answered with the same attempt, and the entry has made 1 attempt

### Requirement: Start refused
The assessment platform SHALL refuse with 409, and start no attempt for, a start before its entry's `opens_at`, with the code `examination_not_open`; one after its `closes_at`, or once its examination's close is asked for, with `admission_closed`; one of an entry that is not `admitted`, with `entry_not_admitted`; and one from a suspension of the examination (`specs/platform/invigilation` "Suspending and resuming an examination") until its resumption, with `examination_suspended`.

#### Scenario: Start after the end of admission
- **WHEN** a candidate admitted at 11:59 presses Start at 12:00:30, in an examination whose `closes_at` is 12:00:00
- **THEN** the assessment platform refuses with 409 and the code `admission_closed`, and no attempt starts

#### Scenario: Start after a close is asked for
- **WHEN** an invigilator's close of an examination at 10:30:00 is lost on its way to the kernel, and an admitted candidate presses Start at 10:30:05
- **THEN** the assessment platform refuses with 409 and the code `admission_closed`, and no attempt starts

#### Scenario: Start while waiting
- **WHEN** the entry token of a waiting entry starts an attempt
- **THEN** the assessment platform refuses with 409 and the code `entry_not_admitted`, and no attempt starts

#### Scenario: Start during a suspension of the examination
- **WHEN** an invigilator suspends an examination at 09:30, a candidate admitted before presses Start at 09:35, and the examination is resumed at 09:45
- **THEN** the start is refused with 409 and the code `examination_suspended`, no attempt starts, and a start at 09:46 starts the attempt with the test's whole time

### Requirement: Start code setting
An examination MAY state as `start_code_minutes` the period, from 5 to 120 minutes, at which its start code changes, by which its candidates start only with a code that a coordinator releases and an invigilator announces ("Start with a start code"). An examination that states none SHALL ask its candidates for no start code. It SHALL change only while the examination is a draft.

#### Scenario: Start code of an examination
- **WHEN** an administrator creates an examination whose start code changes every 15 minutes
- **THEN** the examination is returned with `start_code_minutes` 15

#### Scenario: Period out of range
- **WHEN** an administrator creates an examination with `start_code_minutes` 4
- **THEN** the assessment platform refuses with 422, naming `start_code_minutes`

### Requirement: Releasing a start code
A request with `coordination:write` SHALL release the start code of a published examination that states `start_code_minutes`, from 30 minutes before `opens_at` until `closes_at`, after which no attempt starts, and SHALL refuse it otherwise with 409 and the code `start_code_closed`. The answer SHALL hold the code of the current period, 6 symbols of the alphabet of access codes, and when it changes, periods counted from the first release.

#### Scenario: Code released before the examination
- **WHEN** a coordinator releases at 07:50 the start code of an examination that opens at 08:00 and changes its code every 15 minutes
- **THEN** the answer holds a code of 6 symbols that changes at 08:05, and an invigilator reading the code at 08:06 is given another, which changes at 08:20

#### Scenario: Code asked for after the end of admission
- **WHEN** a coordinator releases the start code at 12:00:01 of an examination whose `closes_at` is 12:00:00
- **THEN** the assessment platform refuses with 409 and the code `start_code_closed`

#### Scenario: Release in a suspension across the end of admission
- **WHEN** an examination whose `closes_at` is 12:00 is suspended at 11:50, a coordinator first releases its start code at 12:10, and it is resumed
- **THEN** the release is answered with the code, with which an admitted candidate starts

### Requirement: Reading the start code
After the first release, a request with `invigilation:read` SHALL read the start code of the current period and when it changes, and the assessment platform SHALL refuse a reading before it with 409 and the code `start_code_not_released`.

#### Scenario: Code read before its release
- **WHEN** an invigilator reads the start code of an examination at 07:45, before any release
- **THEN** the assessment platform refuses with 409 and the code `start_code_not_released`

### Requirement: Start with a start code
In an examination that states `start_code_minutes`, a start ("Starting the attempt") SHALL carry the start code of the current period or of the one before, read without regard to case, and SHALL otherwise be refused, starting no attempt, with 409 and the code `start_code_not_released` before the first release, and with 422 and the code `start_code_wrong` after it. A start of "Start repeated", and a readmission to an open attempt, SHALL need no code.

#### Scenario: Code announced in the room
- **WHEN** an invigilator announces the code `K7M2QX` at 08:01, and a candidate types it and presses Start at 08:06, a minute after the code changed
- **THEN** the attempt starts

#### Scenario: Code of two periods before
- **WHEN** a candidate types at 08:21 the code that changed at 08:05
- **THEN** the assessment platform refuses with 422 and the code `start_code_wrong`, and no attempt starts

#### Scenario: Start before the release
- **WHEN** a candidate admitted at 07:58 presses Start before any coordinator has released the code
- **THEN** the assessment platform refuses with 409 and the code `start_code_not_released`

#### Scenario: Computer changed during the attempt
- **WHEN** a candidate whose attempt is open is readmitted on a second computer an hour after the code they typed
- **THEN** the second computer continues the attempt, and no code is asked

### Requirement: Code of a withdrawn entry
The assessment platform SHALL refuse the access code of a withdrawn entry that was not moved with 409 and the code `entry_withdrawn`, before the close and after it, whether its result was released or not, and SHALL give no reason.

#### Scenario: Result withdrawn after the candidate read it
- **WHEN** a candidate who read their released result enters the access code again after the entry was withdrawn
- **THEN** the assessment platform refuses with `entry_withdrawn`, and gives neither the result, the reason, nor who withdrew the entry

### Requirement: Code of a moved entry
The assessment platform SHALL refuse the access code of an entry moved to another examination, while its reinstatement would be refused for that (`specs/platform/entries` "Reinstating an entry"), with the code `entry_moved`, the title of the examination its candidate is now entered in, the `opens_at` of the entry there, and not its access code, changing nothing. An entry token that ended SHALL read that title and `opens_at` too, as long as the code is so refused.

#### Scenario: Code of a moved entry
- **WHEN** a candidate enters the access code of an entry moved to the make-up examination "TKA susulan", which opens at 2027-04-02T00:30:00Z
- **THEN** the assessment platform refuses with `entry_moved`, "TKA susulan", and 2027-04-02T00:30:00Z, and no access code

#### Scenario: Moved during the attempt
- **WHEN** an entry whose attempt is open is moved to that examination, and the page of the attempt asks for the entry
- **THEN** the answer says that the entry token ended as the attempt was completed, and gives "TKA susulan" and 2027-04-02T00:30:00Z
