## ADDED Requirements

### Requirement: Result whose marks no longer agree
While a response that was settled awaits a mark again (`specs/platform/marking` "Mark changed by its marker"), its result SHALL be `awaiting_marking` to staff, to its candidate, on the score board, in an export, and in a QTI document, SHALL have no rank, and SHALL have every outcome of the test and of that item rest on a score still awaited, although the kernel holds the score of before.

#### Scenario: Marks that no longer agree
- **WHEN** two marks of 4 have settled an essay of a ranked examination with a tolerance of 1, and one of the two markers changes theirs to 1
- **THEN** the list of results, the result of the attempt, the export, and the QTI document give the result as awaiting a mark, without a score, and the entry has no rank; and once a third marker gives 3, each gives 3 as final

#### Scenario: Result kept while its marks differ
- **WHEN** an examination releases its results at completion and lets its candidates cancel them, and a candidate keeps theirs while the two marks of its essay differ since one of them was changed
- **THEN** the candidate reads that the result awaits a mark, and the score board shows the entry without a score, until a third marker's mark settles it
