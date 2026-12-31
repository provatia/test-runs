# platform/score-board Specification

## Purpose

Defines the score board of an examination: a public page of the candidate interface that lists, by entry number, the released results of an examination whose results are released as each attempt ends, while staff keep it on.

## Requirements

### Requirement: Score board setting
An examination SHALL state as `score_board` whether its score board is on, `false` unless the request states otherwise. It MAY be on only in an examination whose results are released `at_completion` and whose candidates read anything but `nothing`, and is turned on or off only with `results:release` (`specs/platform/access` "Write scopes of results and records").

#### Scenario: Board of an examination whose candidates read nothing
- **WHEN** an administrator turns on the score board of an examination whose results are released `at_completion` and whose candidates read `nothing`
- **THEN** the assessment platform refuses with 422, naming `score_board`

#### Scenario: Board not stated
- **WHEN** an invigilator creates an examination without stating its score board
- **THEN** the examination is returned with its score board off

#### Scenario: Board of results released by staff
- **WHEN** an administrator turns on the score board of an examination whose results are released `by_staff`
- **THEN** the assessment platform refuses with 422, naming `score_board`

### Requirement: Score board turned on before the publication
A score board SHALL be turned on only while its examination is a draft, so that every candidate is told of it before Start (`specs/platform/candidate-interface` "Score board told to the candidate"), and MAY be turned off in any state.

#### Scenario: Board turned on before the publication
- **WHEN** an administrator turns on the score board of a draft examination whose results are released `at_completion` and whose candidates read `score`, and publishes it at 09:00
- **THEN** the examination is returned with its score board on, and the board's address answers from 09:00 without signing in, and 404 before

#### Scenario: Board turned on after the publication
- **WHEN** an administrator turns on the score board of a published examination
- **THEN** the assessment platform refuses with 409 and the code `examination_published`, and the board is off

#### Scenario: Board turned on after the close
- **WHEN** an administrator turns on the score board of a closed examination
- **THEN** the assessment platform refuses with 409 and the code `examination_closed`, and the board is off

### Requirement: Board reachable only while on
The assessment platform SHALL answer a request for an examination's score board, without a token or a sign-in, only while the board is on, and SHALL answer one for a board that is off, of an examination that was deleted, or of an identifier no examination has, with the same 404.

#### Scenario: Board turned on
- **WHEN** an administrator turns on the score board of a draft examination whose results are released at completion, publishes it, and a person who has not signed in opens its address
- **THEN** the board is shown

#### Scenario: Board turned off
- **WHEN** an administrator turns the board off at 10:30, and the same person asks for it at 10:30:05
- **THEN** the assessment platform answers 404, as for an examination that does not exist, and the open page says that the board is no longer shown and shows no value

### Requirement: What the board shows
The board SHALL show the examination's title and, for each released entry that is not withdrawn, its number and the values of the first 20 outcomes its candidates read, with labels and maxima, held by its last completed attempt neither cancelled nor open to a choice to cancel it (`specs/platform/results-release` "Outcomes candidates read" and "Cancelling a result"). It SHALL show no unreleased entry, and no value of an attempt in progress or resting on a score still awaited.

#### Scenario: Board of SKD CPNS
- **WHEN** an examination's candidates read `SCORE`, `TWK`, `TIU`, and `TKP`, and the entry numbered 4817 is released with 60, 75, and 120 in the three sections and 255 in all
- **THEN** the board shows the row of 4817 with 255, 60, 75, and 120 under the four labels, and no name or reference of its candidate

#### Scenario: Attempt in progress
- **WHEN** the candidate of the entry numbered 2210 saves a correct answer in an attempt in progress
- **THEN** the board has no row of 2210, and the answer it is drawn from holds nothing of 2210

#### Scenario: Result cancelled at the end
- **WHEN** the candidate of the entry numbered 913 cancels the result at the end of the only attempt
- **THEN** the board never has a row of 913

#### Scenario: Second attempt before its choice
- **WHEN** the entry numbered 77, released with `SCORE` 400 from its first attempt of an attempt limit of 2, completes a second with `SCORE` 450 whose candidate has not chosen
- **THEN** the row of 77 shows 400 until the choice, then 450 if the second is kept, or 400 still if it is cancelled

#### Scenario: Board read while a rescoring goes on
- **WHEN** a person reads the board of two released entries before a rescoring of the examination has ended
- **THEN** both rows show no value, and the board counts two entries that await a score

#### Scenario: Entry withdrawn after its release
- **WHEN** a board shows the rows of 1, 2, and 3, and an invigilator withdraws the entry numbered 2
- **THEN** the next reading of the board has the rows of 1 and 3 alone

#### Scenario: Entry not released yet
- **WHEN** the entry numbered 3, withdrawn before its result was released, is reinstated, and the board is read before the release that follows
- **THEN** the board has no row of 3

### Requirement: Maximum of an outcome on the board
A page of the board SHALL name the maximum of an outcome where every result it shows was scored under that maximum, and none where two versions of the test gave them two (`specs/platform/rescoring` "Version that gave a score").

#### Scenario: Board of an attempt that a rescoring skipped
- **WHEN** a rescoring that doubles the points of a test of 2 points skipped the second of the two results of a board
- **THEN** the board shows 4 and 2 under the outcome's label, and names no maximum until a later rescoring has scored both

### Requirement: Row by the first attempt
In an examination whose `solutions_shown` is `at_completion`, a row SHALL show the first such attempt in place of the last, as `specs/platform/ranks` "Rank by the first attempt" ranks it, also where the examination ranks no entry.

#### Scenario: Second attempt after the solutions on the board
- **WHEN** the candidate of the entry numbered 77 ends a first attempt with `SCORE` 385, reads its solutions, and ends a second with 550
- **THEN** the row of 77 shows 385

### Requirement: No row of a terminated attempt
The board SHALL leave out an entry that `specs/platform/ranks` "No rank of a terminated attempt" leaves without a rank, also in an examination that states none.

#### Scenario: Attempt terminated for misconduct
- **WHEN** an invigilator terminates the attempt of the entry numbered 1305, and its result is released
- **THEN** the board has no row of 1305

### Requirement: Board names no candidate
The board, and the answer of the assessment platform it is drawn from, SHALL hold no name, reference, access code, candidate identifier, attempt identifier, or time, and SHALL hold of each entry only its number and values.

#### Scenario: Answer behind the board
- **WHEN** a person reads the answer the board of 30 released entries is drawn from
- **THEN** it holds 30 numbers with their values, and no name, reference, access code, identifier of a candidate or an attempt, or time of a start or a completion

### Requirement: Values follow the results
A release, and a value that a mark, a correction, or a rescoring changes, SHALL show on an open board within 15 seconds, by the page's refresh of "Page refreshed while shown".

#### Scenario: Entry released
- **WHEN** the entry numbered 4817 is released at 10:15:00
- **THEN** a board open since 10:00 shows the row of 4817 by 10:15:15

### Requirement: Readings of a board
Each instance of the assessment platform SHALL read which entries a board shows, and the results of each of its pages from the kernel, at most once every 5 seconds, whatever the number of people who read it and whichever pages they ask for. A reading that fails SHALL be the answer to everyone who asks within those 5 seconds.

#### Scenario: Board read by many
- **WHEN** 500 people read the first page of a board for 1 minute
- **THEN** an instance asks the kernel for that examination's results at most 12 times in that minute

#### Scenario: Pages past the last
- **WHEN** a person asks within 5 seconds for the pages 1 to 10, and for the page 2147483647, of a board of 250 released entries
- **THEN** the entries are read from the database once, and the results of each of the 3 pages from the kernel once, and each page past the third is answered without a row

#### Scenario: Board of a kernel that fails
- **WHEN** 10 people ask within 5 seconds for a board whose results the kernel fails to give
- **THEN** the kernel is asked for them no more often than for one of the 10, and each is answered 503

### Requirement: Pages of the board
The board SHALL list its entries in the order of their numbers, those whose result still awaits a score after every other, 100 to a page, with a control to each other page, and SHALL say how many await one, whichever page is shown. Where the page shown is gone, it SHALL show the last one.

#### Scenario: Examination of 250 released entries
- **WHEN** 250 entries of an examination are released
- **THEN** the board's first page lists the 100 of the lowest numbers, and its third the 50 of the highest

#### Scenario: Entry withdrawn from the last page
- **WHEN** 101 entries are released, a person has the board's second page open, and one of the entries is withdrawn
- **THEN** the page shows the 100 that are left, and never that no result is released

#### Scenario: Entry that awaits a mark
- **WHEN** the entries numbered 4 and 5 are released, and the result of 4 awaits the mark of its essay, which is then given
- **THEN** the board lists 5 before 4 and says that one result awaits a score, and after the mark lists 4 before 5 and says nothing of a score awaited

#### Scenario: Result that awaits its score again
- **WHEN** a rescoring leaves the final result of the only entry of a board without a score, since the response processing of the new version stops
- **THEN** the board shows no value of the entry, and says that one result awaits a score

### Requirement: Board after the close
After the examination closes, the board SHALL stay reachable while it is on, SHALL say that the examination is closed, and SHALL show the values the results hold.

#### Scenario: Board after the close
- **WHEN** an examination closes at 12:00 with its board on, and an essay of the entry numbered 4 is marked at 14:00, which makes its `SCORE` 78
- **THEN** at 13:00 the board says that the examination is closed and shows 4 without a value of `SCORE`, and at 14:01 shows 78

### Requirement: Page refreshed while shown
The page of the board SHALL ask for the board every 10 seconds while it is shown, and nothing while it is hidden, and a refresh SHALL neither move the focus nor be announced by a screen reader.

#### Scenario: Board left open in a hidden tab
- **WHEN** a person opens the board, leaves its tab for 10 minutes, and returns to it
- **THEN** the page asked for nothing while hidden, and asks once it is shown

### Requirement: Board that takes long to load
While the first answer of the board is awaited for longer than a second, its page SHALL say that it is loading and what to check if that lasts, and nothing of the browser.

#### Scenario: Board that takes long to load
- **WHEN** a person opens the board, and the assessment platform does not answer for 6 seconds
- **THEN** the page says after a second that it is loading, and does not ask for a newer browser

### Requirement: Accessibility of the board
The page of the board SHALL conform to WCAG 2.2 level AA, SHALL be operable with a keyboard alone, SHALL give its values as a table whose headers a screen reader announces with each value, and SHALL need no horizontal scrolling in a viewport 320 CSS pixels wide except within the table, which WCAG 2.2 success criterion 1.4.10 allows.

#### Scenario: Value read by a screen reader
- **WHEN** a person using a screen reader moves to the value of `TWK` in the row of the entry numbered 4817
- **THEN** the screen reader announces 4817, "Tes Wawasan Kebangsaan", and the value

### Requirement: Language of the board
The page of the board SHALL take its strings from the locale chosen in its tab (`specs/platform/candidate-interface` "Language chosen by the candidate"), otherwise from the first the browser prefers, otherwise from English, and SHALL stand the title and the labels staff write in elements whose language is stated as unknown, by an empty `lang` attribute.

#### Scenario: Board in Indonesian
- **WHEN** a person whose browser prefers Indonesian opens the board of an examination titled "Tryout SKD 3"
- **THEN** every string of the page is Indonesian, and the title has an empty `lang` attribute

### Requirement: First load of the board
The files the page of the board loads, its scripts and its stylesheet, SHALL be at most 11.1 kB compressed with Brotli, and the answer it is drawn from SHALL be read with the same number of database statements for a page of 1 entry as for one of 100.

#### Scenario: First load of the board
- **WHEN** the candidate interface is built
- **THEN** the scripts and the stylesheet the board's page loads are at most 11,100 bytes compressed with Brotli

#### Scenario: Statements of a page
- **WHEN** the board of an examination of 1 released entry is read, and then that of one of 100
- **THEN** both answers are read with the same number of database statements
