# platform/staff-interface/accessibility Specification

## Purpose

Defines how every screen of the staff interface is shown and operated: with a keyboard, a screen reader, and on a narrow screen, and in which language, time zone, and form of a number.

## Requirements

### Requirement: Conformance to WCAG 2.2 level AA
Every screen of the staff interface SHALL conform to WCAG 2.2 level AA.

#### Scenario: Automated check of every screen
- **WHEN** the accessibility check runs on each screen of the staff interface, in the light, dark, and high-contrast variants of the default theme
- **THEN** it reports no violation of a WCAG 2.2 level A or AA rule

#### Scenario: Mark chosen in the colours of the system
- **WHEN** the system forces its own colours, light or dark, and a marker chooses a mark
- **THEN** the mark chosen is apart from the others, and its number has a contrast of at least 4.5 to 1

### Requirement: Keyboard and screen reader operation
Every operation SHALL be performable with a keyboard alone, and every control, state, and change of state SHALL be announced by a screen reader. What opens or is answered late SHALL leave the focus with a staff member who has moved it meanwhile. Where the control that has it goes, the focus SHALL go to what takes its place, the next of its kind, what adds one, or else the heading. What stays in place as the page scrolls SHALL neither cover a control that has the focus nor hold one out of view.

#### Scenario: Minutes typed as the choices open
- **WHEN** an invigilator opens the choice of more time and is at the field of other minutes, by the keyboard, before the browser has told the interface that the choice is open
- **THEN** the focus stays at the field, and the key that gives these minutes gives no others

#### Scenario: Entry of a form taken out
- **WHEN** an administrator who publishes an adaptive test, with the keyboard alone, takes out the second of two CAT engines
- **THEN** the focus is on the button that adds a CAT engine

#### Scenario: Start code released with the keyboard
- **WHEN** a coordinator presses "Release the start code" with the keyboard
- **THEN** the focus is on the start code, which a screen reader reads out

#### Scenario: Results released with the keyboard
- **WHEN** an administrator releases every result of an examination with the keyboard, and the button goes
- **THEN** the focus is on the heading of the results

#### Scenario: Focus on a phone
- **WHEN** a staff member moves with the Tab key through a list longer than the screen, on one so narrow that the areas are a bar at its end
- **THEN** each control that takes the focus stands above the bar

#### Scenario: Six criteria beside a long essay
- **WHEN** a marker goes with the Tab key through the form of a mark of six criteria, from 0 to 9 each, beside an essay much longer than their window of 1,366 by 650 CSS pixels
- **THEN** each control that takes the focus is in view, down to the button that leaves the response to another marker, and the lower end of the form stays beside the essay as they scroll through it

#### Scenario: Admission by keyboard
- **WHEN** an invigilator using only a keyboard and a screen reader opens the invigilation screen while one entry waits
- **THEN** the screen reader announces the waiting candidate's name and reference, and the invigilator admits the entry without a pointer

#### Scenario: Paused and resumed with the keyboard
- **WHEN** an invigilator presses "Pause" on the page of a candidate with the keyboard, and "Resume" as it takes its place
- **THEN** the focus is on "Resume" first, and on "Pause" after

#### Scenario: Examination resumed with the keyboard
- **WHEN** a coordinator presses, with the keyboard, the button that resumes a whole examination that is paused, and the notice that holds it goes
- **THEN** the focus is on what stands where the notice stood

#### Scenario: More time heard before it is given
- **WHEN** an invigilator opens the choice of more time with a screen reader
- **THEN** it says with each button that gives time that time given cannot be taken back

#### Scenario: Status read after it was said
- **WHEN** a screen reader has said that a candidate needs the invigilator, and the invigilator reads the page from its start 10 seconds later
- **THEN** nothing there says so of a candidate who was admitted meanwhile

#### Scenario: Signed in with the keyboard
- **WHEN** a staff member types the last digit of the code that signs them in
- **THEN** the focus is on the heading of the screen that takes the place of the sign-in

#### Scenario: Required field left to fill in
- **WHEN** a form opens with an empty field that is required
- **THEN** a screen reader is told that the field is required, and not that its entry is invalid

#### Scenario: Recording read again
- **WHEN** a marker presses "Try again" with the keyboard beside a recording that was not read
- **THEN** the button keeps the focus until the recording is read, and the recording's player has it then

### Requirement: Minimum width
Every screen of the staff interface SHALL need no horizontal scrolling of the page in a viewport 320 CSS pixels wide, also with its text enlarged to 200%; on one narrower than 640, a table of data SHALL show the values of each row under one another, each beside its column's name. On a wider one a table that is wider still SHALL scroll within its own region, and SHALL break no short value over two lines.

#### Scenario: Results on a phone
- **WHEN** an administrator opens the results of an examination in a viewport 320 CSS pixels wide
- **THEN** each candidate stands with their score in view, and neither the page nor a part of it scrolls horizontally

#### Scenario: Text enlarged on a phone
- **WHEN** staff open any screen in a viewport 320 CSS pixels wide with the text of their browser at 200%
- **THEN** the page does not scroll horizontally, a date and time shows every digit of its parts, and a fact stands under its name where a word of either finds no room beside the other

#### Scenario: Table on a phone
- **WHEN** an invigilator opens the report of an examination in a viewport 320 CSS pixels wide
- **THEN** each candidate's number, name, room, state, start, and end stand under one another, each beside what it is, and nothing lies out of view

#### Scenario: Long name on a phone
- **WHEN** a staff member opens the record of "Citra Kusumawardhani Suryaningrat Hadiwinoto" in Indonesian in a viewport 320 CSS pixels wide
- **THEN** no word of the name breaks, and what can be done stands under it

### Requirement: Controls apart
No control of the staff interface SHALL lie over a part of another, in a viewport 320 CSS pixels wide as on a wider one. What has no room beside the others SHALL stand on a line of its own. The areas at the foot of a phone SHALL cover neither the end of a page, nor what takes the focus, nor what a notice offers, in any size of text up to 200%. The refusal of a list, which stays in view, SHALL cover at most a third of the screen.

#### Scenario: Three things to do with a candidate on a phone
- **WHEN** staff open the candidates of a draft examination in a viewport 320 CSS pixels wide
- **THEN** the room, what items read, and the withdrawal of each are buttons of which none covers another

#### Scenario: Areas on two rows at the foot of a phone
- **WHEN** an administrator, whose text is enlarged to 130%, or to 200%, so that the names of the four areas take two rows in a viewport 320 CSS pixels wide, reads a page to its end, and moves the focus to a control below what is in view
- **THEN** the last line of the page and the control stand whole above the areas

#### Scenario: Long refusal of a list
- **WHEN** a list refuses what a staff member pressed in its last row, on a phone whose text is enlarged to 200%, or in a window enlarged four times, and they go back through the list with the keyboard
- **THEN** the refusal stays in view on at most a third of the screen, and each control that takes the focus stands below it, and below the sum of a new test where there is one

### Requirement: Menus seen whole
What a button opens over the page SHALL be seen whole wherever the window is as high as it is, and SHALL scroll within the window otherwise. It SHALL stay where it is while something is chosen in it, which the button says once it is closed. A list in it that goes on SHALL end within one of its lines, so that it is seen to. The focus SHALL begin at what is chosen in it, or else at the first it offers.

#### Scenario: Menu near the end of the screen
- **WHEN** an author opens the menu of a button that stands 480 pixels below the top of a window 600 pixels high, and the menu is 236 pixels high
- **THEN** each of its entries is seen without scrolling

#### Scenario: Hours offered in a narrow window
- **WHEN** a coordinator opens the choice of the time of a new examination in a window 320 to 800 pixels wide, wherever in its line the button stands
- **THEN** each of the 9 hours is seen without scrolling

#### Scenario: Classes ticked one after another
- **WHEN** a coordinator ticks X-1, X-2, and X-3 where they choose whom an examination is for
- **THEN** after each tick the box of X-9 stands where it stood, and the sentence names the three once the choice is closed

#### Scenario: Class ticked at the end of a long list
- **WHEN** a coordinator scrolls to the last of 24 classes, more than the window has room for, and ticks it
- **THEN** its box stands where it stood

#### Scenario: Hour that is chosen already
- **WHEN** a coordinator opens the choice of the time with the keyboard, where 08:00 is chosen and 07:00 stands before it
- **THEN** the focus is on 08:00, so that Enter leaves the time as it is

#### Scenario: Tests beyond the foot of a list
- **WHEN** a coordinator chooses the test of an examination among ten
- **THEN** the list ends within a line of one of them, at any size of the text

### Requirement: Quick answers without a flash
Rows that are asked for anew, and a form that is being saved, SHALL fade only once their answer has been awaited for 220 milliseconds, also where the system of the staff member asks for less motion.

#### Scenario: Quick answer where less motion is asked for
- **WHEN** a staff member whose system requests reduced motion searches a list, and the answer comes within 200 milliseconds
- **THEN** the rows shown before do not change their colours until the new ones stand in their place

### Requirement: Localisation
The staff interface SHALL take every interface string from a locale, SHALL provide English and Indonesian locales, and SHALL use the locale the staff member chose, which it keeps with the staff member, otherwise the first language of the browser for which a locale exists, otherwise English. It SHALL state a page's language before it draws the page. Its own words inside a question, a passage, or an answer SHALL state its language, as WCAG 2.2 success criterion 3.1.2 Language of Parts requires.

#### Scenario: Staff member's choice
- **WHEN** a staff member whose browser prefers English chooses Indonesian and signs in a week later on another computer
- **THEN** every interface string is shown in Indonesian

#### Scenario: Browser language without a locale
- **WHEN** a staff member who has made no choice signs in with a browser that prefers Japanese
- **THEN** every interface string is shown in English

#### Scenario: Page heard in Firefox
- **WHEN** a staff member opens the staff interface in a Firefox that prefers Indonesian, whose screen reader is told the language that the document stated as each part was drawn
- **THEN** the screen reader says the page in an Indonesian voice

#### Scenario: Rubric in another language than the interface
- **WHEN** a marker whose interface is English takes a response to a question in Indonesian with a rubric for scorers
- **THEN** a screen reader is told that "Guide for markers" is English, and that the rubric is Indonesian

### Requirement: Names in order
Where the staff interface lists things to be found by their names or numbers, as groups, topics, the rooms that open together, the staff members of a room, and access codes, it SHALL order them by the alphabet of its language, and each number in them by its value.

#### Scenario: Ten classes
- **WHEN** an administrator opens the groups, of which the assessment platform lists "X-1", "X-10", and "X-2", and then chooses whom a new examination is for
- **THEN** both show "X-1", "X-2", and "X-10", and the examination's candidates stand in that order of their groups

#### Scenario: Ten rooms
- **WHEN** an invigilator chooses among the rooms "Lab 1", "Lab 10", and "Lab 2" the one that the invigilation screen shows
- **THEN** "Lab 2" stands before "Lab 10"

#### Scenario: Candidates numbered from 1
- **WHEN** an invigilator prints the access codes of the candidates 10, 100, and 9
- **THEN** the slip of 9 comes first, then that of 10, then that of 100

#### Scenario: Staff to choose from
- **WHEN** an administrator opens the page of a room, for whose staff "Joko", "Citra", and "Ani" were added in that order
- **THEN** they may tick "Ani", "Citra", and "Joko", in that order

### Requirement: Times in the browser's time zone
The staff interface SHALL show every time, and take every time a staff member enters, in the time zone of the browser, SHALL name that time zone on each screen of a staff session and on what is printed or downloaded, as WIB, WITA, or WIT where it is one of Indonesia's, and otherwise as the browser names it in the language shown, and SHALL send times to the API in UTC.

#### Scenario: Opening time entered in Jakarta
- **WHEN** an invigilator whose browser's time zone is `Asia/Jakarta` enters 2027-01-11 15:00 as an examination's `opens_at`
- **THEN** the request carries `2027-01-11T08:00:00Z`, and the page names the time zone WIB

#### Scenario: Time zones by the names people give them
- **WHEN** staff members whose browsers' time zones are `Asia/Makassar` and `Asia/Singapore` read the interface in English and in Indonesian
- **THEN** the page names WITA to the first in both, and to the second Singapore Time and Waktu Singapura

### Requirement: Time by the assessment platform
Where the staff interface compares a time that the assessment platform states with the present, such as whether an examination has opened, a room is over, or a day is today, it SHALL go by the platform's clock, as the `Date` header of its last answer to a read gives it, and not by the device's.

#### Scenario: Invigilator's computer an hour ahead
- **WHEN** an examination may be started from 13:00 to 13:30 in a room of 20 candidates, of whom 3 wait and nobody has started, and at 13:05 the clock of the invigilator's computer is an hour ahead, or an hour behind
- **THEN** the room's screen says who is still to come, and not that everyone has finished, and the list of examinations says that it can be started until 13:30

#### Scenario: Audit trail on a computer a day ahead
- **WHEN** an administrator whose computer's clock is a day ahead opens the audit trail
- **THEN** it shows the records of the day by the assessment platform's clock

#### Scenario: New examination on a computer three days ahead
- **WHEN** a coordinator whose computer's clock is three days ahead opens the address of a new examination on a Saturday
- **THEN** the examination is proposed for the Monday after it

### Requirement: Dates entered by their parts
The staff interface SHALL ask for a date by its day, its month, and its year, and for a time by its hour and its minute, each in a field named in the words of the locale, since a browser writes a date as its own language does, and 01/11 is two dates. What is typed into a pressed field SHALL replace what it held. One that limits a list, or stands in the sentence of a new examination, SHALL count once it is entered, and one that does not exist SHALL change nothing, which its field SHALL say.

#### Scenario: Date entered in Indonesian
- **WHEN** a coordinator who reads the interface in Indonesian, in a browser that writes the month first, enters 1 as "Tanggal", 11 as "Bulan", and 2027 as "Tahun" of another day for a new examination
- **THEN** the examination opens on 1 November 2027

#### Scenario: Hour typed over another
- **WHEN** a coordinator presses the field of the hour, which holds 08, and types 20
- **THEN** the hour is 20

#### Scenario: Date that does not exist
- **WHEN** an administrator limits the audit trail to 31 November 2026 as its last day
- **THEN** the trail stays limited as it was, and the field says that the date must exist

#### Scenario: Whole date pasted as a day
- **WHEN** a coordinator pastes `01/11/2027` in the place of the day of 26 December 2026
- **THEN** the field holds `01/11/2027` as its day, the examination opens on 26 December 2026 as before, and the field says that the date must exist

### Requirement: Dates that keep an examination from being created
While the sentence of a new examination holds a date or a time of the day that does not count, the staff interface SHALL create no examination, and SHALL show the field again as it was entered, until it is corrected or something offered is chosen in its place.

#### Scenario: Day that does not exist in a sentence
- **WHEN** a coordinator enters 31 November 2027 as another day for a new examination, presses beside the menu that asks for it, which closes, and creates the examination
- **THEN** no examination is created, and the menu is open again at the field, which holds what was entered and says that the date must exist

### Requirement: Keys that a field calls up
On a device used by touch, a field SHALL call up the keys of a number alone only where these can write whatever it takes. One that takes minutes and seconds, or a number that may be below 0, SHALL call up every key.

#### Scenario: Seven and a half minutes typed on a telephone
- **WHEN** an invigilator opens the page of a candidate on a telephone, and touches the field of the candidate's own time, that of a score from 0, and that of a score from -4
- **THEN** the first and the third call up every key, and the second those of a number with decimals

#### Scenario: Number below 0 typed on a telephone
- **WHEN** an author on a telephone touches the field of a right answer that is a number, that of the points of its question, and those of the points to pass a test and one of its sections
- **THEN** the second calls up the keys of a number with decimals, and each other every key

### Requirement: Numbers that may be thousands
The interface SHALL read a point and a comma in a number as the mark before its decimals, and the first of the two in a right answer that holds both as parting its thousands. It SHALL say what a right answer counts as where that may have been meant as thousands. With more than 2 decimals it SHALL take neither points, nor a mark, nor a score that may reach 1,000. A field SHALL show a stored number as the language of the interface writes it.

#### Scenario: Right answer that may be thousands
- **WHEN** an author enters `1.500` as the right number of a question
- **THEN** the interface says that it counts as 1.5, and how 1500 is written

#### Scenario: Right number with its thousands parted
- **WHEN** an author enters `1.384,5` as the right number of a question
- **THEN** the question is saved with 1384.5 as its right answer

#### Scenario: Right number opened again
- **WHEN** an author with the interface in Indonesian opens a question of 1.5 points whose right answer is 1.234, and saves it as it is
- **THEN** its fields show `1,5` and `1,234`, and the question keeps both numbers

#### Scenario: Mark of a thousand
- **WHEN** a marker enters `1.000` as the mark of an essay of 1000 points and records it
- **THEN** no mark is recorded, and the field says how a thousand is written

#### Scenario: Ability with 3 decimals
- **WHEN** a staff member gives an ability from -4 to 4, which a CAT engine left out, the value `-1,234`
- **THEN** the result has the ability -1.234

### Requirement: Design tokens and gallery
Every control of the staff interface SHALL take its colours, fonts, spacing, sizes, radii, and durations from the design tokens and themes of `specs/player/design-system`, and SHALL appear in the component gallery with its documentation and each of its states. Every screen SHALL be compared with a picture of each state in which it looks otherwise on a wide screen, and of its first state on a narrow one.

#### Scenario: Variant changed
- **WHEN** the dark variant of the default theme is applied to the staff interface
- **THEN** every control takes the dark variant's colours, and the gallery shows each control in the light, dark, and high-contrast variants

#### Scenario: Screen changed
- **WHEN** a change moves, cuts, or leaves out something of a screen 1,280 CSS pixels wide in a state it can be in, such as empty, refused, or shown to an invigilator, or 320 wide in its first
- **THEN** the test of that screen fails, and shows the picture before and after
