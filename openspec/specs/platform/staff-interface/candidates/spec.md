# platform/staff-interface/candidates Specification

## Purpose

Defines the screens of candidate records and of their groups.

## Requirements

### Requirement: Copy for a candidate
The screen of a candidate record SHALL offer the copy of `specs/platform/candidates` "Copy of what is held about a candidate" as a file to a staff member who may read every part of it, and SHALL say beside it that the results of an examination are in it once they are released.

#### Scenario: Candidate who asks for their data
- **WHEN** an administrator opens the candidate with the number `S-001` and presses "Download everything about them"
- **THEN** the browser saves `S-001.zip`

### Requirement: Access codes as a workbook
The access codes of an examination SHALL be saved as an Excel workbook, with headings in the language of the interface and a row for each code that the staff member receives, in order of the candidates' numbers: the number, the name, the room, the groups, the entry's number, the code, and the link that enters with it.

#### Scenario: Codes to be sent one by one
- **WHEN** an invigilator saves in Indonesian the access codes of an examination, among them that of the candidate `0042` in the room "Lab 1", who is in the groups "Olimpiade" and "XI IPA 2"
- **THEN** the workbook has the columns "Nomor", "Nama", "Ruang", "Grup", "Nomor ujian", "Kode akses", and "Tautan", and the candidate's row holds the text 0042, "Lab 1", "Olimpiade;XI IPA 2", and the code as the slip shows it

### Requirement: Access needs in plain words
The screen of a candidate record SHALL say the candidate's access needs in one line of plain words, such as "Half as much time again, larger text", and SHALL name what the PNP document states besides, and that it is kept. Once a change of the needs is saved, it SHALL offer to undo it.

#### Scenario: Need set by mistake
- **WHEN** an invigilator saves access needs for the wrong candidate and presses "Undo"
- **THEN** the candidate has the access needs from before, what the form has no field for included

#### Scenario: Removal of needs that is not taken back
- **WHEN** an invigilator removes a candidate's access needs, presses "Undo", and the request is refused
- **THEN** the screen says why, and that the candidate has no access needs

#### Scenario: Document from elsewhere in the form
- **WHEN** an invigilator adds a PNP document that gives 15 more minutes and prohibits `captions`
- **THEN** the form shows the 15 minutes, and the page says that the document also turns captions off, and that this is kept

### Requirement: Access needs beside a time of their own
The screen of a candidate record SHALL say that every examination started from then on follows the access needs, and that a time of their own for a time limit of an examination counts in place of more time from them. It SHALL name each examination that `specs/platform/entries` "Additional times of a candidate record" lists, with that time and the way to it, whatever the access needs state, so that whoever changes them reads it before and after.

#### Scenario: More time after a time of their own
- **WHEN** an examination "Algebra" gives a candidate 10 minutes of their own, and an invigilator opens the candidate and saves half as much time again
- **THEN** the page names "Algebra" with 10 minutes before the change and after it, and leads to the candidate there

### Requirement: Access needs that an end cuts short
The screen of a candidate record SHALL also name each examination that `specs/platform/entries` "Ends before the additional time of a candidate record" lists, with when everyone stops there and the way to its page, and SHALL say that whoever may change its settings can let everyone stop later. It SHALL read them again once the access needs change.

#### Scenario: More time than a published examination leaves
- **WHEN** everyone stops at 11:00 in the published examination "Probe 1", and an invigilator saves half as much time again for a candidate entered in it, who may then finish after that
- **THEN** the page names "Probe 1" with 11:00 and who can let everyone stop later, and leads to it

### Requirement: Form of access needs
The screen of a candidate record SHALL let a staff member who may change it state the access needs in a form, each named by what the candidate gets: time, breaks, larger text, high contrast, reading aloud, and a screen reader first, and the others one step away. The form SHALL say which supports show only where a question holds content for them, and that the examination says how long breaks last. A PNP document SHALL still be taken as a file.

#### Scenario: More time given with the keyboard
- **WHEN** an invigilator, with the keyboard alone, opens the access needs of a candidate, chooses half as much time again, turns larger text on, and saves
- **THEN** the page says "Half as much time again, larger text", a screen reader is told that the needs are saved, and the candidate's next attempt has both

### Requirement: One of reading aloud and a screen reader
While reading aloud or a screen reader is chosen in a form of supports, the form SHALL NOT let the other be chosen, and SHALL say so beneath it, with the one to clear first.

#### Scenario: Reading aloud beside a screen reader
- **WHEN** an invigilator opens the access needs of a candidate who uses a screen reader
- **THEN** "Reading aloud" cannot be chosen, and the form says beneath it that only one of the two can be, and which to clear first

### Requirement: Corrections of who and what is named
The screen of a candidate SHALL offer a correction of their name and reference, and SHALL say that score reports that show the earlier ones are issued again; that of a group its renaming and its deletion, which SHALL say that its candidates and their examinations stay; and that of a staff member a change of their email address, which SHALL say that it signs them out.

#### Scenario: Misspelt name of a candidate
- **WHEN** an invigilator corrects the name and the reference of a candidate on their screen
- **THEN** the screen is titled with the corrected name, and the candidate keeps their groups

#### Scenario: Mistyped group
- **WHEN** an invigilator renames a group, and then deletes it and confirms
- **THEN** the list of groups shows the new name, and then no such group, and the candidates that were in it stay

#### Scenario: Mistyped address of a staff member
- **WHEN** an administrator enters another email address for a staff member and saves it
- **THEN** the screen of the staff member shows the address

### Requirement: Groups that a list takes candidates out of
Before it enters a list of candidates that names groups, the staff interface SHALL say how many of those here take the groups of their line and leave any other.

#### Scenario: Class entered again
- **WHEN** an invigilator chooses the list of a class of 38, of whom 36 are candidates in the groups "X-1" and "Olimpiade Fisika", to enter the other two
- **THEN** the interface says before anything is entered that 36 take the groups of their line and leave any other

#### Scenario: Names corrected in a list
- **WHEN** an administrator chooses a list whose groups are those that its 38 candidates have, and that spells 5 of their names otherwise
- **THEN** the interface says that 5 get another name, and of nobody that they leave a group

### Requirement: List of candidate records as it was shown
A list of candidate records SHALL be entered as the page said that it would be, or not at all. Where a colleague entered one of them meanwhile, or gave them another name or other groups, the page SHALL stay, say so, show what the list would change then, and ask again whether names are replaced.

#### Scenario: Name corrected while a list is looked at
- **WHEN** the page says that a list of 2 candidates changes nobody, a colleague corrects the name of one, and the administrator enters the list
- **THEN** nothing is entered, and the page says so, and that the list would give 1 another name, which stays theirs unless the administrator asks for the list's

### Requirement: Photos of many candidates at once
In an organisation that holds photos, a staff member with `candidates:write` SHALL choose up to 500 photo files at once, each named by the reference of its candidate, whose capitals may be small. Before any is stored, the staff interface SHALL show each photo beside its candidate's name and reference, say which replace one held, and name each file it leaves out with the reason: no photo in it, no candidate of that reference, or a second file for one candidate.

#### Scenario: Photos of a class
- **WHEN** a teacher chooses ten files, of which `2027-0041.jpg` to `2027-0045.jpg` and `2027-0048.jpg` are photos of candidates, the first of whom holds one, `2027-0046.jpg` holds text, `2027-0074.jpg` names nobody, `2027-0042.png` is a second one, and `IMG_2214.jpg` came from a camera
- **THEN** six faces are shown beside six names, one is said to replace the photo held, the other four files are named each with its reason, and nothing is stored

#### Scenario: Organisation without photos
- **WHEN** a staff member opens the candidates of an organisation whose photos are off
- **THEN** nothing offers photos

### Requirement: Photos stored one by one
Once they are confirmed, the staff interface SHALL store each photo on its own and say how many are stored while it works. Where some are not, it SHALL name them with the reason, and store those alone when asked again.

#### Scenario: Network lost half-way
- **WHEN** the network fails after 120 of 300 photos are stored, and the teacher presses the button again once it is back
- **THEN** the page said that 120 were stored and 180 were not, and the 180 alone are sent

### Requirement: Photo made small before it is sent
The staff interface SHALL send of a photo a JPEG copy whose longer side is at most 400 pixels, turned as the file says, whether it stores one or many.

#### Scenario: Photos of a telephone on a slow line
- **WHEN** a teacher stores 300 photos of 4,000 by 3,000 pixels and 4 MB each
- **THEN** less than 30 MB are sent

### Requirement: Candidates who still lack a photo
The page of photos SHALL list the candidates who have an entry in an examination that is not closed and hold no photo, each with the way to their record.

#### Scenario: Two left
- **WHEN** 300 photos of the 302 candidates of an examination to come are stored
- **THEN** the page names the two without one
