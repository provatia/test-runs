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
The access codes of an examination SHALL be saved as an Excel workbook, with headings in the language of the interface and a row for each code that the staff member receives, in order of the candidates' numbers: the number, the name, the room, the entry's number, the code, and the link that enters with it.

#### Scenario: Codes to be sent one by one
- **WHEN** an invigilator saves in Indonesian the access codes of an examination, among them that of the candidate `0042` in the room "Lab 1"
- **THEN** the workbook has the columns "Nomor", "Nama", "Ruang", "Nomor ujian", "Kode akses", and "Tautan", and the candidate's row holds the text 0042, "Lab 1", and the code as the slip shows it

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

### Requirement: Form of access needs
The screen of a candidate record SHALL let a staff member who may change it state the access needs in a form, each named by what the candidate gets: time, breaks, larger text, high contrast, and reading aloud first, and the others one step away. The form SHALL say which supports show only where a question holds content for them, and that the examination says how long breaks last. A PNP document SHALL still be taken as a file.

#### Scenario: More time given with the keyboard
- **WHEN** an invigilator, with the keyboard alone, opens the access needs of a candidate, chooses half as much time again, turns larger text on, and saves
- **THEN** the page says "Half as much time again, larger text", a screen reader is told that the needs are saved, and the candidate's next attempt has both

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
