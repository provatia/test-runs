## ADDED Requirements

### Requirement: Last mark within reach
The screen of an examination's marking and that of a response to mark SHALL name the last mark that its marker gave and may still change, with its question where that is another, and SHALL lead to its response. The screen of that response SHALL show the mark given and when, take another in its place by the same keys and fields, and name and lead to the one before it. It SHALL then lead back to the response the marker held, or to the marking, changed or not.

#### Scenario: Wrong key seen on the next answer
- **WHEN** a marker presses 3 and Enter where they meant 4, sees on the next response that they gave 3, follows it, and presses 4 and Enter
- **THEN** the button read that it changes 3 to 4, the mark is 4, and the response they had open is shown again, still theirs

#### Scenario: Wrong key on the last answer
- **WHEN** a marker gives the last response left to them 3 where they meant 4, and the marking of the examination is shown
- **THEN** it says that they gave 3 last, for which question, and leads to the response, where they change it to 4

#### Scenario: Three answers back
- **WHEN** a marker follows the last mark, and from its screen twice the one before
- **THEN** the response they marked third from last is shown with the mark they gave it

#### Scenario: Candidate reads the result at once
- **WHEN** a marker opens a response of an examination whose results are released at completion
- **THEN** the screen says before the mark is recorded that the candidate reads it at once and that only an administrator changes it, and no mark given before is offered for a change

### Requirement: Marks that count no more
Where staff read the marks of a response, beside its score and in how the result came about, the screen SHALL say of a mark that its marker changed, and of one that a rescoring has put outside the range, that it does not count and why.

#### Scenario: Mark its marker changed
- **WHEN** an administrator opens the result of an attempt whose essay a marker gave 3 and two minutes later 4
- **THEN** both marks stand with their times, the 3 as one that its marker changed, and nothing of the kind stands beside the 4

### Requirement: Page of the markers of an examination
To an administrator, the settings of an examination, in each state, and its marking SHALL lead to a page that chooses its markers among everyone who marks, programs included. The page SHALL say that administrators mark too, that every marker does while nobody is ticked, and that the marks of whoever is left out still count.

#### Scenario: Marker chosen before the examination
- **WHEN** an administrator opens the settings of a draft, follows its markers, ticks "Dewi", and saves
- **THEN** the settings name "Dewi" as who marks it, and "Rudi" does not see the examination among those to mark once its responses come

#### Scenario: Chosen marker who can no longer mark
- **WHEN** an administrator opens the markers of an examination whose only chosen marker is deactivated
- **THEN** the page says that nobody chosen can mark and that the responses wait for an administrator
