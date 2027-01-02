# platform/attempt-settings Specification

## Purpose

Defines what an examination states of how its attempts go, and gives to its delivery: when they end, the schedule of the test parts, how often a question may be shown, the supports and breaks offered, and the context values they start with.

## Requirements

### Requirement: End that waits for every answer
An examination SHALL state as `end_waits_for_answers` whether the end of its attempts waits until every question is answered, `false` unless the request states otherwise, which publication SHALL give to its delivery (`specs/kernel/deliveries` "End that waits for every answer").

#### Scenario: End that waits for every answer
- **WHEN** a candidate of an examination whose end waits until every question is answered ends the attempt with 2 of 110 questions unanswered
- **THEN** the attempt is still in progress, and is completed once the 2 are answered and the candidate ends it

### Requirement: Time warning minutes
An examination SHALL state as `time_warning_minutes` the minutes, from 1 to 60, before the end of a timed unit at which the player warns the candidate, 5 unless the request states another, which publication SHALL give to its delivery (`specs/kernel/deliveries` "Time warning minutes").

#### Scenario: Warning one minute before the end
- **WHEN** an examination states `time_warning_minutes` 1, and a candidate's test has 1 minute remaining
- **THEN** the player warns the candidate that 1 minute remains, and gave no warning at 5 minutes

#### Scenario: Warning out of range
- **WHEN** an administrator creates an examination with `time_warning_minutes` 61
- **THEN** the assessment platform refuses with 422, naming `time_warning_minutes`

### Requirement: Schedule of test parts
An examination MAY state as `part_schedule` the time each test part of its test opens and closes, which publication SHALL give to its delivery (`specs/kernel/deliveries` "Schedule of test parts"), and which SHALL be refused with 422, naming the member, where the kernel would refuse it. A request SHALL change it, and its delivery's, until an attempt of the examination starts, and SHALL be refused after with 409 and the code `attempt_started`.

#### Scenario: Subtests of SIMAK UI
- **WHEN** an examination schedules the part `math` from 08:30 to 09:25 WIB and `english` from 09:25 to 09:55 WIB, and a candidate admitted at 09:30 starts
- **THEN** the candidate begins at the first question of `english` with 25 minutes left, and `math` is ended without an answer

#### Scenario: Schedule changed after a start
- **WHEN** an administrator changes the `part_schedule` of a published examination one attempt of which has started
- **THEN** the assessment platform refuses with 409 and the code `attempt_started`, and the delivery keeps its schedule

#### Scenario: Schedule of a part the test does not hold
- **WHEN** an administrator schedules the part `physics`, which the examination's test does not hold
- **THEN** the assessment platform refuses with 422, naming `/part_schedule/0/test_part`

### Requirement: Supports offered to every candidate
An examination MAY state as `offered_supports` a PNP document of at most 8,192 bytes of UTF-8 that only offers supports as options, and SHALL refuse one that activates or prohibits a support or declares additional testing time, naming it. Each attempt SHALL start with the candidate record's PNP document, to which each support the examination's offers is added as an option, with its parameters, unless the candidate's names that support; a change SHALL apply to the attempts started after it.

#### Scenario: Contrast and text size for every candidate
- **WHEN** an examination offers `high-contrast` and `text-appearance` with a `font-size` of 18, and a candidate with no PNP document starts an attempt
- **THEN** the player offers the candidate high contrast and larger text as options, both off when the attempt loads

#### Scenario: Candidate's own document kept
- **WHEN** the same examination is taken by a candidate whose PNP document activates `text-appearance` with a `font-size` of 24 and prohibits `high-contrast`
- **THEN** the candidate's text is shown at 24 points when the attempt loads, and the player offers no high contrast

#### Scenario: Screen reader of a candidate offered reading aloud
- **WHEN** an examination offers `spoken` with the `reading-type` `computer-read-aloud`, and a candidate whose PNP document activates it with `screen-reader` starts an attempt, or the other way round
- **THEN** the attempt starts with the candidate's own document alone, whose `reading-type` holds

#### Scenario: Candidate's document of the greatest length
- **WHEN** the same examination is taken by a candidate whose PNP document has 65,536 bytes and names neither support
- **THEN** the attempt starts with the candidate's document alone

#### Scenario: Examination that activates a support
- **WHEN** an administrator states for an examination a PNP document that activates `magnification` at initialisation
- **THEN** the assessment platform refuses with 422, naming `magnification`

#### Scenario: Supports document too long
- **WHEN** an administrator states offered supports of 8,193 bytes
- **THEN** the assessment platform refuses with 422, naming `offered_supports`

#### Scenario: Supports changed during the window
- **WHEN** an administrator adds `high-contrast` to the offered supports at 10:00, while one attempt is in progress that started at 09:00
- **THEN** that attempt offers no high contrast, and an attempt started at 10:05 offers it

### Requirement: Supports offered as access needs
An examination SHALL return the access needs its `offered_supports` offer, and SHALL take a change of them, as `specs/platform/candidates` "Access needs of a candidate record", "Reading aloud or a screen reader", and "Change of access needs" say of a candidate record. Stated with `offered_supports`, they SHALL be written into those.

#### Scenario: Supports offered without a document
- **WHEN** an administrator states high contrast and text at 24 points as the supports an examination offers, whose `offered_supports` also offer `braille`
- **THEN** `offered_supports` is a PNP document that offers the three, and the answer names `braille` beside the two

### Requirement: No break offered to everyone
The assessment platform SHALL refuse with 422, naming `breaks`, an examination whose `offered_supports` gives `breaks`, so that a candidate's own PNP document alone grants them.

#### Scenario: Breaks among the supports offered
- **WHEN** an administrator states for an examination a PNP document whose `environment` gives `breaks` as true
- **THEN** the assessment platform refuses with 422, naming `breaks`

### Requirement: Limit of breaks of an examination
An examination MAY state `break_minutes`, from 0 to 1,440, which SHALL be the `break_seconds` of its delivery (`specs/kernel/deliveries` "Breaks of a delivery limited"): how long the breaks of one attempt may take together, for the candidates whose PNP document names `breaks`. It SHALL NOT change once the examination is published.

#### Scenario: Ten minutes of breaks
- **WHEN** an examination that states `break_minutes` 10 is published
- **THEN** the kernel returns its delivery with `break_seconds` 600

#### Scenario: Limit changed after the publication
- **WHEN** an administrator changes the `break_minutes` of a published examination
- **THEN** the assessment platform refuses with 409, and the limit stays

### Requirement: Time that does not fit before the end
Where an examination states an `ends_at`, staff SHALL be told, until its close, how many entries may lose additional time or breaks at it, and when the last would finish. An attempt SHALL count from its start or else the `closes_at` of its room, later by a suspension, for the maximum time of the test or the limited parts it takes (`specs/platform/admission` "Test parts that a candidate takes"), or, in a `part_schedule`, until the last closes for it, with its additional time and `break_minutes`.

#### Scenario: More time given after the publication
- **WHEN** a published examination closes admission at 09:00, ends at 11:00, and holds a test of 120 minutes, and a candidate who has not started is given half as much time again
- **THEN** staff are told that 1 entry may not finish before 11:00, and that it would by 12:00

#### Scenario: End set before a candidate with more time finishes
- **WHEN** a candidate with half as much time again started an attempt at that test at 08:20, and the end is moved to 11:00
- **THEN** staff are told that 1 entry would finish by 11:20, and nothing of it once the attempt is over

#### Scenario: Additional time in a suspension
- **WHEN** an examination that closes admission at 09:00, ends at 11:00, and holds a test of 120 minutes is suspended at 08:50, and a candidate with half as much time again has not started
- **THEN** staff are told at 09:10 that 1 entry may not finish before 11:00, and that it would by 12:20

#### Scenario: Further attempt of a candidate with more time
- **WHEN** a candidate with half as much time again has completed one attempt of the 2 that an examination allows, and its end leaves 120 minutes for a test of 120
- **THEN** staff are told that 1 entry may not finish before it, and nothing once the second is over, or where the first was terminated

#### Scenario: End too early for additional time
- **WHEN** an examination closes admission at 09:00, ends at 11:00, and holds a test of 120 minutes, and one of its 30 candidates is given twice the time
- **THEN** staff are told before the publication that 1 entry may not finish before 11:00, and that it would by 13:00

#### Scenario: End too early for the breaks
- **WHEN** an examination closes admission at 09:00, ends at 11:00, holds a test of 120 minutes, and states `break_minutes` 15, and one of its 30 candidates is granted breaks
- **THEN** staff are told before the publication that 1 entry may not finish before 11:00, and that it would by 11:15

#### Scenario: End late enough
- **WHEN** the same examination ends at 11:15
- **THEN** staff are told nothing

#### Scenario: Time of the test parts
- **WHEN** the same examination holds a test that states no time limit itself, and two test parts of 60 minutes each, and ends at 11:00
- **THEN** staff are told that 1 entry would finish by 11:15

#### Scenario: Additional time of the test parts taken
- **WHEN** the same examination holds a test of parts of 60, 40, and 30 minutes, of which a candidate with twice the time takes the last two
- **THEN** staff are told that 1 entry would finish by 11:20

#### Scenario: Additional time in scheduled test parts
- **WHEN** the same examination holds a test of one part, open from 09:00 to 11:00, and a candidate is given half as much time again
- **THEN** staff are told that 1 entry would finish by 12:00

### Requirement: Time that nothing limits before the end
An entry whose breaks no `break_minutes` limits, or whose additional time is unlimited, SHALL count among those that may not finish before `ends_at`. Staff SHALL be told no time by which all of them would where one is such an entry, or takes a test part without a maximum time. They SHALL be told neither candidate nor need, and the examination SHALL be published all the same once they confirm.

#### Scenario: Breaks without a limit
- **WHEN** an examination that states an `ends_at` and no `break_minutes` has one candidate who is granted breaks
- **THEN** staff are told that 1 entry may not finish before the end, and no time by which it would

#### Scenario: Additional time beside a part without a limit
- **WHEN** an examination closes admission at 09:00 and holds a test of instructions without a time limit and a part of 80 minutes, a candidate is given half as much time again, and the examination ends at 10:55, and then at 11:00
- **THEN** staff are told that 1 entry may not finish before 10:55, and no time by which it would, and nothing of 11:00

#### Scenario: Unlimited time beside a part without a limit
- **WHEN** the same examination ends at 17:00, and the candidate's additional time is unlimited
- **THEN** staff are told that 1 entry may not finish before the end, and no time by which it would

### Requirement: Longer time in a room
To a request with `candidates:read`, an examination SHALL be answered with each of its rooms in which the additional time or the breaks of a candidate let their attempt last longer than it would without, and with how long the longest of those lasts, its breaks included: with no time where nothing limits it, as where no `break_minutes` is stated. It SHALL name neither candidate nor need, and to a staff member who is not an administrator only rooms that their assignments cover.

#### Scenario: Twice the time in one room
- **WHEN** an examination of a test of 60 minutes has 2 entries in "Lab 1" and 1 in "Lab 2", whose candidate has a time multiplier of 2
- **THEN** it is answered with "Lab 2" alone, and with 7,200 seconds for it

#### Scenario: Breaks in another
- **WHEN** a candidate in "Lab 1" is granted breaks, and the examination states `break_minutes` 15, and then none
- **THEN** it is answered with 4,500 seconds for "Lab 1", and then with "Lab 1" without a time

#### Scenario: More time in a room beside a part without a limit
- **WHEN** a test has instructions without a time limit and a part of 60 minutes, and an entry in "Lab 1" has 30 minutes more for that part
- **THEN** the examination is answered with "Lab 1" without a time

#### Scenario: Longer times read by the staff of one room
- **WHEN** an invigilator assigned to "Lab 1" alone reads that examination
- **THEN** they are answered with the longer time of "Lab 1" and not with that of "Lab 2"

#### Scenario: Longer times read by who releases the results
- **WHEN** a staff member whose one role is Results reads that examination
- **THEN** they are answered without longer times

#### Scenario: More time for the shorter subject
- **WHEN** candidates choose a subject of 60 minutes or one of 30, and an entry in "Lab 1" has 15 minutes more for the shorter, and one in "Lab 2" 15 more for the longer
- **THEN** the examination is answered with 2,700 seconds for "Lab 1", and with 4,500 for "Lab 2"

### Requirement: Context of the attempts
An examination MAY state values for context variables, of at most 65,536 bytes of JSON and 1,000 values of JSON counted as those of a request's body, which a request MAY change until the examination is closed. The assessment platform SHALL give them to the kernel with each attempt it starts from then on, as `specs/platform/entries` "Context of an entry" states, with the entry's room, where it has one, as the environment identifier (`specs/kernel/attempts` "Context for the attempt").

#### Scenario: Room read as the environment identifier
- **WHEN** an entry in the room `lab-3` starts an attempt of a test whose item sets the outcome `ROOM` from `QTI_CONTEXT.environmentIdentifier`
- **THEN** the attempt's result holds `lab-3` for `ROOM`

#### Scenario: Context variable of an examination
- **WHEN** an examination states `"B2"` for the context variable `COHORT`, and an entry of it starts an attempt of a test whose item sets the outcome `GROUP` from `COHORT`
- **THEN** the attempt's result holds `"B2"` for `GROUP`

#### Scenario: Context too long
- **WHEN** a request gives an examination a context variable a text of 65,536
- **THEN** the assessment platform refuses it, naming the member

### Requirement: Context the kernel refuses
The assessment platform SHALL refuse with 422, naming each `/context_values/<variable>`, the context values the kernel would refuse at the start (`specs/kernel/attempts` "Context for the attempt"), when a request gives them or changes the test, and, naming the entry, at publication. A start the kernel still refuses SHALL leave the entry `admitted` without an attempt, refused with 409 and `examination_settings_refused` with the kernel's reasons.

#### Scenario: Value the test does not declare
- **WHEN** an invigilator gives a published examination a value for `COHRT`, a context variable no item of its test declares, and an integer for `COHORT`, which an item declares a string
- **THEN** the assessment platform refuses with 422, naming `/context_values/COHRT` and `/context_values/COHORT`, and the examination's context is unchanged

#### Scenario: Every waiting entry admitted with a refused context
- **WHEN** an invigilator admits every waiting entry of a published examination, with 3 entries waiting, whose context the kernel refuses at the start, as a value of `COHRT` that no item of its test declares
- **THEN** the 3 entries are `admitted`, and the start of each is refused with 409 and `examination_settings_refused`, naming `/context_values/COHRT` as the kernel does, and leaves it `admitted` with no attempt

#### Scenario: Context corrected after a refusal
- **WHEN** the invigilator then replaces `COHRT` with `COHORT`, which an item declares, and the candidate presses Start again
- **THEN** the attempt starts, and the entry has made 1 attempt

### Requirement: Choice of a part the test lacks
Where a context variable chooses test parts (`specs/platform/access` "What a test needs of each candidate"), the assessment platform SHALL refuse a value that names anything but these parts, as it does one of "Context the kernel refuses", and SHALL name the parts. The kernel takes such a value, and the candidate would sit without the part meant, with nobody told. A variable that chooses no part SHALL take every value of its cardinality and base type.

#### Scenario: Subject misspelt
- **WHEN** staff give an entry `physics` and `biologi` for `SUBJECTS`, by which its candidate chooses among the test parts `physics`, `chemistry`, and `biology`
- **THEN** the assessment platform refuses with 422, naming `/context_values/SUBJECTS`, `biologi`, and the three parts, and the entry is unchanged

#### Scenario: Subject misspelt in a list
- **WHEN** a list of candidates gives its second candidate the same value, and its first `physics`
- **THEN** the assessment platform refuses it, naming `/candidates/1/context_values/SUBJECTS`, and enters nobody

#### Scenario: Variable that chooses no part
- **WHEN** staff give the identifier `biologi` for `INTERESTS`, a variable that the test declares and by which no part is chosen
- **THEN** the assessment platform takes it

### Requirement: Entry without a part
A start of an entry to which the test would present nothing (`specs/kernel/attempts` "Start of an attempt that would present nothing"), as where candidates choose every test part and the entry names none, SHALL be refused with 409 and `nothing_presented`, and SHALL leave the entry `admitted` without an attempt, so that it uses up none and staff can still give it a part.

#### Scenario: Entry that names no part
- **WHEN** a candidate whose entry gives no `SUBJECTS` presses Start in an examination of one attempt, whose test parts `physics`, `chemistry`, and `biology` are each chosen by it, and presses it again once staff have given the entry `chemistry`
- **THEN** the first start is refused with 409 and `nothing_presented`, the entry staying `admitted` with no attempt, and the second starts the attempt at the item of `chemistry`
