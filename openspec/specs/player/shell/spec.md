# player/shell Specification

## Purpose

Defines how the complete player presents an attempt: navigation, time, attempt states, breaks, save state, notices, comments, highlights with their notes, and review.

## Requirements

### Requirement: Navigation follows the kernel
The player SHALL offer only the moves the kernel reports as available, and, in a test part navigated in linear mode, the move to the next item also while the kernel holds it back, saying what to do first when the candidate asks for it.

#### Scenario: Linear part
- **WHEN** the kernel reports that moving back is unavailable
- **THEN** the player offers no control for moving back

#### Scenario: Question to be answered before going on
- **WHEN** a candidate in a linear test part asks for the next item before they have answered one that may not be skipped, and again once they have
- **THEN** the player first stays and tells them to answer the question, and then shows the next item

### Requirement: Time follows the kernel
The player SHALL show the time left as the attempt controller exposes it: that of the test or that until the delivery's end, whichever is less, as it ends the attempt; and, beside its title or number, that of each test part, section, and question that ends before what holds it. It SHALL let the candidate hide it and show it again, show it itself once the delivery's warning minutes are left, and, when a limit elapses, show the position the kernel moves the attempt to and tell whose time is up.

#### Scenario: Remaining time shown
- **WHEN** the kernel reports 600 seconds remaining in the current section
- **THEN** the player shows 10:00 for the section

#### Scenario: Timer named by its unit's title
- **WHEN** the kernel reports 600 seconds remaining in the section `S1`, titled "Warm-up"
- **THEN** the player shows 10:00 beside "Warm-up"

#### Scenario: Timer of a test part without a title
- **WHEN** the kernel reports 600 seconds remaining in the second test part, which declares no title, and 1,200 in the test
- **THEN** the player shows 10:00 beside "Part 2", and tells of its end by that name

#### Scenario: Times hidden
- **WHEN** the candidate hides the time, the kernel gives 5 warning minutes, and 5 minutes then remain in a time limit
- **THEN** the time is not shown until then, and shown and highlighted from then on, until the candidate hides it again

#### Scenario: Times hidden until the minute the delivery states
- **WHEN** the candidate hides the time, the kernel gives 1 warning minute, and 5 minutes and then 1 minute remain in a time limit
- **THEN** the time is not shown at 5 minutes, and is shown and highlighted from 1 minute on

#### Scenario: Elapsed section time
- **WHEN** the time limit of the current section elapses
- **THEN** the player shows the position the kernel moved the attempt to, with the focus on it where what had the focus is gone, and tells the candidate that the section's time ended

#### Scenario: Question closed by the end of a time
- **WHEN** the time limit of a section elapses in a nonlinear test part, where the kernel leaves the candidate at its question and closes it
- **THEN** the player tells the candidate that the section's time is up while that question is on screen, and again when they return to it

#### Scenario: Time until the delivery's end shown
- **WHEN** the attempt controller exposes 1,200 seconds until the delivery's end and 2,400 seconds remaining in the test
- **THEN** the player shows 20:00 alone

#### Scenario: Test's time ends before the delivery's end
- **WHEN** the attempt controller exposes 300 seconds until the delivery's end and 120 seconds remaining in the test
- **THEN** the player shows 02:00 alone

#### Scenario: Delivery's end reached
- **WHEN** the kernel reports the attempt completed with the reason `delivery_ended`
- **THEN** the player tells the candidate that the time is up for everyone, and shows no item

### Requirement: Moved on by the time of an item
Where the kernel moves the attempt on because an item's time ran out, the player SHALL show the next item, or the end, without the candidate's action, and SHALL tell a screen reader once that the time of the question ended.

#### Scenario: Time of a question ends
- **WHEN** the time of the question on screen runs out in a linear test part
- **THEN** the player shows the next question and announces once that the time of the previous one ended

#### Scenario: Next asked for as the time of a question ends
- **WHEN** a candidate presses Next at a question of a linear test part, and its time runs out before the player has read its answer
- **THEN** the player shows the question after it, and passes over no other

### Requirement: Presses as the question changes
When another question takes the place of the one on screen, the player SHALL ignore presses on it and on the moves, such as Next and what stands in its place at the last question, for the next 500 milliseconds, as they were meant for what stood there before, unless the candidate asked for it within the 500 milliseconds before.

#### Scenario: Press as the question changes
- **WHEN** the time of a question runs out as a candidate is about to press "Go on without an answer", and the press falls on an option of the next question, which stands there now
- **THEN** no option is chosen, and the same press a second later chooses it

#### Scenario: Press as a move is answered late
- **WHEN** a candidate presses Next, the kernel answers a second later, and they press an option as the next question comes, meaning to change their answer to the one before
- **THEN** no option of the next question is chosen, and the same press a second later chooses it

#### Scenario: Next pressed again as a move is answered late
- **WHEN** a candidate presses Next, the kernel answers a second later, and they press Next again as the next question comes
- **THEN** that question stays, and the same press a second later goes on from it

#### Scenario: Next pressed again as the last question comes
- **WHEN** a candidate presses Next, the kernel answers a second later with the last question, and they press again where Next stood and "Review" stands now
- **THEN** the last question stays on screen, and the same press a second later opens the review

### Requirement: Suspended and waiting states
The player SHALL show a suspended state, accepting no input, while the kernel reports the attempt as suspended, and a waiting state while the kernel reports that the next item is not yet available, and SHALL continue from the same position when the state ends. While the next item is awaited, it SHALL say that the time stands still, where a time limit does, and after a minute whom to tell.

#### Scenario: Suspended attempt
- **WHEN** the kernel reports the attempt as suspended, the candidate clicks a choice, and the kernel later reports the attempt as in progress
- **THEN** the player shows a suspended state, records no response for the click, and then resumes at the same position

#### Scenario: Slow CAT engine
- **WHEN** the kernel reports that the next item of an adaptive section is not yet available
- **THEN** the player shows a waiting state and presents the item once the kernel provides it

#### Scenario: CAT engine that is away
- **WHEN** a candidate has 600 seconds for a section, and its CAT engine answers nothing for a minute
- **THEN** the player shows the 600 seconds throughout, says that the time stands still, and after the minute that the candidate leaves the page open and tells whoever gave them the test

### Requirement: Delivery's end that is shown
The player SHALL show and tell the time until the delivery's end only in the last 24 hours before it, and only where the kernel says that it comes first (`specs/kernel/candidate-session` "Delivery's end that comes first"), but for "Time that a pause does not stop".

#### Scenario: Delivery's end after the time of every test part
- **WHEN** 600 seconds remain in the test part "Reading", the first of two that allow 30 minutes each, and the delivery ends in 10 hours
- **THEN** the player shows 10:00 beside "Reading", and no time of the whole test

#### Scenario: Delivery's end before the last test part can end
- **WHEN** 600 seconds remain in that test part, and the delivery ends in 20 minutes
- **THEN** the player shows 10:00 beside "Reading", and 20:00 for the whole test

#### Scenario: Test without a time limit days before the delivery's end
- **WHEN** a candidate takes a test without a time limit 3 days before the delivery's end, and again 5 hours before it
- **THEN** the player shows no time at first, and later 5:00:00

### Requirement: What a pause says of the answers
While the attempt is suspended, the player SHALL say that the answers are kept only once the kernel has every answer and comment given before. Until then, and from a second after the pause began, it SHALL say that the last change is not saved yet, that it is sent by itself, and to leave the page open. It SHALL tell each to assistive technology once, and not at each attempt to send.

#### Scenario: Answer on its way at a pause
- **WHEN** an invigilator pauses the test as a candidate writes or a file of theirs is on its way, and the kernel has it half a second later, or 3 seconds later
- **THEN** the player says once that the answers are kept, the second time after it has said that the last change is not saved yet

#### Scenario: Answer that does not go during a pause
- **WHEN** an invigilator pauses the test as a candidate writes, and nothing sent from the page arrives while the pause lasts
- **THEN** the player says once that the last change is not saved yet and to leave the page open, and not that the answers are kept

#### Scenario: Attempt ended a moment after a pause
- **WHEN** a client suspends the attempt as a candidate writes, speaks, or sends a file, and terminates it once the player says that the answers are kept
- **THEN** the attempt's result holds the text, the recording, or the file, and the player tells of no change that was not saved

### Requirement: Time that a pause does not stop
While the attempt is suspended and its delivery ends in less than 24 hours, the player SHALL say beside the pause, visibly and to assistive technology, in what time the test closes for everyone, counting the minute under way as the clock does: in whole hours above an hour and by 5 minutes above 10, both rounded down, and then by the minute.

#### Scenario: Pause in a test that closes for everyone
- **WHEN** an invigilator pauses a candidate 12 minutes before the delivery's end
- **THEN** the player says that the test is paused and that it closes for everyone in 10 minutes, and 3 minutes later in 9

#### Scenario: Pause days before the delivery's end
- **WHEN** a client suspends an attempt 3 days before the delivery's end
- **THEN** the player says that the test is paused, and nothing of the end

### Requirement: Connection lost during a pause
Where the connection is lost while the attempt is suspended, the player SHALL say so in words of their own, that the answers are kept on the device and sent once it is back, and not to go on answering. It SHALL say so once in a pause, though requests go on failing and getting through by turns.

#### Scenario: Connection that comes and goes during a pause
- **WHEN** an answer cannot be sent for 3 seconds of a pause, and then every 20 seconds the kernel is read and the answer fails to be sent again
- **THEN** a screen reader says once that the connection is lost, and the player shows all along that the last change is not saved yet; if the connection is still lost as the pause ends, it says so again, with how to go on

### Requirement: Connection lost after the end
Where the connection is lost once the attempt is over, the player SHALL say so in words of their own while something that the candidate gave is still to be saved, and otherwise SHALL say nothing of it. It SHALL NOT ask to go on answering, nor say that the device keeps the answers, which it no longer does.

#### Scenario: Test ended without a connection
- **WHEN** a client ends an attempt while the last answer cannot be sent and the connection is lost
- **THEN** the player says that the test was ended, to leave the page open while the last answer is being sent, and that this waits for the connection; once nothing is left to send, it says nothing of the connection

### Requirement: Pause said again
While the attempt is suspended, a key that would write in a field, or a press of a control, that the pause has closed SHALL have the player say again to assistive technology what it says of the pause, since a screen reader falls silent at the next key: once a second has passed without another, and at most once in 8 seconds.

#### Scenario: Candidate who types on at a pause
- **WHEN** a candidate with a screen reader types on for 3 seconds after an invigilator has paused the test, and presses "Next" 2 seconds later
- **THEN** the pause is said again a second after their last key, and once more some seconds later, and no other time; a key that moves the focus has it said no more

### Requirement: Notices beneath a dialog
Since an open modal dialog takes the rest of the page from assistive technology, what a notice of the player begins to say meanwhile SHALL be said from within the dialog, once, and SHALL NOT be said again as the dialog closes.

#### Scenario: Pause while a dialog is open
- **WHEN** an invigilator pauses the test while a candidate with a screen reader has the display settings or a feedback open
- **THEN** a screen reader says once that the test is paused while the dialog is open, and says nothing of it as the candidate closes the dialog

### Requirement: Nothing said over a recording
While media of the question plays or an answer is recorded, and for the 15 seconds before one is, the player SHALL show its notices and the save state as they come, and SHALL NOT have assistive technology say them. Once neither has gone on for half a second, what the notices then show and was not said SHALL be said once, and of a time warned of whose notice has gone, what is left by then. Media that stands still, as without a connection, or repeats itself without end holds nothing back.

#### Scenario: Time warning over a recording that plays once
- **WHEN** the kernel gives 3 warning minutes, and 3 minutes come to remain 2 seconds into the 6 seconds of a recording with a `max-plays` of 1
- **THEN** the player shows the notice at once, and a screen reader says it once the recording is over

#### Scenario: More time during a spoken answer
- **WHEN** staff grant a candidate time while they record a spoken answer
- **THEN** the player shows at once that they have more time, and a screen reader says it once the answer is recorded

#### Scenario: More time before a spoken answer
- **WHEN** staff grant a candidate time 5 seconds into the preparation of 20 seconds of a spoken answer, and another 10 seconds into it
- **THEN** a screen reader says the first at once, and the second once the answer is recorded

#### Scenario: Warning that has gone by the end of a recording
- **WHEN** the kernel gives 5 warning minutes, and 5 minutes come to remain 2 minutes before the end of a recording
- **THEN** a screen reader says once it is over that 3 minutes are left

#### Scenario: Answer saved while a recording plays
- **WHEN** a candidate answers while the recording of the question plays
- **THEN** the player shows that the answer is saved, and a screen reader does not say it

#### Scenario: Recording that stands still without a connection
- **WHEN** the connection is lost while a recording plays, which then waits for its next part
- **THEN** a screen reader says that the connection is lost

### Requirement: End of a pause
Once the attempt is no longer suspended, the player SHALL say for 6 seconds, visibly and to assistive technology, that the pause is over and that the candidate can go on, but after a break, whose end it tells in the place of its screen, also where the pause ended the break or came after its limit.

#### Scenario: End of a pause
- **WHEN** a client resumes an attempt that it has suspended
- **THEN** the player says that the pause is over and that the candidate can go on, and 6 seconds later no longer

### Requirement: Control for a break
The player SHALL offer, on every item of an attempt whose candidate the kernel grants breaks, a control that starts a break, and SHALL offer it to no other candidate. It SHALL need no confirmation, except "Break during a recording" of `specs/player/rendering`. Once the time of breaks is used up it SHALL say so in the place of the control.

#### Scenario: Break by keyboard and screen reader
- **WHEN** a candidate who is granted breaks presses the control with the keyboard
- **THEN** the break starts, the focus is on the heading of the break's screen, and a screen reader announces that the attempt is on a break and that its time stands still

#### Scenario: Candidate without breaks
- **WHEN** a candidate whose PNP document does not name `breaks` takes the test
- **THEN** no control and no text of the player names a break

### Requirement: Break that a pause came before
Where a client suspends the attempt before a break asked for has started, which then does not start, the player SHALL say so beside the control, visibly and to assistive technology, until the candidate asks again or leaves the question.

#### Scenario: Break asked for that a pause came before
- **WHEN** a candidate asks for a break while an answer cannot be sent, and a client suspends the attempt and resumes it
- **THEN** the player says beside the control that the break did not start and can be asked for again, and shows the question

### Requirement: Screen of a break
During a break the player SHALL show that the attempt is on a break and its time stands still, the time of breaks left where it is limited, the time until the delivery's end where "Delivery's end that is shown" has it shown, both told once with the heading, and a control that returns, and SHALL hold nothing of the question, the candidate's answers, highlights, or notes in the page, nor offer a tool.

#### Scenario: Question during a break
- **WHEN** a candidate takes a break on an item titled "Olympus Mons" with an answer typed
- **THEN** neither the title, the question, nor the answer is in the page or its accessibility tree until they return, and both are then as they were, with the focus on the question

#### Scenario: Times heard on a break
- **WHEN** a candidate with a screen reader takes a break with 40 seconds of breaks left, an hour before the test closes for everyone, or has it given back after a pause
- **THEN** the heading that takes the focus says that their time stands still, and its description first that 00:40 of break time is left, and then that the test closes for everyone in 1:00:00

#### Scenario: Attempt suspended by the invigilator during a break
- **WHEN** a client suspends an attempt on a break
- **THEN** the player shows the suspended state in place of the break's, with no control that returns

#### Scenario: Break given back after a pause
- **WHEN** a client suspends an attempt on a break, and gives the break back
- **THEN** the player shows the break's screen again, with the time of breaks left and the control that returns, and does not say that the candidate can go on

#### Scenario: Break that a pause ended
- **WHEN** a client suspends an attempt on a break, or after the break's limit with the candidate away, and resumes it without giving a break back
- **THEN** the player says with the focus that the break is over and that the time runs, does not say that the candidate can go on, and shows the question only once they ask for it

### Requirement: Break without a connection
While the connection is lost during a break the player SHALL say so, and that the candidate goes on once it is back. From a return asked for then until the kernel answers it SHALL say that the return is asked for and that the time of the test may be running, and SHALL then show the question by itself. Once the time of breaks has run out it SHALL say that the break is over and the time runs, whether or not the kernel can be reached.

#### Scenario: Return asked for without a connection
- **WHEN** a candidate on a break presses the control that returns while the connection is lost, and it comes back
- **THEN** until then the player says that the question opens once the network is back and that the time may be running, and not that it stands still, and then shows the question with the focus on it

#### Scenario: Limit reached without a connection
- **WHEN** the time of breaks runs out while the connection is lost
- **THEN** the player says that the break is over and that the time of the test runs

### Requirement: Last minute of a break
The player SHALL say, visibly and to assistive technology, when 60 seconds of the time of breaks are left, once, and SHALL say when the kernel has ended a break at its limit that the time of the test runs, keeping the question hidden until the candidate asks for it.

#### Scenario: Limit reached with the candidate away
- **WHEN** the limit ends a break and the candidate does nothing
- **THEN** the player says that the break is over and that the time runs, with the time left in the test, and shows the question once the candidate presses the control that returns

### Requirement: Page translated by the browser
What the player writes anew under a candidate, as the times left, the place in the test with its counts, and the save state, SHALL be right also where the candidate had the browser translate the page.

#### Scenario: Page translated by the browser
- **WHEN** a candidate has the browser translate the page at the first question, with 29:54 left, and moves to the second after 6 seconds
- **THEN** the page shows 29:48, and the place of the second question

### Requirement: Save state is visible
The player SHALL show, in words, whether the candidate's answers are being saved, are held on the device without a connection, are saved, or are not saved, and SHALL say that they are saved only while the kernel has recorded every one that they can still give. It SHALL show an answer as being saved from the first key of a text, though "What is typed is given once for a pause" of `specs/player/rendering` gives it to the attempt controller later, and from the start of a recording.

#### Scenario: Save state while the candidate types
- **WHEN** a candidate types a word into a text field
- **THEN** the player shows at once that the response is being saved, and that it is saved once the kernel has recorded it

#### Scenario: Save state while the candidate speaks
- **WHEN** a candidate records a spoken answer
- **THEN** the player shows from the start of the recording that the response is being saved, and that it is saved once the kernel has recorded it

#### Scenario: Save state without a connection
- **WHEN** a candidate answers a question while the kernel answers no request, and the connection returns
- **THEN** the player shows that the answer is on the device, and that it is saved once the kernel has recorded it

#### Scenario: Arrival at an interaction that nobody has answered
- **WHEN** a candidate reaches a portable custom interaction without a response, which gives the state it starts in, or tells of a change as it starts
- **THEN** the player announces nothing of a save, and shows no answer as saved, until the candidate answers

#### Scenario: Save state of a question answered before
- **WHEN** a candidate reloads the page at a question whose answer the kernel has recorded
- **THEN** the player shows that the answer is saved

### Requirement: Answer that is not saved
The player SHALL show an answer as not saved when the kernel or an intermediary refused it, as long as the candidate can give it again, when the device could not hold it, and while the question on screen shows one that its interaction could not give. It SHALL tell the candidate which answer was refused and why, and SHALL ask for it again only as long as its question takes one.

#### Scenario: Refused response
- **WHEN** the kernel refuses a held response because time had elapsed
- **THEN** the player tells the candidate which response was not accepted and why

#### Scenario: Question that closes while the candidate types
- **WHEN** the time of a section ends while a candidate types, and the kernel refuses their last change, as the next part has opened or has not opened yet
- **THEN** the player says, until the candidate moves on, that it was not saved because the question had closed, does not ask for it again, and shows the answers they give after it as saved

#### Scenario: Text that gives no answer
- **WHEN** a candidate types "1.500" where a whole number is asked for, presses Next at once, and presses it again
- **THEN** the player shows the answer as not saved, stays at the question the first time, with the focus in the field, which a screen reader says with why, and goes on the second

#### Scenario: Refused answer that is still to be given
- **WHEN** the kernel refuses an answer to question 1 as too long, and the candidate goes on to questions 2 and 3 of a test part navigated in nonlinear mode
- **THEN** the player shows at each that an answer is not saved, and names question 1 as the one to answer again, until it is answered

### Requirement: No answer dropped without a word
The player SHALL give the attempt controller every answer an interaction reports, those of an item the candidate has just left included, and SHALL tell the candidate which question's answer the kernel did not record, by its number where the candidate knows it, and why.

#### Scenario: Typing after Next
- **WHEN** a candidate presses Next in a test part navigated in nonlinear mode and types on until the next item is shown
- **THEN** the kernel records what was typed for the item left

#### Scenario: Typing after Next on an item that closes
- **WHEN** a candidate presses Next, types on until the next item is shown, and the item left has closed
- **THEN** the player tells the candidate that the last change to that question was not saved because the question had closed, until the candidate moves on

#### Scenario: Typing as the attempt ends
- **WHEN** a candidate types on until the kernel has ended the attempt
- **THEN** the player tells the candidate that the last change to that question was not saved because the test had ended, and does not say that every answer is saved

#### Scenario: Attempt ended while it is suspended
- **WHEN** a client suspends the attempt, and terminates it before the last change to a question has arrived
- **THEN** the player tells the candidate that the last change to that question was not saved because the test had ended, and does not say that every answer is saved

#### Scenario: Page closed before the end was answered
- **WHEN** the attempt ends while the last change to a question gets no answer, the candidate closes the page, and opens the attempt again
- **THEN** the player tells the candidate that their last change to a question was not saved because the test had ended

#### Scenario: Question answered on another device since
- **WHEN** a candidate goes back to a computer that could not send an answer to a question, after another answer to it was saved from a second
- **THEN** the player tells them, by the number of the question, that their last change to it was not saved because the question was also answered elsewhere, and that what was saved there is kept

#### Scenario: File read as the candidate answers beside it
- **WHEN** a candidate chooses a file, and types an answer beside it that the kernel records while the device still reads the file
- **THEN** the player shows that an answer is being saved until the kernel has recorded the file too

#### Scenario: File read as the attempt ends
- **WHEN** a candidate chooses a file, and the attempt ends while the device still reads it
- **THEN** the player does not say that every answer is saved, nor does its completion event

### Requirement: Check of an answer
In a test part that submits each item, the player SHALL give the candidate, beneath a question it shows, a control that has their answer checked, where the item view states that a submission shows something. Elsewhere it SHALL give none, since a check might make the answer final. A question without an answer SHALL stay unchecked, with the word that it needs one first, and so SHALL an answer just checked until it changes, but at an adaptive item, since a press by mistake would use up a try.

#### Scenario: Question without feedback
- **WHEN** a candidate answers a question without feedback of a nonlinear test part that submits each item, goes on, and comes back
- **THEN** no such control is shown, and the answer can still be changed

#### Scenario: Check that would show nothing more
- **WHEN** a candidate has an answer checked at a question that may be tried twice, whose explanation comes only while another try is left
- **THEN** the explanation stands in the question, the control is gone, the question has the focus, and the answer can be changed

#### Scenario: Check without an answer
- **WHEN** a candidate activates the control at a question they have not answered
- **THEN** the player submits nothing, and says that the question is to be answered first

#### Scenario: Same answer checked again
- **WHEN** a candidate has an answer checked, and activates the control again without changing it
- **THEN** the player submits nothing, and as many checks are left as before

#### Scenario: Part that submits its items together
- **WHEN** a candidate answers a question of a test part with simultaneous submission
- **THEN** no such control is shown

### Requirement: Checks left
Where the item view limits the checks, the player SHALL say beside the control how many are left, and before the last that the answer is final after it. While the answer that stands is checked and may be changed, it SHALL say that another answer is what the control waits for. Once the item is closed, it SHALL say that the answer is final.

#### Scenario: Answer checked
- **WHEN** a candidate answers a question that may be tried twice, and whose explanation comes after each try, activates the control, and reads the explanation that then stands in the question
- **THEN** the control says to change the answer to check it once more, and that it can no longer be changed after that, and the answer can be changed

#### Scenario: Last check
- **WHEN** the candidate changes the answer and activates the control again
- **THEN** the question takes no other answer, the control says so and does nothing more, and the next question can be opened

### Requirement: What a submission brings is told
Once an item is submitted and stays on screen, the player SHALL have a screen reader hear the feedback in the question, and after a hint what came with it, SHALL say of an answer changed meanwhile that the one before it is checked, and SHALL leave the focus on the control pressed. A button of the content, which is rendered anew with the question, SHALL have the focus again, also once the candidate closes a feedback that opened over it; where it is gone, the question SHALL have it.

#### Scenario: Explanation told
- **WHEN** a candidate has an answer checked by the keyboard, and an explanation comes into the question
- **THEN** a status says that the answer is checked, the explanation, and how many checks are left, and the control has the focus

#### Scenario: Second wrong answer
- **WHEN** a candidate has another wrong answer checked, for which the question shows the explanation of the first
- **THEN** the status says the explanation again

#### Scenario: Answer changed while it is checked
- **WHEN** a candidate has "Mars" checked, and chooses "Venus" before the kernel has answered
- **THEN** the page says that the answer before the change is checked and not the new one, with the explanation of "Mars", and "Venus" stays chosen

#### Scenario: Hint told
- **WHEN** a candidate presses the button "Show hint" of a question by the keyboard, and the hint comes into the question
- **THEN** a status says the hint, and the button has the focus

#### Scenario: Hint in a dialog
- **WHEN** the hint is modal feedback, and the candidate closes its dialog
- **THEN** the button has the focus

### Requirement: Submission that a pause came before
Where a client suspends the attempt before the kernel has submitted an item as the candidate asked, with the control that checks an answer or a button of the content, the player SHALL say so beneath the question, visibly and to assistive technology, until the candidate asks for something else, changes the answer, or leaves the question. What a submission brings that was made just before SHALL come once the attempt goes on.

#### Scenario: Check that a pause came before
- **WHEN** a candidate has an answer checked, and a client suspends the attempt before the kernel has the submission, and resumes it
- **THEN** the page says that the answer was not checked because the test was paused first, and offers as many checks as before

#### Scenario: Hint that a pause came before
- **WHEN** a candidate presses "Show hint", and a client suspends the attempt before the kernel has the submission, and resumes it
- **THEN** the page says that what they asked for did not come because the test was paused first, and the button brings the hint

#### Scenario: Feedback that a pause holds back
- **WHEN** the kernel submits an item as a candidate has the answer checked, and a client suspends the attempt before the page has the explanation, and resumes it
- **THEN** the page then says that the answer is checked, and shows the explanation

### Requirement: Move or end that a pause came before
Where a client suspends the attempt before the kernel has made a move as the candidate asked, the player SHALL show the question as it was once the attempt goes on, for them to ask again, and beneath one submitted by itself SHALL say that what they asked for did not come. The end of the test SHALL come as the attempt goes on, since the candidate may have left the page. The player SHALL tell the host of no failure.

#### Scenario: Move that a pause came before
- **WHEN** a candidate asks for the next question, and a client suspends the attempt before the kernel has the move, and resumes it
- **THEN** the question is on screen as it was, and the next one opens once asked for again

#### Scenario: End that a pause came before
- **WHEN** a candidate ends the test, and a client suspends the attempt before the kernel has the end, and resumes it
- **THEN** the test ends, without another press, also where the last question of a linear part ends it

### Requirement: Question closed while on screen
Once a question on screen takes no more answers, whatever closed it, the player SHALL say so in a status, and not only beneath the question.

#### Scenario: Hint that closes a question
- **WHEN** a candidate presses "Hint" by the keyboard, whose use ends the question, and the hint comes
- **THEN** the status says the hint, and that the answer can no longer be changed

### Requirement: Broken constraint
Where the kernel names the constraint a refused response or submission breaks, the player SHALL show beside the interaction the message its content declares for that constraint, or the locale's where it declares none.

#### Scenario: Author's message for a broken constraint
- **WHEN** the kernel refuses the submission of an item whose choice interaction has `min-choices="2"` and `data-min-selections-message="Choose two answers"`, with one choice selected
- **THEN** the player shows "Choose two answers" beside the interaction, which assistive technology reads as the interaction's description

### Requirement: Leaving with a held response
The player SHALL ask for confirmation before the page is left while a response to any item, the items left included, is held and not saved, or a text being typed or a recording under way is not given to the attempt controller.

#### Scenario: Leaving with unsaved responses
- **WHEN** a candidate tries to leave the page while a response is held and not saved
- **THEN** the browser asks for confirmation before leaving

#### Scenario: Going on past a response no longer sent
- **WHEN** an intermediary has refused the save of a response to the item on screen and the candidate presses Next
- **THEN** the player stays on the item and tells the candidate to give the response again before going on

#### Scenario: Leaving while typing
- **WHEN** a candidate tries to leave the page within a second of the last key
- **THEN** the browser asks for confirmation before leaving

#### Scenario: Leaving while recording
- **WHEN** a candidate tries to leave the page while the recording interaction records them
- **THEN** the browser asks for confirmation before leaving

### Requirement: Answers that could not be sent
Of each question with an answer that an intermediary refused, the player SHALL tell the candidate that it could not be sent, naming the question by its number, or by its title where it has none, until the candidate gives the answer again. Where the candidate asks for the end meanwhile, the player SHALL open the first of these questions.

#### Scenario: End while an earlier answer could not be sent
- **WHEN** an intermediary has refused the file a candidate gave to question 2, question 3 is on screen, and the candidate ends the test
- **THEN** the player opens question 2 and names it as the one to answer again, and once the kernel has the file it names none, and the candidate can end the test

#### Scenario: Two answers that could not be sent
- **WHEN** an intermediary has refused an answer to question 2, and one to a page titled "About you" that has no number
- **THEN** the player names question 2 and "About you"

### Requirement: Notices
The player SHALL tell the candidate when the connection has been lost for 3 seconds, what becomes of their answers meanwhile, and when it returns and every answer is saved, and what remains, to the second, each time the delivery's warning minutes come to remain in a time limit shown, and that every saved answer is kept when the time of the attempt is up, promising nothing of one that is not saved. Each SHALL be a notice that needs no dismissal and is announced to assistive technology.

#### Scenario: Five minutes remaining
- **WHEN** the kernel gives 5 warning minutes and 5 minutes remain in the current time limit
- **THEN** the candidate is told once, visibly and through assistive technology, without a prompt that must be dismissed

#### Scenario: Minute the delivery states
- **WHEN** the kernel gives 1 warning minute, and 5 minutes and then 1 minute remain in the current time limit
- **THEN** the candidate is told nothing at 5 minutes, and is told once at 1 minute that 1 minute is left

#### Scenario: Entering with less than five minutes
- **WHEN** the kernel gives 5 warning minutes and a candidate enters a section whose time limit is 2 minutes
- **THEN** the candidate is told that 2 minutes are left for it

#### Scenario: Entering with less than a minute
- **WHEN** a candidate opens an attempt again with 12 seconds left
- **THEN** the candidate is told that 12 seconds are left, and no longer once 6 are

#### Scenario: Connection lost and back
- **WHEN** the attempt controller's requests fail for lack of a connection and later succeed
- **THEN** the player shows and announces that the connection is lost, and then that it is back, without a prompt that must be dismissed

#### Scenario: Connection back with an answer refused
- **WHEN** the connection returns, and the kernel refuses an answer given without it
- **THEN** the player tells which answer was not saved, and does not say that every answer is saved

#### Scenario: Comment on its way as the connection is back
- **WHEN** a candidate writes a comment without a connection, and the connection returns
- **THEN** the player says that everything is saved once the kernel has the comment too, and does not say it where the kernel refuses the comment

#### Scenario: Connection back at once
- **WHEN** one request fails for lack of a connection and the next, a second later, succeeds
- **THEN** the player tells nothing of the connection

#### Scenario: Connection back during a pause
- **WHEN** the connection is lost with an answer on its way, the invigilator pauses the test, and the connection comes back
- **THEN** the player no longer says that it is lost, and says that it is back once the pause is over and the answer is saved

#### Scenario: Five minutes until the delivery's end
- **WHEN** the kernel gives 5 warning minutes, and 5 minutes remain until the delivery's end and 30 minutes in the test's time limit
- **THEN** the candidate is told once that 5 minutes are left, visibly and through assistive technology, without a prompt that must be dismissed

#### Scenario: End moved later after the notice
- **WHEN** the candidate was told at 5 minutes until the delivery's end, the end is then moved 15 minutes later, and 5 minutes again come to remain
- **THEN** the candidate is told a second time

### Requirement: Time that others change
Where a time left that the player shows becomes longer or shorter than by passing, as when staff grant time or move the delivery's end, by 30 seconds or more, the player SHALL tell the candidate once whether they have more time or less and how much is left, in a notice as those of "Notices" are, and SHALL say no longer what was left before.

#### Scenario: End moved earlier
- **WHEN** two hours are left until the delivery's end, and staff move it to 39 minutes and 30 seconds from now
- **THEN** the candidate is told, visibly and through assistive technology, that they have less time now, and that 39 minutes are left

#### Scenario: End moved past the time of the last test part
- **WHEN** 20 minutes are left in the last test part, "Reading", and 5 until the delivery's end, and staff move the end 3 hours later
- **THEN** the candidate is told that they have more time now, and that 20 minutes are left for "Reading"

#### Scenario: Time granted within the warning minutes
- **WHEN** a candidate was told that 2 minutes are left, and staff grant them 2 more 10 seconds later
- **THEN** the candidate is told that they have more time now, and that 3 minutes and 50 seconds are left, and no longer that 2 minutes are

### Requirement: Where notices stand
A notice SHALL stand where the candidate goes on. It SHALL cover no control of the page before the end, and no control of a question that has the focus (WCAG 2.2 success criterion 2.4.11). A question scrolled away from the focus SHALL stay where the candidate reads it.

#### Scenario: Notice on the page before the end
- **WHEN** a candidate on the page before the end, on a screen 320 pixels wide, asks for the end without a connection
- **THEN** the notice is in sight, and covers no control of the page wherever it is scrolled

#### Scenario: Focus under a notice
- **WHEN** a notice is shown on a question longer than the screen, and the candidate moves the focus from control to control
- **THEN** each control that has the focus is in sight, and under neither the notice, the moves, nor the save state

#### Scenario: Question read with the keyboard
- **WHEN** a candidate whose focus is on a choice presses Page Down twice to read on, and the connection is lost
- **THEN** the question goes on with each press, and stays where they read as the notice comes and goes

### Requirement: Commenting
When the kernel reports that comments are allowed on the current item, the player SHALL let the candidate enter a comment and SHALL save it with the item. What the candidate has typed in it as they go on, as the item leaves the screen under them, and in the last seconds of the time, SHALL go the way of a typed answer. Where the kernel does not record it, the player SHALL say so, by the number of the question where the candidate knows it.

#### Scenario: Comment allowed
- **WHEN** the current item allows comments and the candidate enters the comment "Question 2 has two correct answers"
- **THEN** the player saves the comment, and shows "Question 2 has two correct answers" in the comment field when the candidate returns to the item

#### Scenario: Comment left in its field while the attempt is suspended
- **WHEN** the attempt is suspended while a candidate writes a comment, and they leave the field
- **THEN** the player saves the comment, and does not wait for the attempt to resume

#### Scenario: Comment typed as the candidate goes on
- **WHEN** a candidate has typed a comment in a part navigated in linear mode, and presses Next with a screen reader, which leaves the focus in the comment's field
- **THEN** the kernel records the comment before the move closes the item

#### Scenario: Comment typed as a break of another page starts
- **WHEN** a candidate writes a comment, another page of the attempt starts a break, and the candidate returns from it
- **THEN** the kernel records the comment, and its field shows it

#### Scenario: Comment typed as the time runs out
- **WHEN** a candidate has typed a comment and not left its field as the delivery ends
- **THEN** the result holds the comment

#### Scenario: Comment typed as the attempt ends
- **WHEN** a client ends the attempt while a candidate types a comment
- **THEN** the player tells the candidate that what they last wrote in the comment on that question was not saved, and does not say that every answer is saved

#### Scenario: Comment typed as the candidate session token is refused
- **WHEN** the kernel refuses the candidate session token as a candidate writes a comment, and the page gives the player a new one, or places another player with it
- **THEN** the player saves the comment, and its field shows it

#### Scenario: Comment written in another window since
- **WHEN** the kernel refuses the candidate session token as a candidate writes a comment, they write another on the same question in another window, and the page gives the player a new token
- **THEN** the kernel keeps the other, the field shows it, and a notice says until the candidate saves a comment there again that what they last wrote was not saved, as the comment was also changed on another device or in another window

### Requirement: Review mode
For a completed attempt, the player SHALL show, read-only, the end-of-test feedback and the responses, correct responses, scores, and feedback the kernel returns for review. Where the attempt ended while the player showed it, or no items are returned, the player SHALL say how it ended, and that every answer is saved once the kernel has recorded every one, or that the last one is still on its way.

#### Scenario: Review with solutions
- **WHEN** the kernel returns items with responses, correct responses, scores, and feedback
- **THEN** the player shows each item read-only with the candidate's response, the correct response, the score, and the feedback

#### Scenario: Question without a correct response in review
- **WHEN** the kernel returns an essay for review, whose correct response is NULL
- **THEN** the player shows the candidate's response, the score, and the feedback, and no correct response

#### Scenario: Drawing in review
- **WHEN** the kernel returns for review an item whose response is a drawing
- **THEN** the player shows the drawing as the candidate drew it

#### Scenario: Review not permitted
- **WHEN** the kernel returns no items for review
- **THEN** the player shows that the attempt is complete, with any end-of-test feedback

### Requirement: Score beside its greatest in review
The player SHALL show beside the score of a question in review the greatest that the kernel returns with it (`specs/kernel/review` "Greatest score in review") or, where it returns none, the item's `MAXSCORE`.

#### Scenario: Essay reviewed with its points
- **WHEN** the kernel returns for review an essay with 4 points, and 6 as the greatest score
- **THEN** the player shows "Score: 4 of 6"

### Requirement: Question shown once in review
Where the kernel returns the correct responses of an item and each belongs to a choice interaction, the player SHALL show the item once, with words beneath each choice that the candidate chose or that is correct, which say so to the eye and in the name of the choice. It SHALL show any other item once where the kernel says that the answer is right (`specs/kernel/review` "Right answer in review"), and say so, and else a second time with its correct responses.

#### Scenario: Choice reviewed
- **WHEN** the kernel returns for review a choice of three planets, of which the candidate chose Venus, and Mars is correct
- **THEN** the player shows it once, with "Your answer" beneath Venus, "Correct answer" beneath Mars, and nothing beneath the third

#### Scenario: Several choices reviewed
- **WHEN** the candidate chose Mars and Venus of three planets, and Mars and Earth are correct
- **THEN** "Your answer, correct" stands beneath Mars, "Your answer" beneath Venus, and "Correct answer" beneath Earth

#### Scenario: Pairs reviewed
- **WHEN** the kernel returns for review two items whose terms are paired, says of one that its answer is right, and of the other that it is not
- **THEN** the player shows the first once, under "Your answer, correct", and the second twice, under "Your answer" and "Correct answer"

### Requirement: Annulled question in review
Of an item that the kernel says is annulled (`specs/kernel/review` "Annulled item in review"), the player SHALL say above the answer that the question was annulled and that everyone has its points, and nothing of right or wrong, nor why it was annulled or by whom.

#### Scenario: Annulled question reviewed
- **WHEN** the kernel returns for review a choice of two planets that is annulled, worth 1 point, of which the candidate chose Venus
- **THEN** the player shows it once, with Venus chosen, "This question was annulled: everyone has its points." and "Score: 1" above it, and no words beneath a choice

### Requirement: Awaited scores in review
Where the kernel returns scores for review and the attempt's result still awaits one (`specs/kernel/review` "Review while a score is awaited"), the player SHALL say above the questions that some answers are still to be marked and that what it shows may change, and SHALL say of each question whose score is awaited, in the place of the score, that it awaits a mark.

#### Scenario: Essay reviewed before it is marked
- **WHEN** the kernel returns for review an essay whose score is awaited, a choice with 1 point, and a question of a questionnaire, which has no score
- **THEN** the player says above them that some answers are still to be marked, and beside the essay that it awaits a mark, shows the point of the choice, and says nothing of a score beside the third

#### Scenario: Review without scores before an essay is marked
- **WHEN** the review policy shows the candidate's responses alone, and the score of an essay is awaited
- **THEN** the player shows the essay and says nothing of a score

### Requirement: Questions in review
In review, the player SHALL head each question by the number it had during the attempt, and SHALL name in its place each the kernel leaves out: as one the candidate did not open, or as one that is not shown there.

#### Scenario: Review after a question passed over
- **WHEN** the kernel returns the items 1 and 3 for review, reports the items 2 and 5 as not presented, and the item 4 as one that may not be reviewed
- **THEN** the player heads them "Question 1" to "Question 5" in that order, and says of the second and the fifth that they were not opened, and of the fourth that it is not shown there

### Requirement: Explanation in review
In review, the player SHALL show the feedback blocks the kernel returns with an item last, after the item as the candidate answered it and, where that is shown, the item with its correct responses, under the heading "Explanation", so that a candidate finds each question's explanation (`specs/kernel/review` "Explanation of each question") in one place after its answer; inline and modal feedback stay where the item places them.

#### Scenario: Explanation after the answer
- **WHEN** the kernel returns for review an item with the candidate's response, its correct response, and the feedback block "Mars has two moons"
- **THEN** the player shows the item with the candidate's response, and after it "Mars has two moons" under the heading "Explanation", which the item itself does not show

### Requirement: Feedback that asks in review
In review, a feedback block that holds an interaction, as one of an adaptive item may, SHALL stay where the item places it, as part of the question and not of its explanation.

#### Scenario: Question asked in a feedback block
- **WHEN** the kernel returns for review an adaptive item that asks its question in a feedback block, with the candidate's response, its correct response, and the feedback block "Mars has two moons"
- **THEN** the player shows the question with the candidate's response and the correct one, and "Mars has two moons" alone under the heading "Explanation"

### Requirement: Supports in review
The player SHALL show the review with the candidate's active supports and the catalog cards the kernel returns with the review; the candidate turns the supports of `specs/player/accessibility` "PNP support sets" on and off as during the attempt.

#### Scenario: Review with supports
- **WHEN** the candidate's PNP document activates `magnification`, with an `all-content` zoom amount of 2, and `glossary-on-screen`, and the kernel returns for review an item whose term refers to a catalog glossary entry
- **THEN** the player shows the reviewed item at twice its size, and shows the entry's definition when the candidate activates the term

### Requirement: List of questions
The player SHALL show the number of the question on screen, and that of the last of its test part where the kernel states it (`specs/kernel/candidate-session` "Number of a question"), and SHALL name the region of the question by them. In a test part navigated in nonlinear mode it SHALL open from them a list of the questions the candidate may open, which says of each whether it is answered and whether it is flagged, in words for assistive technology and not by colour alone.

#### Scenario: Question opened from the list
- **WHEN** a candidate at the first of three questions opens the list and chooses the third
- **THEN** the player shows the third question, and closes the list

#### Scenario: Questions of a second part
- **WHEN** a candidate goes on from a test part of 10 questions to the first of the 4 of another
- **THEN** the player shows "11 of 14", and lists the questions 11 to 14

#### Scenario: Question of a linear part
- **WHEN** a candidate is at the fifth of the 100 questions of a linear test part
- **THEN** the player shows "5 of 100" as text, assistive technology names the question "Question 5 of 100", and nothing opens a list

#### Scenario: Question of a part whose length is open
- **WHEN** a candidate is at the fifth question of a test part whose last question the kernel does not state
- **THEN** the player shows "Question 5", and assistive technology names the question so

#### Scenario: List asked for before it has loaded
- **WHEN** a candidate opens the list while its code is still loading
- **THEN** the player says beside the control that the list is loading, answering and going on work meanwhile, and the list opens by itself once it is there

#### Scenario: List no longer wanted
- **WHEN** a candidate opens the list with the keyboard and presses Escape while its code is still loading
- **THEN** the player no longer says that the list is loading, and the list stays closed once it is there

#### Scenario: List that does not load
- **WHEN** a candidate opens the list and its code does not load, as the connection dropped before it had
- **THEN** the player says beside the control that it did not load and what to do, and the list opens at the next press that finds a connection, or by itself once the network is back, without the page loading anew

#### Scenario: List that is never answered for
- **WHEN** a candidate opens the list, and the request for its code gets no answer for 30 seconds
- **THEN** the player says beside the control that it did not load, and to reload the page, as their answers are kept, or that it is loading still where an answer would be lost with the page

#### Scenario: List by the keyboard
- **WHEN** a candidate opens the list with the keyboard
- **THEN** the focus is on the question on screen, the arrow keys move it among the questions, Tab leads on to the control under them, and Escape closes the list and returns the focus to the control that opened it

### Requirement: Item of several questions
Where the kernel says that an item stands for several questions (`specs/kernel/candidate-session` "Questions an item stands for"), the player SHALL show the numbers of the first and the last wherever it shows a question's number, and SHALL count its questions, those answered and those not, wherever it counts questions. The list SHALL hold the item once, with one flag, under the words its name says, and SHALL say how many of its questions are answered while some are and some are not.

#### Scenario: Place of an item of ten questions
- **WHEN** a candidate opens the second item of a test of 40 questions, whose first two items stand for 10 each
- **THEN** the player shows "11 to 20 of 40", and assistive technology reads "Questions 11 to 20 of 40"

#### Scenario: Item answered in part
- **WHEN** that candidate fills 3 of the 10 gaps of the item, with the 10 questions before it answered, and opens the list
- **THEN** the player shows that 13 questions are answered and 27 are not, and the list holds one control for the item, "11 to 20", which assistive technology reads as "Questions 11 to 20, 3 of 10 answered"

#### Scenario: End with an item answered in part
- **WHEN** that candidate asks for the end
- **THEN** the page before the end says that 27 questions are not answered, and lists the questions 11 to 20 with 3 of 10 answered

### Requirement: Titles kept from the candidate
The title of a question and that of a passage SHALL reach the candidate nowhere, neither on the page nor in its accessibility tree, since staff give them for themselves, and one may tell the answer. The player SHALL name a question by its number, and the region of its passages in the words of the locale.

#### Scenario: Title that tells the answer
- **WHEN** question 1 is titled "Answer: Phobos" and its passage "Text on Phobos", and a candidate opens it with 5 seconds left for it, opens the list, lets the time run out, and ends and reviews the attempt
- **THEN** the player says "5 seconds left for question 1." and then that the time for question 1 is up, and neither title is in the page or its accessibility tree at any time

### Requirement: Item of no question
Where the kernel says that an item stands for no question (`specs/kernel/candidate-session` "Items that stand for no question"), the player SHALL name it by its title wherever it names a question by its number, SHALL count it nowhere, and SHALL say of it neither that it is answered nor that it is not.

#### Scenario: Page of instructions with a title
- **WHEN** a candidate opens a page titled "Petunjuk" that stands for no question, in a nonlinear test part of 60 questions
- **THEN** the player shows "Petunjuk" in the place of "1 of 60", assistive technology reads the page and its control in the list as "Petunjuk", and the count is of 60 questions

#### Scenario: End after a page of instructions
- **WHEN** a linear test ends with such a page, and the candidate asks there for the end
- **THEN** the page before the end does not say that a question is not answered

### Requirement: What is answered
What is answered SHALL be what the kernel reports, with the candidate's answer to the question on screen, unless the kernel refused it. A default value that the author gave a response is no answer until the candidate chooses it.

#### Scenario: List after a reload
- **WHEN** a candidate has answered the first of three questions, goes on to the second, and opens the attempt again on another device
- **THEN** the list says that the first question is answered and that the others are not

#### Scenario: Answer the kernel refuses
- **WHEN** a candidate answers a question of a linear test part, the kernel refuses the answer, and the candidate asks for the next question
- **THEN** the player shows that the question is not answered

### Requirement: Recording played or hint asked for is no answer
What the player tells is answered SHALL leave out the plays of a recording and the choice of an end attempt interaction in an item that holds an interaction of another kind, as the kernel does (`specs/kernel/candidate-session` "Recording played or hint asked for is no answer"), so that a question whose recording was played or whose hint was read, and whose option was not chosen, is passed over only as "Question about to be passed over" states.

#### Scenario: Question listened to and passed over
- **WHEN** a candidate in a linear test part plays the recording of a question, chooses no option, and asks for the next question
- **THEN** the player shows that the question is not answered, and shows the next question only once the candidate goes on without an answer

#### Scenario: Hint read and the question left
- **WHEN** a candidate asks for the hint of the first of three questions of a nonlinear test, and opens the list of questions
- **THEN** the list says that none of the three is answered

#### Scenario: Recordings alone
- **WHEN** a candidate in a linear test part plays one of the two recordings of an item that asks nothing else, and asks for the next item
- **THEN** the player shows the next item at once

### Requirement: Flagged questions
The player SHALL let the candidate flag the question on screen to come back to it, and take the flag off. The device SHALL keep the flags with the attempt until it ends, the player opens another attempt there, or its host says that the attempt continues in another browser (`specs/platform/candidate-interface` "Attempt continued in another browser"); they reach neither the kernel nor anyone else.

#### Scenario: Flag over a reload
- **WHEN** a candidate flags the second question and reloads the page
- **THEN** the list says that the second question is flagged

#### Scenario: Flags of an attempt that ended
- **WHEN** a candidate who flagged a question ends the attempt
- **THEN** the device keeps no flag of it

#### Scenario: Flags of an attempt continued on another computer
- **WHEN** a candidate who flagged a question on a lab computer continues the attempt on a second computer, and the first computer's next request is refused
- **THEN** the first computer keeps no flag of the attempt

### Requirement: Questions that cannot be opened again
In a test part navigated in linear mode, the player SHALL tell the candidate that they cannot come back to a question once they have gone on from it: at the first question of the part, and at the one the attempt is opened at.

#### Scenario: First question of a linear part
- **WHEN** a candidate opens a linear test, goes on to the second question, and reloads the page
- **THEN** the player tells at the first question that they cannot come back to a question, no longer at the second, and again after the reload

### Requirement: Question about to be passed over
In a test part navigated in linear mode, where a candidate asks for the next question and the one on screen can be answered and is not, the player SHALL first show a page that says that it is not answered and that they cannot come back to it, with a control that goes on without an answer and one that leads back (WCAG 2.2 success criterion 3.3.4).

#### Scenario: Next without an answer in a linear part
- **WHEN** a candidate in a linear test part asks for the next question without an answer to the one on screen
- **THEN** the player shows that the question is not answered, and shows the next question only once the candidate goes on without an answer

#### Scenario: Next past a default in a linear part
- **WHEN** a candidate in a linear test part asks for the next question from one whose response has a default value, first without touching it, and then after choosing that same value
- **THEN** the player first shows that the question is not answered, and then shows the next question at once

#### Scenario: Back to a question about to be passed over
- **WHEN** a candidate leads back from that page, answers the question, and asks for the next one
- **THEN** the player shows the next question at once, and the kernel has the answer

### Requirement: Questions left at once
In a test part navigated in linear mode, an answered question, and one without an interaction, SHALL be left at once; one that the kernel lets no one leave without an answer SHALL say at once what it needs.

#### Scenario: Question whose constraints ask for an answer
- **WHEN** a candidate in a linear test part asks for the next question without an answer to one whose `validate-responses` is true and whose choice interaction has a `min-choices` of 2
- **THEN** the player stays at the question, which says how many answers it needs, and offers no way on without one

#### Scenario: Information without a question
- **WHEN** a candidate in a linear test part asks for the next item from one that has no interaction
- **THEN** the player shows the next item at once

### Requirement: Page before the end
The player SHALL end the attempt, or a test part that another follows, only from a page that says how many questions are not answered and how many are flagged, lists each of them with a control that opens it, or says in a part navigated in linear mode whether more questions follow, says that answers cannot be changed afterwards, and leads back to the question that was on screen (WCAG 2.2 success criterion 3.3.4).

#### Scenario: Questions still open
- **WHEN** a candidate who has answered the first and the third of four questions, and flagged the first, asks for the end
- **THEN** the page says that 2 questions are not answered and 1 is flagged, and lists the first as flagged, and the second and the fourth as not answered

#### Scenario: Every question answered
- **WHEN** a candidate who has answered every question and flagged none asks for the end
- **THEN** the page says that every question is answered, and lists none

#### Scenario: Back from the page before the end
- **WHEN** a candidate on the page before the end goes back
- **THEN** the player shows the question that was on screen, with its answer, and the attempt goes on

#### Scenario: End before the last question of a linear test
- **WHEN** a candidate at the second of three questions of a linear test asks for the end
- **THEN** the page says that more questions follow, which stay unanswered

#### Scenario: End of a test part
- **WHEN** a candidate at the last question of the first of two test parts asks to go on
- **THEN** the page says that the questions of the part cannot be opened afterwards, and goes on to the next part once the candidate asks for it

### Requirement: Page before the end that does not load
Where the page before the end does not load, the player SHALL ask for it again every 5 seconds while the candidate stays at the question. It SHALL tell the candidate after 3 seconds that this takes longer than usual, and after 30 seconds to reload the page, unless an answer would be lost with it.

#### Scenario: Page before the end that does not load at first
- **WHEN** a candidate asks for the end, and the code of the page before the end does not load the first time it is asked for
- **THEN** the player tells that this takes longer than usual, asks for the code again, and shows the page, with the focus on it

#### Scenario: Page before the end that never loads
- **WHEN** a candidate asks for the end, and the request for the code of the page before the end gets no answer for 30 seconds
- **THEN** the player tells the candidate that the page did not load, and to reload it, as their answers are kept

### Requirement: Last move of a test
The player SHALL lead to the page before the end where a move to the next item would end the test, also while the kernel holds the end back, as it held it when the last question was shown. In a part navigated in linear mode that another follows, a move on from the last question goes to the next part as "Question about to be passed over" and "Questions left at once" state.

#### Scenario: Last question of a linear test
- **WHEN** a candidate is at the last question of a linear test, where a move to the next item ends the test
- **THEN** the player offers no move to the next question, and ends the test only from the page before the end

#### Scenario: Last question while a minimum time holds the end back
- **WHEN** a candidate is at the last question of a nonlinear test whose minimum time has not passed, so that the kernel reports that the end is not available
- **THEN** the player leads to the page before the end, which offers the end, and the kernel's refusal of it says when it is allowed

#### Scenario: Last question closed by its time
- **WHEN** the last question of a linear test was shown while its least time held the end back, and its time has run out since
- **THEN** the player offers the end of the test, which completes the attempt

### Requirement: Test ended before its last part
Where another test part follows, the player SHALL end the whole test only from a page of its own, which says that more questions follow and stay unanswered, and SHALL go past the rest of a part navigated in linear mode only from a page of its own too.

#### Scenario: End of the test before its last part
- **WHEN** a candidate on the page before the end of the first of two test parts chooses to end the test
- **THEN** the page says that more questions follow, which stay unanswered, and the test ends only once the candidate ends it there

### Requirement: Opening on a poor network
While an attempt is being opened for longer than 1 second, the player SHALL tell the candidate, as a status, that it opens by itself once the network is back, and SHALL then show it with no further action.

#### Scenario: Opened without a connection
- **WHEN** a page gives the player an attempt while the kernel answers no request, and the connection returns
- **THEN** the player tells that the test is opening, and then shows the first question

#### Scenario: Words that do not load at first
- **WHEN** a page gives the player an attempt, and the code of the words in the candidate's language does not load the first time it is asked for
- **THEN** the player asks for it again, tells the host, and shows the first question once the words have loaded

### Requirement: Going on without a connection
When a move or the end gets no answer, the player SHALL tell the candidate that it is carried out once the connection is back, SHALL go on accepting answers to the question on screen, and SHALL then carry it out with no further action. When what they asked for has taken 3 seconds though there is a connection, it SHALL tell them that it goes on by itself.

#### Scenario: Next on a slow network
- **WHEN** a candidate presses Next, and the kernel has not answered 3 seconds later
- **THEN** the player tells that this takes longer than usual and goes on by itself, until it does

#### Scenario: Next while offline
- **WHEN** a candidate without a connection presses Next, and the connection returns
- **THEN** the player tells that the question opens once the network is back, and shows the next question once it is

#### Scenario: End while offline
- **WHEN** a candidate without a connection ends the attempt from the page before the end, and the connection returns
- **THEN** the player tells the candidate to leave the page open, and shows the attempt completed once the kernel has ended it

### Requirement: Time up without a connection
Once a time that the candidate sees run stands at zero while the connection is lost, the player SHALL tell them, in place of keeping on with the question, that the time is up by the page's clock, that answers not saved by then count only if they get time back, as after an outage of the kernel, and not to leave yet but to find a network or another device, since the test may be going on without the page.

#### Scenario: Part of the test that ends while offline
- **WHEN** the time of the first of two parts runs out while a candidate has no connection
- **THEN** the player says that the time is up by its clock, what counts, and that the test may be going on without the page, and no longer to keep answering the question

### Requirement: Test busy for a moment
While the kernel, or an intermediary in its place, takes no request for now, answering 429 or 503, the player SHALL tell the candidate, as a status and in place of saying that it takes longer than usual, that the test is busy for a moment, that their answers are kept, and that it goes on by itself. Once a time that the candidate sees run stands at zero, it SHALL tell instead that the time is up by the page's clock, and that answers not saved by then count only if they get time back.

#### Scenario: Time up while the kernel is busy
- **WHEN** the time of the test runs out while the kernel answers each request with 503
- **THEN** the player says that the time is up by its clock and which answers count, and no longer that the answers are kept

#### Scenario: Proxy busy for a moment
- **WHEN** the proxy in front of the kernel answers a candidate's save with 429 and no problem document
- **THEN** the player tells that the test is busy for a moment, and tells nothing of it once the answer is saved

#### Scenario: Kernel busy for a moment
- **WHEN** a candidate presses Next, the player has told for 3 seconds that this takes longer than usual, and the kernel answers 503 with `Retry-After: 10`
- **THEN** the player tells that the test is busy for a moment, that the answers are kept, and that it goes on by itself, and tells nothing of it once the next question is shown

### Requirement: Tenant suspended during a test
While the kernel refuses every request because the operator has suspended the tenant, the player SHALL tell the candidate, as a status, that the service behind the test is suspended, that a time limit goes on, that their answers are kept and are sent once the service is back, and to ask whoever gave them the test. It SHALL NOT say why, nor that the attempt is paused.

#### Scenario: Tenant suspended while a candidate answers
- **WHEN** the operator suspends the tenant while a candidate answers a question, and reinstates it later
- **THEN** the player tells that the service is suspended, that the answers are kept, and whom to ask, and tells nothing of it once the answer is saved

### Requirement: Answer that the device did not take
From when the device refuses an answer that the kernel lacks, or has not taken it for a second, until it has it, the player SHALL NOT say that the answers are kept. Without a connection, and while the test is busy or its service suspended, it SHALL say in place of it that this device could not keep the last answer, and to leave the page open until it is saved.

#### Scenario: Test busy while the storage of the device is full
- **WHEN** a candidate answers on a device whose storage is full, and the kernel answers the save with 503
- **THEN** the player says that the test is busy for a moment, that this device could not keep the last answer, and to leave the page open, and not that the answers are kept

#### Scenario: Answer that the device is slow to take
- **WHEN** a candidate without a connection gives a second answer, and the storage of the device does not answer
- **THEN** the player shows that the answer is being saved, not that it is on the device, and says from 1 second on that this device could not keep it, and to leave the page open

### Requirement: Answered count in view
In a test part navigated in nonlinear mode, the player SHALL show beside the number of the question on screen how many questions of the list are answered and how many are not, on every question and at every width down to 320 CSS pixels, without the list being opened. An item that holds no interaction (`specs/kernel/candidate-session` "Items that ask for no answer") SHALL be counted neither way, and the list SHALL show it with neither state.

#### Scenario: Count beside the question
- **WHEN** a candidate at the fourth of 10 questions has answered the first three, and then answers the fourth
- **THEN** the player shows beside "4 of 10" that 3 are answered and 7 are not, and then that 4 are answered and 6 are not

#### Scenario: Count on a narrow screen
- **WHEN** a candidate answers a question on a screen 320 CSS pixels wide
- **THEN** the count is in sight beside the number of the question, and covers no control, and the moves keep one line

#### Scenario: Page of instructions in the list
- **WHEN** a candidate of a nonlinear test part of 11 items, the first a page of instructions, has answered 3 of the other 10
- **THEN** the player shows that 3 are answered and 7 are not, and the list shows the page of instructions as neither answered nor unanswered

### Requirement: Answer shown in the list
The list of questions SHALL show beside each answered question the labels of its chosen choices that the kernel gives (`specs/kernel/candidate-session` "Chosen choices of answered items"), as the question shows them, and SHALL give them in words with the question to assistive technology.

#### Scenario: Chosen option in the list
- **WHEN** a candidate has chosen the option labelled "B" of question 2, whose options are labelled A to E, and opens the list
- **THEN** the list shows "B" beside question 2, and assistive technology reads question 2 as answered with B

#### Scenario: Answer without a label
- **WHEN** a candidate has answered question 3, a text entry, and opens the list
- **THEN** the list says that question 3 is answered, and shows no label beside it

### Requirement: End that waits for every answer
Where the kernel says that the end waits for every answer (`specs/kernel/candidate-session`), the page before the end SHALL offer no control that ends the attempt or a test part while a question the candidate can still answer is not answered, and SHALL say how many are not answered and that the end comes once each is. Where a time limit of the test or the delivery's end ends the attempt too, it SHALL say so; elsewhere, to give the answer they think best where they do not know one.

#### Scenario: End asked for with questions open
- **WHEN** a candidate in such a delivery without a time limit has answered 8 of 10 questions and asks for the end
- **THEN** the page before the end says that 2 questions are not answered and lists them, says that the test can be ended once they are answered and to give the answer they think best where they do not know one, and offers no control that ends it

#### Scenario: End that waits in a test with a time limit
- **WHEN** a candidate in such a delivery whose test has a time limit has answered 8 of 10 questions and asks for the end
- **THEN** the page before the end says that the test can be ended once the 2 questions are answered, and ends by itself when the time is up, and advises nothing on an answer they do not know

#### Scenario: End once every question is answered
- **WHEN** that candidate answers the two questions and asks for the end again
- **THEN** the page before the end offers the control that ends the attempt

#### Scenario: Questions that take no answer any more
- **WHEN** a candidate in such a delivery has answered 7 of 10 questions, 2 of the other 3 are closed, as their time is up, and they ask for the end before and after they answer the last
- **THEN** the page before the end first lists that question alone and offers no control that ends the test, and then says that 2 questions are not answered and offers it

#### Scenario: End asked for at an unanswered question of a linear part
- **WHEN** a candidate in such a delivery asks for the end at the last question of a linear part, which is not answered
- **THEN** the page before the end says that the question is not answered, and that the test can be ended once it is, and offers no control that ends it

### Requirement: End asked for before a stage still to come
Where a candidate asks for an end while an adaptive section of the part they are in, navigated in nonlinear mode, may present another stage, and no question listed keeps the end waiting, the page before the end SHALL say that more questions may follow, and beside a control that ends the test that they then stay unanswered. Where the end waits for every answer, it SHALL offer the next question in place of the end, and where none is open SHALL say that an earlier question leads to the stage.

#### Scenario: Stage still to come where the end waits for nothing
- **WHEN** a candidate in a delivery whose end waits for nothing has answered every question of the first stage of an adaptive section in a nonlinear part, and asks for the end from the list of questions
- **THEN** the page before the end says that more questions may follow, and stay unanswered if the test ends now, and offers the end

#### Scenario: End asked for while a stage is still to come
- **WHEN** a candidate in a delivery whose end waits for every answer has answered every question of that stage, and asks for the end from the list of questions
- **THEN** the page before the end says that more questions may follow, offers no control that ends the test, and leads to the next stage
- **AND** from an item behind the section, where no next item is open, it says from where more questions are reached, and offers no control that ends the test

#### Scenario: End asked for on a page of instructions before a stage still to come
- **WHEN** that candidate goes back to a page before the section, which stands for no question, and asks for the end
- **THEN** the page before the end says that more questions may follow, offers no control that ends the test, and leads to the next item

### Requirement: Highlights
The player SHALL let the candidate highlight a passage in an item or a shared stimulus that is no control and not hidden from assistive technology, and take a highlight off, by pointer, by keyboard alone, and by screen reader. It SHALL show a highlight by more than colour, in forced colours too, SHALL expose it to assistive technology as highlighted, and SHALL show it again wherever the attempt controller holds it (`specs/player/attempt-controller` "Highlights and notes held with the attempt").

#### Scenario: Highlight by the keyboard
- **WHEN** a candidate, with the keyboard alone, highlights "two moons" in the paragraph "Mars has two moons" of an item
- **THEN** "two moons" is shown highlighted, and a screen reader reads it as highlighted

#### Scenario: Highlight whose code does not load at first
- **WHEN** a candidate highlights "Which" while the network drops the code that holds highlights, and does so again once it does not
- **THEN** the player says "Highlighted: Which" only as the second one is shown

#### Scenario: Highlight in a language that only a school knows
- **WHEN** a candidate, with the keyboard alone, highlights a word of an item whose language is `x-school`
- **THEN** the word is shown highlighted

#### Scenario: Highlight in a stimulus shared by two items
- **WHEN** a candidate highlights "Phobos" in the stimulus `passage-1` beside `item-1`, and moves to `item-2`, which references `passage-1`
- **THEN** "Phobos" is shown highlighted beside `item-2`

#### Scenario: Highlight taken off
- **WHEN** a candidate takes off the highlight of "two moons"
- **THEN** the paragraph is shown without a highlight, and a screen reader reads none

#### Scenario: Highlight in forced colours
- **WHEN** the system forces its colours and a paragraph holds a highlight
- **THEN** the highlighted words are shown apart from the others in the system's colours

### Requirement: Words chosen by the keyboard
A candidate who highlights by the keyboard SHALL choose words from the first one in sight, by a word and by a line.

#### Scenario: Words far down a long text chosen by the keyboard
- **WHEN** a candidate scrolls to the middle of a text of 900 words, presses "Highlight" with nothing selected, and then Down and Up
- **THEN** the first word in sight is chosen, then the nearest word of the line below it, and then that of the line above, which is the first again

### Requirement: Highlight that is not made
Where a candidate asks for a highlight with no text selected, the player SHALL show how words are selected and chosen by the keys, for as long as they may be chosen. Where the attempt holds as many highlights as it may, or there is no text to highlight, it SHALL say so, visibly and to assistive technology, until the candidate next presses anything.

#### Scenario: Highlight pressed on a phone before words are selected
- **WHEN** a candidate on a phone presses "Highlight" with nothing selected, then selects "two moons", and presses it again
- **THEN** the first press shows that words are selected in the text first, and the second highlights "two moons"

#### Scenario: Option selected to be highlighted
- **WHEN** a candidate selects the text of an option and presses "Highlight"
- **THEN** the player shows, and a screen reader reads, that there is no text to highlight, and the option stays as it was

#### Scenario: Text hidden from a screen reader selected to be highlighted
- **WHEN** a candidate selects a paragraph that carries `data-qti-suppress-tts="screen-reader"` and presses "Highlight"
- **THEN** the player says that there is no text to highlight, and the paragraph stays as it was, absent from the accessibility tree and from the order of focus

#### Scenario: Highlight over the bound
- **WHEN** a candidate who holds 500 highlights in an attempt selects "two moons" and presses "Highlight"
- **THEN** the player shows, and a screen reader reads, that an attempt holds at most 500, and no highlight is made

### Requirement: Notes on a highlight
Where the PNP document activates or offers `note-taking-on-screen` and does not prohibit it, the player SHALL let the candidate write a note of at most 2,000 characters on a highlight, read it, change it, and delete it, by pointer, by keyboard alone, and by screen reader, SHALL expose the note to assistive technology as the note of its highlight, and SHALL say where notes are written that they stay on this device, and do not follow the attempt to another.

#### Scenario: Note written by the keyboard
- **WHEN** the PNP document offers `note-taking-on-screen`, and a candidate turns it on and, with the keyboard alone, writes "Check the year" on the highlight "two moons", moves to another item, and returns
- **THEN** the highlight shows that it has a note, and the candidate reaches "Check the year" from the highlight by the keyboard, which a screen reader reads as its note

#### Scenario: Notes after a move to another computer
- **WHEN** a candidate who wrote notes continues the attempt on a second computer
- **THEN** the second computer shows no note, and the place where notes are written said on the first that they stay on that device

#### Scenario: Note longer than allowed
- **WHEN** a candidate types a 2,001st character into a note
- **THEN** the note keeps 2,000 characters, and says that a note holds at most 2,000

#### Scenario: Attempt without a PNP document
- **WHEN** a candidate of an attempt without a PNP document highlights "two moons"
- **THEN** the highlight is shown, and the player offers no note on it

### Requirement: End refused for a minimum time
Where the kernel refuses the end for a minimum time (`specs/kernel/candidate-session` "End before a minimum time"), the page before the end SHALL say so, visibly and to assistive technology, with when the end is allowed, and SHALL keep the candidate in the attempt.

#### Scenario: End before the minimum time
- **WHEN** a candidate ends the test and the kernel refuses with `minimum_time_not_elapsed`, stating 1,200 seconds
- **THEN** the page says, visibly and to assistive technology, that the test can be ended in 20 minutes, and the candidate is still in the attempt

### Requirement: Next part refused for a minimum time
While a minimum time holds back the end of a test part that another follows, the page before the end SHALL offer the next part, and the end of the whole test only where the kernel offers it, and SHALL say, visibly and to assistive technology, once the kernel has refused the next part, when it can be opened.

#### Scenario: Next part before the minimum time
- **WHEN** a candidate in the first of two nonlinear test parts asks for the next part, and the kernel refuses with `minimum_time_not_elapsed`, stating 45 seconds
- **THEN** the page offers the next part and not the end of the test, says that the candidate can go to the next part in 45 seconds, and the candidate is still in the first

### Requirement: Move refused for a minimum time
Where the kernel refuses a move from the question on screen for a minimum time, of the question, its section, or its test part, the player SHALL keep that question on screen, and SHALL say, visibly and to assistive technology, when the candidate can go on, and not that the question waits for an answer.

#### Scenario: Next before the minimum time
- **WHEN** a candidate who has answered a question that is held while its recording plays asks for the next, and the kernel refuses with `minimum_time_not_elapsed`, stating 45 seconds
- **THEN** the player still shows the question, says, visibly and to assistive technology, that the candidate can go on in 45 seconds, and does not say to answer it

### Requirement: Minimum time that has passed
Once a minimum time of which the player told the candidate has passed, the player SHALL say in the same place, and once to assistive technology, that what they asked for is allowed now, and SHALL NOT say so before the kernel allows it. While the attempt is suspended, the time stands still.

#### Scenario: Move allowed once the minimum time has passed
- **WHEN** a candidate whom the player told that they can go on in 45 seconds stays at the question for as long
- **THEN** the player says that they can go on now, and the next question opens as they ask for it

#### Scenario: End and next part allowed once the minimum time has passed
- **WHEN** the end of the test, or the next part, is held back for 45 seconds, and these pass
- **THEN** the page before the end says that the test can be ended now, or that the next part can be opened now

#### Scenario: Attempt suspended while a minimum time holds
- **WHEN** a supervisor suspends the attempt 40 seconds after the player told of 45, and resumes it a minute later
- **THEN** the player says that the candidate can go on only once these 45 seconds have passed since then

### Requirement: Question that may not be reviewed
Where the kernel gives an item without its content (`specs/kernel/candidate-session` "Item that may not be reviewed"), the player SHALL say in its place, to assistive technology too, that the question is handed in and is not shown again, and SHALL take it for answered as the kernel does.

#### Scenario: Question handed in for good
- **WHEN** a candidate answers a question that may not be reviewed, hands it in with the button it holds, opens the list of questions, goes on to the next question, and comes back
- **THEN** in the place of the question stands, both times, that it is handed in and is not shown again, the focus stands there, and the list says that it is answered

### Requirement: Waiting for a test part to open
Where the kernel says that the attempt awaits the opening of a test part (`specs/kernel/candidate-session` "Test part awaiting its opening"), the player SHALL show in place of a question the part's title, the time of day it opens in the time zone of the candidate's device, which it SHALL name, and the time left until then, and SHALL show the part's first question when it opens, with the focus on it.

#### Scenario: Next part not yet open
- **WHEN** a candidate on a device set to Asia/Jakarta ends the part titled "Matematika Dasar" at 09:10, and the part titled "Bahasa Inggris" opens at 09:25
- **THEN** the player shows "Bahasa Inggris", 09:25 WIB, and 15:00 left, and at 09:25 shows the first question of "Bahasa Inggris" with the focus on it

### Requirement: Test parts closed before the start
Where the kernel names test parts that closed before the attempt started (`specs/kernel/candidate-session` "Attempt started after a test part opened"), the player SHALL tell the candidate, before the first question, the titles of those parts, and that no time is added for them.

#### Scenario: Candidate who missed a part
- **WHEN** a candidate starts at 09:30 an attempt whose part titled "Matematika Dasar" closed at 09:25
- **THEN** the player tells the candidate, before the first question of the next part, that "Matematika Dasar" closed before they started and that no time is added

### Requirement: Bar over the question
The player SHALL show the tools, the save state, and the times in one bar over the question, the tools at its start and the others at its end, and, on a screen without room for both, the save state and the times on the first line and the tools under it, and SHALL give them to the keyboard and to assistive technology in the order they are seen.

#### Scenario: Wide and narrow screen
- **WHEN** a candidate opens a question with a time limit on a screen 1280 pixels wide, and turns to one 320 pixels wide
- **THEN** the tools stand before the save state on one line, and then under it, after it in the order of reading

#### Scenario: Tools that scroll past the save state
- **WHEN** a candidate scrolls a question on a screen 320 pixels wide
- **THEN** the tools pass under the save state and the times, and cover neither

### Requirement: Room of the question
The save state and the times above the question, and the notices and the moves below it, SHALL stay in place while the question scrolls, as long as they leave it half of the height of what scrolls it, or a third during a pause. Else the moves SHALL stand after the question, and the notices alone stay in place, in the room that is left; an upper bar that alone leaves less SHALL stand before the question. On a screen less than 30 rem high the upper bar and the moves SHALL always scroll with it.

#### Scenario: Large text on a phone
- **WHEN** a candidate whose browser shows text at 200% reads a question on a screen 320 pixels wide and 640 high, and the connection is lost and comes back
- **THEN** the save state and the notices stay in place, the question has at least 320 pixels, the moves stand after it, and what the candidate reads does not move

#### Scenario: Pause on a small phone
- **WHEN** an invigilator pauses a candidate on a screen 375 pixels wide and 553 high, in a test that closes for everyone
- **THEN** both notices of the pause are in sight

#### Scenario: Room at its limit
- **WHEN** the two bars are 400 pixels high together on a screen 800 pixels high, and then 799
- **THEN** on the first both stay in place, and on the second the moves stand after the question

#### Scenario: Low window in the middle of a question
- **WHEN** a candidate writes in the middle of a question on a screen 683 pixels wide and 330 high, as a laptop enlarged to 200% has, or 320 wide and 256 high, and comes to the delivery's warning minute, loses the connection, or is paused
- **THEN** the notice is in sight where they write, covers neither the field nor more than half of the screen, or two thirds during the pause, and the moves stand after the question

#### Scenario: Moves reached with Tab in a low window
- **WHEN** a candidate whose browser shows text at 200% goes with Tab from the question to "Next" and back on a screen 320 pixels wide and 256 high
- **THEN** each control that takes the focus is in sight

### Requirement: Question read by pages
What the bars in place cover SHALL count as out of sight to the browser (`scroll-padding`, CSS Scroll Snap 1), beside what the host page states for itself, for as long as the player is shown, so that Page Down and Page Up pass no line unread, and a control that takes the focus by a key is seen whole where it fits.

#### Scenario: Page Down where the bars take half of the screen
- **WHEN** a candidate reads a question longer than the screen with Page Down, and the two bars take half of the screen
- **THEN** a press goes on by no more than the half that shows the question

#### Scenario: Text box reached with Tab
- **WHEN** a candidate comes with Tab to the text box of an essay, whose first line alone stands above the lower bar
- **THEN** the whole box is in sight between the bars

#### Scenario: Host page with a bar of its own
- **WHEN** a host page keeps 80 pixels at its top clear for a bar of its own, shows the player, and removes it
- **THEN** the 80 pixels and the height of the player's bar are kept clear while the player is shown, and the 80 pixels after it

### Requirement: Tools that can act
The player SHALL offer "Highlight" and the supports of a question only while it shows one, and on the page before the end only the colours, which change that page too.

#### Scenario: Tools on the page before the end
- **WHEN** a candidate whose PNP document offers `text-appearance` and `line-reader` goes to the page before the end, and back
- **THEN** the page offers "Display" alone, with its colours and no size, and the question both and "Highlight" again
