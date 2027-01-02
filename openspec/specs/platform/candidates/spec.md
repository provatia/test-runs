# platform/candidates Specification

## Purpose

Defines the candidate records of an organisation, to which whatever the assessment platform holds of a candidate belongs: their creation and import, groups, PNP documents, photos, and erasure.

## Requirements

### Requirement: Candidate records
A candidate record SHALL hold a name of 1 to 200 characters and a reference of 1 to 100 characters, unique within its organisation, such as a registration number. Whatever else tells of a candidate, such as a PNP document, a photo, an incident, a mark, or a score report, SHALL be held with the record or with an entry of it, and SHALL go with it ("Erasure of a candidate record").

#### Scenario: Reference in use
- **WHEN** an invigilator creates a candidate record with the reference `2027-0042` in an organisation that already holds one with that reference
- **THEN** the assessment platform refuses with 409 and the code `reference_in_use`

#### Scenario: Same reference in two organisations
- **WHEN** two organisations each create a candidate record with the reference `2027-0042`
- **THEN** both are created

### Requirement: Changing a name or a reference
The assessment platform SHALL change the name and the reference of a candidate record on request, refusing a reference another holds, and SHALL show the new ones wherever it shows a candidate's from then on, in every examination of the candidate. The earlier reference then names no candidate record.

#### Scenario: Reference corrected
- **WHEN** an invigilator changes the reference `2027-0042` of a candidate record to `2027-0024`
- **THEN** the candidate record is found by `2027-0024`, keeps its identifier, its candidate identifier, and its entries, and the audit trail holds one `candidate.update`

#### Scenario: Reference given to another
- **WHEN** an invigilator changes the name of a candidate record and gives it a reference another candidate record holds
- **THEN** the assessment platform refuses with 409 and the code `reference_in_use`, and the candidate record keeps its name and its reference

#### Scenario: File with the earlier reference
- **WHEN** an invigilator changes the reference `2027-0042` of a candidate record to `2027-0024` and then imports a file with a row for `2027-0042`
- **THEN** the import creates another candidate record with the reference `2027-0042`

### Requirement: Names and references are not formulas
The assessment platform SHALL refuse a name, that of a group included, or a reference that starts with `=`, `+`, `-`, or `@`, or with the full-width form of one of them, so that no exported file holds a cell a spreadsheet program reads as a formula. A tab, a carriage return, and a line feed, at which such a program also starts a formula, are refused anywhere in either (`specs/platform/api-conventions` "Control characters in text").

#### Scenario: Name that starts with an equals sign
- **WHEN** an invigilator creates a candidate record named `=HYPERLINK("https://elsewhere.example")`
- **THEN** the assessment platform refuses with 422, naming `/name`

#### Scenario: Group whose name starts with a plus sign
- **WHEN** an invigilator creates a group named `+Year 12`
- **THEN** the assessment platform refuses with 422, naming `/name`

#### Scenario: Hyphen inside a reference
- **WHEN** an invigilator creates a candidate record with the reference `2027-0042`
- **THEN** the candidate record is created

### Requirement: Candidate identifier in the kernel
The assessment platform SHALL give each candidate record a candidate identifier for the kernel, random and derived from neither the name nor the reference, SHALL use it for every attempt of that candidate record, and SHALL return it with the candidate record.

#### Scenario: Two examinations
- **WHEN** a candidate takes two examinations of one organisation
- **THEN** the kernel holds both attempts under one candidate identifier, which the candidate record returns, and which holds no part of the name or reference

### Requirement: PNP document of a candidate record
A candidate record SHALL be able to hold one PNP document of at most 65,536 bytes of UTF-8, which the assessment platform SHALL supply with every attempt it starts for that candidate record. It SHALL refuse a document that does not conform to the QTI 3 profile of AccessForAll PNP 3.0, with the line and column of each fault, and one whose additional testing time is a multiplier below 1 or not finite, or a negative number of minutes, with which the kernel would start no attempt.

#### Scenario: Additional testing time
- **WHEN** a candidate record holds a PNP document declaring 15 additional minutes and the candidate is admitted to an examination whose test has a 30-minute maximum
- **THEN** the attempt reports 45 minutes remaining at its start

#### Scenario: Invalid document
- **WHEN** an invigilator saves a PNP document whose `magnification` gives `all-content` the `zoom-amount` `large`
- **THEN** the assessment platform refuses with 422, naming the line and column of `zoom-amount`, and the candidate record keeps its earlier document

#### Scenario: Additional testing time that adds none
- **WHEN** an invigilator saves a PNP document whose additional testing time is a multiplier of 0.5
- **THEN** the assessment platform refuses with 422, naming `/pnp_document` and `time-multiplier`

### Requirement: Access needs of a candidate record
The assessment platform SHALL return, to those who may read a candidate record's PNP document, the access needs it states: the additional testing time, breaks, the languages of the interface, and each support on from the start or offered, where the kernel or the player acts on it in an attempt of the platform. It SHALL name whatever else the document states by its element, without its value.

#### Scenario: Statements that are no access needs
- **WHEN** a candidate record holds a PNP document that activates `braille`, prohibits `captions`, and names medical equipment
- **THEN** it is returned without access needs, and with the three named, the equipment without its description

### Requirement: Reading aloud or a screen reader
Reading aloud, `spoken`, and a candidate's own screen reader, `screen-reader`, for which recordings wait as `specs/player/rendering` states, SHALL be two access needs, of which a PNP document states one, by the `reading-type` of its element `spoken`. A change that states both SHALL be refused with 422, naming the second. The one SHALL take the place of the other.

#### Scenario: Screen reader in the place of reading aloud
- **WHEN** a candidate record's PNP document activates `spoken` with the `reading-type` `computer-read-aloud`, and an invigilator states `screen-reader` in the place of `spoken`
- **THEN** the document holds one `spoken`, still active from the start, with the `reading-type` `screen-reader`

#### Scenario: Screen reader beside reading aloud
- **WHEN** a change states `spoken` as active and `screen-reader` as offered
- **THEN** the assessment platform refuses with 422, naming `/access_needs/offered/0/support`, and changes nothing

### Requirement: Change of access needs
A change of the access needs ("Changes by merge patch" of `specs/services/api-conventions`) SHALL be written into the candidate record's PNP document, or a new one. A testing time of another `kind` SHALL replace the one held. The settings of a support no longer needed SHALL go with it, but for the look of text besides its size, and all else the document states SHALL stay. A document that would state nothing SHALL be removed. A change that states a PNP document too SHALL be refused with 422.

#### Scenario: Needs stated without a document
- **WHEN** an invigilator states a time multiplier of 1.5 and text at 24 points from the start for a candidate record without a PNP document, and the candidate starts an attempt of a test with a 30-minute maximum
- **THEN** the attempt reports 45 minutes remaining at its start, and its text is shown at 24 points

#### Scenario: Document from elsewhere changed
- **WHEN** a candidate record holds a PNP document that prohibits `captions`, gives `text-appearance` a `font-color` and a `font-size` of 18, and names medical equipment, and an invigilator changes the size to 24
- **THEN** the document gives 24 points, still prohibits `captions`, and keeps the colour and the equipment

#### Scenario: More languages than a change states
- **WHEN** a candidate record's PNP document names 22 languages of the interface, of which a change states at most 20, and an invigilator gives the candidate breaks
- **THEN** the candidate record has the breaks and the 22 languages

#### Scenario: Needs unchanged
- **WHEN** an invigilator states the access needs a candidate record already has
- **THEN** its PNP document stays as it was written, character by character, and no change is recorded

#### Scenario: Last need removed
- **WHEN** a candidate record's PNP document states additional testing time alone, and an invigilator removes it from the access needs
- **THEN** the candidate record holds no PNP document

#### Scenario: Time of another kind
- **WHEN** a candidate record holds a time multiplier of 1.5, and an invigilator changes its `more_time` with `{"minutes": 30}`, and then with `{"kind": "minutes", "minutes": 30}`
- **THEN** the first change is refused with 422, naming `/access_needs/more_time/minutes`, and changes nothing, and the second gives 30 minutes in the place of the multiplier

#### Scenario: Needs and a document in one change
- **WHEN** a change states access needs and a PNP document
- **THEN** the assessment platform refuses with 422, naming `/access_needs`, and changes nothing

### Requirement: Access needs in no record
Neither the audit record nor the event of a change to a candidate record SHALL say which access needs were stated.

#### Scenario: Needs in the audit record
- **WHEN** an invigilator changes a candidate record's access needs
- **THEN** the audit record names the change and the candidate record, and neither it nor the event holds a need

### Requirement: PNP document changes and open attempts
A change to a candidate record's PNP document SHALL apply to the attempts started after it and SHALL leave an open attempt as it was started.

#### Scenario: Document changed during an attempt
- **WHEN** an invigilator adds a PNP document activating `magnification` to a candidate record whose attempt is in progress
- **THEN** that attempt continues without magnification, and the candidate's next attempt starts with it

### Requirement: Groups
An organisation SHALL be able to hold groups, each with a name of 1 to 200 characters unique within the organisation, and a candidate record SHALL be able to belong to any number of them. The assessment platform SHALL refuse a name that holds `;`, which stands between two groups of a candidate in an imported and in an exported file.

#### Scenario: Candidate in two groups
- **WHEN** an invigilator adds a candidate record to the groups "Year 12" and "Resit"
- **THEN** listing the candidate records of either group returns it

#### Scenario: Semicolon in the name of a group
- **WHEN** an invigilator creates a group named `Year 12; morning`
- **THEN** the assessment platform refuses with 422, naming `/name`

### Requirement: Renaming and deleting a group
The assessment platform SHALL rename a group on request, its members staying, and SHALL delete one on request, leaving the candidate records that were its members, their other groups, and every entry made from it as they are.

#### Scenario: Group renamed
- **WHEN** an invigilator renames the group "Yaer 12" to "Year 12"
- **THEN** its members are listed as before, the audit trail holds `group.update`, and a rename to the name of another group is refused with 409 and the code `group_name_in_use`

#### Scenario: Group deleted
- **WHEN** an invigilator deletes the group "Resit", from which an examination's candidates were entered
- **THEN** the candidate records and the entries stay, and the audit trail holds `group.delete`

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

### Requirement: Import of candidate records
The assessment platform SHALL import candidate records from UTF-8 comma-separated values with the columns `reference`, `name`, and `groups`, the last holding group names separated by `;`. A row whose reference no candidate record has SHALL create one, any other row SHALL give the candidate record of its reference the row's groups, and a group named and not held SHALL be created. A file without the column `groups` SHALL leave each candidate record in its groups.

#### Scenario: New and existing rows
- **WHEN** an invigilator imports the rows `2027-0042,Budi Santoso,Year 12` and `2027-0043,Citra Dewi,Year 12;Resit` into an organisation that holds `2027-0042`, Budi Santoso, in the group "Year 11"
- **THEN** `2027-0043` is created, both belong to "Year 12", and `2027-0042` to "Year 11" no more

#### Scenario: File without groups
- **WHEN** an invigilator imports the rows `2027-0042,Budi Santoso` and `2027-0043,Citra Dewi` under the columns `reference` and `name` into that organisation
- **THEN** `2027-0043` is created in no group, and `2027-0042` still belongs to "Year 11"

#### Scenario: Two files at once
- **WHEN** two files that name the same three candidates, of whom the organisation holds none, in opposite orders are imported at the same moment
- **THEN** both are taken: one creates the candidate records, and the other leaves them unchanged

### Requirement: Names an import replaces
An import SHALL refuse a row that gives a candidate record's reference with another name than the record has, unless the request asks that names are replaced. It SHALL then say which candidate records it renamed, each with the name before, and how many issued score reports show such a name, which are withdrawn and issued again (`specs/platform/score-reports` "Report withdrawn when its values change").

#### Scenario: Number of somebody else
- **WHEN** an invigilator imports the row `2027-0042,Siti Aminah,` into an organisation that holds `2027-0042` under the name "Budi Santoso"
- **THEN** the assessment platform refuses with 422, naming row 1 and `name`, and `2027-0042` is still named "Budi Santoso"

#### Scenario: Names replaced on purpose
- **WHEN** the invigilator imports that row again and asks that names are replaced, and "Budi Santoso" has one issued score report
- **THEN** `2027-0042` is named "Siti Aminah", and the answer names `2027-0042` with "Budi Santoso", and one score report

### Requirement: Preview of an import
The assessment platform SHALL answer a request for the preview of an import as it would answer the import at that moment, its refusals included, and SHALL change and record nothing for it.

#### Scenario: Preview of an import
- **WHEN** an invigilator asks for the preview of a file that creates one candidate record and renames another
- **THEN** the answer is that of the import sent after it, and until then no candidate record, group, score report, or audit record differs

### Requirement: File taken as it was looked at
The answer to a preview SHALL carry the entity tag of what the file found of the candidate record of each row: that there was none, or its name and, where the file has the column `groups`, its groups. The file sent with that tag as `If-Match` SHALL be refused whole, with 412 and `precondition_failed`, where it finds otherwise, unless it changes nothing. A file without `If-Match` is taken on what is there.

#### Scenario: Candidate corrected while a file is looked at
- **WHEN** an administrator asks for the preview of a file that gives `2027-0041` the name and the groups it has, a colleague then corrects its name, or puts it in the group "Resit", and the administrator imports the file with the `If-Match` of the answer
- **THEN** the assessment platform refuses with 412 and `precondition_failed`, and `2027-0041` has what the colleague gave it

#### Scenario: File sent again after a lost answer
- **WHEN** a file that was looked at is taken, and is sent again with the same `If-Match`
- **THEN** the second answer counts every row as unchanged

### Requirement: Import is atomic and bounded
An import SHALL change nothing when any row is invalid, naming each invalid row by its number, one that gives the reference of an earlier row included, as references are held, without the spaces around them. The assessment platform SHALL refuse a file of more than 10,000 rows or 2 MiB. A row against the syntax of comma-separated values, such as one with an opening double quote and no closing one, SHALL be the last one named, since where the next row starts is unknown.

#### Scenario: One invalid row
- **WHEN** an invigilator imports 200 rows of which row 57 has an empty name
- **THEN** the assessment platform refuses with 422, naming row 57 and `name`, and no candidate record is created or changed

#### Scenario: Reference given twice in two spellings
- **WHEN** an invigilator imports a file whose row 1 gives "Budi Santoso" the reference `2027-0042`, and whose row 2 gives "Siti Aminah" the same reference with a space after it
- **THEN** the assessment platform refuses with 422, naming row 2 and `reference`, and no candidate record is created or changed

#### Scenario: Unclosed quote after an invalid row
- **WHEN** an invigilator imports a file whose row 2 has an empty name and whose row 4 opens a double quote that nothing closes
- **THEN** the assessment platform refuses with 422, naming row 2 and `name`, and row 4, and no candidate record is created or changed

#### Scenario: File of 10,001 rows
- **WHEN** an invigilator imports a file of 10,001 rows
- **THEN** the assessment platform refuses with 422 and the code `too_many_rows`

### Requirement: Groups and memberships of a file
A file of candidate records SHALL name at most 1,000 groups, and give at most 100,000 memberships, 10 for each of its rows at their bound, each name of a row counted: the row that passes either bound SHALL be named as invalid in `groups`, and the groups of no row after it read, since each membership takes hundreds of times the bytes of its name while the import is made.

#### Scenario: Groups beyond the bounds of a file
- **WHEN** an invigilator imports a file whose first row names 1 group and second row 1,000 others
- **THEN** the assessment platform refuses with 422, naming row 2 and `groups`, and no candidate record or group is created

### Requirement: Records of an import
An import SHALL leave, for each candidate record it creates or renames, the audit record and the event of that change, and for each group it creates, adds members to, or removes members from, an audit record of each of these, which names the group, and no event, as a request for the change alone leaves.

#### Scenario: Import that moves a candidate record to another group
- **WHEN** an invigilator imports a row that gives the candidate record `2027-0042` its name and the group "Resit" in place of "Year 12"
- **THEN** the audit trail gains `group.add_members` naming "Resit" and `group.remove_members` naming "Year 12" and no record naming the candidate record, and the event log gains no event

### Requirement: Erasure of a candidate record
The assessment platform SHALL erase a candidate record at a request with `records:delete`: its name, reference, PNP document, photo, group memberships, entries, access codes, incidents, marks, and score reports, and, in the kernel, every attempt of its candidate identifier. The candidate record SHALL cease to be retrievable when the request is accepted.

#### Scenario: Candidate with two entries
- **WHEN** an administrator erases a candidate record that has entries in two examinations, one with a result
- **THEN** the candidate record, both entries, and the result are no longer retrievable, and the other entries of both examinations are unchanged

#### Scenario: Open attempt
- **WHEN** an administrator erases a candidate record whose attempt is in progress
- **THEN** the candidate's next request to the kernel is refused and the attempt is no longer listed

#### Scenario: Requests at the moment of an erasure
- **WHEN** an invigilator suspends the attempt of an entry, and its candidate takes the attempt in another tab, as the candidate record is erased
- **THEN** the first is refused with 404 and the code `not_found`, and the second with 401, as every request after them is

#### Scenario: Photo erased with the record
- **WHEN** an administrator erases a candidate record that holds a photo, during the window of an examination it has an entry in
- **THEN** the photo is no longer returned, also to an invigilator of that examination

### Requirement: Copy of what is held about a candidate
At a request with the scopes that read each part of it, the assessment platform SHALL return, as one file, what the organisation holds about a candidate: the candidate record with its photo, its groups, and its audit records; each entry, with what happened to it, its rank and the one before the last rescoring, the scales of its cohort scores, its score reports, and the result of each completed attempt with its responses, comments, scores, and marks; and each file the candidate uploaded.

#### Scenario: Candidate who asks for their data
- **WHEN** an administrator exports a candidate record of the group "Year 12" that holds a photo, and has an attempt with an essay and the drawing `orbits.png` in a closed examination, and an entry in a draft
- **THEN** the archive holds the photo, the drawing, under a name that ends in `.png`, and a document, which holds the name, the group, both entries, and of the first the attempt with the essay and its comment

#### Scenario: Candidate whose rank a rescoring changed
- **WHEN** a rescoring took a candidate from rank 1 to rank 2, and an administrator exports their candidate record once the results are released
- **THEN** the document holds the rank 2, and 1 as the rank before the rescoring

#### Scenario: Candidate whose score a new scale changed
- **WHEN** an administrator has the cohort scores of an examination computed again on a new scale after the release, with a reason, and exports the candidate record of one of its candidates
- **THEN** the document holds the scale of the release and the new one, with the administrator and the reason

#### Scenario: Scope for a part alone
- **WHEN** a platform credential with every scope but `marks:read` exports a candidate record
- **THEN** the assessment platform refuses with 403, naming `marks:read`

### Requirement: Results left out of a copy
The copy SHALL leave out the rank, the score reports, and the attempts of an entry until its results are released, or, where none will be, since the candidates of the examination read nothing, the entry is withdrawn, or it has no attempt whose result was not cancelled, until the close; and SHALL say so of each entry it leaves them out of. It SHALL hold the right answer to no question, which others may still be asked.

#### Scenario: Results that wait for their release
- **WHEN** an administrator exports a candidate record whose completed attempt was not released, and again after the release
- **THEN** the first copy says that the results await their release and holds no attempt, and the second holds the attempt

#### Scenario: Candidates whom no release reaches
- **WHEN** an administrator exports, after the close, the candidate record of a candidate who was absent, and that of one who cancelled the result of their only attempt
- **THEN** neither copy says that results await their release, and the second holds the attempt

#### Scenario: Reason of a withdrawal
- **WHEN** an administrator withdraws, after the close, the entry of an absent candidate with the reason "Another person at the door", and exports the candidate record
- **THEN** the copy holds the withdrawal with that reason

#### Scenario: Questions with a right answer
- **WHEN** an administrator exports a candidate record whose released attempt holds a choice, which has a right answer
- **THEN** the copy holds the candidate's answer and its score, and not the right one

### Requirement: Completion of an erasure
An erasure SHALL be complete when the kernel reports the removal of the candidate identifier's data, that of an attempt an admission under way at the erasure started included, and the assessment platform SHALL then hold the candidate's name, reference, PNP document, photo, and candidate identifier in no row, and SHALL record a `candidate.erased` event.

#### Scenario: Erasure completed
- **WHEN** a candidate record is erased and the kernel reports the removal of its candidate identifier's data
- **THEN** no row of the assessment platform's database holds the name, the reference, the photo, or the candidate identifier, and the event log holds `candidate.erased` naming the candidate record's identifier

#### Scenario: Attempt started during an erasure
- **WHEN** the kernel starts an attempt for an admission that read the candidate record before its erasure, after it erased the candidate identifier's other attempts
- **THEN** the attempt is erased as well, and the event log holds one `candidate.erased` for the candidate record

#### Scenario: Kernel unreachable during an erasure
- **WHEN** a candidate record is erased while the kernel cannot be reached for 10 minutes
- **THEN** the candidate record is not retrievable meanwhile, and the erasure completes after the kernel is reachable again

### Requirement: Candidate records left by a retention
With each examination deleted because its retention has passed (`specs/platform/examinations` "Retention of closed examinations"), the assessment platform SHALL erase, as "Erasure of a candidate record" states, each candidate record that had an entry in it, has none in another examination, and belongs to no group. The deletion of an examination at a request SHALL erase no candidate record.

#### Scenario: Candidate of the deleted examination alone
- **WHEN** the retention of the only examination of a candidate record in no group passes
- **THEN** the candidate record is erased with the examination, and the event log holds `candidate.erased` naming it once the kernel has removed the data of its candidate identifier

#### Scenario: Candidate of a group or of another examination
- **WHEN** the retention passes of an examination with three candidate records, of which one belongs to the group "Year 12" and another has an entry in a draft
- **THEN** these two stay with their name and reference, and the third is erased

#### Scenario: Examination deleted at a request
- **WHEN** an administrator deletes the only examination of a candidate record in no group
- **THEN** the candidate record stays

### Requirement: Photos held by choice
Only a staff session of an administrator SHALL turn on or off the photos of its organisation's candidate records, off unless turned on, and set their retention, from 1 to 1,095 days. Turning photos off SHALL erase every photo of the organisation within 1 hour.

#### Scenario: Photos turned on
- **WHEN** an administrator turns on the photos of the organisation with a retention of 365 days
- **THEN** the organisation is returned with photos on and that retention

#### Scenario: Photos turned on by a platform credential
- **WHEN** a platform credential carrying every scope turns on the photos of its organisation
- **THEN** the assessment platform refuses with 403 and the code `administrator_required`

#### Scenario: Photos turned off
- **WHEN** an administrator turns off the photos of an organisation that holds 2,000 of them
- **THEN** within 1 hour no row of the database holds any of them

### Requirement: Photo of a candidate record
In an organisation that holds photos, a request with `candidates:write` SHALL store for a candidate record one photo, a JPEG or PNG within the bounds of `specs/platform/questions` "Files of a question", in place of an earlier one, encrypted as `specs/services/secrets` "Secrets a service reads back" states. It SHALL refuse a photo with 409 and the code `photos_off` where photos are off, and another file with 422, naming `photo`. A candidate record SHALL say whether it holds one.

#### Scenario: Photo stored
- **WHEN** an invigilator stores a JPEG photo of 180 kB for the candidate record `2027-0042`, and lists the candidate records
- **THEN** `2027-0042` is returned as holding a photo, and the list holds no image

#### Scenario: Organisation without photos
- **WHEN** an invigilator stores a photo in an organisation whose photos are off
- **THEN** the assessment platform refuses with 409 and the code `photos_off`

#### Scenario: Image too large
- **WHEN** an invigilator stores a PNG image of 10,001 by 10 pixels
- **THEN** the assessment platform refuses with 422, naming `photo`, and the candidate record keeps its earlier photo

### Requirement: Photo stored without its metadata
The assessment platform SHALL store of a photo only a JPEG copy whose longer side is at most 400 pixels and that holds none of the file's metadata.

#### Scenario: Photo taken by a telephone
- **WHEN** an invigilator stores a JPEG photo of 4,000 by 3,000 pixels whose metadata holds the place it was taken, and the photo is returned during the window
- **THEN** the image returned is 400 by 300 pixels and holds no metadata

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

### Requirement: Whether an entry has a photo
An observed entry that waits (`specs/platform/invigilation` "Observing an examination") and each access code disclosed (`specs/platform/entries` "Disclosing access codes"), also in the answer that adds or moves the entry, SHALL say to a request with `admission:write`, and to no other, whether the entry's candidate record holds a photo, so that none is asked for that is not held, and a photo that does not come is not taken for one that is not held.

#### Scenario: One of two who wait has a photo
- **WHEN** two candidates wait, of whom one's candidate record holds a photo, and an invigilator observes the examination
- **THEN** each of the two entries says whether its candidate record holds a photo, and the audit trail has no `entry.view_photo` record

#### Scenario: Observer without admission
- **WHEN** a platform credential with `invigilation:read` alone observes the same examination
- **THEN** neither entry says whether its candidate record holds a photo

#### Scenario: Slips of candidates with and without a photo
- **WHEN** an invigilator enters a candidate whose record holds a photo in a published examination that has an entry of one without, and reads the access codes, as a platform credential with `entries:write` alone does after them
- **THEN** the answer that adds the entry and the invigilator's list say of each code whether there is a photo for its slip, and the list of the credential says nothing of photos

### Requirement: Removing a photo
A request with `candidates:write` SHALL remove the photo of a candidate record, leaving the record otherwise as it was.

#### Scenario: Photo removed at the candidate's request
- **WHEN** an invigilator removes the photo of the candidate record `2027-0042`, and lists the candidate records
- **THEN** `2027-0042` is returned as holding no photo, with its name, reference, and entries

### Requirement: Photo retention
The assessment platform SHALL erase a photo within 1 hour after its organisation's retention has passed since the later of the photo's storage and the close of the last examination in which its candidate record has an entry. A draft, which nothing closes, SHALL count as closed at its `closes_at`.

#### Scenario: Draft never published
- **WHEN** the only examination of a candidate record with a photo is a draft whose `closes_at` was 2027-03-01T12:00:00Z, in an organisation whose retention is 30 days
- **THEN** the photo is held at 2027-03-31T11:00:00Z and erased by 2027-03-31T13:00:00Z

#### Scenario: Entry deleted from a draft
- **WHEN** the retention of 30 days has passed since the storage of a photo, and the only entry of its candidate record is deleted from a draft that closes in a year
- **THEN** the photo is erased within 1 hour

#### Scenario: Retention passed
- **WHEN** a photo stored on 2027-01-02 belongs to a candidate record whose last examination closed at 2027-03-01T12:00:00Z, in an organisation whose retention is 30 days
- **THEN** the photo is held at 2027-03-31T11:00:00Z and erased by 2027-03-31T13:00:00Z
