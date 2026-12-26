## MODIFIED Requirements

### Requirement: Listing candidate records
The assessment platform SHALL list candidate records to a request with `candidates:read`, each with its name, its reference, and whether it holds a PNP document and a photo, filterable by group, by the start of the name or of the reference without regard to case, by the whole reference with its case, and, with `examinations:read` too, by lacking a photo while the record has an entry, not withdrawn, in an examination that is not closed, nor a draft whose `closes_at` has passed.

#### Scenario: Search by reference
- **WHEN** an invigilator lists candidate records whose reference starts with `2027-00`
- **THEN** the candidate records `2027-0041` and `2027-0042` are returned and `2026-0007` is not

#### Scenario: One reference among those that begin with it
- **WHEN** 200 candidate records have references that begin with `1`, one of them `1` itself, and an invigilator lists those whose reference is `1`
- **THEN** that one alone is returned

#### Scenario: Photos that are still missing
- **WHEN** of three candidate records without a photo one has an entry in a draft, one in an open examination it was withdrawn from, and one in a closed examination alone, and an invigilator lists those that lack a photo
- **THEN** the first alone is returned

### Requirement: Copy of what is held about a candidate
At a request with the scopes that read each part of it, the assessment platform SHALL return, as one file, what the organisation holds about a candidate: the candidate record with its photo, its groups, and its audit records; each entry, with what happened to it, its rank and the one before the last rescoring, its score reports, and the result of each completed attempt with its responses, comments, scores, and marks; and each file the candidate uploaded.

#### Scenario: Candidate who asks for their data
- **WHEN** an administrator exports a candidate record of the group "Year 12" that holds a photo, and has an attempt with an essay and the drawing `orbits.png` in a closed examination, and an entry in a draft
- **THEN** the archive holds the photo, the drawing, under a name that ends in `.png`, and a document, which holds the name, the group, both entries, and of the first the attempt with the essay and its comment

#### Scenario: Candidate whose rank a rescoring changed
- **WHEN** a rescoring took a candidate from rank 1 to rank 2, and an administrator exports their candidate record once the results are released
- **THEN** the document holds the rank 2, and 1 as the rank before the rescoring

#### Scenario: Scope for a part alone
- **WHEN** a platform credential with every scope but `marks:read` exports a candidate record
- **THEN** the assessment platform refuses with 403, naming `marks:read`

### Requirement: When a photo is shown
The assessment platform SHALL return a photo only to a request with `admission:write`: for an entry of its candidate record, from 24 hours before the `opens_at` of the entry's examination until its close, refusing a request outside that time with 409 and the code `photo_not_shown`, and in the copy of what is held about its candidate. A list, an export of results, an event, an audit record, a score report, or a log SHALL hold no photo.

#### Scenario: Photo beside the waiting candidate
- **WHEN** a candidate waits at 08:03 in an examination open from 08:00, and the invigilator assigned to the examination asks for the photo of the entry
- **THEN** the photo is returned

#### Scenario: Photo asked for two days before
- **WHEN** the invigilator assigned to the examination asks at 15:00 two days before for the photo of an entry of it
- **THEN** the assessment platform refuses with 409 and the code `photo_not_shown`

#### Scenario: Photo asked for by a proctoring service without admission
- **WHEN** a platform credential with `examinations:read` and `invigilation:read` asks for the photo of an entry during the window
- **THEN** the assessment platform refuses with 403 and names `admission:write`
