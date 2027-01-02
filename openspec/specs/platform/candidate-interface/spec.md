# platform/candidate-interface Specification

## Purpose

Defines the candidate interface, the pages on which a candidate enters an access code, waits for admission, takes the examination in the player, and reads a released result.

## Requirements

### Requirement: Entry page
The entry page SHALL take an access code, shown in groups as it is printed, and SHALL enter with it once, as soon as it is whole, which it says beforehand, or when the candidate enters it by a control the keyboard and assistive technology reach. It SHALL say, in the candidate's language, why a code is refused: that it is not known, when the examination opens and in how long, that no attempt is left, that staff ended the last or withdrew the entry, or where it was moved; and SHALL keep the code.

#### Scenario: Code that enters itself
- **WHEN** a candidate types the 12 symbols of an access code in small letters, or pastes it with its hyphens
- **THEN** the field shows it in three groups of capital letters and digits, and the candidate waits, having pressed nothing

#### Scenario: Enter pressed behind the last symbol
- **WHEN** a candidate types the last symbol of an access code, and presses Enter before the assessment platform has answered
- **THEN** the code is sent once, and its answer shows the page of the entry

#### Scenario: Mistake in the code
- **WHEN** a candidate types an access code with one wrong symbol
- **THEN** the page says under the field that the code is not known, keeps it in the field, selected, and enters as soon as the code is right

#### Scenario: Too early
- **WHEN** a candidate enters a valid access code 20 minutes before the examination opens at 08:00
- **THEN** the page says that their turn is from 08:00, in the candidate's time zone, in 20 minutes, and offers a control that tries the code again

#### Scenario: Code of a later session
- **WHEN** a candidate of the room "Bandung 2", whose hours begin at 13:00, enters their access code at 08:00 of the same day
- **THEN** the page says that their turn is from 13:00, in 5 hours, in the room "Bandung 2", and offers a control that tries the code again

#### Scenario: Page left open until the turn
- **WHEN** a candidate enters their access code at 05:25 for a turn from 07:00, and leaves the page open
- **THEN** the page says that the turn begins in 1 hour 35 minutes, at 06:50 in 10 minutes, and at 07:00 now, without a screen reader saying it each time

#### Scenario: Session moved while its candidates wait to start
- **WHEN** the hours of the room "Bandung 2" are moved from 08:00 to 13:00 after a candidate of it was admitted, who then presses Start
- **THEN** no attempt starts, and the page says that their turn is from 13:00, in the room "Bandung 2", and takes the code again

#### Scenario: Attempt ended by an invigilator
- **WHEN** a candidate whose attempt an invigilator terminated enters the access code again
- **THEN** the page says that the examination was ended for them, that the answers up to then are saved, and that they have no other attempt, and offers no control that tries again

#### Scenario: Entry withdrawn
- **WHEN** a candidate enters the access code of an entry that was withdrawn
- **THEN** the page says that they are no longer registered for the examination, and to ask whoever gave them the code why, and says neither that the code is not known nor that they were expelled

#### Scenario: Moved to another examination
- **WHEN** a candidate whose entry was moved to "TKA susulan" enters the access code of the entry moved
- **THEN** the page says that they were moved to "TKA susulan", when and in how long it opens, and to ask whoever gave them the code for the new one

### Requirement: Access code in the address
The entry page SHALL enter with the access code that the fragment of its address holds, as a printed QR code gives it, and SHALL take it out of the address. In a tab that holds an entry, the entry SHALL stay, the code SHALL be sent nowhere, and the page SHALL say, over what it shows, whose entry it holds and how to leave it for the other code, until the candidate goes on.

#### Scenario: Code in the address
- **WHEN** a candidate opens the address of the entry page with an access code after its `#`, from a QR code
- **THEN** the candidate waits, having typed nothing, neither the address of the page nor one the tab goes back to holds the code, no request but the entry carried it, and the page loaded again enters no second time

#### Scenario: Code opened in the tab of an entry
- **WHEN** a candidate who waits opens the address with another access code in the same tab
- **THEN** an alert dialog says that the candidate who waits, by name, is using the page, and to close the tab to go in with the other code; once they go on they still wait, no request carries that code, and the address of the page does not hold it

### Requirement: Opening time told anew
Shown again, or online again, before the opening time it told, the entry page SHALL ask for that time anew, and SHALL keep the time told where it gets no answer.

#### Scenario: Examination put off while the page slept
- **WHEN** a candidate is told that their turn is from 08:00, the examination is put off to 09:00 while their phone sleeps, and the phone wakes at 07:30
- **THEN** the page says that their turn is from 09:00, the candidate having pressed nothing

### Requirement: Entry after the close
For a code accepted after admission has ended or the examination is closed, the entry page SHALL say so and what `specs/platform/results-release` "What a candidate reads" gives, or, after the close, that no attempt was made with the code where none was.

#### Scenario: After the end of admission
- **WHEN** a candidate who has made no attempt enters the access code after the `closes_at` of the entry
- **THEN** the page says that the examination no longer admits candidates, shows no score, and offers the entry page

#### Scenario: Closed without an attempt
- **WHEN** a candidate who has made no attempt enters the access code after the examination closed
- **THEN** the page says that nobody took the examination with this code and to ask whoever gave it what can be done, and promises no result

### Requirement: Waiting page
After an accepted access code of an examination that an invigilator admits, the candidate interface SHALL show the candidate's name and reference and the examination's title, and SHALL say that an invigilator will admit them and that they then press Start, or that an open attempt goes on where it stopped. When the entry is admitted, it SHALL show the start page for a new attempt, and continue an open attempt with no action of the candidate.

#### Scenario: Admitted while waiting
- **WHEN** a candidate waits and an invigilator admits the entry
- **THEN** within 2 seconds the page shows the start page, and no attempt has started

#### Scenario: Waiting to go on
- **WHEN** a candidate whose attempt is open enters the access code on a second computer, and an invigilator admits the entry
- **THEN** the waiting page says first, of a test with a time limit, that its time goes on unless the invigilator paused it, and to tell them; then that the examination goes on where it stopped, and not that the time begins then; and once admitted shows the item the candidate was on, the candidate having pressed nothing

#### Scenario: Refused while waiting
- **WHEN** an invigilator refuses the waiting entry
- **THEN** the page says that the entry was not admitted and offers the entry page again

#### Scenario: Refused while the page asks nothing
- **WHEN** an invigilator refuses the waiting entry while the candidate's phone sleeps or has no connection, and the page asks again afterwards
- **THEN** the page says that the entry was not admitted, and not that the candidate waits elsewhere

#### Scenario: Code entered in another tab
- **WHEN** a candidate who waits in one tab enters the access code in a second tab
- **THEN** the first tab says that the access code was replaced, or entered again elsewhere, and offers the entry page, and the second shows the waiting page

### Requirement: Waiting page without a connection
The waiting page SHALL send a request that is not answered again after the pauses of `specs/player/attempt-controller` "Pauses between retries" or as the device comes online, and, hidden, SHALL send no other until it is shown; while two in a row are not answered, it SHALL say that it gets no answer, that the candidate keeps their place, until the last start where they have not started, and what to check if that lasts.

#### Scenario: Waiting without a connection
- **WHEN** two waiting requests in a row are not answered, and a later one is
- **THEN** the page says that it gets no answer, and no longer once the request is answered

#### Scenario: Platform that comes back to a full room
- **WHEN** the waiting requests of two candidates are refused with 503 at the same moment, and again until the assessment platform is back
- **THEN** each page draws its pauses apart from the other's, of up to 1 second at first and up to 30 later, so the two are sent again at the same moment only by chance

#### Scenario: Connection that swallows requests
- **WHEN** the connection of a waiting page takes each request and answers none
- **THEN** within 100 seconds the page says that it gets no answer

#### Scenario: Page hidden while its candidate waits
- **WHEN** the waiting request of a hidden page is not answered, or is answered without a change, and the candidate returns to the page 10 minutes later
- **THEN** the page has sent no request meanwhile, and sends one as it is shown

#### Scenario: Admitted while the phone was locked
- **WHEN** an invigilator admits a candidate whose phone is locked, and the candidate unlocks it
- **THEN** the page asks anew at once, whatever became of the request that waited, and shows Start

### Requirement: Start page
When the entry is admitted with no open attempt, the candidate interface SHALL show the candidate's name and reference, the examination's title, and Start, and SHALL start the attempt only at the press. Pressed again before its answer, Start SHALL do nothing. While the examination is suspended, the page SHALL say so, and no time to start by, and SHALL say within a minute that it goes on. It SHALL show the attempt that a press began also where the answer to the press was lost.

#### Scenario: Details confirmed and started
- **WHEN** a candidate is admitted, reads their name, reference, and the examination's title on the start page for 3 minutes, and presses Start
- **THEN** the first item is shown in the player with the test's whole time remaining

#### Scenario: Start whose answer is lost
- **WHEN** a candidate presses Start, and the connection fails after the attempt has begun and before the answer comes
- **THEN** the page shows the attempt once a request is answered, the candidate having pressed nothing more

#### Scenario: Start pressed again before its answer
- **WHEN** a candidate presses Start, and again a second later, while the assessment platform has not answered the first press
- **THEN** one start is sent, and its answer shows the attempt

#### Scenario: Start after the end of admission
- **WHEN** a candidate presses Start after the examination's `closes_at`
- **THEN** the page says that the examination no longer admits candidates and shows no item

#### Scenario: Start after a withdrawal
- **WHEN** an invigilator withdraws an entry that is admitted, and its candidate presses Start before the page has learnt of it
- **THEN** the page says that the entry was not admitted, and neither that the candidate waits elsewhere nor that the access code can be entered again, which it cannot until the entry is reinstated

#### Scenario: Start during a suspension of the examination
- **WHEN** an invigilator suspends the examination at 09:30, a candidate presses Start at 09:35, before the page has learnt of it, and the examination is resumed at 09:50
- **THEN** the page says that the examination is suspended, shows no item, and keeps a start code typed; it says so no more by 09:51, the candidate having pressed nothing, and Start then starts the attempt

#### Scenario: Entry changed beside a typed start code
- **WHEN** a candidate has pressed Start with a start code that was refused, and is moved to another room
- **THEN** the page names the new room and keeps the code typed

### Requirement: What an attempt allows is said before it
The start page, and the waiting page of a new attempt, SHALL say what `specs/platform/admission` "What an attempt allows" gives of it: the room, the time, the questions, the times of the test parts, until when it may start, when everyone stops, and, where there are several attempts, which one this is and which one a rank counts. They SHALL say that a time of the whole begins at the press of Start, and not where test parts follow the clock, and SHALL say within a minute what of it changes.

#### Scenario: Time, questions, and the last start
- **WHEN** a candidate with 12.5 minutes of additional time is admitted at 08:00 to a test of 100 minutes and 110 questions, which may be started until 08:30
- **THEN** the start page says 112.5 minutes, 110 questions, and to start by 08:30, and that the time begins at the press of Start

#### Scenario: Everyone stops at one time
- **WHEN** the start page is shown in an examination whose `ends_at` is 12:30
- **THEN** it says that everyone stops at 12:30, whenever they started

#### Scenario: Test without a time limit
- **WHEN** the start page of a test without a time limit is shown
- **THEN** it says that the test begins at the press of Start, and speaks of no time of the candidate's own

#### Scenario: Time limit of some parts alone
- **WHEN** the start page is shown of a test that begins with instructions without a time limit, before parts of 138 minutes together
- **THEN** it says 138 minutes and that parts without a time limit come beside them, and that the test begins at the press of Start

#### Scenario: Parts that follow the clock
- **WHEN** the start page is shown in an examination whose first part, "Reading", is open from 08:00 to 09:00
- **THEN** it gives "Reading" those times, and does not say that the time begins at the press

#### Scenario: Room and hours changed while the candidate waits
- **WHEN** the start page is shown to a candidate who is moved to the room "Bandung 2", whose `closes_at` is 11:00
- **THEN** within a minute it names "Bandung 2" and says to start by 11:00, the candidate having pressed nothing

#### Scenario: Paused before the start
- **WHEN** the start page is shown while an examination whose `closes_at` is 10:00 is suspended, and it is resumed 20 minutes later
- **THEN** the page speaks of no time to start by, and within a minute after it says to start by 10:20

#### Scenario: Second attempt of a ranked examination
- **WHEN** a candidate returns for the second of 3 attempts, in an examination whose rank counts the last
- **THEN** the start page says that this is attempt 2 of 3, and that the rank counts the last one completed

### Requirement: Test part without a title
A test part without a title SHALL be named by its number in the test on the start page and on the waiting page of a new attempt.

#### Scenario: Second part without a title
- **WHEN** the start page is shown in an examination whose second part, which has no title, is open from 09:00 to 09:45
- **THEN** it gives "Part 2" those times

### Requirement: Time zone of an hour
Each hour that a candidate page shows SHALL be in the time zone of the browser and SHALL stand with the name of that zone, as people call it.

#### Scenario: Hours beside a clock of another zone
- **WHEN** a candidate in Makassar, whose phone is set to the time of Jakarta, may start until 08:30 there
- **THEN** the start page says to start by 08:30 WIB

### Requirement: Last start that passes without a connection
Once the last start has passed, a waiting or start page that gets no answer SHALL say so to a candidate who has not started, and whom to tell, in place of saying that they keep their place.

#### Scenario: Last start that passes without a connection
- **WHEN** the page of a candidate who waits to be let in, until 08:30 at the latest, gets no answer from 08:20 on
- **THEN** the page says that the candidate keeps their place until 08:30, and within a minute after it that the time to start has passed, and to tell the invigilator

### Requirement: Clock that the pages go by
What the pages of the candidate interface tell by the present time SHALL go by the time that the last answer of the assessment platform states, whatever the clock of the device says: how long it is until a turn, which hour is one of today, whether an attempt may still be started, and when the candidate ended one, which the answer after the end tells. A page that tells how long it is until a turn, and whose device's clock was set meanwhile, SHALL ask for that time anew before it tells it again.

#### Scenario: Device whose clock is wrong
- **WHEN** a candidate ends the first of 2 attempts at 08:00, the second to be started by 08:30, at a computer whose clock is a day ahead
- **THEN** the page says that the attempt ended at 08:00, and that one is left, to be started by 08:30, without a date

#### Scenario: Clock set right before a turn
- **WHEN** a computer whose clock is 3 hours behind is set right a minute after its page said that a turn begins in 1 hour 35 minutes
- **THEN** the page says that it begins in 1 hour 34 minutes, and says no other wait while the assessment platform does not answer

#### Scenario: Clock set right during an attempt
- **WHEN** a computer whose clock was a day ahead as an attempt began is set right during it, and the candidate ends the attempt at 08:00
- **THEN** the page says that the attempt ended at 08:00, without a date

### Requirement: Hour that has passed
Once an hour has passed until which a candidate may choose, or their rank may change, and the examination stays open since somebody still writes, the page SHALL say that this holds until the examination closes, and SHALL NOT name the hour, on a page left open since before it too.

#### Scenario: Hour that passes on an open page
- **WHEN** a candidate reads at 16:59 that they can choose until the examination closes, at 17:00, and leaves the page open, while another candidate writes on
- **THEN** within a minute of 17:00 the page says that they can choose until the examination closes, and names no hour

### Requirement: What a wrong answer costs is said before it
The start page, and the waiting page of a new attempt, SHALL say what the entry reads of the cost of an answer (`specs/platform/admission` "What a wrong answer costs"): that wrong answers can take points away, where they do or may, in which places where the entry names some, and that a question left unanswered can take some too, or takes none. Where the entry reads that the latter is not shown, the page SHALL say that it can take some where a wrong answer takes none, and otherwise nothing of it.

#### Scenario: Wrong answers that cost points in one part
- **WHEN** a candidate is admitted to a test in whose part "Verbal" a wrong answer takes a point and no answer takes none
- **THEN** the start page says that wrong answers can take points away in "Verbal", and that a question left unanswered takes none

#### Scenario: Unanswered questions that cost points
- **WHEN** both a wrong answer and no answer take a point in a test, and in another no answer alone does
- **THEN** the start page of the first says that wrong answers can take points away, and a question left unanswered too, and that of the second that unanswered questions can

#### Scenario: Unanswered questions that may cost points
- **WHEN** an entry reads that a wrong answer takes nothing, and that what no answer takes is not shown
- **THEN** the start page says that unanswered questions can take points away

### Requirement: Marking that is still being read
Where the entry reads that the test is not described (`specs/platform/admission` "What an attempt allows"), the start page, and the waiting page of a new attempt, SHALL say so before Start, which is offered all the same, and SHALL show what an attempt allows once the entry reads it.

#### Scenario: Test described after the start page
- **WHEN** a candidate is admitted before the kernel has described the test, in which a wrong answer takes a point
- **THEN** the start page says before Start that how the test is marked is still being read, and once it is described that wrong answers can take points away

### Requirement: Details that are not the candidate's
The start page SHALL say that a candidate whose details these are not presses nothing and tells the invigilator, or, where entries are admitted automatically, whoever gave them the access code.

#### Scenario: Entry of an examination that admits automatically
- **WHEN** a candidate enters the access code of an examination that admits automatically
- **THEN** the start page is shown at once, with no waiting page, and says that a candidate whose details these are not tells whoever gave them the access code

### Requirement: Start that staff have to mend
When a start is refused for what staff gave the examination or the entry, the start page SHALL stay and offer Start again. It SHALL say that the examination could not start, or, where the test has no part for the candidate (`specs/platform/attempt-settings` "Entry without a part"), that no part of it is open for them, and to tell the invigilator, or, where entries are admitted automatically, whoever gave them the access code.

#### Scenario: Start that the kernel refuses
- **WHEN** a candidate presses Start and the assessment platform answers with the kernel's refusal of the examination's context
- **THEN** the page says that the examination could not start and that the candidate should tell the invigilator, or whoever gave them the access code where the examination admits automatically, keeps the start page, and offers Start again

#### Scenario: Candidate whose parts nobody entered
- **WHEN** a candidate whose entry names no part presses Start in an examination whose every test part is one that candidates choose, and presses it again once a coordinator has entered theirs
- **THEN** the page first says that no part of the examination is open for them, and to tell the invigilator, and then shows the first item

### Requirement: Start code on the start page
Where the examination states a start code (`specs/platform/admission` "Start code setting"), the start page SHALL take it in a field beside Start, SHALL say that the invigilator announces it, and, when the start is refused for it, SHALL say under the field whether the code is wrong or not yet released, keeping the code typed.

#### Scenario: Code announced and typed
- **WHEN** a candidate types the code the invigilator announced and presses Start
- **THEN** the first item is shown in the player

#### Scenario: Code mistyped
- **WHEN** a candidate types a code with one symbol wrong and presses Start
- **THEN** the page says under the field that the code is wrong, keeps it in the field, selected, and shows no item

#### Scenario: Code left empty
- **WHEN** a candidate presses Start without a code in the field
- **THEN** the page says the same under the field, and nothing of the network

### Requirement: Score board told to the candidate
Where the examination's score board is on, the start page SHALL say, before Start, that the entry's number and its released scores appear on a public board, with the number and the board's address, and the end page and the result page SHALL show the number and a link to the board. The address of the candidate interface without its last slash SHALL lead to the one with it, beside which the board stands.

#### Scenario: Board told before the start
- **WHEN** a candidate of an examination whose score board is on is shown the start page of the entry numbered 4817
- **THEN** before Start the page says that 4817 and the released scores appear on a public board, and gives its address

#### Scenario: Own row found from the result
- **WHEN** that candidate reads the result released at completion
- **THEN** the page shows 4817 and a link that opens the board

#### Scenario: Address typed without its last slash
- **WHEN** a candidate opens `/candidate`
- **THEN** the page is that of `/candidate/`, and the address it gives of the board opens the board

### Requirement: Earlier results before another attempt
In an examination whose results are released at completion, the start page and the waiting page SHALL show, below Start and below what the candidate waits for, the released result of each earlier attempt of the entry, as "Released result" does.

#### Scenario: Second attempt of three
- **WHEN** a candidate whose first attempt, of an attempt limit of 3, was released at completion closes the end page, and enters the access code again a day later
- **THEN** the start page shows the result of the first attempt below Start

#### Scenario: Answers of the first attempt before the second
- **WHEN** that candidate, whose examination lets them read `score_and_responses`, opens the review of the first attempt from the start page and goes back
- **THEN** the review shows the responses of the first attempt, and the start page then stands as the entry does

#### Scenario: Answers of the first attempt while the kernel does not answer
- **WHEN** that candidate opens the review of the first attempt from the start page, and the kernel answers neither for it nor for the results
- **THEN** the start page still shows the result of the first attempt, and says that the answers could not be opened

### Requirement: Device check before Start
Where the examination's `device_check` is `sound` or `sound_and_microphone` (`specs/platform/admission` "Device check setting"), the start page SHALL offer Start only after the candidate has played a sample sound and said that they heard it, and, for `sound_and_microphone`, recorded up to 5 seconds from the microphone and said that they heard it played back.

#### Scenario: Headset and microphone checked
- **WHEN** a candidate of an examination whose `device_check` is `sound_and_microphone` plays the sound, says they heard it, records 5 seconds, hears it back, and says they heard it
- **THEN** Start is offered

#### Scenario: Answer pressed twice
- **WHEN** a candidate presses twice in a row, with a mouse, that they heard the sound, and Start comes to stand where they pressed
- **THEN** the check has passed, and the attempt has not started

#### Scenario: Computer without a sound output
- **WHEN** a candidate plays the sample sound in a browser that never ends it, as it has no output for it
- **THEN** within 1 second of the sound's length the page asks whether they heard it

#### Scenario: Check by keyboard and screen reader
- **WHEN** a candidate using only a keyboard and a screen reader takes the check
- **THEN** the screen reader announces each step, and that the sound and the recording have ended, and nothing while either sounds or is made; a short tone tells that the recording starts, and each answer is given by keyboard

### Requirement: Sounds of the device check
The device check SHALL play the sample sound and the recording as the player plays the recordings of a test, so that a device which mutes the one mutes the other, and SHALL offer the player's control of the volume (`specs/player/rendering` "Volume of media"), which sets that of the test's recordings too, until another access code is entered.

#### Scenario: Phone set to silent
- **WHEN** a candidate takes the check on an iPhone set to silent, which plays the recordings of a test aloud
- **THEN** it plays the sample sound and the candidate's recording aloud too

#### Scenario: Volume set in the check
- **WHEN** a candidate sets the volume to 50% in the check, and starts a test whose first item holds a recording
- **THEN** the recording plays at 50%, which the control of its volume shows

#### Scenario: Next candidate in the same tab
- **WHEN** a candidate sets the volume to 0% in the check, and another candidate then enters their access code in the same tab
- **THEN** the check offers its sound at 100%

### Requirement: Device check not passed
Where a candidate answers that they did not hear the sound or its playback, or the browser refuses the microphone or does not record from it, the start page SHALL say, for a refused microphone, how to allow it, and SHALL say to tell the invigilator, or whoever gave them the access code where the examination admits automatically, SHALL offer the check again, and SHALL offer Start once the candidate confirms that they go on without it, as a candidate who cannot hear does.

#### Scenario: Sound not heard
- **WHEN** a candidate says that they did not hear the sample sound
- **THEN** the page says to tell the invigilator, offers the check again, and offers Start only after the candidate confirms going on without the check

#### Scenario: Microphone refused by the browser
- **WHEN** the browser refuses the microphone to the start page
- **THEN** the page says that the microphone is not allowed, how to allow it, and to tell the invigilator, offers the check again, and offers Start only after the candidate confirms going on without the check

#### Scenario: Microphone gone as the recording starts
- **WHEN** a candidate allows the microphone and unplugs it, so that the browser starts no recording
- **THEN** the page says that their voice was not heard and to check the microphone, offers the check again, and offers Start only after the candidate confirms going on without the check

#### Scenario: Sound not heard without an invigilator
- **WHEN** a candidate of an examination that admits automatically says that they did not hear the sample sound
- **THEN** the page says to tell whoever gave them the access code, and offers the check again

### Requirement: Recording of the device check
The recording of "Device check before Start" SHALL leave the browser by no request, and SHALL be dropped when the start page is left.

#### Scenario: Recording kept in the browser
- **WHEN** a candidate records 5 seconds in the device check and presses Start
- **THEN** the browser has sent no request holding the recording, and the page of the attempt holds none

### Requirement: Player loaded while the candidate waits
The candidate interface SHALL load the player once an access code is accepted whose candidate waits, is admitted, or takes an attempt, or opens a review, and not before. When the player does not load, it SHALL say that the page could not be loaded, SHALL keep the entry token, and SHALL offer a control that tries again. While a page is loading, or a press of Start or a choice of a result waits for its answer, for longer than a second, the page SHALL say so.

#### Scenario: Page that takes long to load
- **WHEN** a candidate reloads the page during an attempt, and the assessment platform does not answer within a second
- **THEN** the page says that it is loading and what to check if that lasts

#### Scenario: Page that takes long to load where less motion is asked for
- **WHEN** a candidate whose system requests reduced motion loads a page
- **THEN** the page says that it is loading once a second has passed, and not before

#### Scenario: Entry page without the player
- **WHEN** a candidate opens the entry page, and then enters an access code and waits
- **THEN** the entry page downloads no code of the player, which is downloaded while the candidate waits

#### Scenario: Player that does not load
- **WHEN** a candidate presses Start whose browser could not download the player, and tries again once it can
- **THEN** the page says that it could not be loaded, and then shows the first item, without the access code being entered again

### Requirement: The examination in the player
The candidate interface SHALL present the attempt in the complete player of `specs/player/composition`, with the candidate session token the assessment platform gives its entry token. Where the kernel refuses to open an attempt, but for its token, the page SHALL say that it could not be loaded, and SHALL offer to try again; where it refuses to open a review, the results SHALL say that the answers could not be opened. Once a question is there, the focus SHALL go to it from the page's heading.

#### Scenario: Timed test
- **WHEN** a candidate presses Start in an examination whose test has a time limit of 90 minutes
- **THEN** the player shows the first item and 90 minutes remaining

#### Scenario: Examination with an end
- **WHEN** a candidate presses Start at 12:10 in an examination whose `ends_at` is 12:30 and whose test has a time limit of 90 minutes
- **THEN** the player shows 20 minutes remaining, and no other time

#### Scenario: First question heard
- **WHEN** a candidate using a screen reader presses Start, and then no key
- **THEN** the focus is on the heading of the page until the first question is there, and then on the question, which the screen reader says

#### Scenario: Attempt that the kernel refuses to open
- **WHEN** a candidate presses Start, and the kernel refuses to open the attempt, as for a request that it takes to be from outside Safe Exam Browser
- **THEN** the page says that it could not be loaded, and shows the first item once the kernel opens the attempt after the candidate has pressed the control that tries again

#### Scenario: Review that the kernel refuses to open
- **WHEN** a candidate opens the review of a result, and the kernel refuses to open it
- **THEN** the page shows the results again, and says that the answers could not be opened

### Requirement: Windows that take the attempt from each other
A tab that loses the attempt within 5 seconds after it took it again, as to a duplicate that is shown beside it, and in which the candidate has pressed nothing meanwhile, SHALL read its entry before it takes it once more, and SHALL show at once what that tells of a readmission or an end. It SHALL then leave the attempt to the other for half a second to a second, and for twice as long after each further such loss in a row. What the kernel refuses meanwhile SHALL NOT begin that time anew.

#### Scenario: Three windows of an attempt, all shown
- **WHEN** a candidate has the tab of their attempt and two duplicates in three windows, all shown, and presses Next in the one that has the attempt
- **THEN** each window takes the attempt again three times at most, and none again until the candidate acts or a waiting request ends

#### Scenario: Attempt lost again and again
- **WHEN** a tab loses the attempt four times in a row, each time as soon as it has taken it again, and the kernel refuses another of its requests during each pause
- **THEN** it takes the attempt again at once after the first loss, and once after each other, with pauses of at most 1, 2, and 4 seconds

#### Scenario: Readmission right after the attempt was taken again
- **WHEN** an invigilator admits a candidate on a second computer within 5 seconds after the tab on the first took the attempt again, and the kernel refuses the next request of the first
- **THEN** the first says without a pause that the examination goes on elsewhere

### Requirement: Attempt with the window the candidate works in
Where the candidate has pressed a key or a control in a tab since it last lost the attempt, the tab SHALL take the attempt again at once as it loses it, and SHALL end a pause that has begun. Each press SHALL allow this once at most, so that windows used in turns come to rest too. What the tab sends by itself, as an answer held on the device, SHALL NOT count as a press.

#### Scenario: Attempt lost beside a duplicate while the candidate works
- **WHEN** a candidate has the tab of their attempt and its duplicate in two windows, both shown, and goes from question to question in one of them, whose attempt the other takes three times
- **THEN** that one takes the attempt again without a pause each time, and the pauses of the other alone grow

#### Scenario: Answer held beside a duplicate that is shown
- **WHEN** the tab of an attempt and its duplicate, both shown, hold an answer that the kernel could not take, and both send it again and again
- **THEN** both pause before they take the attempt from each other, as without the answer, and it is saved once the kernel can take it

### Requirement: Gestures of the browser leave the attempt
While an attempt is shown, the browser's Back, by its button or by a swipe from the edge of a phone, SHALL leave the candidate at the question on screen, with the tab and its entry token. A page pulled down at its top SHALL not load again.

#### Scenario: Back during an attempt
- **WHEN** a candidate at the second question swipes from the edge of an Android phone, whose tab was opened by the QR code of the slip
- **THEN** the tab stays open and shows the second question, and does so again after another touch and another swipe

#### Scenario: Page pulled down at its top
- **WHEN** a candidate on a phone pulls down the top of a question while its recording plays
- **THEN** the page is not loaded again, and the recording plays on

### Requirement: No translation offered
The page SHALL ask the browser to offer no translation of itself, which would change what a test of a language asks.

#### Scenario: Test of English on a phone set to Indonesian
- **WHEN** a candidate whose phone is set to Indonesian opens a passage in English in Chrome
- **THEN** nothing is laid over the question that offers to translate it

### Requirement: Reload continues the attempt
The candidate interface SHALL keep its entry token for the browser tab only, so that reloading the tab continues the attempt without an access code, and a new tab or a restarted browser asks for the access code. A browser gives the duplicate of a tab its entry token too, so that a tab SHALL take the attempt again only while it is shown, and then each time it has lost it, and a start page SHALL leave an attempt that it did not begin where it is.

#### Scenario: Page reloaded
- **WHEN** an admitted candidate reloads the tab
- **THEN** the player shows the item the candidate was on, with the responses saved before the reload

#### Scenario: Next candidate at the same computer
- **WHEN** a candidate completes an attempt and closes the tab, and another candidate opens the candidate interface in the same browser
- **THEN** the entry page asks for an access code and shows nothing of the first candidate

#### Scenario: Tab duplicated
- **WHEN** the kernel refuses the candidate session token of a tab the candidate does not see, as its duplicate has taken the attempt
- **THEN** the hidden tab asks for no other token until it is shown, and the attempt goes on undisturbed in the one the candidate sees

#### Scenario: Duplicate loaded behind the tab
- **WHEN** a candidate duplicates the tab of their attempt, writes on in the first, and later goes to the duplicate, which had loaded behind it
- **THEN** the attempt goes on undisturbed in the first until the duplicate is shown, which then takes it

#### Scenario: Answers in a tab that lost the attempt twice
- **WHEN** a candidate opens the duplicate of their attempt's tab twice within a minute, closes it each time, and changes an answer in the first tab after each
- **THEN** the first tab takes the attempt again both times and saves both answers, which the device then holds no more

#### Scenario: Answer beside a duplicate that is shown
- **WHEN** a candidate has the tab of their attempt and its duplicate in two windows, both shown, and changes an answer in the first, from which the duplicate has just taken the attempt
- **THEN** the first window takes the attempt again and saves the answer, while the duplicate goes on waiting for a change

#### Scenario: Attempt begun in a duplicate of the tab
- **WHEN** a candidate duplicates the tab of the start page, and presses Start in one of the two
- **THEN** the attempt goes on undisturbed there, and the other still offers Start

### Requirement: Page that asks on
Where what a tab asks for its entry is not answered, or the player of an open attempt does not load, the page that says so SHALL ask again by itself, after the pauses of `specs/player/attempt-controller` "Pauses between retries", each after the time that a `Retry-After` of the refusal gives, at most 60 seconds, or as the device comes online, and, hidden, not until it is shown. Where the files of the pages after the entry page do not load, it SHALL ask for them again within 30 seconds.

#### Scenario: Attempt taken again once the network is back
- **WHEN** a candidate loads the page of an open attempt again while the assessment platform cannot be reached, which can be a minute later
- **THEN** the page says that it could not be loaded, and then shows the item the candidate was on, who has pressed nothing

#### Scenario: Entry answered for, and the attempt not
- **WHEN** the assessment platform answers for the entry of an open attempt, and gives no candidate session token for minutes
- **THEN** the pauses between two requests for one grow to 30 seconds all the same

#### Scenario: Platform that asks to be left alone for a time
- **WHEN** the assessment platform refuses to take an attempt again with status 503 and `Retry-After: 45`
- **THEN** the page asks again more than 45 seconds later, and at most 46

#### Scenario: Files missing for a while
- **WHEN** a candidate opens the page of their entry on a computer that holds none of its files, and all but those of the entry page are answered with status 502 for a minute
- **THEN** the page says that it could not be loaded, and shows the page of the entry within 30 seconds after the files are there, without a press

### Requirement: Attempt continued in another browser
When the kernel refuses the candidate session token and a readmission has replaced the entry token, the candidate interface SHALL stop the player, SHALL say that the attempt continues in another browser, SHALL show no item, and SHALL offer the entry page.

#### Scenario: Readmitted on a second computer
- **WHEN** a candidate is readmitted on a second computer while the first still shows an item
- **THEN** at its next request the first computer shows no item and says that the attempt continues in another browser

#### Scenario: First computer loaded again
- **WHEN** a candidate goes on with an attempt on a second computer, and the page on the first, which held an answer and a flag of it, is loaded again
- **THEN** the first computer says that the attempt continues in another browser, holds neither, and offers the entry page

#### Scenario: Code entered in a second tab during an attempt
- **WHEN** a candidate who flagged a question opens the link of their access code in a second tab of the same browser, and goes on with the attempt there
- **THEN** the first tab says that the attempt goes on elsewhere, and the device still holds the flag

#### Scenario: Moved to another examination during the attempt
- **WHEN** an invigilator moves an entry whose attempt is open to a make-up examination, and the page learns of it as the kernel refuses its candidate session token
- **THEN** the page shows no item, and says that the candidate was moved, to which examination, when it opens, whom to ask for its code, and that the responses saved are kept, and neither that the examination is over nor that the attempt continues in another browser

#### Scenario: Moved to another examination before Start
- **WHEN** staff move an admitted entry to another examination while its candidate has the start page open
- **THEN** the entry page says to which one, when it opens, and whom to ask for its code, and takes that code

### Requirement: Entry token that is no longer known
Once its entry token is no longer known, as 12 hours after its issue or once the candidate record is erased, the candidate interface SHALL ask for the access code again, and SHALL say that one lasts 12 hours at most, and whom to ask where it is no longer known. It SHALL NOT say that 12 hours have passed, that a candidate was erased, or that the candidate waits, or the attempt continues, elsewhere, and SHALL keep the responses that the device holds, for the attempt taken again.

#### Scenario: Attempt left open overnight
- **WHEN** a candidate leaves an attempt of a simulation open, and goes on with it 13 hours after they entered the access code
- **THEN** the page asks for the access code again, says that one lasts 12 hours at most, and the access code opens the attempt with the responses given before

#### Scenario: Candidate erased while they write
- **WHEN** an administrator erases a candidate record whose candidate writes an answer
- **THEN** the page shows no item, asks for the access code again, and says to ask whoever gave the code if it is no longer known, and neither that 12 hours have passed nor that anybody was erased

### Requirement: End of the attempt
When the attempt is completed, the candidate interface SHALL say that every answer is saved only where the player reports that it is, and otherwise that those saved before the end are kept and one that had not arrived by then is not, and which question's last change that may be. Unless "Result at the end" applies, it SHALL say how the attempt ended, and SHALL say when only where the candidate ended it or its result says so. It SHALL discard its entry token once the page needs it no more.

#### Scenario: Attempt ended by the candidate
- **WHEN** a candidate ends an attempt at 09:42 on 16 January, of an examination that closes at 17:00, whose candidates read `score` and whose results are released by staff
- **THEN** the page says that all answers are saved, that the same access code shows the result once it is released, after the examination has closed, which is due on 16 January at 17:00, and whose attempt of which examination ended at 09:42

#### Scenario: Result told by the institution
- **WHEN** a candidate ends an attempt of an examination whose candidates read `nothing`
- **THEN** the page says that the result is not shown here and who tells it

#### Scenario: Test that its CAT engine ends
- **WHEN** the CAT engine of the last section gives no more items, with 29 minutes of the test left
- **THEN** the page says that the candidate is done, and not that their time is up

#### Scenario: CAT engine that failed to the end
- **WHEN** the CAT engine of the last section fails for 10 minutes, which ends the attempt
- **THEN** the page says that a failure ended the examination early, and whom to ask what follows

#### Scenario: Attempt that ends while its page is offline
- **WHEN** a candidate without a connection changes the answer to question 1, their attempt ends meanwhile, and the connection returns
- **THEN** the page says how the attempt ended, and that the last change to question 1 was not confirmed as saved, also above a result it shows, and the device no longer holds the answer

#### Scenario: Attempt terminated by the close
- **WHEN** an examination closes while a candidate's attempt is in progress
- **THEN** the page says that the examination is over and that the responses saved are kept

#### Scenario: Attempt ended at the examination's end
- **WHEN** the kernel completes a candidate's attempt at the examination's `ends_at`
- **THEN** the page says that the examination is over and that the responses saved are kept

### Requirement: End told by the entry
The candidate interface SHALL also say how an attempt ended that ended while the page slept or was closed, and SHALL tell a termination by an invigilator from one by the close of the examination, once the entry says which it was.

#### Scenario: Attempt terminated shortly before the close
- **WHEN** an invigilator terminates a candidate's attempt, and the examination is closed 20 seconds later
- **THEN** the page goes on saying that the examination was ended for the candidate

#### Scenario: Close told before the end of the attempt
- **WHEN** the close of the examination terminates an attempt, and the entry is told as closed, with its attempt still open, before how the attempt ended
- **THEN** the page asks on, and says that the examination is over once the entry says so

#### Scenario: Time up while the page slept
- **WHEN** the maximum time of an attempt elapses while the candidate's phone sleeps, and the candidate looks at the page an hour later
- **THEN** the page says that the time is up and that the responses saved are kept, and names no time as that of the end

### Requirement: What follows an attempt
The end page SHALL name the examination and the candidate, and SHALL say when the attempt ended, where it showed the end; how the candidate learns what is not there yet, by the same access code or from the institution, as `candidates_read` decides; when the examination is due to close, which staff may do before, until it is closed; and how many attempts are left and until when one may start, unless staff terminated the last. The hours SHALL be those that the examination has as the attempt ends.

#### Scenario: Solutions after the close
- **WHEN** a candidate reads the result released as their attempt ended, in an examination that shows the solutions at its close, on 16 January at 17:00
- **THEN** the page says that the same access code shows the solutions once the examination has closed, which is due then

#### Scenario: Close brought forward during the attempt
- **WHEN** staff move the end of an examination from 17:00 to 15:00 while a candidate takes the first of 2 attempts, and the candidate ends it at 14:00
- **THEN** the page says that the next attempt starts by 15:00

#### Scenario: Attempts left
- **WHEN** a candidate ends the first of 2 attempts, in an examination whose `closes_at` is 22 January at 17:00
- **THEN** the page says that one attempt is left, to be started by then with the same access code

#### Scenario: Examination closed before its hour
- **WHEN** a candidate has ended an attempt, an administrator closes the examination 3 hours before its `closes_at`, and the candidate enters the access code again before the release
- **THEN** the page says that the same access code shows the result once it is released, and names no hour

#### Scenario: Result cancelled before an early close
- **WHEN** a candidate cancels the result of the first of 2 attempts, an administrator closes the examination before its `closes_at`, and the candidate enters the access code again
- **THEN** the page says that the result is never released, and of no attempt left

### Requirement: Result at the end
Where the examination's candidates may cancel a result, the end page SHALL first offer the choice of "Choosing to keep or cancel a result". Where the entry's result is released at completion, the end page SHALL then show the result as "Released result" does, in place of how the attempt ended. Where either is not answered for, the page SHALL say that it could not be loaded, SHALL keep the entry token, and SHALL offer a control that tries again.

#### Scenario: Score at the end
- **WHEN** a candidate ends an attempt of an examination whose results are released at completion and whose candidates read `SCORE`, `TWK`, `TIU`, and `TKP`
- **THEN** within 10 seconds the page says that all answers are saved and shows 412 of 550, 95 of 150, 115 of 175, and 202 of 225 under their labels, and no rank

#### Scenario: Result that is not answered for
- **WHEN** a candidate ends an attempt whose result they may cancel, the request for that result is answered with 503, and the candidate tries again once the assessment platform answers
- **THEN** the page says that it could not be loaded, and then offers the result to keep or cancel

### Requirement: Choosing to keep or cancel a result
Where candidates may cancel a result, the end page SHALL show the outcomes of `specs/platform/results-release` "Cancelling a result", with labels and maxima, and a control for either. It SHALL say until when they can choose, and that a result not chosen is kept. A second step, which says that a cancelled result is not released and that only a later correction of the score lets them undo it, SHALL confirm a cancel. Then it SHALL say what became of the result, and show one kept and released.

#### Scenario: Result cancelled
- **WHEN** a candidate of the reference simulation of TOEFL iBT reads `READING` 4.5 and `LISTENING` 5.0 at the end, presses Cancel the result, and confirms
- **THEN** the page says that the result is cancelled and will not be released, and shows no outcome

#### Scenario: Cancel after the close
- **WHEN** a candidate presses Cancel the result and confirms, and the examination has closed while the page stood open
- **THEN** the page says that the result was not cancelled, as the examination has closed, and is kept

#### Scenario: Cancel not confirmed
- **WHEN** a candidate presses Cancel the result and then goes back from the confirmation
- **THEN** the result is neither kept nor cancelled, and both controls are offered again

### Requirement: Choice while scores are given again
While the examination is rescored (`specs/platform/rescoring` "Results while a rescoring goes on"), the end page SHALL say that the scores are computed again, and SHALL show no value and neither control of "Choosing to keep or cancel a result". Once these are there it SHALL show them with both controls, without a press. Of a choice refused meanwhile, or while cohort scores are computed, it SHALL say that it was not saved since the scores were computed again, and not that the result changed.

#### Scenario: Cancel confirmed as a rescoring begins
- **WHEN** a candidate reads a result of 412 of 550, an administrator rescores the examination with a corrected answer key that gives the candidate 5 points more, and the candidate confirms Cancel the result
- **THEN** the page says that the scores are being computed again, and then shows 417 of 550 with both controls and says that the choice was not saved, and the result is not cancelled

#### Scenario: Rescoring that leaves a score alone
- **WHEN** a candidate reads a result of 412 of 550, and confirms Cancel the result while the examination is rescored with a corrected answer key that gives them nothing more
- **THEN** the page then shows 412 of 550 with both controls, and says that the choice was not saved since the scores were computed again

#### Scenario: Cancelled result kept while cohort scores are computed
- **WHEN** a candidate whose cancelled result a corrected answer key changed presses Keep the result while the cohort scores of the examination are computed again
- **THEN** the page shows the result with both controls, and says that the choice was not saved since the scores were computed again

### Requirement: Cancelled result offered again
Where a cancelled result may be kept after all (`specs/platform/results-release` "Cancelled result kept after all"), the page of the access code SHALL offer it as "Choosing to keep or cancel a result" does, before any released result, and SHALL say that the candidate cancelled it, that its scores were computed again and changed since, and that it stays cancelled unless they keep it, now or with the same code until their score changes again.

#### Scenario: Cancelled result whose score a rescoring corrected
- **WHEN** a candidate who cancelled a result of 412 of 550 enters the access code after a rescoring that gives them 5 points more, and presses Keep the result
- **THEN** the page says so and shows 417 of 550 with both controls, and then says that they kept the result, or shows it where it is released

### Requirement: Choice on a result that has changed
Where a choice is refused since the result holds other outcomes than those shown (`specs/platform/results-release` "Choice made on the result as it was read"), the end page SHALL show the result as it is by then with both controls, and SHALL say that it changed after the candidate read it and that the choice was not saved.

#### Scenario: Score corrected while the page is open
- **WHEN** a candidate reads 412 of 550 at the end of an attempt, a rescoring that gives them 5 points more begins and ends while the page stays open, and they confirm Cancel the result
- **THEN** the page shows 417 of 550 with both controls and says that the choice was not saved, and the result is not cancelled

### Requirement: Result of an examination ended for misconduct
The page with the results SHALL say of a terminated attempt, before its scores, that the examination was ended for the candidate.

#### Scenario: Passed in an examination ended for misconduct
- **WHEN** a candidate whose attempt staff terminated, and who had 4 of 4 points by then, reads the released result
- **THEN** "Your examination was ended for you." stands above the 4 of 4 and "Passed"

### Requirement: Result of a section cut short
Beside a result of which a failure of a CAT engine cut a section short, the candidate interface SHALL say that a part of the examination ended early because of a failure, and whom to ask what that means for the result.

#### Scenario: Engine that failed during a section
- **WHEN** a CAT engine fails for 10 minutes during the second of three sections, and the candidate reads the released result
- **THEN** the page shows the score, and beside it that a part of the examination ended early because of a failure

### Requirement: Released result
For an access code of a released entry, whose candidates read anything but `nothing`, the candidate interface SHALL show what `specs/platform/results-release` "What a candidate reads" gives, with the candidate's name: each outcome with its label, value, and declared maximum, and the rank and number ranked where given (`specs/platform/ranks`). It SHALL offer the review the examination allows, in the player.

#### Scenario: Result with a review of responses
- **WHEN** a candidate whose result of 32 of 40 is released, in an examination whose candidates read `score_and_responses`, enters the access code
- **THEN** the page shows 32 of 40 and a control that opens each item with the candidate's response

#### Scenario: Section scores and rank
- **WHEN** a candidate whose result holds 412 of 550 in all and three section scores, ranked 2 of 119, enters the access code after the close of an examination whose candidates read their rank
- **THEN** the page shows the total first, then the three section scores, each with its label, and says that the candidate is 2 of 119

#### Scenario: Result not released
- **WHEN** a candidate who made an attempt enters the access code of their unreleased entry after the examination closed
- **THEN** the page says that the results are not released, shows no score, and offers the entry page

#### Scenario: Examination whose candidates read nothing
- **WHEN** a person enters the access code of a released entry in an examination whose candidates read `nothing`
- **THEN** the page says that the examination is closed and shows no score and no control for a review

### Requirement: Results of several attempts
Where a page shows the results of several attempts, or of attempts before the one it is for, each SHALL be headed by the time its attempt was completed, and beside it SHALL stand what belongs to that attempt alone: its review, its score report, and the rank where it is the attempt ranked.

#### Scenario: Second of three results
- **WHEN** a candidate reads the results of 3 attempts, whose rank is that of the second, and opens the review beside the second
- **THEN** each result is headed by the time its attempt was completed, the rank stands beside the second alone, and the review is that of the second attempt

### Requirement: Result of an examination still open
Before the close, the candidate interface SHALL show a rank as the one so far, with the time of the close, until which it may change. One still to come, after the close too, it SHALL name so, and ask for during 30 seconds without a press of the candidate. It SHALL say whether everyone's first or last attempt ranks them, where they may make several, and how many more the candidate may start with the same code. It SHALL offer a review that shows the solutions as one that does.

#### Scenario: Practice test read at its end
- **WHEN** a candidate ends the first of 3 attempts at "Latihan SKD CPNS", open until 31 March 2027, with 385 of 550, the 3rd of the 812 ranked by their first attempts, and may read the solutions with the result
- **THEN** the page shows 385 of 550, "Rank 3 of 812 so far", that each person's first attempt decides it, that it may change until 31 March 2027, "See the answers and explanations", and that the candidate can take it 2 more times

#### Scenario: Rank computed after the page
- **WHEN** a candidate reads their result a second after they ended, and a computation 9 seconds later ranks them
- **THEN** the page says that their rank is still to come, and then shows it without a press

### Requirement: Rank that is not final
After the close too, the candidate interface SHALL show a rank that is not final (`specs/platform/ranks` "Final rank") as the one so far, with how many results are still to come, and that the same code shows the final one later. Beside a final one that changed (its "Final rank that changed") it SHALL say when, and, where the rank states a cut, whether the rank changed or only the place within the cut. Beside a cut that leaves their result out at any rank (its "Cut by rank") it SHALL say why.

#### Scenario: Rank read before the last mark
- **WHEN** a candidate ranked 1 of 28 reads their result after the close, while one essay still awaits a mark, in an examination whose rank has a cut
- **THEN** the page says "Rank 1 of 28 so far", that 1 result is still to come and the same code shows the final rank later, and nothing of a cut

#### Scenario: Place changed by the mark of another
- **WHEN** a candidate whose final rank was 2 of 29 reads their result after a correction of another's mark, which made it 3 on 5 January
- **THEN** the page says "Rank 3 of 29", and that their place among those ranked changed on 5 January

#### Scenario: Cut that a correction moved
- **WHEN** a candidate outside the cut reads their final rank of 2, which was 2 too when they were within it until 5 January
- **THEN** the page says that their rank, or whether they are within the cut, changed on 5 January

#### Scenario: First who did not pass
- **WHEN** a candidate reads that they have the rank 1 and are outside the cut, which holds 15 and whose `eligible` outcome their result holds false
- **THEN** the page says that the cut counts only those who also meet what it asks for besides the rank, and that they do not

### Requirement: Outcomes without a value
The candidate interface SHALL show no outcome that `specs/platform/results-release` "Scores without a value" leaves out, such as the score of a part the candidate was not presented. One that rests on a score still awaited it SHALL show by its label, with what it awaits, a mark, a score, or its computation, in the place of its value and maximum. It SHALL say of a result awaiting a mark or a score that it may still change, and of one awaiting cohort scores that the same code shows them later.

#### Scenario: Result awaiting a mark
- **WHEN** a candidate whose result was released at completion while their essay awaits a mark enters the access code
- **THEN** the page shows the outcomes, says of the total, which counts the essay, that it awaits a mark, and says that the result may still change

#### Scenario: Interview still to come
- **WHEN** a candidate whose result was released at completion, with every answer marked, enters the access code before their interview is held, whose score the total adds
- **THEN** the page says of the interview and of the total that they are still to come, and that the result may still change, and speaks of no answer to be marked

#### Scenario: Scores computed again
- **WHEN** a key is corrected after the release of a tryout with standardised scores, and a candidate enters the access code before these are computed again
- **THEN** the page says of the total, which rests on them, that it is being computed, and that the same code shows it later

#### Scenario: Score of a part not taken
- **WHEN** a candidate who took Listening and Reading of TOEIC, and not Speaking and Writing, enters the access code of their final result
- **THEN** the page shows the total, Listening, and Reading, and no row of Speaking or Writing

### Requirement: Result without a score
The candidate interface SHALL show an outcome whose value is NULL by its label with "No score", and SHALL say that no score could be computed from the answers and whom to ask.

#### Scenario: Result without a score
- **WHEN** a candidate whose ability a CAT engine never sent, and staff went without, enters the access code after the release
- **THEN** the page says "No score" beside each label, and that no score could be computed from the answers, and names no rank

### Requirement: Comments of markers on the result page
A result SHALL show the comments that `specs/platform/results-release` "Comment of a marker" gives of each response together, under the number of its question where it has one, each by itself as the plain text its marker wrote, with its line breaks, and SHALL say where a score was corrected that they were written before.

#### Scenario: Comment that holds markup
- **WHEN** a candidate reads a result whose comment for question 3 is `Use <b>more</b> detail`, a line break, and `See line 2.`
- **THEN** the page shows both lines under question 3, with `<b>` and `</b>` as they were typed

#### Scenario: Comment before a correction
- **WHEN** the score of that response is corrected and the candidate reads the result again
- **THEN** the page says that the score was corrected after the comment was written

#### Scenario: Comments of two markers on one question
- **WHEN** a candidate reads a result that has two comments for question 4
- **THEN** the page shows both under question 4, a line between them, and nothing that says whose each is

### Requirement: Whom a candidate is told to ask
Where a page tells the candidate to ask or tell someone, or who will tell them their result, it SHALL name whoever gave them the access code, and an invigilator only where one admits the entry, or announces a start code.

#### Scenario: Unknown code at home
- **WHEN** a candidate alone at home mistypes the access code of a practice test
- **THEN** the page says that the code is not known, and to check it or to ask whoever gave them the code, and speaks of no invigilator

### Requirement: Who holds the examination
Once an access code is accepted, the waiting page, the start page, the end page, and the result page SHALL name the organisation that holds the examination, as text, and the title of each page of the candidate SHALL end with its name. The entry page, which serves every organisation, SHALL name none.

#### Scenario: Name of the organisation
- **WHEN** a candidate of the organisation "Observatorium Bosscha" enters their access code and is admitted, and reads their released result later
- **THEN** the waiting page, the start page, and the result page name "Observatorium Bosscha", as do their titles, and the entry page did not

### Requirement: Language of the candidate pages
The candidate interface SHALL take every interface string from a locale, SHALL provide English and Indonesian locales, and SHALL use the language the candidate chose ("Language chosen by the candidate"), otherwise the first interface language of the candidate record's PNP document for which a locale exists, otherwise the first language of the browser for which one exists, otherwise English. It SHALL give the player the locale it uses, and SHALL state a page's language before it draws the page.

#### Scenario: PNP document over the browser
- **WHEN** a candidate whose PNP document declares Indonesian as the interface language enters an access code in a browser that prefers English
- **THEN** the waiting page and the player show every interface string in Indonesian

#### Scenario: Before the access code
- **WHEN** a candidate opens the entry page in a browser that prefers Indonesian
- **THEN** the entry page is shown in Indonesian

#### Scenario: Entry page heard in Firefox
- **WHEN** a candidate opens the entry page in a Firefox that prefers Indonesian, whose screen reader is told the language that the document stated as each part was drawn
- **THEN** the screen reader says the page in an Indonesian voice

### Requirement: Language chosen by the candidate
Every candidate page, the score board, and the lookup page of score reports SHALL offer a choice among the languages with a locale, each named in its own language, which a keyboard and a screen reader use as any field, and which leaves the focus where it is. The pages that show the player SHALL offer none: the page before them does, and the room is the question's. The language chosen SHALL be that of the pages, of their `lang`, and of the player for as long as the tab is open.

#### Scenario: Candidate who reads Indonesian in a browser that prefers English
- **WHEN** a candidate in a browser that prefers English enters their code, chooses Bahasa Indonesia on the waiting page, and the tab is loaded again
- **THEN** the waiting page is in Indonesian, with `lang="id"`, the focus on the choice, and so is the page loaded again

#### Scenario: Language chosen before the access code
- **WHEN** a candidate in a browser that prefers English types 4 symbols of their code, and chooses Bahasa Indonesia on the entry page
- **THEN** the entry page is in Indonesian with the 4 symbols in the field, and so are the pages, the score board, and the lookup page opened after it in the tab

#### Scenario: Language named with enlarged text
- **WHEN** a candidate opens the entry page in Indonesian in a viewport 360 CSS pixels wide with the text of their browser at 200%
- **THEN** the choice names Bahasa Indonesia whole

#### Scenario: Language chosen on a closed examination
- **WHEN** a candidate enters the access code of a closed examination whose results are not released
- **THEN** the page that says so offers the choice of the language

### Requirement: Language of text that staff write
On the candidate pages, each text that staff or authors write and that stands by itself, such as the examination's title and the labels of the outcomes a candidate reads, SHALL stand in an element whose language is stated as unknown, by an empty `lang` attribute, so that no voice of the locale reads it.

#### Scenario: Title in a language not stated
- **WHEN** a candidate whose pages are in Indonesian waits for the examination titled "Mars, January", and later reads its released result
- **THEN** the title on the waiting page and the heading of the result page have an empty `lang` attribute

#### Scenario: Labels of the outcomes
- **WHEN** a candidate whose pages are in English reads a result whose outcome is labelled "Tes Wawasan Kebangsaan"
- **THEN** the label has an empty `lang` attribute

### Requirement: Accessibility of the candidate pages
The entry, waiting, start, end, and result pages SHALL conform to WCAG 2.2 level AA, SHALL be operable with a keyboard alone and announced by a screen reader, and SHALL need no horizontal scrolling in a viewport 320 CSS pixels wide, also with their text enlarged to 200%.

#### Scenario: Entry by keyboard and screen reader
- **WHEN** a candidate using only a keyboard and a screen reader enters an access code, is admitted, and presses Start
- **THEN** the screen reader announces the candidate's name, that they are waiting, that they may start, and the start of the examination

#### Scenario: End heard by a screen reader
- **WHEN** an invigilator closes the examination while a candidate using a screen reader reads a question
- **THEN** the screen reader announces that the examination is over and that every answer is saved, without the candidate moving

#### Scenario: Four outcomes on a small screen
- **WHEN** a candidate reads a result of four outcomes whose labels hold up to 30 characters in a viewport 320 CSS pixels wide
- **THEN** each label stands beside or above its value, and the page needs no horizontal scrolling

#### Scenario: Score with enlarged text
- **WHEN** a candidate reads a score of three digits in a viewport 320 CSS pixels wide with the text of their browser at 200%
- **THEN** the digits stand on one line, and the page does not scroll horizontally

#### Scenario: Result cancelled by keyboard
- **WHEN** a candidate using only a keyboard and a screen reader cancels a result at the end
- **THEN** the screen reader announces the outcomes, the two controls, the confirmation, as an alert dialog, and what it says, and the choice made, and the focus moves to the confirmation and back to the page

#### Scenario: Confirmation opened by a key pressed twice
- **WHEN** a candidate presses Enter twice on the control that cancels a result, and then goes back from the confirmation with Enter pressed twice
- **THEN** the confirmation stays open after the first two presses and closed after the others, and the result is neither kept nor cancelled

### Requirement: Beginning of a page
What a candidate page, the score board, and the lookup page say SHALL begin at one height, below the choice of the language, whatever the page and its state, so that neither a page after another nor a line more moves where reading starts. The pages that show the player begin with it.

#### Scenario: One beginning
- **WHEN** each page is shown in each of its states, 1280 and 320 CSS pixels wide
- **THEN** its first element stands at the same distance from the top of the window

### Requirement: Place of a message
Why a control did not do what it was pressed for SHALL stand in a notice directly above the control. What is wrong with something typed SHALL stand under its field, which is then marked as invalid, and nothing else SHALL mark a field so.

#### Scenario: Code that could not be checked
- **WHEN** a candidate enters a code while the assessment platform cannot be reached, or while the proxy in front of it answers 429, without a problem, to the requests of the candidate's address
- **THEN** the notice above Try again says so, to try again in a moment, and what to check if that lasts; the code stays in its field, and the field is not marked as invalid

### Requirement: Time a request of a candidate page may take
The candidate interface SHALL take a request as not answered whose whole answer has not come 30 seconds after it was sent, or, for a waiting request, 10 seconds after the end of its wait.

#### Scenario: Entry that is not answered
- **WHEN** a candidate enters a whole access code, and no answer comes for 30 seconds
- **THEN** the entry page says that the code could not be checked

#### Scenario: Score board or report that is not answered for
- **WHEN** a person opens the score board of an examination, or the page of a score report, and no answer comes for 30 seconds
- **THEN** the page says that what it shows cannot be read now

### Requirement: Service suspended
Where the assessment platform refuses a request of the candidate because the operator has suspended the organisation (`specs/platform/organisations` "Suspended organisation"), the page SHALL say that the service is suspended, that saved answers are kept, and to ask whoever gave the candidate the access code, and SHALL offer to try again. It SHALL NOT say why the service is suspended.

#### Scenario: Start while the service is suspended
- **WHEN** a candidate presses Start while the organisation is suspended, and again once it is not
- **THEN** the start page says that the service is suspended and whom to ask, and the second press starts the attempt

#### Scenario: Attempt opened again while the service is suspended
- **WHEN** a candidate reloads the page of an open attempt while the organisation is suspended, and tries again once it is not
- **THEN** the page says that the service is suspended and whom to ask, and then shows the attempt

### Requirement: Browsers served
A candidate SHALL be able to take a test, from the access code to the end page, by the keyboard alone and by touch on a small screen, in Chrome and Edge from 135, Firefox from 136, and Safari from 16.4.

#### Scenario: Test taken in the engines of Firefox and Safari
- **WHEN** a candidate in Firefox checks the sound and the microphone, and responds to an interaction of each kind that the reference simulations hold, and one in WebKit, the engine of Safari, to one of each kind that IELTS Academic and TOEFL ITP hold, each from the access code on, and both end
- **THEN** each reaches the end page, and every interaction shows the response given

### Requirement: Browser that cannot run the page
Where its script has not run within 5 seconds, or its words have not loaded, each page of the candidate interface, that of the score board and the lookup page of score reports included, SHALL say in English and in Indonesian to load it again, and which browsers it needs.

#### Scenario: Phone too old for the page
- **WHEN** a candidate opens the page on a phone whose browser cannot run its script
- **THEN** the page says after 5 seconds, in both languages, to load it again, and that it needs Chrome or Edge 135, Firefox 136, Safari 16.4, or later, and on an iPhone iOS 16.4 or later

#### Scenario: Words that do not load
- **WHEN** the connection fails after the page's script has loaded and before its words in the candidate's language have
- **THEN** the page says after 5 seconds, in both languages, to load it again

### Requirement: First load of the candidate interface
The files the entry page loads, its scripts and its stylesheet, SHALL be at most 14.8 kB compressed with Brotli.

#### Scenario: First load of the candidate interface
- **WHEN** the candidate interface is built
- **THEN** the scripts and the stylesheet the entry page loads are at most 14,800 bytes compressed with Brotli

### Requirement: Uses only the candidate endpoints
The candidate interface SHALL make every request either to a candidate endpoint of the assessment platform or, through the player, to the kernel's candidate endpoints.

#### Scenario: Requests of an attempt
- **WHEN** a candidate enters an access code, is admitted, and completes the attempt
- **THEN** every request the browser made is to a candidate endpoint of the assessment platform or of the kernel

### Requirement: Content of the candidate pages is restricted
The pages of the candidate interface SHALL be served with a content security policy that allows scripts and styles from the assessment platform's origin and only what `specs/player/portable-custom-interactions` "Host page policy" names for the organisation's kernel, and that forbids every other site from framing them.

#### Scenario: Portable custom interaction in an examination
- **WHEN** an admitted candidate changes the response of a portable custom interaction
- **THEN** the interaction runs and the kernel records the response

#### Scenario: Candidate page in a frame
- **WHEN** a page of another origin loads the entry page in a frame
- **THEN** the browser refuses to show it

### Requirement: Microphone of the candidate pages
The pages of the candidate interface SHALL be served with a permissions policy that allows the camera to no origin, and the microphone to the page's own origin and to no other, so that only the start page, for "Device check before Start", and the recording interaction, by `specs/player/rendering` "Microphone for the recording interaction alone", ask for it.

#### Scenario: Recording interaction
- **WHEN** an admitted candidate reaches a recording interaction
- **THEN** the browser asks the candidate for the microphone

#### Scenario: Device check
- **WHEN** a candidate records in the device check of the start page
- **THEN** the browser asks the candidate for the microphone

#### Scenario: Other content
- **WHEN** a portable custom interaction other than the recording interaction asks for the microphone
- **THEN** the browser refuses it without asking the candidate

#### Scenario: Microphone limited by the pages
- **WHEN** an attempt runs in Safe Exam Browser, whose configuration allows the microphone, and a portable custom interaction other than the recording interaction asks for it
- **THEN** the candidate pages are served with the policy `microphone=(self), camera=()`, and that interaction is refused the microphone

#### Scenario: Camera of no page
- **WHEN** a page of the candidate interface, or a frame of its content, asks for the camera in Safe Exam Browser for Windows, which grants the camera to every page
- **THEN** the candidate pages are served with the policy `camera=()`, and the camera is refused
