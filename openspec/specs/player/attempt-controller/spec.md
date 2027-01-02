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

### Requirement: One trip for a change
The attempt controller SHALL send a save and a move so that the browser can use the answer to an earlier preflight for the same address again, which the kernel lets it keep. The request then reaches the kernel in one round trip.

#### Scenario: Answer changed on a page of another origin
- **WHEN** a candidate answers a question in Chrome and changes the answer, on a page of another origin than the kernel's
- **THEN** the browser sends one preflight and two saves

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
While a client has the attempt suspended, the attempt controller SHALL send each change it holds or is given at once, whether an item is on screen or, as after a break, none is, since the kernel takes one given before (`specs/kernel/attempts` "Changes given before a suspension"). Once the kernel has refused one for that suspension, and in a break, it SHALL hold them all, and SHALL send what it holds at once as the attempt goes on.

#### Scenario: Answer given as a client suspends the attempt
- **WHEN** a client suspends the attempt, and the answer given just before is reported only then
- **THEN** the attempt controller sends it at once, and exposes it as saved and the attempt as suspended

#### Scenario: Answer given too long after a suspension
- **WHEN** the page learns of a client's suspension more than 90 seconds after it began, the answer given just before is reported only then, the page is closed, and the attempt is opened again and resumes
- **THEN** the answer is on the item, and the kernel has it

#### Scenario: Long suspension
- **WHEN** an answer reaches the kernel more than 90 seconds after a client suspended the attempt, the kernel refuses it, and the client resumes the attempt 10 minutes later
- **THEN** the attempt controller sends the answer again as it learns of the suspension at the latest, no more while that lasts, and at once as the attempt resumes

#### Scenario: Answer given as a client suspends the attempt in a break
- **WHEN** the answer given as a break started is reported during the break, which a client's suspension then ends, or only after the suspension
- **THEN** the attempt controller sends it once the client has suspended the attempt and not before, and it is on the item once the attempt resumes

#### Scenario: Move asked for as a client suspends the attempt
- **WHEN** the host asks for the next item while an answer is on its way, a client suspends the attempt before the kernel has either, and resumes it later
- **THEN** the kernel has the answer, the attempt controller rejects the move with the kernel's refusal, and exposes the same item with its answer as the attempt resumes

#### Scenario: Answer given in another window before a pause
- **WHEN** a page without a connection holds an answer, the candidate gives a later one in another window, a client suspends the attempt, and the connection of the first page returns
- **THEN** the later answer stays, and the attempt controller tells that the first gave way to it

### Requirement: Durable holding
The attempt controller SHALL store a response durably on the device, in the device's store, before reporting it as held, and held responses SHALL survive the page or application being closed and the device losing its power. Without storage on the device, the attempt controller SHALL refuse to open unless the host names a store, which holds responses for as long as it keeps them, as one in memory does for the life of the process.

#### Scenario: Runtime without storage on the device
- **WHEN** a host opens an attempt in a runtime without IndexedDB and names no store
- **THEN** the attempt controller refuses to open, and sends nothing

#### Scenario: Browser closed while offline
- **WHEN** a candidate answers the item on screen while offline, closes the browser, and reopens the attempt on the same device with a connection
- **THEN** the response is sent and reported as saved

#### Scenario: Power lost while offline
- **WHEN** a candidate answers the item on screen while offline, the attempt controller reports the response as held, and the device loses its power
- **THEN** the response is still on the device once it has power again

### Requirement: Response given as the page is left
The attempt controller SHALL hold on the device a response given as its page is left, though the page ends before the device's store has answered (`specs/player/rendering` "What is typed is given before it can be lost").

#### Scenario: Page that ends before its store answers
- **WHEN** a response is given and the page is gone before the store has taken it
- **THEN** the attempt, opened there again, sends the response

### Requirement: Store that fails
A store that fails, or does not answer within 5 seconds, SHALL NOT stop the sending of responses: the attempt controller exposes the failure and sends from memory. It SHALL NOT wait for a store that did not answer in time again until that store answers.

#### Scenario: Store that does not answer
- **WHEN** the device's store answers nothing while a candidate gives a response and ends the attempt
- **THEN** the kernel records the response and then the end, and the attempt controller exposes the store's failure

#### Scenario: Store slow to take a response
- **WHEN** the device's store has not answered the writing of a response within 1 second, and then does
- **THEN** the attempt controller exposes until then that the device does not hold the response, and then that it is held

#### Scenario: Store that answers late
- **WHEN** the store lists the responses it holds only after the attempt controller has opened the attempt without them, and the candidate has answered one of the two questions they are for again
- **THEN** the attempt controller sends the response to the other question, and neither sends the older response to the question answered again nor leaves it held once the later one is saved

#### Scenario: Store that cannot list its responses
- **WHEN** a host opens an attempt and the store fails to list the responses it holds
- **THEN** the attempt controller opens the attempt with no response held, exposes the store's failure, and sends the responses the candidate gives

### Requirement: Ordered delivery to the kernel
The attempt controller SHALL send the answers held in the order in which the candidate first gave them, each save again under its first save identifier until the kernel acknowledges or refuses it or the candidate gives a newer version of its answer. It SHALL expose whether the newest version of each is held, saved, or refused.

#### Scenario: Save turned away for now
- **WHEN** an intermediary answers a save with status 429 and an HTML page, twice, and then passes it on
- **THEN** the attempt controller sends the save again after each pause, exposes no failure, and reports the response as saved

#### Scenario: Connection drops
- **WHEN** the connection drops after the candidate answers the item on screen
- **THEN** the attempt controller reports the response as held, and as saved once the connection returns

#### Scenario: Several answers held as the page was closed
- **WHEN** a candidate answers six questions while offline, closes the browser, and opens the attempt on the same device with a connection
- **THEN** the kernel receives the six answers in the order in which they were given

#### Scenario: Page opened while another writes an answer
- **WHEN** the attempt is opened in a second page in the moment in which the first writes an answer to the device
- **THEN** both pages show the answer as saved, and the kernel has recorded it once

#### Scenario: Two questions answered while offline
- **WHEN** the device holds two versions of the answer to each of two items, and the connection returns
- **THEN** the kernel receives the later version of each, in one save for each

#### Scenario: Answer changed on another device
- **WHEN** the acknowledgement of a save is lost, the candidate changes the answer on another device, and the attempt controller sends the save again
- **THEN** the kernel acknowledges it with the newer answer, which the attempt controller exposes in place of its own

#### Scenario: Portable custom interaction changed on another device
- **WHEN** the acknowledgement of a save of a portable custom interaction is lost, the candidate changes that interaction on another device, and the attempt controller sends the save again
- **THEN** the attempt controller retrieves the item, and exposes the newer answer together with the state it was given with

#### Scenario: Save sent again
- **WHEN** the kernel records a save but its acknowledgement is lost, and the attempt controller sends the save again
- **THEN** the second request carries the save identifier of the first, and the kernel applies the save once

### Requirement: Newest version of an answer first
The attempt controller SHALL send the newest version of an answer first: those before it, hundreds after half an hour of typing without a connection, would keep it waiting while its time runs out. It SHALL hold the older ones, and send the next of them where the kernel, or an intermediary in its place, refuses the newest. It SHALL remove them unsent, whichever page of the device gave them, once the kernel has acknowledged a newer one, or refused it because its item takes no answer any more.

#### Scenario: Answer changed while offline
- **WHEN** the candidate selects choice `A` and then choice `B` of the item on screen while offline, and the connection returns
- **THEN** the kernel receives the save of `B` alone, and the device holds neither

#### Scenario: Connection back as the time ends
- **WHEN** a candidate types for 30 minutes without a connection, in 360 versions, and it returns 5 seconds before the item's time ends
- **THEN** the kernel records the last version, from one save

#### Scenario: Answer changed while its save is on its way
- **WHEN** the candidate changes an answer twice before the kernel answers its save
- **THEN** the attempt controller next sends the second change, and never the first

#### Scenario: Portable custom interaction answered while offline
- **WHEN** a portable custom interaction reports two responses while offline, each with its state, and the connection returns
- **THEN** the kernel receives the second response with the second state alone

#### Scenario: Answers of two pages of one device
- **WHEN** a candidate answers one question in two pages of one device while offline, both are closed, and the attempt is opened again with a connection
- **THEN** the attempt controller sends the version given last, in whichever page, and the device holds none

#### Scenario: Answer of a closed page before one saved
- **WHEN** a page is closed while it holds an answer given offline, the kernel saves a later answer to the same question from another page of the device, and the attempt is opened again
- **THEN** the attempt controller sends nothing, and the later answer stays recorded

#### Scenario: Answer of a closed page after one saved
- **WHEN** a page is closed while it holds an answer given offline, the kernel saves an earlier answer to the same question from another page of the device, and the attempt is opened again
- **THEN** the attempt controller sends the answer of the closed page, which takes the place of the other

#### Scenario: Newest version refused
- **WHEN** the device holds two versions of an answer, and the kernel refuses the second as more than it takes
- **THEN** the attempt controller sends the first, which the kernel records, and exposes the refusal of the second alone

#### Scenario: Change refused before a move
- **WHEN** a candidate answers while offline, asks for the next question, and changes the answer, the connection returns, and the kernel refuses the change
- **THEN** the attempt controller sends the answer before the change, and then the move

#### Scenario: Newest version refused by an intermediary
- **WHEN** the device holds two versions of an answer, and an intermediary answers the save of the second with status 413 and an HTML page
- **THEN** the attempt controller sends the first, which the kernel records, and keeps the second held

#### Scenario: Page closed while an answer is removed from the device
- **WHEN** the kernel has saved the last of three versions of an answer, and the page is closed before the device has removed them
- **THEN** the attempt opened again sends the last alone, under its first save identifier

#### Scenario: Time over before the connection returns
- **WHEN** the device holds three versions of an answer whose item's time has ended, and the connection returns
- **THEN** the attempt controller sends the last alone, exposes its refusal, and holds none

### Requirement: State without a response
The attempt controller SHALL take the state of a portable custom interaction without a response, and send it with the response given before it in the same page where the kernel has not acknowledged that, and alone otherwise. A state sent alone SHALL NOT be exposed as a response held, saved, or refused. A response that another page gave before it SHALL be sent first, and SHALL stay held until the kernel has answered it. One that the kernel refused before it SHALL stay exposed as refused.

#### Scenario: State without a response
- **WHEN** a host gives a portable custom interaction's state without a response, while the response given before it is not yet acknowledged
- **THEN** the kernel receives the state with that response; without one before it, it receives the state alone

#### Scenario: State with a file
- **WHEN** a host gives a file as a response, with the state of its interaction
- **THEN** the kernel receives both in one request

#### Scenario: State without a response is no response held
- **WHEN** a host gives a portable custom interaction's state without a response, and none was given before it
- **THEN** the attempt controller exposes no response as held or saved, before the kernel has acknowledged the state and after

#### Scenario: State without a response, refused
- **WHEN** the time of a question ends as its portable custom interaction gives the state it starts in, and the kernel refuses that state
- **THEN** the attempt controller exposes no response as refused

#### Scenario: Refused answer before a state without a response
- **WHEN** the device holds an answer of one page and a later state without a response of another, and the kernel refuses both, as the question has closed
- **THEN** the attempt controller exposes the refusal of the answer, and that alone

#### Scenario: State without a response gives way
- **WHEN** a device comes back online with a state that was given without a response, after the question was answered on another device
- **THEN** the attempt controller shows that answer, and tells of none that gave way

#### Scenario: Attempt left with a state without a response
- **WHEN** a host leaves an attempt that is over while the device holds a state given without a response
- **THEN** the attempt controller names no item for it, and the device holds nothing of it

#### Scenario: State without a response in a second page
- **WHEN** a candidate answers a portable custom interaction in one page of a device while offline, a second page then gives its state without a response, both are closed, and the attempt is opened again with a connection
- **THEN** the kernel receives the answer, then the state alone, and the device holds neither

#### Scenario: State without a response after the answer of a closed page
- **WHEN** a page is closed while it holds an answer given offline, the kernel saves a later state without a response from another page of the device, and the attempt is opened again
- **THEN** the attempt controller sends the answer

#### Scenario: State without a response after a refused one
- **WHEN** the kernel refuses a response to a portable custom interaction that breaks a constraint, and then saves a state given without a response
- **THEN** the attempt controller exposes the response as refused, with the constraint, until the candidate gives it again

#### Scenario: State without a response before the store answers
- **WHEN** the store lists the answer it holds to a portable custom interaction only once the kernel has saved the state that the interaction starts in
- **THEN** the attempt controller sends the answer

#### Scenario: State without a response that an intermediary refuses
- **WHEN** an intermediary refuses the state that a portable custom interaction starts in, which nobody has answered, and the candidate ends the attempt
- **THEN** the attempt controller has the kernel end it, and asks for no answer again

#### Scenario: State without a response after an answer that an intermediary refuses
- **WHEN** the attempt is opened again while the device holds an answer of one page and a later state without a response of another, and an intermediary refuses the answer and passes on the state
- **THEN** the answer stays held, and the attempt opened again sends it

### Requirement: Time that ends while a file is sent
The attempt controller SHALL show the item that the kernel moves the candidate to without waiting for a file that it sends or holds, and SHALL send none any more whose item takes no answer: what comes after it would wait for minutes, while the time of the next question runs. It SHALL then ask the kernel whether the file was recorded, and expose the refusal where it was not.

#### Scenario: Question whose time ends while its file is sent
- **WHEN** the time of a question ends while a file given to it is being sent
- **THEN** the attempt controller shows the next question at once, ends the upload, exposes the kernel's refusal of the file, and sends the answers to the next question

#### Scenario: Files that wait as the time ends
- **WHEN** the time of a question ends while two files given to it wait behind an answer being sent
- **THEN** the attempt controller shows the next question at once, sends neither file, and exposes the kernel's refusal of each

### Requirement: File given again
The attempt controller SHALL end the upload of a file once the candidate has given its response again, with another file or none, and SHALL go on at once with what was given after it: a file takes minutes over a slow connection, for which every later answer, a move, and the end would wait.

#### Scenario: Other question answered while a file is sent
- **WHEN** a candidate answers another question of the item while the upload of a file is under way
- **THEN** the upload goes on, and the kernel records the file and then the answer

#### Scenario: File taken back while it is sent
- **WHEN** a candidate takes back a file whose upload is under way
- **THEN** the attempt controller ends the upload, the kernel records that the response is empty, and the device holds nothing more

#### Scenario: Two files given without a connection
- **WHEN** a candidate gives two files in turn for one response while the connection is lost, and it returns
- **THEN** the attempt controller sends the second file alone

### Requirement: Characters the kernel refuses
Wherever a text holds U+0000 or half a surrogate pair, as one copied from another program may, the client of the kernel SHALL send U+FFFD, the replacement character, in its place: the kernel refuses a request that holds either (`specs/services/api-conventions` "Null characters"), and with it each later version of the same answer.

#### Scenario: Answer with characters the kernel refuses
- **WHEN** a candidate pastes text that holds half a surrogate pair and U+0000 into an extended text or a text entry, and types on
- **THEN** the kernel records both versions, with U+FFFD in place of each of the two

### Requirement: Answers of the kernel alone
The attempt controller SHALL take for the answer to a request only a whole success of the kernel's, or its problem document with a status below 500, and SHALL send a request again that gets anything else in its place, as from an intermediary, but for "Saves an intermediary refuses". While what comes is a success that is not the kernel's, as the page with which a captive portal asks for a sign-in, it SHALL expose that there is no connection.

#### Scenario: Save behind a captive portal
- **WHEN** an intermediary answers a save with status 200 and an HTML page, and later passes it on
- **THEN** the attempt controller reports the response as held and exposes no connection, then sends the save again, and reports the response as saved

#### Scenario: Move that an intermediary answers
- **WHEN** an intermediary answers a move, and later the end, with status 403 and an HTML page, once each
- **THEN** the attempt controller sends each again, and exposes the next item, and later the attempt completed

#### Scenario: Play that an intermediary answers
- **WHEN** an intermediary answers a play of a media interaction with status 403 and an HTML page, once
- **THEN** the attempt controller sends the play again, and the kernel counts it once

#### Scenario: Opening that an intermediary answers
- **WHEN** an intermediary answers the first request that opens an attempt with status 403, with an HTML page, or with the beginning of the kernel's answer
- **THEN** the attempt controller sends it again, and exposes the item on screen, with no failure

### Requirement: Saves an intermediary refuses
A save that an intermediary answers in the kernel's place with a status from 400 to 499, other than 408 and 429, SHALL stay held, unsent until the attempt reopens, and SHALL be exposed as a failure. The attempt controller SHALL send the saves after it, and SHALL refuse a move, submission, or end that would leave it unsaved.

#### Scenario: Save refused by an intermediary
- **WHEN** an intermediary answers the save of an uploaded file with status 413 and an HTML page, and the candidate then gives another response
- **THEN** the attempt controller exposes the failure, reports the file response as held, sends it no more while the attempt is open, and sends the next save

#### Scenario: Move past a response no longer sent
- **WHEN** an intermediary has refused the save of the item on screen's file response, and the host asks the attempt controller to move, to submit the item, or to end the attempt
- **THEN** the attempt controller refuses each with an error saying a response is no longer sent, sends nothing for it, exposes no loss of the connection, and keeps the response held; once the candidate gives the response again and it is saved, the move is sent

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

### Requirement: Item older than the state told of
Where a retrieval of the item brings an earlier state of the attempt than the kernel told of, the attempt controller SHALL retrieve it again after the pauses of "Pauses between retries", as after a failure. Where the kernel tells of a newer state meanwhile, the attempt controller SHALL end the pause and start again from a ceiling of 1 second.

#### Scenario: Kernel that went back to a backup
- **WHEN** the kernel has told of a state of the attempt, and answers six retrievals of the item in a row with an earlier one
- **THEN** the attempt controller waits above half of, and at most, 1, 2, 4, 8, 16, and 30 seconds before the second to seventh retrievals

#### Scenario: Newer state than the one waited for
- **WHEN** the attempt controller pauses after a sixth retrieval that brought an earlier state than the kernel told of, and the kernel tells of a newer state
- **THEN** the attempt controller retrieves the item at once, and waits at most 1 second before the next retrieval where that one brings an earlier state too

### Requirement: Slow network
The attempt controller SHALL give a request up only once nothing of its answer has arrived for 30 seconds: for a waiting request 10 seconds beyond its wait, and for an upload 30 seconds beyond the time its file takes at 100 kbit/s, which each of 100 candidates has of 10 Mbit/s they share. Given up earlier, a request that a slow network would have carried would be sent again from its start for as long as the network is slow.

#### Scenario: Answer over a slow network
- **WHEN** the answer to a request arrives over 80 seconds, some of it every 20 seconds
- **THEN** the request succeeds, and is sent once

#### Scenario: Upload over a shared network
- **WHEN** a candidate uploads a photo of 5 MB, and no answer arrives
- **THEN** the upload is given up after 430 seconds: the 400 the photo takes at 100 kbit/s, and 30 more

### Requirement: Time the answer says to wait
Where the answer to a failed request carries a `Retry-After` the page may read, the attempt controller SHALL wait that time first, at most 60 seconds, so that an answer is not held past its item's time, and then the pause of "Pauses between retries", so that players told the same time do not send again together.

#### Scenario: Time to wait given
- **WHEN** an intermediary answers a save with status 429 and `Retry-After: 5`
- **THEN** the attempt controller sends the save again more than 5.5 seconds later, and at most 6

#### Scenario: Time to wait the kernel gives
- **WHEN** the kernel answers a save with 503 `temporarily_unavailable` and `Retry-After: 10`
- **THEN** the attempt controller exposes that the kernel cannot take it for now, sends the save again more than 10.5 seconds later, and at most 11, and exposes it no more once the save is saved

### Requirement: Pauses before the time ends
While a time limit or the delivery's end is ahead, the attempt controller SHALL draw each pause, with the time of a `Retry-After`, from a ceiling of at most half the time left until the first of them, or 1 second, so that an answer still held as the connection returns is sent before the time ends.

#### Scenario: Connection back shortly before the time ends
- **WHEN** a candidate answers without a connection, which returns 12 seconds before the item's time ends, and the device says nothing of it
- **THEN** the attempt controller sends the answer before the time ends

### Requirement: Pauses after the time ran out
Once a time limit or the delivery's end has passed by the device's clock, and no response of the kernel has told of it, the attempt controller SHALL draw each pause from a ceiling of at most 16 seconds after the time of a `Retry-After`, since the kernel gives the time of an outage back from its end on.

#### Scenario: Outage across the end of the time
- **WHEN** the kernel is lost 31 seconds before the delivery's end, the candidate answers then, and the kernel is back 68 seconds later, with the end put off by as long
- **THEN** the attempt controller sends the answer at most 16 seconds after the kernel is back, and exposes the 15 seconds or more left then

### Requirement: Tenant suspended during an attempt
While the operator suspends the tenant, for which the kernel refuses every request with `tenant_suspended`, the attempt controller SHALL hold the responses given, SHALL send each request again as "Pauses between retries" states, and SHALL expose that the tenant is suspended, and no refusal.

#### Scenario: Answer given while the tenant is suspended
- **WHEN** the operator suspends the tenant while a candidate is in an attempt, the candidate answers, and the operator reinstates the tenant 5 minutes later, before the item's time is over
- **THEN** the attempt controller reports the response as held and the tenant as suspended, and the response as saved within a minute of the reinstatement

### Requirement: Pauses end when the connection returns
Once the connection was lost and one request is answered, or the host says that the device is online, the attempt controller SHALL end the pauses of the others, and SHALL give up and send again those on their way, which may hang on a connection that is gone, but for the transfer of a file. After a request for the state that failed or was given up, it SHALL send one that the kernel answers at once, as that alone tells that the connection is back.

#### Scenario: Connection back
- **WHEN** a save waits 4 seconds to be sent again and the waiting request is answered first
- **THEN** the attempt controller sends the save at once

#### Scenario: Connection back while nothing is sent
- **WHEN** the waiting request gets no answer, the connection returns, and nothing happens in the attempt
- **THEN** the attempt controller exposes the connection as the next request is answered, and not only at the end of its wait

#### Scenario: Item whose time ended without a connection
- **WHEN** an item's time ends while the connection is lost and an answer to it is held, and the first request answered once it returns reports the next item
- **THEN** the attempt controller sends the answer at once, and shows the next item

#### Scenario: Save that hangs as the connection returns
- **WHEN** a save is on its way as the connection is lost, gets no answer, and another request is answered
- **THEN** the attempt controller sends the save again at once, under its save identifier

#### Scenario: Waiting request from before the connection was lost
- **WHEN** a save gets no answer, is sent again, and is saved, while a waiting request from before is on its way
- **THEN** the attempt controller gives the waiting request up, and asks at once where the attempt stands

#### Scenario: File on its way as the page is shown again
- **WHEN** a file is on its way as the page is shown again
- **THEN** the attempt controller goes on sending it, and does not begin it anew

### Requirement: Refused responses are reported
When the kernel refuses a held response, the attempt controller SHALL remove it from the device and SHALL expose the refusal and its reason, unless the candidate has given the response again since.

#### Scenario: Held response arrives after the time limit
- **WHEN** a response held on the device is sent after the kernel ended the item's time limit
- **THEN** the attempt controller exposes that the response was not accepted because time had elapsed

#### Scenario: Response given again before it is refused
- **WHEN** the kernel refuses a response as more choices than its interaction takes, and the candidate has chosen fewer since
- **THEN** the attempt controller sends the later response, and exposes neither the refusal nor the constraint

#### Scenario: Refused response removed from the device
- **WHEN** the kernel refuses a held response and the candidate reopens the attempt on the same device
- **THEN** the attempt controller sends nothing for that response and exposes the response the kernel recorded

### Requirement: Responses leave the device when the attempt ends
The attempt controller SHALL remove every response held on the device for an attempt once it learns that the attempt is completed. Those held in a form of a later version of the attempt controller stay held, reported as unreadable, until then. On opening a completed attempt, the attempt controller still sends the responses it held, so that the kernel's refusals show which it did not take.

#### Scenario: Attempt completed
- **WHEN** the attempt controller opens an attempt that is completed, or learns that another connection has ended it
- **THEN** the attempt controller removes every response held on the device for the attempt

#### Scenario: Held responses of a completed attempt
- **WHEN** the device holds a response for an attempt that is completed when the attempt controller opens it
- **THEN** the attempt controller sends the response and exposes the kernel's refusal of it

#### Scenario: Held responses of a completed attempt without a session
- **WHEN** the device holds two versions of an answer for an attempt that is completed when the attempt controller opens it, and the kernel refuses the save because the candidate session has ended
- **THEN** the attempt controller exposes the failure and holds neither version

#### Scenario: Held response refused because the attempt ended
- **WHEN** the kernel refuses a held response because the attempt is not in progress
- **THEN** the attempt controller exposes the refusal, shows the attempt completed, and removes every response held on the device for it

#### Scenario: Response as the attempt ends
- **WHEN** a host gives the attempt controller a response for the last item shown, once the attempt controller has learned that the attempt is completed
- **THEN** the attempt controller sends it, exposes the kernel's refusal, and holds nothing on the device

#### Scenario: Responses in a form of a later version
- **WHEN** the device holds a response in a form of a later version of the attempt controller and the attempt controller first uses the device's storage
- **THEN** the attempt controller keeps that response on the device, sends nothing for it, and reports it as unreadable

#### Scenario: Attempt that the host knows to be completed
- **WHEN** the kernel refuses the candidate session token of a completed attempt whose last response the device holds, or refuses that response as the attempt is completed, and the host has the device leave the attempt
- **THEN** the attempt controller gives the item of that response, and removes every response held on the device for the attempt

### Requirement: Change overtaken by the end is told of
Of a response the kernel has neither acknowledged nor refused once the attempt controller learns that the attempt is completed, the attempt controller SHALL hold the identifier of its newest save, the item, and the response's identifier, without the response, until the kernel has answered it, so that the attempt opened again can tell the candidate that their last change was not saved.

#### Scenario: Page closed before the end was answered
- **WHEN** the attempt controller learns that the attempt has ended while the save of a response gets no answer, the page is closed, and the attempt is opened again
- **THEN** the device holds no response, and the attempt controller exposes the kernel's refusal of the save, with its item and no value, and then holds nothing of it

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
- **WHEN** the kernel recorded choice `A` for the item on screen, the device still holds choice `B`, given after it, and the attempt is opened again
- **THEN** the attempt controller exposes choice `B` as held and sends it to the kernel

### Requirement: Answer overtaken elsewhere
A response that the device has held for more than 10 seconds, or since an earlier page, SHALL NOT take the place of one given elsewhere since, on another device or in another page. The attempt controller SHALL drop it, expose the one the kernel has recorded, and expose the one dropped among the refusals, without a problem. Of two given on one device, the one given last SHALL be recorded. A response that the candidate gives after that SHALL take the place of either.

#### Scenario: Back at the first computer
- **WHEN** the first computer loses its connection and holds two versions of an answer, the candidate goes on at a second, where the kernel records another answer to the same question, and the attempt is opened again on the first
- **THEN** the attempt controller sends neither version, exposes the answer of the second computer, and exposes the later version among the refusals, without a problem

#### Scenario: Back at the first computer, at another question
- **WHEN** a candidate answers a question on the second computer that the first still holds an answer to, goes on to the next, and opens the attempt again on the first
- **THEN** the attempt controller drops the answer held to the question before, and exposes it among the refusals

#### Scenario: Question left unanswered on the second computer
- **WHEN** a candidate answers one part of a question on the first computer without a connection, answers only another part on the second, and opens the attempt again on the first
- **THEN** the kernel records the answer held, and keeps the other

#### Scenario: Page left open without a connection
- **WHEN** a page is left open without a connection for 11 seconds after an answer, the kernel records another answer to the same question from a second device meanwhile, the candidate changes the answer in the page, and its connection returns
- **THEN** the attempt controller drops both versions of the page, and exposes the answer of the second device

#### Scenario: Answer given just now
- **WHEN** a candidate answers a question in a page that knows nothing of an answer another device has given to it
- **THEN** the kernel records the answer of the page, which was given last

#### Scenario: Answer given just now after a state without a response
- **WHEN** a page has held the state of a portable custom interaction, given without a response, for more than 10 seconds or since an earlier page, another device has answered the interaction since, and the candidate answers it in the page
- **THEN** the kernel records the answer of the page, which was given last

#### Scenario: Acknowledgement lost before a later answer
- **WHEN** the kernel records an answer whose acknowledgement is lost, and the candidate gives another in the same page that waits for the connection for 11 seconds, or until the attempt is opened again
- **THEN** the kernel records the later answer too

#### Scenario: Earlier answer sent by another page
- **WHEN** the device takes an answer given without a connection but not the one after it, another page of the device sends the first, and the attempt is opened again in the page that has the second
- **THEN** the kernel records the second too

#### Scenario: Hesitation between two answers
- **WHEN** the first computer holds choice `B` and then `C` of one question, both given without a connection, and the candidate selects `B` on a second
- **THEN** the attempt controller drops both, and `B` stays recorded

#### Scenario: Same answer on both devices
- **WHEN** the first computer holds the answer that the kernel has recorded from a second
- **THEN** the attempt controller exposes no refusal

#### Scenario: File of the same name on both devices
- **WHEN** the first computer holds a file that it could not send, and the kernel has recorded one of the same name and media type from a second
- **THEN** the attempt controller drops the file held, and exposes that among the refusals

#### Scenario: Portable custom interaction answered on both devices
- **WHEN** the first computer holds the response and the state of a portable custom interaction, and the kernel has recorded others from a second
- **THEN** the attempt controller exposes the response of the second computer together with its state

#### Scenario: Answers of two open pages of one device
- **WHEN** a candidate answers one question in two open pages of one device without a connection, one after the other, and it returns after 12 seconds, to either page first
- **THEN** the kernel has the answer given last once both pages are connected

#### Scenario: Another response of the item changed on another device
- **WHEN** another device answers one part of the question on screen, and the candidate answers another part in the page
- **THEN** the attempt controller exposes both answers once the kernel has recorded the second

### Requirement: Kernel authority
While the attempt is open, the attempt controller SHALL keep a waiting request for the attempt's state open, whatever else it sends or holds, and SHALL adopt the kernel's state, position, item, and timers wherever they differ from its own. While the candidate has no item to work on, as while the attempt is suspended or awaits a test part or a stage, that request SHALL wait 20 seconds rather than 55, since no other would find out that it is lost.

#### Scenario: Section ended by the kernel
- **WHEN** the kernel reports that the current section has ended while the candidate was typing
- **THEN** the attempt controller moves to the position the kernel reports and exposes that the section ended

#### Scenario: Item closed while the candidate stays at it
- **WHEN** the time of the item on screen, in a part navigated in nonlinear mode, ends without the candidate's position changing
- **THEN** the attempt controller exposes the item closed

#### Scenario: Time that ends while an answer hangs
- **WHEN** the time of an item ends while the save of an answer to it is on its way and gets no answer
- **THEN** the attempt controller exposes the next item at once

#### Scenario: Break that ends while an answer waits for it
- **WHEN** the kernel moves the candidate on as their break starts, an answer given before waits for the end of the break, and the break reaches its limit
- **THEN** the attempt controller exposes the next item and the break as over, and sends the answer

#### Scenario: Suspension by a client
- **WHEN** a client suspends the attempt
- **THEN** the attempt controller exposes the attempt as suspended without any action by the candidate

#### Scenario: Attempt put back while its page is open
- **WHEN** a candidate has answered the second question, and the kernel goes back to a backup made at the first, the version of the attempt moved on
- **THEN** the attempt controller exposes the first question, and after the next move the second, without the answer

#### Scenario: End of a suspension that is lost on its way
- **WHEN** a client suspends the attempt and resumes it, and the waiting request sent in between gets no answer
- **THEN** the attempt controller exposes the attempt as in progress at most 32 seconds after the client resumed it

### Requirement: Timers between responses
The attempt controller SHALL count each active timer that runs, and the time until the delivery's end, down by the device's clock from what a response of the kernel reports. A later response under the same version of the attempt SHALL only lower a timer: one that reports more took longer to arrive, and granted time raises the version.

#### Scenario: Countdown corrected by the kernel
- **WHEN** the kernel reports 120 seconds remaining, 30 seconds pass with no response from the kernel, and the kernel's next response reports 85 seconds remaining
- **THEN** the attempt controller exposes 90 seconds remaining before that response and 85 seconds once it arrives

#### Scenario: Answer that took long to arrive
- **WHEN** the kernel reports 50 seconds remaining, the acknowledgement of a save given at once takes 8 seconds to arrive, and a client then grants 600 seconds
- **THEN** the attempt controller exposes 42 seconds remaining as the acknowledgement arrives, and the time granted once the kernel reports it

#### Scenario: Time while a stage is awaited
- **WHEN** 120 seconds are left in a section, and the CAT engine takes a minute to choose the next question
- **THEN** the attempt controller exposes 120 seconds until the question arrives, and counts them down from then on

#### Scenario: Time until the delivery's end
- **WHEN** the kernel reports 1,200 seconds until the delivery's end and 60 seconds pass with no response from the kernel
- **THEN** the attempt controller exposes 1,140 seconds until the delivery's end

#### Scenario: Delivery without an end
- **WHEN** the kernel's responses carry no time until a delivery's end
- **THEN** the attempt controller exposes none

### Requirement: Delivery's end put off between responses
The time until the delivery's end, which no version of the attempt tells of, and that until a test part opens SHALL go up only where a response reports more than the attempt controller counts, and that by over a second more than the response can have been on its way: the time since its request was sent, without the wait of a waiting request that elapsed, and at most 30 seconds where a change ended the wait.

#### Scenario: Delivery put off
- **WHEN** the kernel reports 1,200 seconds until the delivery's end, 10 seconds pass, a response reports 1,199, and the next, once a client has put the end off by 5 minutes, 1,490
- **THEN** the attempt controller exposes 1,190 seconds until the end with the first response, and 1,490 with the second

#### Scenario: Outage of 24 seconds
- **WHEN** the kernel is lost 35 seconds before the delivery's end, and is back 24 seconds later, with the end put off by as long
- **THEN** the attempt controller exposes the time that the kernel has left once a request is answered, and not 24 seconds less

#### Scenario: End put off while the candidate reads
- **WHEN** nothing but waiting requests is sent, and the delivery's end is put off by 24 seconds during one of them
- **THEN** the attempt controller exposes the time that the kernel has left once the wait elapses

### Requirement: Whether the delivery's end comes first
Beside the time until the delivery's end the attempt controller SHALL expose whether that end comes first (`specs/kernel/candidate-session` "Delivery's end that comes first"), as the kernel's last response has it.

#### Scenario: Time limits that end the attempt before the delivery's end
- **WHEN** the kernel reports 36,000 seconds until the delivery's end, first that it does not come first, and in the next response that it does
- **THEN** the attempt controller exposes both as they arrive

### Requirement: Asset URLs renewed before expiry
While an item is on screen, the attempt controller SHALL retrieve it again once half the time its asset URLs remain valid has passed, counted from the arrival of the item view, or as the attempt goes on where it is suspended then. It SHALL send a failed retrieval again as "Pauses between retries" states, and SHALL expose the new URLs.

#### Scenario: Item on screen until half its asset URLs' time has passed
- **WHEN** an item view states that its asset URLs remain valid for 3,600 seconds, and the item stays on screen for 1,800 seconds after the view arrived
- **THEN** the attempt controller retrieves the item again and exposes the new URLs

#### Scenario: Answers given meanwhile
- **WHEN** an item view states that its asset URLs remain valid for 3,600 seconds, and a response to the item is saved 1,000 seconds after the view arrived
- **THEN** the attempt controller retrieves the item again 1,800 seconds after the view arrived

#### Scenario: Suspended as the asset URLs are to be renewed
- **WHEN** a client suspends the attempt for an hour, in which half the time that the item's asset URLs remain valid passes
- **THEN** the attempt controller retrieves the item again as the attempt resumes, and does not ask for it before

#### Scenario: Device clock behind the kernel's
- **WHEN** the device's clock is 10 minutes behind the kernel's and an item view states that its asset URLs remain valid for 600 seconds
- **THEN** the attempt controller retrieves the item again 300 seconds after the view arrived

### Requirement: Files in memory
The attempt controller SHALL keep the bytes of a file it is given for as long as the response that holds them is exposed or its upload is not settled.

#### Scenario: Item with a file retrieved again
- **WHEN** the attempt controller retrieves the item on screen again for new asset URLs, and its response holds a file the kernel has saved
- **THEN** the attempt controller exposes the response with the file's bytes, and does not retrieve the file

### Requirement: Files the kernel holds
The attempt controller SHALL give a host that asks for it any file that a response of the attempt names, during the attempt and in its review. It SHALL retrieve each from the kernel once, again only where it was refused and the host asks again, and none that no host asks for, such as an upload of which the name alone is shown.

#### Scenario: File of an item left
- **WHEN** the candidate leaves an item whose response holds a file, returns to it twice, and the host asks for the file each time
- **THEN** the attempt controller retrieves the file once, and gives the host its bytes each time

#### Scenario: Files that nobody asks for
- **WHEN** an attempt whose response holds a file is opened again, and the host does not ask for the file
- **THEN** the attempt controller exposes the response with the file's identifier, and does not retrieve the file

#### Scenario: File the kernel refuses
- **WHEN** the kernel refuses a file, and the host asks for it again
- **THEN** the attempt controller tells the host of the refusal, and then asks the kernel again

### Requirement: Moves are sent until they are answered
The attempt controller SHALL send a move, a submission, and the end of the attempt again while they get no answer, as "Pauses between retries" states, so that each is carried out once, and SHALL send a response given meanwhile before them. It SHALL tell whether a submission had the response that stands.

A move SHALL be made from the item exposed as it was asked for: where the attempt has gone on meanwhile, the attempt controller SHALL expose where it stands, and pass over no other item.

#### Scenario: Move overtaken by the end of an item's time
- **WHEN** the kernel has moved the candidate from `I1` to `I2` as the time of `I1` ran out, and the host asks for the next item while `I1` is still exposed
- **THEN** the attempt controller exposes `I2`, and moves the candidate from no item

#### Scenario: Move whose answer is lost
- **WHEN** the kernel moves the candidate from `I1` to `I2` and its answer is lost
- **THEN** the attempt controller sends the move again, and shows `I2`

#### Scenario: Answer given while a move waits
- **WHEN** a host asks for the next item while offline, the candidate changes the answer to the item on screen, and the connection returns
- **THEN** the attempt controller sends the answer, and then the move

#### Scenario: Response given during a submission
- **WHEN** a candidate changes the answer after the submission of the item has left, and before the kernel answers it
- **THEN** the attempt controller saves the new answer, and tells that the submission had an earlier one

#### Scenario: Submission that a pause follows
- **WHEN** the kernel submits the item on screen, and a client suspends the attempt before the attempt controller has retrieved the item again
- **THEN** the attempt controller tells the host of the submission once the attempt goes on, with the item as it then stands

#### Scenario: End whose answer is lost
- **WHEN** the kernel ends the attempt and its answer is lost
- **THEN** the attempt controller exposes the attempt as completed, with no failure

### Requirement: End that a pause came before
Where a client suspends the attempt before the kernel has the end that the host asked for, or a move that ends the test, the attempt controller SHALL end the attempt as it goes on.

#### Scenario: End asked for as a client suspends the attempt
- **WHEN** the host ends the attempt, a client has suspended it before the kernel has the end, and resumes it later
- **THEN** the attempt controller ends the attempt as it goes on, and rejects nothing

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
- **WHEN** a candidate asks for a break and takes that back before an answer comes, once or twice
- **THEN** no break starts once the kernel answers, one that it had started already ends as the attempt controller learns of it, and the item stays exposed throughout

#### Scenario: Answer acknowledged once a break has started
- **WHEN** the acknowledgement of an answer is lost, a break starts by another page, and the kernel acknowledges the answer sent again before the attempt controller has learnt of the break otherwise
- **THEN** the attempt controller exposes the break, the answer as saved, and no item

#### Scenario: Answer to the break that comes after the return
- **WHEN** the answer to the request for a break arrives after the candidate has asked to return from it
- **THEN** the attempt controller exposes the break as over, and sends the answers given since

#### Scenario: Suspended before the break starts
- **WHEN** a client suspends the attempt after a candidate has asked for a break and before it starts, and resumes it later
- **THEN** no break starts

### Requirement: Time after the device slept
When the host says that the device is online, or that its page is shown again, the attempt controller SHALL ask the kernel at once where the attempt stands: the clock by which it counts the time left may have stood still while the device slept.

#### Scenario: Device that slept
- **WHEN** a device sleeps for 100 seconds of the 120 that are left, its clock standing still, and its page is shown again
- **THEN** the attempt controller exposes 20 seconds as soon as the kernel answers, and not only at the end of the waiting request

### Requirement: Response the kernel lacks
The attempt controller SHALL expose whether the kernel lacks the response last given to some item, on screen or left: one it refused, or one no longer sent that the candidate can give no more, as its item has closed or the attempt has ended. It SHALL expose which of these items still take a response. Such a response SHALL NOT keep the attempt from ending, nor count as held.

#### Scenario: Response the kernel lacks
- **WHEN** the kernel refuses a response, the candidate moves on, and then gives the response again and it is saved
- **THEN** the attempt controller exposes that the kernel lacks a response, and the item as one that takes it again, until it is saved, and no longer

#### Scenario: Response that cannot be given again
- **WHEN** the kernel refuses a response because its item has closed, or the attempt awaits a test part or a stage, or the candidate leaves for good the item of a refused one
- **THEN** the attempt controller exposes that the kernel lacks a response, and no item that takes it again

#### Scenario: Attempt that ends past a response no longer sent
- **WHEN** a proxy has refused the save of a file, and the attempt's time ends
- **THEN** the attempt controller exposes that no response is held, and that the kernel lacks one

#### Scenario: End past an item that has closed
- **WHEN** a proxy has refused the save of a file, the time of its section ends, and the candidate ends the attempt from the next section
- **THEN** the attempt controller ends the attempt

#### Scenario: Move past an item that closed on screen
- **WHEN** a proxy has refused the save of a file, the time of its section ends in a nonlinear test part, and the candidate asks for the next item
- **THEN** the attempt controller moves the candidate on, and exposes that the kernel lacks a response

### Requirement: Response the device does not hold
The attempt controller SHALL expose whether the device's store failed to take a response that the kernel has not saved, which closing the page would lose.

#### Scenario: Response the device does not hold
- **WHEN** a candidate gives a response and the store refuses it
- **THEN** the attempt controller exposes so until the kernel has saved the response

### Requirement: New candidate session token
An attempt controller that is opened after another one of the same page and attempt, as with a new candidate session token, SHALL take up the responses that the device's store did not take from that one, with those that the store holds.

#### Scenario: New candidate session token on a device that is full
- **WHEN** the kernel refuses the candidate session token of a response that the store refuses too, and the attempt is opened again with a new one after the controller before
- **THEN** the kernel records the response, and the attempt controller exposes until then that the device does not hold it

### Requirement: Response given again
The attempt controller SHALL expose the items with a response that is sent no more, as an intermediary refused it, until the candidate gives it again, and SHALL remove the one refused from the device once the kernel has saved the later one, which it would otherwise replace as the attempt opens again.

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
