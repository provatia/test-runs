# platform/staff-interface/loading Specification

## Purpose

Defines what a screen of the staff interface loads and when, and what it says while that is awaited or does not come.

## Requirements

### Requirement: A wait and a failure are said
When what a screen shows has not come after a second, the staff interface SHALL say that it is loading, in the same words on every screen, and to a screen reader as well. When it does not come, the staff interface SHALL say so and SHALL offer a control that asks for it again. It SHALL say that there is no connection only where no answer came. The same holds of a file that is downloaded: a menu closed while it was awaited SHALL open again to say why it did not come.

#### Scenario: File refused after its menu is closed
- **WHEN** an administrator downloads the score reports from "More", closes "More" while the file is awaited, and the assessment platform refuses it
- **THEN** "More" opens again and says why

#### Scenario: Too many requests of one address
- **WHEN** a staff member opens the staff interface, or presses a button, while the proxy in front of the assessment platform answers 429, without a problem, to the requests of their address
- **THEN** the interface says that too many requests come from this network, and to try again in a minute

#### Scenario: Slow or lost connection
- **WHEN** a marker opens a response, the assessment platform does not answer for a while, and the connection is then lost
- **THEN** the screen says that it is loading, then that there is no connection, and shows the response once the marker tries again with the connection back

#### Scenario: Connection lost while a screen follows
- **WHEN** the connection is lost while the invigilation screen, or the list of examinations, is shown
- **THEN** the screen says it once, however many lists it reads, and keeps what it read last, and the invigilation screen is headed as not up to date where it said that all is well

#### Scenario: Silence while a screen follows
- **WHEN** a reading of the invigilation screen, which repeats it every 2 seconds, has had no answer for 8 seconds
- **THEN** the screen is headed as not up to date where it said that all is well, and says that it cannot be brought up to date, until a reading is answered within 8 seconds

#### Scenario: Silence that a press does not end
- **WHEN** the invigilator presses "Try again" on that screen, and no answer comes for another 8 seconds
- **THEN** the screen says after a second that it is loading, and is headed as not up to date all the while

### Requirement: File that did not arrive whole
When the answer to a download breaks off, the staff interface SHALL say that the file did not arrive whole and is to be downloaded again, and SHALL save nothing.

#### Scenario: Download that breaks off
- **WHEN** an administrator downloads the score reports of an examination, and the answer ends before the last of them, as where the examination is rescored meanwhile
- **THEN** the staff interface says that the file did not arrive whole, and to download it again, and saves no file

### Requirement: Form that is answered late
While what a form sent has not been answered after a second, the staff interface SHALL say beneath the form that it is still working, and to a screen reader as well.

#### Scenario: Publication that takes long
- **WHEN** a staff member publishes an examination that shares questions with another, confirms it, and the assessment platform does not answer for a while
- **THEN** the screen says under the button that it is still working, and the examination is shown as published once the answer comes

#### Scenario: Form that waits for a password
- **WHEN** an administrator who adds somebody is asked for their own password, and takes a minute to enter it
- **THEN** nothing on the screen says that it is still working

### Requirement: Reads sent again
A read, the download of a file included, that the assessment platform refuses with 503 and `Retry-After` SHALL be sent again after that time without anyone asking, while the screen says that it is loading, and SHALL be said to have failed once 30 seconds would pass since it was first sent. A change SHALL NOT be sent again without the staff member asking.

#### Scenario: Results while others are read
- **WHEN** a staff member opens the results of an examination, and the assessment platform refuses the first read with 503 and `Retry-After: 10`
- **THEN** the screen says that it is loading, and shows the results 10 seconds later, with nothing pressed

#### Scenario: Results refused for long
- **WHEN** a staff member opens the results of an examination, and each read of them is refused after 10 seconds with 503 and `Retry-After: 10`
- **THEN** the screen says after 30 seconds that they were not read, and offers to try again

### Requirement: Lists that are empty or not read
Where a list is not read, the staff interface SHALL say why, and SHALL state nothing that only the whole list tells, such as that nothing needs the staff member or that nobody is assigned. It SHALL say that no name or number matches only of a search.

#### Scenario: List of examinations that is not read
- **WHEN** a staff member opens their examinations while the assessment platform refuses the lists, or an examination with rooms while it refuses the staff
- **THEN** the first says once why it is refused and not that nothing needs them, and the second names no room as without staff

#### Scenario: Nobody stands so
- **WHEN** an invigilator shows those absent of an examination in which nobody is, and then searches for "Ani", whom it does not hold
- **THEN** the list says that nobody is there, and then that nobody has this name or number

#### Scenario: List read in part
- **WHEN** the second page of a list is refused, and the staff member asks for the list again
- **THEN** the entries of the first page stay, and nothing is stated that only the whole list tells until the whole list is read

### Requirement: Rows of what is asked for
While a list that is limited in another way is awaited, by words, a topic, a room, or a choice, the staff interface SHALL let nothing be done with the rows of the one before, alone or together, and SHALL show that others are awaited. It SHALL say of a list that it is empty only once that list is read, and SHALL show no row of the one before where the list is refused.

#### Scenario: Topic chosen on a slow connection
- **WHEN** a teacher who adds questions to a test chooses the topic "Planets", and the answer takes 2 seconds
- **THEN** the questions shown before are dimmed and cannot be added, one by one or all together, the screen says after a second that it is loading, and the questions of "Planets" can be added once they come

### Requirement: Questions asked for as they are looked at
The staff interface SHALL ask for a question, a passage, or the document of one only when a staff member opens it, in a result too, so that the audit trail names the questions that were looked at (`specs/platform/audit` "Reading of questions recorded").

#### Scenario: Result of many questions opened
- **WHEN** an administrator opens the result of an attempt of 40 questions, and later the last of them
- **THEN** the staff interface asks for no question at first, and then for the last alone

### Requirement: Code loaded when it is first shown
The staff interface SHALL load the code of an area, of the player for a preview and for a response to mark, of the screen of a sign-in link, and of a QR code, and its strings of a language, when each is first shown, the player with the strings of its elements, and SHALL hold no string of a language it does not offer.

#### Scenario: First screen of a staff member
- **WHEN** an administrator opens their own account in English, and then the item bank
- **THEN** the first screen downloads the English strings, and no Indonesian ones, no code of the player, and no code of an area; the item bank's code is downloaded as its link is pointed at or it is opened, and its heading takes the focus

### Requirement: Screen that does not load or fails
When a screen's code or the strings of a language do not load, or a defect stops a screen as it is shown, the staff interface SHALL say so in the place of that screen, in the language of the interface, with a control that loads the page again, and SHALL keep the rest of the page and what was entered.

#### Scenario: Area that does not load
- **WHEN** a staff member opens an area whose code cannot be downloaded, and loads the page again once it can
- **THEN** the interface says in its place that the page could not be loaded, announced by a screen reader, and shows the area after the control is pressed

#### Scenario: Language chosen without a connection
- **WHEN** a staff member with an incident half entered chooses another language, whose strings do not load
- **THEN** the interface says so in that language, and the browser asks before the page is loaded again

#### Scenario: Screen that fails as it is shown
- **WHEN** a defect stops a screen of the item bank as a staff member opens it
- **THEN** the interface says in its place that something failed on its side, announced by a screen reader, and the links to the other areas stay

### Requirement: Screens shown once their code has come
The staff interface SHALL begin to load the code of a screen as a pointer comes onto a link to it or the focus does, and that of a response to mark as it is taken, and SHALL show the first screen of a page once its code has come, so that a screen whose code has come is shown at once, and not after the 300 ms with which React reveals a part it waited for.

#### Scenario: Area opened once its link is neared
- **WHEN** a staff member focuses the link to the candidates area, and presses it once its code has come
- **THEN** the candidates screen is shown within 100 ms of the press, and a staff member's first screen as soon as it is read

#### Scenario: Link neared without a connection
- **WHEN** a pointer passes over the link to the candidates area while the connection is lost, and an invigilator presses it once the connection is back
- **THEN** the candidates screen is shown, and nothing entered elsewhere is lost

### Requirement: Part of a screen whose code is awaited
While the code of a part of a screen loads, the staff interface SHALL leave the rest of the screen in its place, and SHALL say in the place of that part alone when it does not load.

#### Scenario: Question read before the player
- **WHEN** an author opens a question, which is read before the code that shows it has come
- **THEN** its heading and the link that changes it stay on the page, and the question joins them

### Requirement: Code of the editor
The staff interface SHALL load the code of the text editor when a question, a passage, or the instructions of a test are first written, that of the formula editor when a formula is first opened, and that of each kind beyond the first six when it is first chosen, each with its words in one language. None of it, and no word that the item bank alone uses, SHALL be loaded before the item bank is opened.

#### Scenario: Formula never opened
- **WHEN** an author writes and saves a question without a formula
- **THEN** no code of the formula editor is downloaded

#### Scenario: Examination opened
- **WHEN** an invigilator signs in and opens an examination
- **THEN** no code of the item bank or of its editor is downloaded, and no word that only their screens show

### Requirement: First load of the staff interface
The files the page of the staff interface loads before any area is opened, its scripts with the strings of one language and its stylesheet, SHALL be at most 80 kB compressed with Brotli.

#### Scenario: First load of the staff interface
- **WHEN** the staff interface is built
- **THEN** the scripts and the stylesheet its page loads before an area is opened, in the language whose strings are the longer, are at most 80,000 bytes compressed with Brotli
