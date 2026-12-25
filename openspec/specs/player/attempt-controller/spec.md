# player/attempt-controller Specification

## Purpose

Defines the headless attempt controller: the state and operations of an attempt, exposed without an interface for use from any UI technology.

## Requirements

### Requirement: Headless attempt controller
The attempt controller SHALL expose the complete state of an attempt (position, item view, responses, save state, available moves, timers, suspension, waiting, review, highlights and notes) and the operations on it (respond, upload a file, navigate, submit, comment, highlight, write a note, end) as a programmatic interface with no rendering and no dependency on a UI framework or on the DOM.

#### Scenario: Custom interface on the attempt controller
- **WHEN** an application renders its own interface from the attempt controller's state and calls its operations
- **THEN** a candidate completes an attempt without any Provatia interface component being loaded

#### Scenario: Response held for an item left
- **WHEN** a response to an item is held and not saved, and another connection moves the candidate to another item
- **THEN** the attempt controller exposes that a response is held, though the item on screen holds none

#### Scenario: Running without a DOM
- **WHEN** the attempt controller is used in a JavaScript runtime that has no DOM
- **THEN** it loads an attempt, records responses, and completes it

#### Scenario: File uploaded without a DOM
- **WHEN** the attempt controller, in a JavaScript runtime that has no DOM, is given a 2 MB PNG file for the upload interaction of the item on screen
- **THEN** the kernel holds the file under the attempt and the attempt controller exposes a response that refers to it

### Requirement: Uses only the candidate API
The attempt controller SHALL obtain everything it exposes and submit everything it collects through the documented candidate endpoints.

#### Scenario: Network activity during an attempt
- **WHEN** a candidate completes an attempt through the attempt controller
- **THEN** every request made to the kernel was to a documented candidate endpoint

### Requirement: Immediate acceptance
The attempt controller SHALL accept a response and reflect it in its state without waiting for the kernel.

#### Scenario: Slow connection
- **WHEN** a candidate selects a choice while requests take 3 seconds
- **THEN** the attempt controller's state shows the selection before any response from the kernel arrives

### Requirement: Responses to the item on screen
The attempt controller SHALL accept and hold a response for the item on screen, and for an item it has shown before, as text typed until the next item arrived, which it SHALL send as any other, so that the kernel decides whether the item still takes it, and which SHALL change nothing it exposes of the item on screen. It SHALL reject a response for an item it has not shown, which the kernel has not presented, holding and sending nothing.

#### Scenario: Response before an item is shown
- **WHEN** a host gives the attempt controller a response before the kernel has presented an item
- **THEN** the attempt controller rejects it, and holds and sends nothing

#### Scenario: Response for another item
- **WHEN** item `item-1` is on screen and a host gives the attempt controller a response for `item-2`, which the attempt controller has not shown
- **THEN** the attempt controller rejects it, and holds and sends nothing

#### Scenario: Response for an item left
- **WHEN** the candidate has moved from `item-1` to `item-2` in a test part navigated in nonlinear mode, and a host gives the attempt controller a response for `item-1`
- **THEN** the attempt controller holds and sends it, the kernel records it for `item-1`, and the responses exposed for `item-2` stay as they were

#### Scenario: Response for an item left and closed
- **WHEN** the move from `item-1` closed it, and a host gives the attempt controller a response for `item-1`
- **THEN** the attempt controller sends it and exposes the kernel's refusal, with the item and the response

### Requirement: Response during a suspension
While a client has the attempt suspended, the attempt controller SHALL hold each response it is given, whether an item is on screen or, as after a break, none is. It SHALL send no change while it knows of a suspension or a break, which the kernel would refuse, and SHALL send what it holds at once as the attempt goes on.

#### Scenario: Answer given as a client suspends the attempt
- **WHEN** a client suspends the attempt, the answer given just before is reported only then, the page is closed, and the attempt is opened again and resumes
- **THEN** the answer is on the item, and the kernel has it

#### Scenario: Long suspension
- **WHEN** a client suspends the attempt as an answer is sent, which the kernel refuses, and resumes it 10 minutes later
- **THEN** the attempt controller sends the answer once more, as the attempt resumes, and not before

#### Scenario: Answer given as a client suspends the attempt in a break
- **WHEN** a client suspends an attempt on a break, the answer given as the break started is reported only then, and the attempt resumes later
- **THEN** the answer is on the item once the attempt resumes, and the kernel has it

### Requirement: Durable holding
The attempt controller SHALL store a response durably on the device, in the device's store, before reporting it as held, and held responses SHALL survive the page or application being closed. Without storage on the device, the attempt controller SHALL refuse to open unless the host names a store, which holds responses for as long as it keeps them, as one in memory does for the life of the process.

#### Scenario: Runtime without storage on the device
- **WHEN** a host opens an attempt in a runtime without IndexedDB and names no store
- **THEN** the attempt controller refuses to open, and sends nothing

#### Scenario: Browser closed while offline
- **WHEN** a candidate answers the item on screen while offline, closes the browser, and reopens the attempt on the same device with a connection
- **THEN** the response is sent and reported as saved

### Requirement: Store that fails
A store that fails, or does not answer within 5 seconds, SHALL NOT stop the sending of responses: the attempt controller exposes the failure and sends from memory. It SHALL NOT wait for a store that did not answer in time again until that store answers.

#### Scenario: Store that does not answer
- **WHEN** the device's store answers nothing while a candidate gives a response and ends the attempt
- **THEN** the kernel records the response and then the end, and the attempt controller exposes the store's failure

#### Scenario: Store that answers late
- **WHEN** the store lists the responses it holds only after the attempt controller has opened the attempt without them, and the candidate has answered one of the two questions they are for again
- **THEN** the attempt controller sends the response to the other question, and neither sends the older response to the question answered again nor leaves it held once the later one is saved

#### Scenario: Store that cannot list its responses
- **WHEN** a host opens an attempt and the store fails to list the responses it holds
- **THEN** the attempt controller opens the attempt with no response held, exposes the store's failure, and sends the responses the candidate gives

### Requirement: Ordered delivery to the kernel
The attempt controller SHALL send held responses in the order given, each again under its first save identifier until the kernel acknowledges or refuses it, and SHALL expose whether each is held, saved, or refused. A save that an intermediary answers in the kernel's place with 408, 429, or a status from 500 is sent again ("Pauses between retries").

#### Scenario: Save turned away for now
- **WHEN** an intermediary answers a save with status 429 and an HTML page, twice, and then passes it on
- **THEN** the attempt controller sends the save again after each pause, exposes no failure, and reports the response as saved

#### Scenario: Connection drops
- **WHEN** the connection drops after the candidate answers the item on screen
- **THEN** the attempt controller reports the response as held, and as saved once the connection returns

#### Scenario: Two responses in order
- **WHEN** the candidate selects choice `A` and then choice `B` of the item on screen while offline, and the connection returns
- **THEN** the kernel receives the save of `A` before the save of `B`, and records `B`

#### Scenario: Answer changed on another device
- **WHEN** the acknowledgement of a save is lost, the candidate changes the answer on another device, and the attempt controller sends the save again
- **THEN** the kernel acknowledges it with the newer answer, which the attempt controller exposes in place of its own

#### Scenario: Portable custom interaction changed on another device
- **WHEN** the acknowledgement of a save of a portable custom interaction is lost, the candidate changes that interaction on another device, and the attempt controller sends the save again
- **THEN** the attempt controller retrieves the item, and exposes the newer answer together with the state it was given with

#### Scenario: Save sent again
- **WHEN** the kernel records a save but its acknowledgement is lost, and the attempt controller sends the save again
- **THEN** the second request carries the save identifier of the first, and the kernel applies the save once

### Requirement: Saves an intermediary refuses
A save that an intermediary answers in the kernel's place with a status other than 408, 429, or one from 500 SHALL stay held, unsent until the attempt reopens, and SHALL be exposed as a failure. The attempt controller SHALL send the saves after it, and SHALL refuse a move, submission, or end that would leave it unsaved.

#### Scenario: Save refused by an intermediary
- **WHEN** an intermediary answers the save of an uploaded file with status 413 and an HTML page, and the candidate then gives another response
- **THEN** the attempt controller exposes the failure, reports the file response as held, sends it no more while the attempt is open, and sends the next save

#### Scenario: Move past a response no longer sent
- **WHEN** an intermediary has refused the save of the item on screen's file response, and the host asks the attempt controller to move, to submit the item, or to end the attempt
- **THEN** the attempt controller refuses each with an error saying a response is no longer sent, sends nothing for it, and keeps the response held; once the candidate gives the response again and it is saved, the move is sent

### Requirement: Pauses between retries
The attempt controller SHALL send a request that opens the attempt, a save, a move, a submission, the end, a waiting request, or a retrieval of the item on screen that failed again after a pause drawn at random from above half a ceiling up to the ceiling, which is 1 second and doubles after each further failure up to 30 seconds, and SHALL start again from a ceiling of 1 second after a request succeeds.

#### Scenario: Six failures in a row
- **WHEN** the kernel fails six sends of a save in a row
- **THEN** the attempt controller waits above half of, and at most, 1, 2, 4, 8, 16, and 30 seconds before the second to seventh sends

#### Scenario: Success after a failure
- **WHEN** a save fails twice, then succeeds, and the next save fails once
- **THEN** the attempt controller sends the next save again after at most 1 second

#### Scenario: Players that failed together
- **WHEN** two players' saves fail at the same moment
- **THEN** each player draws its pause apart from the other's, so the two are sent again at the same moment only by chance

### Requirement: Time the answer says to wait
Where the answer to a failed request carries a `Retry-After` the page may read, the attempt controller SHALL wait that time first, at most 60 seconds, so that an answer is not held past its item's time, and then the pause of "Pauses between retries", so that players told the same time do not send again together.

#### Scenario: Time to wait given
- **WHEN** an intermediary answers a save with status 429 and `Retry-After: 5`
- **THEN** the attempt controller sends the save again more than 5.5 seconds later, and at most 6

#### Scenario: Time to wait the kernel gives
- **WHEN** the kernel answers a save with 503 `temporarily_unavailable` and `Retry-After: 10`
- **THEN** the attempt controller exposes that the kernel cannot take it for now, sends the save again more than 10.5 seconds later, and at most 11, and exposes it no more once the save is saved

### Requirement: Tenant suspended during an attempt
While the operator suspends the tenant, for which the kernel refuses every request with `tenant_suspended`, the attempt controller SHALL hold the responses given, SHALL send each request again as "Pauses between retries" states, and SHALL expose that the tenant is suspended, and no refusal.

#### Scenario: Answer given while the tenant is suspended
- **WHEN** the operator suspends the tenant while a candidate is in an attempt, the candidate answers, and the operator reinstates the tenant 5 minutes later, before the item's time is over
- **THEN** the attempt controller reports the response as held and the tenant as suspended, and the response as saved within a minute of the reinstatement

### Requirement: Pauses end when the connection returns
Once the connection was lost and one request is answered, or the host says that the device is online, the attempt controller SHALL end the pauses of the others.

#### Scenario: Connection back
- **WHEN** a save waits 4 seconds to be sent again and the waiting request is answered first
- **THEN** the attempt controller sends the save at once

### Requirement: Refused responses are reported
When the kernel refuses a held response, the attempt controller SHALL remove it from the device and SHALL expose the refusal and its reason.

#### Scenario: Held response arrives after the time limit
- **WHEN** a response held on the device is sent after the kernel ended the item's time limit
- **THEN** the attempt controller exposes that the response was not accepted because time had elapsed

#### Scenario: Refused response removed from the device
- **WHEN** the kernel refuses a held response and the candidate reopens the attempt on the same device
- **THEN** the attempt controller sends nothing for that response and exposes the response the kernel recorded

### Requirement: Responses leave the device when the attempt ends
The attempt controller SHALL remove every response held on the device for an attempt once it learns that the attempt is completed and those held in a form of an earlier version of the attempt controller when it first uses the device's storage; those in a form of a later version stay held, reported as unreadable. On opening a completed attempt, the attempt controller still sends the responses it held, so that the kernel's refusals show which it did not take.

#### Scenario: Attempt completed
- **WHEN** the attempt controller opens an attempt that is completed, or learns that another connection has ended it
- **THEN** the attempt controller removes every response held on the device for the attempt

#### Scenario: Held responses of a completed attempt
- **WHEN** the device holds a response for an attempt that is completed when the attempt controller opens it
- **THEN** the attempt controller sends the response and exposes the kernel's refusal of it

#### Scenario: Held response refused because the attempt ended
- **WHEN** the kernel refuses a held response because the attempt is not in progress
- **THEN** the attempt controller exposes the refusal, shows the attempt completed, and removes every response held on the device for it

#### Scenario: Response as the attempt ends
- **WHEN** a host gives the attempt controller a response for the last item shown, once the attempt controller has learned that the attempt is completed
- **THEN** the attempt controller sends it, exposes the kernel's refusal, and holds nothing on the device

#### Scenario: Responses in a form of an earlier version
- **WHEN** the device holds a response in a form of an earlier version of the attempt controller and the attempt controller first uses the device's storage
- **THEN** the attempt controller removes that response

#### Scenario: Responses in a form of a later version
- **WHEN** the device holds a response in a form of a later version of the attempt controller and the attempt controller first uses the device's storage
- **THEN** the attempt controller keeps that response on the device, sends nothing for it, and reports it as unreadable

### Requirement: Change overtaken by the end is told of
Of a response the kernel has neither acknowledged nor refused once the attempt controller learns that the attempt is completed, the attempt controller SHALL hold the save identifier, the item, and the response's identifier, without the response, until the kernel has answered it, so that the attempt opened again can tell the candidate that their last change was not saved.

#### Scenario: Page closed before the end was answered
- **WHEN** the attempt controller learns that the attempt has ended while the save of a response gets no answer, the page is closed, and the attempt is opened again
- **THEN** the device holds no response, and the attempt controller exposes the kernel's refusal of the save, with its item and a NULL value, and then holds nothing of it

### Requirement: Responses leave a browser the attempt has left
The attempt controller SHALL remove every response the device holds when its host says that the attempt continues in another browser (`specs/platform/candidate-interface` "Attempt continued in another browser"), from which they can no longer be sent.

#### Scenario: Responses of an attempt continued on another computer
- **WHEN** a candidate whose answer is held on a lab computer continues the attempt on a second computer, and the first computer's next request is refused
- **THEN** the first computer holds no response of the attempt

### Requirement: Resuming
On opening an attempt that is already open, the attempt controller SHALL expose the position and responses recorded by the kernel, with any responses still held on the device applied on top.

#### Scenario: Page reload
- **WHEN** a candidate reloads the page mid-attempt
- **THEN** the attempt controller exposes the same item with the saved response

#### Scenario: Held response over the kernel's
- **WHEN** the kernel recorded choice `A` for the item on screen, the device still holds choice `B` for it, and the attempt is opened again
- **THEN** the attempt controller exposes choice `B` as held and sends it to the kernel

### Requirement: Kernel authority
While the attempt is open, the attempt controller SHALL keep a waiting request for the attempt's state open, and SHALL adopt the kernel's state, position, item, and timers wherever they differ from its own.

#### Scenario: Section ended by the kernel
- **WHEN** the kernel reports that the current section has ended while the candidate was typing
- **THEN** the attempt controller moves to the position the kernel reports and exposes that the section ended

#### Scenario: Item closed while the candidate stays at it
- **WHEN** the time of the item on screen, in a part navigated in nonlinear mode, ends without the candidate's position changing
- **THEN** the attempt controller exposes the item closed

#### Scenario: Suspension by a client
- **WHEN** a client suspends the attempt
- **THEN** the attempt controller exposes the attempt as suspended without any action by the candidate

### Requirement: Timers between responses
Between responses from the kernel, the attempt controller SHALL count each active timer, and the time until the delivery's end where the kernel reports one, down by the device's clock, and SHALL set each to the remaining time of every response the kernel sends.

#### Scenario: Countdown corrected by the kernel
- **WHEN** the kernel reports 120 seconds remaining, 30 seconds pass with no response from the kernel, and the kernel's next response reports 95 seconds remaining
- **THEN** the attempt controller exposes 90 seconds remaining before that response and 95 seconds once it arrives

#### Scenario: Time until the delivery's end
- **WHEN** the kernel reports 1,200 seconds until the delivery's end and 60 seconds pass with no response from the kernel
- **THEN** the attempt controller exposes 1,140 seconds until the delivery's end

#### Scenario: Delivery without an end
- **WHEN** the kernel's responses carry no time until a delivery's end
- **THEN** the attempt controller exposes none

### Requirement: Asset URLs renewed before expiry
While an item is on screen, the attempt controller SHALL retrieve it again once half the time its asset URLs remain valid has passed, counted from the arrival of the item view, SHALL send a failed retrieval again as "Pauses between retries" states, and SHALL expose the new URLs.

#### Scenario: Item on screen until half its asset URLs' time has passed
- **WHEN** an item view states that its asset URLs remain valid for 3,600 seconds, and the item stays on screen for 1,800 seconds after the view arrived
- **THEN** the attempt controller retrieves the item again and exposes the new URLs

#### Scenario: Answers given meanwhile
- **WHEN** an item view states that its asset URLs remain valid for 3,600 seconds, and a response to the item is saved 1,000 seconds after the view arrived
- **THEN** the attempt controller retrieves the item again 1,800 seconds after the view arrived

#### Scenario: Device clock behind the kernel's
- **WHEN** the device's clock is 10 minutes behind the kernel's and an item view states that its asset URLs remain valid for 600 seconds
- **THEN** the attempt controller retrieves the item again 300 seconds after the view arrived

### Requirement: Files in memory
The attempt controller SHALL keep the bytes of a candidate file in memory for as long as the response that shows it is exposed or its upload is not settled, and SHALL retrieve them from the kernel when an item whose response refers to it is presented again.

#### Scenario: Item with a file retrieved again
- **WHEN** the attempt controller retrieves the item on screen again for new asset URLs, and its response holds a file the kernel has saved
- **THEN** the attempt controller exposes the response with the file's bytes, and does not retrieve the file

#### Scenario: File of an item left
- **WHEN** the candidate leaves an item whose response holds a file, and returns to it
- **THEN** the attempt controller retrieves the file once, and exposes the response with its bytes

### Requirement: Moves are sent until they are answered
The attempt controller SHALL send a move, a submission, and the end of the attempt again while they get no answer, as "Pauses between retries" states, so that each is carried out once, and SHALL send a response given meanwhile before them.

A move SHALL be made from the item exposed as it was asked for: where the attempt has gone on from that item meanwhile, the attempt controller SHALL expose where the attempt stands, and pass over no other item.

#### Scenario: Move overtaken by the end of an item's time
- **WHEN** the kernel has moved the candidate from `I1` to `I2` as the time of `I1` ran out, and the host asks for the next item while `I1` is still exposed
- **THEN** the attempt controller exposes `I2`, and moves the candidate from no item

#### Scenario: Move whose answer is lost
- **WHEN** the kernel moves the candidate from `I1` to `I2` and its answer is lost
- **THEN** the attempt controller sends the move again, and shows `I2`

#### Scenario: Answer given while a move waits
- **WHEN** a host asks for the next item while offline, the candidate changes the answer to the item on screen, and the connection returns
- **THEN** the attempt controller sends the answer, and then the move

#### Scenario: End whose answer is lost
- **WHEN** the kernel ends the attempt and its answer is lost
- **THEN** the attempt controller exposes the attempt as completed, with no failure

### Requirement: Moves and submissions sent again are recognised
A move or a submission sent again SHALL carry the identifier it was first sent with, by which the kernel knows it (`specs/kernel/candidate-session` "Repeated moves are made once" and "Repeated submissions are made once"). Where the kernel refuses a submission, as something else has changed the item, the attempt controller SHALL expose the refusal and the item as it stands.

#### Scenario: Submission that never arrived
- **WHEN** a submission does not reach the kernel, and another page changes the response before the attempt controller sends it again
- **THEN** the attempt controller rejects the submission, exposes the changed response, and submits it when the host asks again

### Requirement: Opening is sent until it is answered
The attempt controller SHALL send the requests that open an attempt again while they get no answer, as "Pauses between retries" states, until the host closes it, and SHALL reject the opening with the kernel's refusal.

#### Scenario: Opened without a connection
- **WHEN** a host opens an attempt while offline, and the connection returns
- **THEN** the attempt controller exposes the item on screen, with no failure

### Requirement: Taking a break
The attempt controller SHALL expose whether the candidate may take a break, the time of breaks left where it is limited, whether they are on one, and the operations that ask for a break, take that back, and return. It SHALL ask the kernel for a break once the kernel has answered every response it sends, and SHALL drop the item view, the highlights, and the notes from its state when the break starts. An answer to that item reported during the break it SHALL hold, and send on return.

#### Scenario: Answer held when the break is asked for
- **WHEN** a candidate types an answer and asks for a break before it is saved
- **THEN** the kernel receives the save before the request for the break, and the answer is there on return

#### Scenario: Answer reported as a break starts
- **WHEN** another page of the candidate starts a break while they type here, and the text typed last is reported once it has started
- **THEN** the answer with that text is on the item on return, and the kernel has it

#### Scenario: Break without a connection
- **WHEN** a candidate asks for a break while the kernel answers no request
- **THEN** the attempt controller exposes the break as asked for and not started, with the time running, and starts it once the kernel answers

#### Scenario: Break given up
- **WHEN** a candidate asks for a break while the kernel answers no request, and takes the request back before it does
- **THEN** no break starts once the kernel answers, and one that the kernel had started, its answer lost, ends as the attempt controller learns of it

#### Scenario: Suspended before the break starts
- **WHEN** a client suspends the attempt after a candidate has asked for a break and before it starts, and resumes it later
- **THEN** no break starts

### Requirement: Time after the device slept
When the host says that the device is online, or that its page is shown again, the attempt controller SHALL ask the kernel at once where the attempt stands: the clock by which it counts the time left may have stood still while the device slept.

#### Scenario: Device that slept
- **WHEN** a device sleeps for 100 seconds of the 120 that are left, its clock standing still, and its page is shown again
- **THEN** the attempt controller exposes 20 seconds as soon as the kernel answers, and not only at the end of the waiting request

### Requirement: Response the kernel lacks
The attempt controller SHALL expose whether the kernel lacks the response last given to some item, on screen or left: one it refused, or one no longer sent that the candidate can give no more, as its item has closed or the attempt has ended. Such a response SHALL NOT keep the attempt from ending, nor count as held.

#### Scenario: Response the kernel lacks
- **WHEN** the kernel refuses a response, the candidate moves on, and then gives the response again and it is saved
- **THEN** the attempt controller exposes that the kernel lacks a response until it is saved, and no longer

#### Scenario: Attempt that ends past a response no longer sent
- **WHEN** a proxy has refused the save of a file, and the attempt's time ends
- **THEN** the attempt controller exposes that no response is held, and that the kernel lacks one

#### Scenario: End past an item that has closed
- **WHEN** a proxy has refused the save of a file, the time of its section ends, and the candidate ends the attempt from the next section
- **THEN** the attempt controller ends the attempt

### Requirement: Response the device does not hold
The attempt controller SHALL expose whether the device's store failed to take a response that the kernel has not saved, which closing the page would lose.

#### Scenario: Response the device does not hold
- **WHEN** a candidate gives a response and the store refuses it
- **THEN** the attempt controller exposes so until the kernel has saved the response

### Requirement: Response given again
The attempt controller SHALL expose that a response is sent no more, as an intermediary refused it, until the candidate gives it again, and SHALL remove the one refused from the device once the kernel has saved the later one, which it would otherwise replace as the attempt opens again.

#### Scenario: Response given again after a proxy refused it
- **WHEN** a proxy refuses the save of a file, and the candidate gives the file again and it is saved
- **THEN** the device holds no response of the attempt, and the attempt controller exposes none as no longer sent

### Requirement: Highlights and notes held with the attempt
The attempt controller SHALL hold the candidate's highlights and notes on the device with the attempt, each with the item or the shared stimulus whose text it marks, at most 500 highlights to an attempt, so that they survive the page being closed, and SHALL send none of them to the kernel or anywhere else: they are no part of a response, and no one marks them.

#### Scenario: Highlights over a reload
- **WHEN** a candidate highlights "two moons" in the stimulus `passage-1`, writes the note "Check the year" on it, and reloads the page
- **THEN** the attempt controller exposes the highlight of "two moons" in `passage-1` with its note

#### Scenario: Highlight over the bound
- **WHEN** a candidate who holds 500 highlights in an attempt makes another
- **THEN** the attempt controller refuses it, keeps the 500, and exposes that an attempt holds at most 500

#### Scenario: Notes never sent
- **WHEN** a candidate writes the note "Check the year" and completes the attempt
- **THEN** no request the attempt controller made carries "Check the year"

### Requirement: Highlight the device does not hold
Where the device fails to hold a highlight or its note, or does not answer within 5 seconds, the attempt controller SHALL expose that failure, and SHALL keep the highlight and its note in its state.

#### Scenario: Highlight the device does not answer for
- **WHEN** a candidate highlights "two moons" and writes notes on it while the device's store of highlights answers nothing
- **THEN** the attempt controller exposes the highlight with its last note, and the failure once

### Requirement: Highlights and notes leave the device
The attempt controller SHALL hold the highlights and notes of one attempt at a time, removing those of every other attempt when it loads one, and SHALL remove them once it learns that the attempt is completed, as it removes the responses held, or learns from its host that the attempt continues in another browser (`specs/platform/candidate-interface` "Attempt continued in another browser").

#### Scenario: Highlights of an attempt that ended
- **WHEN** a candidate who highlighted a passage ends the attempt, or the attempt controller learns that another connection has ended it
- **THEN** the device holds no highlight and no note of the attempt

#### Scenario: Attempt continued on another computer
- **WHEN** a candidate who wrote a note on a lab computer continues the attempt on a second computer, and the first computer's next request is refused
- **THEN** the first computer holds no highlight and no note of the attempt

#### Scenario: Next candidate at the same computer
- **WHEN** a candidate's highlights are held on a computer whose attempt controller never learned the attempt's end, and another candidate's attempt is loaded on it
- **THEN** the computer holds no highlight and no note of the first attempt
