# platform/invigilation Specification

## Purpose

Defines what an invigilator, or a proctoring service acting through a platform credential, does while an examination is held: observing its attempts, intervening in them and in the breaks of their candidates, recording incidents, and reporting on the examination.

## Requirements

### Requirement: Observing an examination
The assessment platform SHALL return to a request with `invigilation:read`, for each entry of an examination, its state, since when it waits while it does, and, for an open attempt as the kernel held it at most 2 seconds before, the attempt's state, the number of items presented and responded to, and the time remaining in each active timed unit, named by its QTI identifier. The response SHALL hold no content of the test.

#### Scenario: Examination in progress
- **WHEN** an invigilator observes an examination in which 28 entries are admitted, 1 is waiting, and 1 is absent
- **THEN** each of the 28 is returned with its attempt's state, items responded to, and time remaining, and no response holds an item's title or body

#### Scenario: Attempt in a timed section
- **WHEN** an invigilator observes an examination in which an attempt has 40 minutes remaining in the test and 10 in its current section `S1`
- **THEN** the attempt is returned with 40 minutes for the test's identifier and 10 minutes for `S1`

#### Scenario: Waiting since
- **WHEN** a candidate enters their access code, is refused, and enters it again, and an invigilator observes the examination
- **THEN** the entry is returned as `waiting` since the second time, and once it is refused again, without one

#### Scenario: Attempt suspended in the kernel
- **WHEN** another client of the kernel suspends an attempt of an examination that an invigilator has just observed
- **THEN** an observation shows the attempt suspended within 2 seconds, or as long after as the request takes

### Requirement: Time left before a common end
Where an examination states `ends_at`, an observation SHALL give no attempt, none of its timed units, and no count more time left than until then, whatever its test allows or was granted, and SHALL give an attempt without a time limit the time until then. It SHALL say of an attempt whether `ends_at` comes before the first of its timed units is over, and count those of which it does.

#### Scenario: Started late before a common end
- **WHEN** an examination's `ends_at` is 12:30, its test takes 100 minutes, and an invigilator observes at 11:40 the one attempt, started at 11:30
- **THEN** the attempt has 50 minutes left, and not 90, and the most time left in an attempt is 50 minutes

#### Scenario: Time granted before a common end
- **WHEN** the invigilator grants that attempt 300 seconds at 11:40
- **THEN** the attempt still has 50 minutes left, and is said and counted as one that the end cuts short

#### Scenario: Most time left at another computer
- **WHEN** of two candidates who write, the one with 10 minutes more enters their access code at another computer, and waits there to be admitted
- **THEN** the most time left in an attempt is theirs

### Requirement: Observed entries found and counted
An observation SHALL be read a page at a time, filterable by room, by the start of a candidate's name or reference, and by where an entry stands: `waiting`; admitted with an attempt `suspended`, `cut_off`, `awaiting_engine`, a CAT engine that fails, or `writing`; `not_started`; `absent`, `refused`, `completed`, or `withdrawn`. The assessment platform SHALL count the entries that stand each way, with the most time left in an attempt in progress and the timed units active in the open attempts.

#### Scenario: Those who stand one way
- **WHEN** an invigilator observes the entries that stand `suspended` of an examination in which 28 attempts are in progress, 1 is suspended in the kernel, and 1 entry waits
- **THEN** the suspended one alone is returned, and the counts are 1 waiting, 1 suspended, and 28 writing

#### Scenario: CAT engine that fails
- **WHEN** a CAT engine fails as one of two candidates waits for its next question, and the other, whose question is on screen, writes
- **THEN** the first stands `awaiting_engine`, with since when the engine fails, and the counts are 1 awaiting an engine and 1 writing

#### Scenario: Admitted and not started
- **WHEN** 1 entry of an examination waits, 1 is admitted whose candidate has not pressed Start, and no attempt is open
- **THEN** the counts are 1 waiting, 1 not started, and 0 writing

#### Scenario: Candidate found by reference
- **WHEN** an invigilator observes the entries whose candidate's name or reference starts with `2027-0043` in an examination of the references `2027-0042`, `2027-0043`, and `2027-0044`
- **THEN** the entry of `2027-0043` alone is returned

### Requirement: Candidate who is cut off
An admitted entry whose attempt is in progress SHALL stand `cut_off`, and neither `writing` nor `awaiting_engine`, once the kernel has heard nothing of its candidate for more than 90 seconds (`specs/kernel/attempts` "Attempt that is not heard of"), until at most 22 seconds after their next request. An observation SHALL give since when.

#### Scenario: Network gone in the middle of an examination
- **WHEN** the last request of one of two candidates comes at 09:12:00, and the page of the other asks at least each 55 seconds
- **THEN** from 09:13:32 at the latest until their next request the first stands `cut_off` since 09:12:00, the other `writing`, and the counts are 1 cut off and 1 writing

### Requirement: Candidates still to come
The counts of an observation SHALL say how many of the absent are still to come: those whose access code is accepted as they are counted, by the hours of their room where it has its own. They SHALL say in the same way how many of the completed may start a further attempt. They SHALL say too how many of the waiting have an attempt open, and how many candidates may still keep or cancel a result (`specs/platform/results-release` "Cancelling a result").

#### Scenario: Rooms one after the other
- **WHEN** an examination that is open for 4 hours has 1 absent entry in "Lab 2", whose hours are the first, 2 in "Lab 3", whose hours are the second, 1 in "Lab 4", which has none of its own, and 1 in no room
- **THEN** 5 are absent, of whom 3 are still to come in the first hour, and 4 in the second

#### Scenario: Second attempt left
- **WHEN** an examination that allows 2 attempts and is open for 4 hours has 3 completed entries, of which one has made 1 attempt, one 2, and one an attempt that an invigilator terminated
- **THEN** 1 may start again, and none once the 4 hours are over

#### Scenario: Attempt open at another computer
- **WHEN** of 3 candidates one writes, one, whose attempt is open, waits at another computer, and one waits who has made none
- **THEN** 1 writes and 2 wait, of whom 1 has an attempt open

#### Scenario: Result not chosen yet
- **WHEN** of 3 candidates who have ended, and who may cancel their result, one has cancelled it, one has kept it, and one has not chosen
- **THEN** 1 may still keep or cancel a result, and none once the examination is closed

### Requirement: Breaks observed
An observation SHALL give an entry whose attempt is on a candidate's break as `on_break`, apart from those that stand `suspended`, with the time the break started and, where breaks are limited, the time left of them, and SHALL be filterable by it and count it. It SHALL give no other support of the candidate's PNP document.

#### Scenario: One on a break
- **WHEN** an invigilator observes an examination in which 27 candidates write, 1 is suspended by an invigilator, and 1 started a break at 09:40 with 6 minutes of breaks left
- **THEN** the counts are 27 writing, 1 suspended, and 1 on a break, and that entry carries 09:40 and 6 minutes

### Requirement: Suspending and resuming an attempt
A request with `invigilation:write` SHALL suspend the open attempt of an entry and resume a suspended one, through the kernel, and the time of a suspended attempt SHALL stop.

#### Scenario: Candidate taken ill
- **WHEN** an invigilator suspends an attempt with 30 minutes remaining and resumes it 20 minutes later
- **THEN** the candidate continues with 30 minutes remaining

### Requirement: Suspending and resuming an examination
A request with `invigilation:write` SHALL suspend every attempt in progress of an examination, or of the one room it names (`specs/platform/entries` "Room of an entry"), and resume the suspended ones ("Suspension that a wider one took over"), as they stand when it is carried out and within the staff member's assignments (`specs/platform/assignments`). It SHALL be answered with the number of attempts changed and each that could not be, with its reason, a failure of the kernel included.

#### Scenario: Fire alarm
- **WHEN** an invigilator suspends an examination in which 28 attempts are in progress, and resumes it 15 minutes later
- **THEN** 28 attempts are suspended and then in progress again, each with the time remaining it had when it was suspended

#### Scenario: Fire alarm in one room
- **WHEN** an administrator suspends the attempts of the room "Lab 2" while 2 attempts are in progress there and 2 in "Lab 3", and resumes them
- **THEN** the 2 attempts of "Lab 2" are suspended and then in progress again, and the 2 of "Lab 3" stay in progress throughout

### Requirement: Suspension that a wider one took over
Of the suspensions of an attempt asked for since it was last resumed, the narrowest SHALL hold it, by itself, with its room, or with the examination, but for that of a room which was resumed since. It SHALL stay suspended as more are resumed. Where none was suspended so widely, each SHALL be resumed, unless the request asks that they stay. The answer SHALL say how many stay suspended, and the observation of an attempt who suspended it, when, and with whom.

#### Scenario: Attempt suspended before the examination was
- **WHEN** an invigilator suspends one attempt by itself, then the examination of 29, and resumes it, and resumes it once more
- **THEN** the first resumption resumes 28 and says that 1 stays suspended, whose observation names the invigilator, the time, and that it was by itself, and the second resumes that one

#### Scenario: Room suspended for a cause of its own
- **WHEN** an administrator suspends the room "Lab 2", one of two attempts in "Lab 3" by itself, and then the examination, and resumes the examination, and then "Lab 2"
- **THEN** the first resumption resumes the other attempt in "Lab 3" alone, and the second the two in "Lab 2"

#### Scenario: Candidate held apart during a fire alarm
- **WHEN** an examination is suspended, and an invigilator suspends one attempt of it by itself, twice, before it is resumed
- **THEN** the second is refused with 409 and the code `attempt_suspended`, that attempt alone stays suspended, and the audit trail holds its suspension by the invigilator

#### Scenario: Everyone resumed by two at once
- **WHEN** one of two attempts is suspended by itself, and then the examination, and two invigilators resume it one after the other, each by a request that asks for whoever was suspended by themselves to stay so
- **THEN** the first resumes the other attempt, the second none, and both are told that 1 stays suspended

### Requirement: Suspension while others are resumed
An attempt that a request suspends by itself while another request resumes more SHALL be suspended once both are answered. The resumption SHALL leave it, and count it among those that stay suspended.

#### Scenario: Attempt suspended by itself as the examination is resumed
- **WHEN** the kernel has yet to resume an attempt as an invigilator suspends it by itself
- **THEN** the invigilator is answered before the resumption is, which says that 1 stays suspended, and the attempt is suspended by itself

#### Scenario: Attempt suspended by itself before its turn to be resumed
- **WHEN** a resumption of an examination of 16 attempts waits for the kernel's answer on one of the first, and an invigilator suspends the last by itself
- **THEN** 15 are resumed, and the answer says that 1 stays suspended

### Requirement: Two requests over many at once
Of two requests that suspend or resume the attempts of an examination, or of a room, the later one SHALL decide over each attempt that both reach, whichever the kernel has first (`specs/kernel/attempts` "Order of suspensions and resumptions"). A resumption SHALL leave suspended, and count so, each that a later suspension holds, and a suspension SHALL leave each that a later resumption resumes. An attempt suspended again SHALL be named with whoever asked last. Neither SHALL wait for the other.

#### Scenario: Suspensions and resumptions in every order of arrival
- **WHEN** staff ask for two or three suspensions and resumptions of an attempt, each by itself, with its room, with the examination, or by its name, one after the other, and the kernel has them in any order
- **THEN** the attempt stands as the last asked, but that one suspended by itself or with its room stays so through a wider suspension and its resumption

#### Scenario: Attempt suspended by itself by a request that is lost
- **WHEN** an attempt is suspended by itself and then with the examination, the request to the kernel for one of them is lost, or its answer, and everyone is resumed but whoever was suspended with fewer
- **THEN** once the queue has settled the request, the attempt is suspended by itself, unless the kernel never had that suspension

#### Scenario: Fire alarm while everyone is resumed
- **WHEN** an examination of 3 attempts is suspended, a resumption of it has begun and has not reached an attempt, and another administrator suspends the examination
- **THEN** all 3 are suspended once both are answered, each by the second administrator and with the examination, and the resumption says that 3 stay suspended

#### Scenario: Everyone resumed while they are suspended
- **WHEN** an examination of 12 attempts is suspended, and is resumed while the kernel has yet to suspend one of the first and nobody has asked for the last
- **THEN** all 12 are in progress once both are answered, and neither answer names an attempt that could not be changed

#### Scenario: Everyone resumed as their suspension begins
- **WHEN** an attempt is suspended by itself, and the examination is suspended and resumed at once, the suspension beginning first
- **THEN** the attempt stays suspended by itself, and the resumption says that 1 stays so

#### Scenario: Everyone suspended once more, and then resumed
- **WHEN** a suspended examination is suspended again, and is resumed while the kernel has yet to have the second suspension of an attempt
- **THEN** the attempt is in progress, also once the kernel has it, and neither answer names an attempt that could not be changed

#### Scenario: Everyone resumed twice, and then suspended
- **WHEN** a suspended examination of 12 attempts is resumed twice and then suspended, while the kernel has yet to have the first resumption of one of them
- **THEN** all 12 are suspended, also once the kernel has it

#### Scenario: Room suspended while it is resumed
- **WHEN** the kernel has yet to resume one of 3 attempts in a resumption of the room "Lab 2", and the room is suspended
- **THEN** all 3 are suspended with their room once both are answered, but for one that was suspended by itself before, which stays so

#### Scenario: Room resumed while it is suspended
- **WHEN** the room "Lab 2" of 12 attempts is suspended, and the kernel has yet to suspend one of the first as the room, or the examination, is resumed, also where the room is given another name meanwhile
- **THEN** all 12 are in progress once both are answered, and where the resumption of the examination asks that whoever was suspended with fewer stay so, all 12 are suspended with their room

#### Scenario: Everyone suspended while a room is resumed
- **WHEN** the kernel has yet to resume one of 3 attempts in a resumption of the room "Lab 2", and the examination is suspended, and resumed once both are answered
- **THEN** all 3 are suspended with the examination, and then in progress

### Requirement: Resumption of those named
A resumption of an examination MAY name up to 1,000 of its entries. It SHALL then resume the attempt of each, whoever it was suspended with, and no other, and leave the examination suspended where it was so as a whole. A suspension asked for after it SHALL hold each attempt of an entry that it names, also one that it has yet to reach, and one asked for before it SHALL hold none of them again.

#### Scenario: Resumption of those named
- **WHEN** one of four attempts is suspended by itself, and then the examination, and an administrator resumes that one and another by their names
- **THEN** these two are in progress, the other two stay suspended, and nobody starts until the examination is resumed

#### Scenario: Everyone suspended while those named are resumed
- **WHEN** 9 attempts are each suspended by itself, a resumption names them, and the examination is suspended while the kernel has yet to resume the first 8 and nobody has asked for the last
- **THEN** all 9 are suspended, and the resumption says that 9 stay so

#### Scenario: Those named resumed while everyone is suspended
- **WHEN** an examination of 9 attempts is suspended, and a resumption names the first and the last while the kernel has yet to suspend the first 8 and nobody has asked for the last
- **THEN** these two are in progress, and the other 7 suspended

### Requirement: Examination suspended until it is resumed
An examination whose every attempt a request suspended, bound to no room, SHALL stay suspended until one resumes every attempt, also once each was resumed by itself or with its room, and SHALL start no attempt until then (`specs/platform/admission` "Start refused"). The counts of its observation SHALL say so, and the audit trail SHALL hold who suspended and who resumed it, also while nobody writes.

#### Scenario: Everyone resumed one by one
- **WHEN** an invigilator suspends an examination in which one candidate writes and another is admitted and has not started, and resumes the attempt of the first by itself
- **THEN** the counts are 0 suspended and say that the examination is suspended, and the second starts only once the invigilator has resumed the examination

#### Scenario: Suspended before anybody started
- **WHEN** an invigilator suspends an examination that nobody has started, suspends it again, and resumes it
- **THEN** the audit trail holds one `examination.suspend` and one `examination.resume` of it, each by the invigilator

### Requirement: End of admission in a suspension
While an examination is suspended as a whole, its admission, and that of each of its rooms, SHALL go on after `closes_at` for 24 hours, and no later than `ends_at`, unless it had ended before, and the examination SHALL not close for want of an open attempt. The resumption SHALL move each `closes_at` as an outage as long would (`specs/platform/outages` "Hours near an outage"), and no `ends_at`, SHALL answer with that of the examination, and SHALL record the change as staff's own.

#### Scenario: Fire alarm at the end of admission
- **WHEN** an examination admits until 10:00 and is suspended from 09:50 to 10:10, while one candidate writes, one has been admitted, one waits, and one has yet to come
- **THEN** meanwhile the last enters their access code, and those who wait are admitted; the resumption answers with 10:20, by when the three start; and the audit trail names who resumed it as who moved the hour

#### Scenario: Rooms in a suspension
- **WHEN** an examination that admits from 08:00 to 12:00 is suspended from 10:00 to 11:30, and its room "Aula" admits until 09:00, "Hall" until 11:00, and "Library" from 11:00 to 12:00
- **THEN** a candidate of "Hall" enters their access code at 11:20, and one of "Aula" is refused; after it "Aula" admits until 09:00, "Hall" until 12:30, "Library" until 12:30, and the examination until 13:30

#### Scenario: Second suspension
- **WHEN** an examination that admits until 10:00 is suspended for 10 minutes and later for 15, and once more, for 40, while staff set its `closes_at` to 10:50
- **THEN** it admits until 10:25 after the second, and until 11:30 after the third

#### Scenario: Suspension near the time everyone stops
- **WHEN** an examination that admits until 12:00 and ends at 12:30 is suspended from 11:45 to 12:20
- **THEN** it admits until 12:30 from then on, and ends at 12:30

#### Scenario: Outage in a suspension
- **WHEN** an examination that admits until 10:00 is suspended at 09:30, and resumed at 09:50 after an outage of the assessment platform from 09:30 to 09:50
- **THEN** it admits until 10:40: 20 minutes later for the outage, and 20 for the suspension

#### Scenario: Suspension that nobody ends
- **WHEN** an examination that admits until 12:00 is suspended before then, no attempt of it is open, and nobody resumes it
- **THEN** it is `published` at 11:00 on the next day, and `closed` by 12:02

### Requirement: Attempt started in a suspension
An attempt whose start the kernel makes while every attempt of its examination is suspended SHALL be suspended with them, and its candidate SHALL receive no candidate session token until the kernel has suspended it. Where the kernel cannot be reached, the assessment platform SHALL ask for the suspension again, as background work and at the candidate's next request, until the examination is resumed. What staff ask for since SHALL hold over it.

#### Scenario: Kernel lost after a start in a suspension
- **WHEN** an invigilator suspends an examination while the kernel starts a candidate's attempt, the kernel accepts no connection when it is asked to suspend that attempt, and the candidate presses Start again once it does
- **THEN** the first start is answered with 503, and the second with an attempt that is suspended

#### Scenario: Resumed before the suspension reached the kernel
- **WHEN** the examination is resumed before the kernel is reachable again, and the candidate presses Start again
- **THEN** the attempt is in progress

#### Scenario: Attempt suspended by staff after the suspension it started in
- **WHEN** the examination is resumed, and the attempt then suspended by itself, with its room, or with the examination, before the suspension that its start brought is answered
- **THEN** it stays suspended so, also once that is answered

### Requirement: Examination resumed beside a break
A resumption of an examination, or of a room, SHALL leave an attempt that is on its candidate's break as it is, and SHALL give back a break that a suspension took over, whether of the examination, a room, or the entry, as `specs/kernel/breaks` "Break given back after a suspension" states. Its answer SHALL count these attempts among those changed, and say how many they are.

#### Scenario: Everyone resumed while one is away
- **WHEN** an invigilator resumes an examination in which 28 attempts are suspended by an invigilator and 1 is on its candidate's break
- **THEN** 28 attempts are in progress, and the one on a break stays on it

#### Scenario: Fire alarm during a break
- **WHEN** an invigilator suspends an examination while one candidate is on a break, and resumes it 15 minutes later
- **THEN** that candidate could not return in between, and is on their break again as the others go on, with the time of breaks they had left as the alarm came, and with all the time of the test they had when the break started

#### Scenario: Break of one of those named
- **WHEN** an invigilator suspends two attempts, each by itself, one of them on its candidate's break, and resumes both by one request that names them
- **THEN** that candidate is on the break again, the other attempt is in progress, and the answer says that 2 were changed and that 1 of them is on a break

### Requirement: Break ended or held by an invigilator
A request with `invigilation:write` SHALL end the break of one entry by resuming its attempt, or hold the candidate by suspending it, until an invigilator resumes it. The resumption of one entry SHALL end a break that a suspension took over, and the observation of the entry SHALL say before that there is one.

#### Scenario: Candidate held after a break
- **WHEN** an invigilator suspends the attempt of an entry on a break, to look into what the candidate did meanwhile
- **THEN** the candidate cannot return until an invigilator resumes the attempt, which goes on with the time left it had when the break started

### Requirement: Granting time
A request with `invigilation:write` SHALL add from 1 to 86,400 seconds to the maximum time of one timed unit, the test unless the request names another by its QTI identifier, of one open attempt, or of every open attempt of an examination or of the one room the request names, the latter answered as "Suspending and resuming an examination" is. It SHALL refuse with 409 and the code `no_time_limit` a request that, with an attempt open, names no timed unit of the test with a time limit.

#### Scenario: Ten minutes for one candidate
- **WHEN** an invigilator grants 600 seconds to an attempt with 5 minutes remaining
- **THEN** the attempt reports 15 minutes remaining

#### Scenario: Network failure in the room
- **WHEN** an invigilator grants 300 seconds to every open attempt of an examination with 28 open attempts
- **THEN** each of the 28 attempts has 300 seconds more remaining

#### Scenario: Time for one room
- **WHEN** an administrator grants 300 seconds to every open attempt of the room "Lab 3" while 2 attempts are open there and 2 in "Lab 2"
- **THEN** the 2 attempts of "Lab 3" have 300 seconds more remaining, and those of "Lab 2" none

#### Scenario: Time for a section
- **WHEN** an invigilator grants 300 seconds to the section `S1` of an attempt whose test has no time limit and whose section `S1` has 2 minutes remaining
- **THEN** the attempt reports 7 minutes remaining in `S1`

#### Scenario: Identifier that names no unit
- **WHEN** an invigilator grants 300 seconds to `S9` of an attempt whose test has no section `S9`
- **THEN** the assessment platform refuses with 409 and the code `no_time_limit`

#### Scenario: Test without a time limit
- **WHEN** an invigilator grants 600 seconds to an attempt whose test has no time limit
- **THEN** the assessment platform refuses with 409 and the code `no_time_limit`

### Requirement: Time for a unit that has ended
The assessment platform SHALL refuse, with 409 and the code `timed_unit_ended`, time for a unit in which the attempt can have none any more (`specs/kernel/attempts` "Time granted to a unit that has ended"). In a request for an examination or a room it SHALL name each such attempt among those not changed.

#### Scenario: Section that has ended
- **WHEN** an invigilator grants 300 seconds to the section `S1` of an attempt whose time in `S1` has run out
- **THEN** the assessment platform refuses with 409 and the code `timed_unit_ended`

### Requirement: Terminating an attempt
A request with `invigilation:write` SHALL terminate the open attempt of an entry, which completes it with the responses saved so far. Termination is the measure for misconduct: its attempt has no report (`specs/platform/score-reports`) and no rank (`specs/platform/ranks`), and its entry makes no further one (`specs/platform/admission` "No attempt after a termination"). A candidate taken ill is moved instead (`specs/platform/entries` "Moving an entry whose attempt is open").

#### Scenario: Candidate removed from the room
- **WHEN** an invigilator terminates, for a second telephone, an attempt in which 12 of 20 items have a saved response
- **THEN** the attempt is completed, its result holds the 12 responses, and the entry is `completed`

### Requirement: Reason of a termination
A termination SHALL state a reason of 1 to 500 characters, which may have several lines, and one without it SHALL be refused with 422. The report of the examination, the record of the entry, and the result of the attempt SHALL give the reason, without the line breaks at its ends.

#### Scenario: Candidate asks why their attempt was ended
- **WHEN** an invigilator terminates an attempt with the reason "A second telephone on the desk" and a line break behind it, and the candidate later asks why
- **THEN** the entry's record and the report of the examination answer with that reason, the time, and who terminated it

### Requirement: Lifting a termination
The assessment platform SHALL lift the termination of an entry's attempt at a request with `results:release` that gives a reason of 1 to 500 characters, also after the close and the release. From then on the attempt SHALL be read as terminated nowhere but in "Record of a lifting", and count as one that the close ended. No time SHALL be given back. It SHALL answer an entry in which no termination stands as it is, and refuse with 409 and the code `attempt_open` one with an open attempt.

#### Scenario: Candidate cleared after the release
- **WHEN** the results of an examination with ranks, a score board, and score reports are released, and an administrator lifts the termination of the entry with the highest score of three, with the reason "The telephone was the invigilator's own"
- **THEN** the entry is ranked 1 of 3 and stands on the score board, a score report is issued within 60 seconds, and its candidate reads all three with the same access code, and that the attempt ended with the examination

#### Scenario: Lifted by who held the examination
- **WHEN** an invigilator, who has `invigilation:write` and `entries:write` and not `results:release`, lifts a termination
- **THEN** the assessment platform refuses with 403 and names `results:release`, and the attempt stays terminated

#### Scenario: Lifted without a reason
- **WHEN** an administrator lifts a termination with an empty reason
- **THEN** the assessment platform refuses with 422, and the attempt stays terminated

#### Scenario: Lifted by two at once
- **WHEN** two staff members lift one termination at the same moment
- **THEN** both are answered with the entry, and the audit trail, the event log, and the report each hold one lifting

#### Scenario: Lifted during a rescoring
- **WHEN** a termination is lifted while a rescoring that raises the score of the attempt is at work
- **THEN** once the rescoring has ended, the entry is ranked by the new score, and its one score report holds that score

#### Scenario: Lifted while a second termination is unanswered
- **WHEN** two requests terminate one attempt, the kernel receives the first alone, and the termination is lifted before the assessment platform has found that out
- **THEN** the attempt is ranked at once and stays so, and the report lists one termination and one lifting

#### Scenario: Attempt after the lifting
- **WHEN** an examination that allows 2 attempts is open, the termination of an entry's first attempt is lifted, its candidate starts the second with the same access code, and an invigilator terminates that
- **THEN** the second attempt is returned as terminated and the first is not, and the access code is refused with `attempt_terminated`

### Requirement: Record of a lifting
The record of the entry, the report of the examination, and the result of the attempt SHALL give the lifting of a termination, with its reason, its time, and who lifted it, and SHALL still give the termination with its own. No event and no audit record SHALL hold the reason.

#### Scenario: Who lifted a termination, and why
- **WHEN** an administrator lifts a termination, and later reads the report of the examination, the record of the entry, and the copy of what is held about the candidate
- **THEN** each lists the termination with its reason and the invigilator, and after it the lifting with its reason and the administrator

### Requirement: Intervention whose answer is lost
Where the kernel's answer to a suspension, a resumption, a grant of time, or a termination is lost, the assessment platform SHALL find out within 3 minutes, or once the kernel answers again, whether the kernel carried it out. It SHALL record one that was carried out for who asked for it, the report giving it the time it was asked for, and SHALL ask for no other again. A termination that was not carried out SHALL count as none, whatever ended the attempt.

#### Scenario: Suspension whose answer is lost
- **WHEN** the kernel suspends an attempt for an invigilator, its answer is lost, and the invigilator resumes the attempt a minute later
- **THEN** within 3 minutes the audit trail holds the suspension, with the invigilator as its actor, and the report lists it before the resumption

#### Scenario: Suspended by one of two whose answers are lost
- **WHEN** two invigilators ask, a second apart, to suspend one attempt, both read a failure, and the kernel received the first alone
- **THEN** within 3 minutes the audit trail holds one suspension, with the first invigilator as its actor

#### Scenario: Termination that never reached the kernel
- **WHEN** the termination that an invigilator asks for never reaches the kernel, and the examination closes a minute later, which completes the attempt
- **THEN** the report lists no termination, and the attempt has a rank

### Requirement: Incidents
A request with `invigilation:write` SHALL record an incident for an entry: a text of 1 to 2,000 characters, the time it occurred, which is that of the request when none is given or one up to 1 minute later, as by a clock that is ahead, and optionally a severity from 0 to 1 and a code of at most 100 characters. An incident SHALL name its recorder and the entry's attempt at the time it occurred.

#### Scenario: Incident recorded by an invigilator
- **WHEN** an invigilator records for an entry, at 09:40, the incident "Mobile telephone on the desk" with the time 09:37
- **THEN** the incident is returned with that text, the time 09:37, the invigilator's identifier, and the attempt in progress at 09:37

#### Scenario: Incident after the end of the attempt
- **WHEN** an attempt ended at 10:30, and an invigilator records for its entry, at 10:50, the incident "Question paper found in the corridor"
- **THEN** the incident names no attempt

#### Scenario: Incident flagged by a proctoring service
- **WHEN** a platform credential records an incident with the severity 0.8 and the code `second_person`
- **THEN** the incident names the platform credential and holds the severity 0.8 and the code `second_person`

#### Scenario: Clock of a proctoring service ahead
- **WHEN** a proctoring service whose clock is 30 seconds ahead records an incident as it happens
- **THEN** the incident is recorded with the time of the request

#### Scenario: Time in the future
- **WHEN** a request records an incident whose time is 5 minutes after the request
- **THEN** the assessment platform refuses with 422, naming `occurred_at`

### Requirement: Incident of a room or an examination
A request with `invigilation:write` SHALL record, once, an incident of everybody in a room, or in the whole examination, with what an incident of an entry holds but an attempt. The report and the record of each entry in that room, or of each, SHALL list it, and a renamed room SHALL keep it. A room that the examination has not SHALL be refused with 422, and to a staff session bound by assignments one that they do not cover, or the whole, with 403 and `not_assigned`.

#### Scenario: Power cut in one room
- **WHEN** the invigilator assigned to "Lab 2" records of it "Power out from 09:12 to 09:25", and the examination is closed
- **THEN** the report of "Lab 2" and the record of each entry in it list the incident once, and neither the report of "Lab 3" nor the record of an entry there does

#### Scenario: Fire alarm in every room
- **WHEN** an administrator records of the whole examination that the fire alarm rang
- **THEN** the report of each room lists it, and the invigilator assigned to "Lab 2" finds it in the list of incidents

#### Scenario: Whole examination from one room
- **WHEN** the invigilator assigned to "Lab 2" records an incident of the whole examination, and then one of "Lab 3"
- **THEN** each is refused with 403 and the code `not_assigned`

#### Scenario: Incident of an unknown room
- **WHEN** a request records an incident of "Lab 9" in an examination without such a room
- **THEN** the assessment platform refuses with 422, naming `room`

#### Scenario: Room renamed after its incident
- **WHEN** "Lab 2" is renamed "Lab 2A" after its incident
- **THEN** the incident is listed with the room "Lab 2A"

### Requirement: Incidents are unalterable
The assessment platform SHALL offer no operation that changes or deletes an incident, and SHALL remove an incident only with its entry, or one of a room or a whole examination with that examination.

#### Scenario: Correcting an incident
- **WHEN** an invigilator wishes to correct the text of an incident recorded 10 minutes earlier
- **THEN** the only means is a second incident, and both are listed

### Requirement: Listing incidents
The assessment platform SHALL list to a request with `invigilation:read` the incidents of an examination, filterable by entry, in the order of the times they occurred. To a staff session bound by assignments (`specs/platform/assignments` "Operations within the assignments"), the list SHALL hold the incidents of the entries and rooms its assignments cover and of the whole examination alone, and the incidents of an entry they do not cover SHALL be refused with 403 and the code `not_assigned`.

#### Scenario: Incidents of one entry
- **WHEN** an examination has 5 incidents, 2 of them for one entry, and an administrator lists the incidents of that entry
- **THEN** the 2 incidents are returned, the earlier first

#### Scenario: Incidents of another room
- **WHEN** the invigilator assigned to "Lab 2" lists the incidents of an examination with one incident in "Lab 2" and one in "Lab 3", and then those of the entry in "Lab 3"
- **THEN** the list holds the incident in "Lab 2" alone, and the second request is refused with 403 and the code `not_assigned`

### Requirement: Incidents named by their candidate
A list of incidents SHALL give each its candidate's name and reference to a request that also has `candidates:read`.

#### Scenario: Incident named by its candidate
- **WHEN** a proctoring service records an incident of the entry of "Candidate 1", `2027-0001`, and an administrator lists the incidents of the examination
- **THEN** the incident is listed with the name "Candidate 1" and the reference `2027-0001`

### Requirement: Record of an entry
To a request with `invigilation:read`, the assessment platform SHALL return, in one list in order of time, an entry's accepted access codes, admissions, refusals, changes of its additional time, incidents and those of its room and the whole examination, withdrawals, reinstatements, terminations lifted, and moves, each with the reason, and the entries of the kernel's activity trail of each of its attempts, an item named by its key and, as the marking progress gives it, its number in the test.

#### Scenario: Reconstructing a disputed attempt
- **WHEN** an entry was admitted at 08:02, suspended at 09:10, resumed at 09:25, readmitted on a second computer at 09:40, and completed at 10:30, with an incident at 09:38
- **THEN** its record lists those events in that order, each with its time and its actor, between the item views and saved responses of the attempt

#### Scenario: Act of another client of the kernel
- **WHEN** another client of the kernel suspends and resumes an attempt with the credential of the assessment platform, and an invigilator does so after it
- **THEN** the record names the invigilator for the second suspension and resumption alone, and `assessment_platform` for the first

#### Scenario: Record after the events are deleted
- **WHEN** an entry's access code was accepted 91 days ago, and the event log no longer holds the event
- **THEN** the entry's record still lists it, with its time and its actor

#### Scenario: Additional time given twice
- **WHEN** an administrator gives an entry 1,800 additional seconds in the timed unit `P1`, and 600 in their place an hour later
- **THEN** its record lists both, each with its time and the administrator, the second with 600 seconds and the 1,800 before

#### Scenario: Entry moved to a make-up examination
- **WHEN** an invigilator moves an entry to the make-up examination with the reason "Power cut in Lab 2, 09:10 to 10:00"
- **THEN** the record of the entry withdrawn and that of the entry added each list the move, with the reason, its time, and the invigilator

### Requirement: Interventions on a closed examination
The assessment platform SHALL refuse with 409 and the code `examination_closed` a suspension, a resumption, a grant of time, or a termination in a closed examination, and SHALL accept an incident for it.

#### Scenario: Incident reported the next day
- **WHEN** an invigilator records an incident for an entry of an examination closed the day before, with a time during the examination
- **THEN** the incident is recorded

### Requirement: Report of an examination
From an examination's close, the assessment platform SHALL return to a request with `invigilation:read` its report: the attendance list; the releases of its start code, the refusals, suspensions, resumptions, grants of time, terminations, liftings of these, incidents, withdrawals, and reinstatements, in the order of their times, each with its actor; and the signatures of "Signing the report". It SHALL refuse the report of an examination not closed with 409 and the code `examination_not_closed`.

#### Scenario: Examination of 40 candidates
- **WHEN** an examination of 40 entries closes, 37 having completed an attempt, 2 absent, and 1 moved to the make-up examination, with 1 incident and 300 seconds granted to each of the 37 attempts at once
- **THEN** its report lists the 40 entries with those states, the make-up examination beside the one moved, the incident, and the grant to each of the 37 attempts, each with its time and actor

#### Scenario: Candidate refused at the door
- **WHEN** an invigilator refuses at 08:10 a candidate without an identity card, who does not come back, and the examination closes
- **THEN** its report lists the entry as `refused`, and the refusal at 08:10 with the invigilator as its actor

#### Scenario: Candidate refused and then admitted
- **WHEN** an invigilator refuses a candidate at 08:10 and admits them at 08:20, and they complete their attempt
- **THEN** the report lists the entry once, as `completed`, and the refusal at 08:10

#### Scenario: Attempt the assessment platform suspended
- **WHEN** the assessment platform suspended an attempt for a request from outside Safe Exam Browser, and the examination is closed
- **THEN** its report lists the suspension with the assessment platform as its actor

#### Scenario: Report before the close
- **WHEN** an invigilator reads the report of a published examination
- **THEN** the assessment platform refuses with 409 and the code `examination_not_closed`

### Requirement: Failures of a CAT engine in the report
The report of an examination, and of a room, SHALL name in its attendance list the sections of each attempt that a failure of their CAT engine cut short.

#### Scenario: Engine down in a room
- **WHEN** a CAT engine fails for 10 minutes during the section `S1` of three candidates of "Lab 2"
- **THEN** the report of "Lab 2" names `S1` beside the attempt of each of the three

### Requirement: Close on request in the report and the record
Where a request closed the examination, its report SHALL list the close, with its time and who asked for it, and each attempt that it ended; the report of a room SHALL list those of its entries. The record of an entry whose attempt it ended SHALL list the close, by who asked for it, in the place of a termination. A report SHALL give the names of the staff members who did what it lists, but for names removed since, and no signature SHALL be of these.

#### Scenario: Closed while candidates write
- **WHEN** an invigilator ends the attempt of one entry for misconduct, and an administrator closes the examination at 22:08 while a second writes and a third has not come
- **THEN** the report lists the close at 22:08 with the administrator, by name, and one attempt that it ended, the record of the second gives the close by the administrator as the end of the attempt, and that of the first the termination by the invigilator alone

### Requirement: Report of a room
From when the hours of a room are over (`specs/platform/admission` "Hours of a room") and none of its entries waits or is admitted, the assessment platform SHALL return the report of that room: its entries, and the happenings of "Report of an examination" that concern one of them. It SHALL refuse one asked for earlier with 409 and the code `room_not_finished`, and one of a room without an entry with 404.

#### Scenario: Session that is over while another writes
- **WHEN** the hours of "Bandung 1" end at 08:30, its last candidate completes their attempt at 10:04, and the hours of "Bandung 2" begin at 13:00
- **THEN** from 10:04 the report of "Bandung 1" lists its entries and what happened to them alone, and that of "Bandung 2" is refused with 409 and the code `room_not_finished`

### Requirement: Breaks in the record and the report
The record of an entry and the report of an examination SHALL list each break, one given back as another, with the times it started and ended, and what ended it: the candidate, the limit, or a staff member or platform credential by name. The record SHALL give the item the break started at. A break SHALL be no incident.

#### Scenario: Two breaks in the report
- **WHEN** an examination is closed in which a candidate took a break from 09:40 to 09:45 that they ended, and one from 10:10 to 10:15 that the limit ended
- **THEN** its report lists both with those times, the first ended by the candidate and the second by the limit

### Requirement: Cut off in the record and the report
The record of an entry SHALL give, with their return or with the suspension or the completion that came first, since when nothing had been heard of a candidate who was cut off. The report of an examination SHALL list these times, the 100 longest of an attempt, each with its beginning and its end. None SHALL be an incident.

#### Scenario: Cut off in the record and the report
- **WHEN** nothing is heard of a candidate from 09:12 to 09:21, and the examination is closed later
- **THEN** the record of the entry gives their return at 09:21 with nothing heard since 09:12, the report lists the time from 09:12 to 09:21, and the examination has no incident

#### Scenario: Silences beyond the longest
- **WHEN** nothing was heard of a candidate for 9 minutes 100 times, and once before for 2 minutes, and the kernel deleted the event of their completion before it was read
- **THEN** the report lists the 100 times of 9 minutes

### Requirement: Breaks kept from readers of results
No result, export of results, rank, score board, or score report of the assessment platform SHALL say that a candidate was granted or took a break.

#### Scenario: Results exported after a break
- **WHEN** a staff member with `results:read` and without `invigilation:read` exports the results of an examination in which one candidate took a break
- **THEN** no column and no value of the export tells which candidate it was

### Requirement: Attendance list
The attendance list of a report SHALL give, for each entry, its number, its room, its state, the times each of its attempts started and completed, and the examination it was moved to, if any, with its candidate's name and reference only to a request that also has `candidates:read`.

#### Scenario: Report read by a proctoring service
- **WHEN** a platform credential with `invigilation:read` and without `candidates:read` reads the report
- **THEN** each entry is given by its number and room, with no name or reference

### Requirement: Signing the report
A staff session with `invigilation:write` SHALL sign the report of a closed examination or of a room, recording the staff member, the time, and the SHA-256 digest of that report without its signatures and the entries that moves added elsewhere; a staff member SHALL sign one again only once it has changed since their last signature of it, which stays. No operation SHALL remove a signature, and one by a platform credential SHALL be refused with 403 and the code `staff_member_required`.

#### Scenario: Report signed by the invigilator and the coordinator
- **WHEN** the invigilator and the coordinator of an examination sign its report at 10:05 and 10:07
- **THEN** the report gives both signatures with their names and times, each as holding what was signed

#### Scenario: Second signature of one staff member
- **WHEN** the invigilator signs the unchanged report again
- **THEN** the report holds one signature of the invigilator, made at 10:05

#### Scenario: Signed again after a change
- **WHEN** an incident is recorded the day after the invigilator signed, and the invigilator signs again
- **THEN** the report holds both signatures of the invigilator, the first as made on a report that has changed since, and the second as holding what was signed

#### Scenario: Room signed while another writes
- **WHEN** the invigilator of "Bandung 1" signs the report of that room at 10:10, an incident is recorded in "Bandung 2" at 14:00, and the examination closes
- **THEN** the report of the examination gives that signature as one of "Bandung 1" that holds what was signed

#### Scenario: Incident in a room already signed
- **WHEN** the reports of "Bandung 1" and "Bandung 2" are signed, and an incident is then recorded of an entry in "Bandung 1"
- **THEN** the signature of "Bandung 1" is given as made on a report that has changed since, and that of "Bandung 2" as holding what was signed

#### Scenario: Signature by a platform credential
- **WHEN** a platform credential with `invigilation:write` signs the report
- **THEN** the assessment platform refuses with 403 and the code `staff_member_required`, and the report holds no new signature

### Requirement: Signature of what was read
The request that signs a report SHALL name the report as its staff member read it, by its `ETag` in `If-Match`, as a change does (`specs/services/api-conventions` "Changes made on what was read"). A report that has changed since SHALL be left unsigned, and the request refused as such a change is.

#### Scenario: Incident recorded before the signature
- **WHEN** an invigilator reads the report, a colleague then records an incident, and the invigilator signs with the `ETag` read
- **THEN** the signature is refused with 412 and the code `precondition_failed`, and the report holds none

### Requirement: Signatures of the report
The report SHALL give each signature with the display name its staff member had as they signed, its time, and whether what was signed still stands; the report of an examination SHALL give those of its rooms too, each with its room. The name SHALL stay with the signature when the staff member's own is changed or removed, and SHALL go with the examination.

#### Scenario: Signer who left
- **WHEN** an administrator removes the name of a staff member who signed the report of an examination, and later deletes the examination
- **THEN** the report gives the signature with the name until then, and no row of the database holds the name afterwards

#### Scenario: Make-up draft deleted after the signatures
- **WHEN** an invigilator moves an entry to a make-up draft, the report of the closed examination is signed, and the draft is then deleted
- **THEN** the signature is given as holding what was signed

#### Scenario: Signed before an upgrade
- **WHEN** a report is signed, and a later version of the assessment platform is then installed
- **THEN** the signature is given as holding what was signed

#### Scenario: Candidate renamed after the signature
- **WHEN** the name or the reference of a candidate in a signed report is corrected
- **THEN** the report gives it as corrected, and the signature as made on a report that has changed since

#### Scenario: Incident recorded after the signatures
- **WHEN** an invigilator records an incident the day after both signed
- **THEN** the report lists the incident, and gives both signatures as made on a report that has changed since
