# platform/ranks Specification

## Purpose

Defines the ranks of an examination's entries by their outcomes, and the cut that a rank decides: what an examination states of them, when they are computed, and who reads them.

## Requirements

### Requirement: Rank of an examination
An examination MAY state a `rank`: as `outcomes`, 1 to 5 outcome variables the test version declares at test level, of single cardinality and base type `integer` or `float`, in the order "Rank" compares them, and as `shown_to_candidates` whether its candidates read their rank, which SHALL be false where they read `nothing`. An examination that states none SHALL rank no entry.

#### Scenario: Rank of SKD CPNS
- **WHEN** an administrator states the rank by `SCORE`, `TKP`, `TIU`, and `TWK`, read by the candidates
- **THEN** the examination is returned with that rank, in that order

#### Scenario: Rank by a text outcome
- **WHEN** an administrator states the rank by `SCORE` and then `LEVEL`, which the test declares of base type `identifier`
- **THEN** the assessment platform refuses with 422, naming `/rank/outcomes/1`

#### Scenario: Six outcomes of a rank
- **WHEN** an administrator states the rank by six outcomes
- **THEN** the assessment platform refuses with 422, naming `/rank/outcomes`

#### Scenario: Rank read where candidates read nothing
- **WHEN** an administrator states a rank read by the candidates of an examination whose candidates read `nothing`
- **THEN** the assessment platform refuses with 422, naming `/rank/shown_to_candidates`

### Requirement: Rank
Where an examination states a rank, the assessment platform SHALL rank each entry that is not withdrawn by its last completed attempt that is not cancelled, once its result is `final` and can no longer be cancelled: by the rank's first outcome, highest first, then by each next outcome in turn, a NULL value of one of these below every other. Entries equal in every outcome SHALL share a rank, and the next SHALL have the one that counts them all: 1, 2, 2, 4. Until then, it SHALL have none.

#### Scenario: Tie broken by the next outcome
- **WHEN** an examination ranks by `SCORE` and then `TKP`, and three final results hold `SCORE` 412, 398, and 398 with `TKP` 170, 165, and 172
- **THEN** their entries have the ranks 1, 3, and 2, of 3 ranked

#### Scenario: Tie in every outcome
- **WHEN** an examination ranks by `SCORE` and then `TKP`, and four final results hold `SCORE` 400, 380, 380, and 350, the two of 380 with the same `TKP`
- **THEN** their entries have the ranks 1, 2, 2, and 4

#### Scenario: Withdrawn entry left out
- **WHEN** an examination ranks by `SCORE`, and of three final results holding 412, 398, and 380 the entry of 398 is withdrawn
- **THEN** the other two have the ranks 1 and 2, of 2 ranked

#### Scenario: Result not yet final left unranked
- **WHEN** an examination that ranks has 120 entries with a completed attempt, 1 of them awaiting a mark
- **THEN** 119 entries are ranked, and the one awaiting a mark has no rank until its result is final

#### Scenario: Last attempt awaiting a mark after a final one
- **WHEN** an entry's first attempt is final with `SCORE` 400, and its second, completed later, awaits a mark
- **THEN** the entry has no rank until the second attempt's result is final, and is then ranked by the second

#### Scenario: Second attempt before its choice
- **WHEN** an entry of an examination whose candidates may cancel a result, with an attempt limit of 2, has a first attempt kept with `SCORE` 400, and a second completed with `SCORE` 450 whose candidate has not chosen
- **THEN** the entry has no rank until the choice is made, and is then ranked by 450 if the second is kept, or by 400 if it is cancelled

### Requirement: Erased candidates in a rank
An entry that has a rank as its candidate is erased (`specs/platform/candidates` "Erasure of a candidate record") SHALL still count in every other entry's rank, in the number ranked, and in the cut, also as other results change. Of it SHALL be kept only the values that the rank compares, and whether it is eligible for the cut, with nothing that tells whose they are. Neither it nor another in its place SHALL be returned. An entry without a rank SHALL leave nothing.

#### Scenario: Candidate erased after the release
- **WHEN** five released entries have the final ranks 1 to 5, with a cut of 2 places, and the candidate of the first is erased
- **THEN** the third is still returned with the rank 3 of 5, outside the cut, and with no change of it, and the results, and their export, hold the ranks 2 to 5

#### Scenario: Mark corrected after an erasure
- **WHEN** a correction then gives the last of the four left the best score of all
- **THEN** it has the rank 1, and the others 3, 4, and 5, of 5 ranked

#### Scenario: Two candidates erased at once
- **WHEN** the candidates of two of five ranked entries are erased in the same moment
- **THEN** the other three keep their ranks, of 5 ranked

#### Scenario: Candidate erased while the examination is open
- **WHEN** before the close a candidate is erased a second after their result became final, and another who is still writing
- **THEN** the final ranks count the first, and not the second

#### Scenario: Candidate erased during a rescoring
- **WHEN** the candidate of the first of four ranked entries is erased while a rescoring goes on, which moves the last past the third
- **THEN** the list of what it changed holds the rank 4 and then 3 of the one, and 3 and then 4 of the other

#### Scenario: Erased candidate below the threshold of the cut
- **WHEN** the candidate of the entry ranked first is erased, whose result holds the cut's `eligible` outcome false
- **THEN** it takes none of the places within the cut, as before

#### Scenario: Withdrawn candidate erased
- **WHEN** the first of three ranked entries is withdrawn, and its candidate erased after the other two have the ranks 1 and 2
- **THEN** they keep these, of 2 ranked

### Requirement: Rank by the first attempt
In an examination whose `solutions_shown` is `at_completion`, "Rank" and "No rank of a terminated attempt" SHALL take the first completed attempt that is not cancelled in place of the last, since who has read the solutions of one may answer the same questions right in the next.

#### Scenario: Second attempt after the solutions
- **WHEN** a candidate of such an examination ends a first attempt with `SCORE` 385, reads the solutions, and ends a second with 550
- **THEN** the entry is ranked by 385

#### Scenario: Second attempt that scores less
- **WHEN** a candidate of such an examination ends a first attempt with `SCORE` 385, and a second with 300
- **THEN** the entry is ranked by 385

#### Scenario: First attempt cancelled
- **WHEN** a candidate of such an examination, whose candidates may cancel a result, cancels their first attempt, and so reads no solution, and keeps the second with `SCORE` 412
- **THEN** the entry is ranked by 412

### Requirement: Equal values of a rank
"Rank" SHALL compare two values of an outcome rounded to 8 decimals, so that one score computed in two ways, which floating-point arithmetic may leave as two numbers, is equal.

#### Scenario: One score computed in two ways
- **WHEN** an examination ranks by `NILAI_AKHIR`, and two final results hold the same score as 4.2 and as 4.199999999999999
- **THEN** their entries share a rank, and where that rank is the last within a cut, both are within it

### Requirement: No rank of a terminated attempt
An entry SHALL have no rank, and SHALL NOT be counted among the ranked, where a request of `specs/platform/invigilation` "Terminating an attempt" completed its last completed attempt, or one that only cancelled ones follow. No earlier attempt SHALL rank in its place, and a cancel of the terminated attempt's result SHALL change nothing. An attempt completed by a close or by a move SHALL be ranked as any other.

#### Scenario: Entry terminated for misconduct
- **WHEN** an examination ranks by `SCORE` with a cut of 1 place and the multiple 2, and an invigilator terminated the attempt of the first of four entries, which hold 420, 410, 400, and 390
- **THEN** the first has no rank and is neither within the cut nor outside it, and the others have the ranks 1, 2, and 3, of 3 ranked, the first two of them within the cut

#### Scenario: Terminated attempt after a final one
- **WHEN** an entry's first attempt is final with `SCORE` 400, and an invigilator terminates its second, whose result its candidate then cancels
- **THEN** the entry has no rank

#### Scenario: Attempts ended by a close or a move
- **WHEN** a close on request ends the attempt of one entry, a move that was undone completed that of another, and both results are final
- **THEN** both entries are ranked

#### Scenario: Termination the kernel refused
- **WHEN** a candidate ends their attempt as an invigilator asks to terminate it, and the kernel refuses the termination
- **THEN** the entry is ranked

### Requirement: Ranks while results change
Each change of what the ranks of an examination depend on SHALL show in them within 30 seconds, and changes alone SHALL have them computed at most once every 15 seconds, however many there are. An entry a change leaves without a rank SHALL be returned without one at once.

#### Scenario: Changes in a short time
- **WHEN** the ranks of an examination were computed at 10:00:00, and entries of it are withdrawn at 10:00:02, 10:00:05, and 10:00:09
- **THEN** the ranks are computed once for the three, no sooner than 10:00:15, and leave out all three by 10:00:32

#### Scenario: Withdrawn entry read before the next computation
- **WHEN** an administrator withdraws the first of three ranked entries, and reads the results a second later
- **THEN** the withdrawn entry has no rank

#### Scenario: Second attempt completed before the next computation
- **WHEN** an entry is ranked by its first attempt, its candidate completes a second, whose result awaits a mark, and an administrator reads the results a second later
- **THEN** the entry has no rank

### Requirement: Rank beside its result
A rank, and its place as to the cut, SHALL be returned only beside the result it was computed from. Where the result returned with it is not `final`, or holds another value of an outcome the rank compares, or of the cut's `eligible`, the entry SHALL be returned without a rank until its rank is computed again: to staff, to its candidate, and in an export.

#### Scenario: Corrected mark read before the next computation
- **WHEN** an examination ranks by `SCORE` with a cut of 1 place, its ranks give the entry of 3 the first and that of 2 the second, and a second after the mark of 2 is corrected to 4 its candidate and staff read the results
- **THEN** both read the 4 without a rank, and once the ranks are computed again the rank 1, within the cut

#### Scenario: Changed score exported before its event is read
- **WHEN** the kernel holds a changed score of the third of three ranked entries whose event the assessment platform has not read, and an administrator exports the results
- **THEN** the export gives the first two their ranks, and the third its new score and no rank

#### Scenario: Eligibility corrected
- **WHEN** a rescoring turns true the outcome of eligibility of a ranked entry and leaves its scores, and the results are read before the ranks are computed again
- **THEN** the entry is returned without a rank, and not as outside the cut

### Requirement: No rank while a rescoring goes on
While a rescoring of its examination goes on, in which no result counts (`specs/platform/rescoring` "Results while a rescoring goes on"), no entry SHALL be returned with a rank or its place as to the cut, to staff or to its candidate, who SHALL read that it is still to come.

#### Scenario: Ranks read while a rescoring goes on
- **WHEN** of two entries with every answer right, a rescoring that doubles their points has revised the first alone, and staff read the results, and again once it has ended
- **THEN** neither entry has a rank in the first reading, and both have the rank 1 in the second

#### Scenario: Rank read by a candidate while a rescoring goes on
- **WHEN** a candidate reads their result after the close while a rescoring goes on, in an examination whose candidates read their rank, and again once it has ended
- **THEN** the first reading holds no rank and says that one is still to come, and the second holds the rank

#### Scenario: Ranks after a rescoring the kernel never received
- **WHEN** the assessment platform has asked for a rescoring that the kernel never received, and finds this out
- **THEN** each entry is returned with the rank it had

### Requirement: Ranks computed at once
As an examination closes, as the rank it states changes, as a request or the close releases its results, as a rescoring of it ends (`specs/platform/rescoring` "Progress of a rescoring"), and as its results are exported, its ranks SHALL hold every change made before, so that no release and no export gives a rank from before a change.

#### Scenario: Release after the last mark
- **WHEN** in a closed examination that ranks two entries, the mark of the second makes its result final, and an administrator releases the results a second later
- **THEN** each candidate reads their rank, of 2 ranked

#### Scenario: Export after a change
- **WHEN** the first of three ranked entries is withdrawn, and an administrator exports the results a second later
- **THEN** the export gives the other two the ranks 1 and 2, and the withdrawn one none

### Requirement: Reading a rank
To a request with `results:read`, each entry's rank and the number of entries ranked SHALL be returned with the results of its examination. A candidate of an examination whose candidates read their rank SHALL read theirs, and the number ranked, with their result. Before the close they SHALL read it with the examination's `closes_at`, until which it may change, and with whether their first or their last attempt decides it where they may make several.

#### Scenario: Rank read by a candidate
- **WHEN** a candidate whose result was released at completion reads it a minute later, and again after the close, in an examination whose candidates read their rank and whose `closes_at` is 2027-03-31T16:59:00Z
- **THEN** the first reading holds the rank 3 of 812 so far, which may change until 2027-03-31T16:59:00Z, and the second the final rank 9 of 2,140

#### Scenario: Result read before the ranks are computed
- **WHEN** the same candidate reads their result a second after they ended, before a computation has counted it
- **THEN** the reading holds no rank, and says that one is still to come

### Requirement: Final rank
The ranks of an examination SHALL be final once it is closed and no entry is still to be ranked by an attempt in progress, or by a result that awaits a mark or another score; one that "No rank of a terminated attempt" or "No rank without a score" leaves without a rank is not. Each rank SHALL be returned with whether it is final and how many entries are still to be ranked. Until it is final it is the rank so far, and nothing SHALL say whether an entry is within the cut.

#### Scenario: Essay marked after a release
- **WHEN** the rank of a closed examination of two essays has a cut of 1 place, the essay marked 3 is released, and the other is marked 4 and released a day later
- **THEN** staff and the first candidate read their rank as 1 of 1 so far, with 1 entry still to be ranked and no word on the cut, and from the next day as 2 of 2, final and outside the cut

#### Scenario: Entries that nobody waits for
- **WHEN** after the close the essay of a terminated attempt awaits a mark, another entry has a final result without the first score of the rank, and every other result is final
- **THEN** the ranks of the others are final

### Requirement: Final rank that changed
Where the rank of a released entry, or its place as to the cut, is final and another than when it was last final, as after a corrected mark, a rescoring, a withdrawal, or a reinstatement, it SHALL be returned with when it became so, to staff and to its candidate.

#### Scenario: Mark corrected after the release
- **WHEN** two released entries have the final ranks 1 and 2, and a correction of a mark on 5 January turns the two about
- **THEN** each is returned with its new rank and with 5 January, also after a later correction that moves neither

#### Scenario: Entry withdrawn and reinstated
- **WHEN** the first of three ranked entries is withdrawn after the release, and reinstated a day later
- **THEN** the two others are returned with the ranks 1 and 2 and the day of the withdrawal, and then with 2 and 3 and the day of the reinstatement, and the first with the rank 1 it had, and no day

### Requirement: No rank without a score
An entry whose deciding result is final and holds NULL as the rank's first outcome, such as the ability of a CAT engine that staff go without, SHALL have no rank, SHALL NOT be counted among the ranked, and SHALL be neither within the cut nor outside it. No earlier attempt SHALL rank in its place.

#### Scenario: Ability that never came
- **WHEN** an examination of three entries ranks by an ability, with a cut of 2 places, and staff go without that of the third, which the CAT engine never sent
- **THEN** the other two have the ranks 1 and 2, of 2 ranked, and the third has no rank, and its candidate reads neither one still to come nor a place as to the cut

### Requirement: Reading why an entry has no rank
The results of an examination returned to a request with `results:read` SHALL say of each attempt whether a request terminated it. A candidate who reads their rank SHALL read that it is still to come while their entry is to be ranked and has none, before the close and after it, and SHALL NOT where "No rank of a terminated attempt" or "No rank without a score" leaves it without one, or where the kernel holds no result of it any more.

#### Scenario: Terminated attempt read by staff
- **WHEN** an administrator reads the results of an examination that ranks, in which an invigilator terminated the attempt of one entry and a close on request ended that of another
- **THEN** the first entry has no rank and its attempt is returned as terminated, and the second has its rank and its attempt is not

#### Scenario: Terminated attempt read by its candidate
- **WHEN** a candidate whose attempt was terminated reads their result before the close, in an examination whose candidates read their rank
- **THEN** the reading does not say that a rank is given

### Requirement: Cut of a rank
A rank MAY state a `cut` ("Cut by rank"): `places`, a whole number from 1 to 1,000,000; `multiple`, from 1 to 100 with at most 2 decimals; `label`, 1 to 200 characters naming the programme's rule, none a control character; and optionally `eligible`, a test outcome of single cardinality and base type `boolean` that a result holds true to be within the cut. The assessment platform SHALL refuse another value of each with 422, naming it.

#### Scenario: Cut of Seleksi Kedinasan
- **WHEN** an administrator states a rank by `SCORE`, `TKP`, `TIU`, and `TWK` with the cut of 120 places, the multiple 3, the label "3 × kebutuhan, Peraturan Menteri PANRB Nomor 13 Tahun 2026, Pasal 13", and `eligible` `LULUS_PG`
- **THEN** the examination is returned with that rank and cut

#### Scenario: Multiple of three decimals
- **WHEN** an administrator states a cut with the multiple 1.125
- **THEN** the assessment platform refuses with 422, naming `/rank/cut/multiple`

#### Scenario: Eligibility by a number
- **WHEN** an administrator states a cut whose `eligible` is `SCORE`, which the test declares of base type `float`
- **THEN** the assessment platform refuses with 422, naming `/rank/cut/eligible`

### Requirement: Cut by rank
In an examination whose rank states a cut ("Cut of a rank"), the assessment platform SHALL place a ranked entry within the cut when its result holds the cut's `eligible` outcome true, where the cut names one, and fewer such entries rank above it than the cut's places times its multiple, rounded down; every entry tied at the cut is thus within it. Every other ranked entry SHALL be outside the cut, and an entry without a rank neither.

#### Scenario: Three times the places, with a tie at the cut
- **WHEN** a cut of 2 places and the multiple 3 applies to 10 ranked entries whose ranks are 1, 2, 3, 4, 5, 6, 6, 8, 9, and 10
- **THEN** the 7 entries of the ranks 1 to 6 are within the cut, and the 3 others outside it

#### Scenario: Multiple that leaves a fraction
- **WHEN** a cut of 7 places and the multiple 1.5 applies to 12 entries ranked 1 to 12
- **THEN** the entries ranked 1 to 10 are within the cut, and those ranked 11 and 12 outside it

#### Scenario: Entry below a threshold
- **WHEN** a cut of 1 place and the multiple 2, whose `eligible` is `LULUS_PG`, applies to entries ranked 1, 2, and 3, of which the first holds `LULUS_PG` false
- **THEN** the entries ranked 2 and 3 are within the cut, and the first outside it

#### Scenario: Entry without a rank at the cut
- **WHEN** an entry of that examination awaits a mark
- **THEN** it is neither within the cut nor outside it, and is not counted for the others

### Requirement: Reading the cut
To a request with `results:read`, whether each entry is within the cut, whether its result holds what the cut asks for as `eligible`, and how many entries are within the cut, SHALL be returned with the results of its examination, once its ranks are final ("Final rank"). A candidate who reads their rank ("Reading a rank") SHALL then read with it whether they are within the cut and hold what it asks for, with its label, and that the organisation, by its name, applies this rule to the ranks.

#### Scenario: Cut read by a candidate
- **WHEN** a candidate ranked 2 of 119, within a cut labelled "3 × kebutuhan, Peraturan Menteri PANRB Nomor 13 Tahun 2026, Pasal 13", reads their result once the ranks are final
- **THEN** the candidate reads the rank 2 of 119, that they are within the cut, the label, and that "Assessment School applies this rule to the ranks of this examination."

#### Scenario: Cut read by staff
- **WHEN** an administrator then reads the results of that examination, in which 360 entries are within the cut
- **THEN** each entry is returned within the cut or outside it, with 360 within it

#### Scenario: Cut read below a threshold
- **WHEN** a candidate outside a cut whose `eligible` is `LULUS_PG` reads their result, which holds `LULUS_PG` false
- **THEN** the cut is returned with `eligible` false
