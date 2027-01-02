# kernel/candidate-session Specification

## Purpose

Defines what a candidate is shown and may do during an attempt. What a candidate may see of a completed attempt is in `specs/kernel/review`.

## Requirements

### Requirement: Candidate view
During an attempt, the kernel SHALL return to a candidate the `candidate` view of each item, as `specs/qti/content-inspection` "Views by role" and "Content the candidate view omits" define it, with the content of the candidate's session. Feedback SHALL be included only as "Feedback during an attempt" and `specs/kernel/review` "Review bounded by the test" allow.

#### Scenario: Choice item in progress
- **WHEN** a candidate retrieves a choice item during an attempt
- **THEN** the returned content contains the prompt and choices and neither the correct response nor the response processing

#### Scenario: Templated item
- **WHEN** a candidate retrieves an item whose body prints template variables
- **THEN** the returned content contains the values computed for this attempt and not the template processing rules

### Requirement: Item view format
The kernel SHALL return an item to a candidate as a JSON document with the members every response to a candidate carries ("Following the attempt"), the identifiers of the attempt and the item reference, the item's markup as QTI XML, its shared stimuli, the rubric blocks that apply at its position, their outcomes printed, the item session's revision, the recorded responses, the available moves, the asset URL validity of "Asset URL lifetime", and the further members of "Further item view members".

#### Scenario: Retrieving an item
- **WHEN** a candidate retrieves the current item
- **THEN** the response is JSON containing the markup, the revision, the responses recorded so far, the available moves, and how many seconds the asset URLs remain valid

#### Scenario: Item with a shared stimulus in a section with a rubric
- **WHEN** a candidate retrieves an item that references a stimulus, in a section with a rubric block for candidates that prints an outcome of the test
- **THEN** the response carries the stimulus and the rubric block, in which the outcome is printed

#### Scenario: Rubric blocks of a section document
- **WHEN** a candidate retrieves an item held in a section document that a test's section references, the test's section and the section document each having a rubric block for candidates, the latter showing an image by a path relative to the section document
- **THEN** the response carries both rubric blocks, the test's first, and the image's asset URL loads it

### Requirement: Titles kept from the candidate
No response to a candidate SHALL hold the title of an item that asks a question, that of a stimulus, or a label or a name that an authoring tool wrote into either (`specs/qti/content-inspection` "Titles and labels the candidate view omits"): authors and their tools write them for themselves, and one may tell the answer.

#### Scenario: Titles that tell the answer
- **WHEN** a candidate retrieves, submits, and reviews an item titled "Answer: Phobos" with a time limit of its own, whose reference to a passage and whose passage are titled "Text on Phobos"
- **THEN** no response to the candidate holds either title

#### Scenario: Labels that tell the answer
- **WHEN** a candidate retrieves and reviews an item whose right choice, and a paragraph of whose passage, an authoring tool labelled "The key"
- **THEN** no response to the candidate holds the label

### Requirement: Further item view members
The item view SHALL also carry: the catalog cards of `specs/kernel/accommodations` "Supports reach the candidate"; for each portable custom interaction, what "Portable custom interactions" lists; whether a comment is allowed and the comment saved ("Candidate comments"); the feedback visible now ("Feedback during an attempt"); the numbers of "Number of a question"; and that an end waits for the answers ("End that waits for every answer").

#### Scenario: Item with a comment and catalog cards
- **WHEN** a candidate whose PNP document activates `sign-language` at initialisation retrieves an item with `sign-language` cards on which comments are allowed and a comment `Check units` was saved
- **THEN** the item view carries the item's `sign-language` cards, states that comments are allowed, and carries `Check units`

### Requirement: Item view session members
The item view SHALL carry whether the item's session control sets `validate-responses`, the submission mode of the item's test part, so that a player submits nothing where a submission is refused ("Submitting an item"), whether a submission shows something (`specs/qti/test-processing`), how many more count where one does and `max-attempts` limits them, and the state ("Item session state"). It SHALL carry no member but these and those "Item view format" and "Further item view members" list.

#### Scenario: Item that validates responses
- **WHEN** a candidate retrieves an item of a test part whose `qti-item-session-control` sets `validate-responses` to true
- **THEN** the item view states that responses are validated

#### Scenario: Submissions left
- **WHEN** a candidate submits an item with feedback, whose `max-attempts` is 2 and whose `show-feedback` is true, twice
- **THEN** its item view states 2 submissions left before the first, 1 after it, and 0 after the second

#### Scenario: Submission that would show nothing
- **WHEN** a candidate submits an item with feedback, whose `max-attempts` is 2 and for which no `show-feedback` is declared, once
- **THEN** its item view stated before that a submission shows something and that 2 are left, and states now that one shows nothing, and no number

#### Scenario: Item of a part that submits simultaneously
- **WHEN** a candidate retrieves an item of a test part whose `submission-mode` is `simultaneous`
- **THEN** the item view states the submission mode `simultaneous`, and that a submission shows nothing

### Requirement: Item session state
The item view SHALL state the item session's state: `interacting` while it accepts responses, and `closed` once they are final.

#### Scenario: Closed item retrieved
- **WHEN** a candidate retrieves again an item whose last attempt the kernel ended, in a nonlinear test part
- **THEN** the item view states that the item session is `closed`

### Requirement: Following the attempt
Every JSON response to a candidate SHALL carry the attempt's identifier, state, version, position, reason for the last change of position, remaining times, and whether the item at the position awaits an adaptive section's next stage. The kernel SHALL answer a request for the attempt's state at once unless it asks to wait and states the version it last saw; such a request SHALL return once the version differs from that one or the requested wait elapses.

#### Scenario: Suspension while a request waits
- **WHEN** a client suspends an attempt while the candidate's waiting request is open
- **THEN** the request returns at that moment, reporting the attempt as suspended

#### Scenario: Section ended by time
- **WHEN** a section's time limit elapses while the candidate's waiting request is open
- **THEN** the request returns the new position with the reason that the section's time ended

#### Scenario: Time granted
- **WHEN** a client grants 10 minutes while the candidate's waiting request is open
- **THEN** the request returns the increased remaining time

#### Scenario: State carried by a save
- **WHEN** a candidate saves a response
- **THEN** the response carries the attempt's state, version, position, reason for the last change of position, and remaining times

#### Scenario: Attempt and stage named by every response
- **WHEN** a candidate retrieves the item, saves a response, reads the attempt's state, submits the item, and moves on, outside an adaptive section
- **THEN** each response carries the attempt's identifier and states that the item at the position awaits no stage

#### Scenario: State changed before the wait
- **WHEN** a candidate asks to wait, stating version 3, for an attempt that a client's suspension has since brought to version 4
- **THEN** the request returns at once, reporting the attempt as suspended at version 4

#### Scenario: Request without a wait
- **WHEN** a candidate requests the state of an attempt at version 4, asking for no wait and stating no version
- **THEN** the request returns at once, reporting version 4

#### Scenario: Section ended where the candidate stays
- **WHEN** the maximum time of a section of a nonlinear test part elapses while the candidate is at an item of it and their waiting request is open
- **THEN** the request returns with the next version and the same position and reason, and the item view states the item session `closed`

### Requirement: Reason after a wait for a stage
The arrival of an adaptive section's stage SHALL leave the reason for the last change of position that of the start or the move that asked for the stage. Where the CAT engine ends the section, the reason SHALL be `section_ended`, and where the section is cut short ("Engine that does not recover" in `specs/kernel/adaptive-delivery`), `section_cut_short`, whether the attempt goes on or is completed, and also where it is suspended meanwhile.

#### Scenario: Reason after a stage arrives
- **WHEN** a candidate moves on from the last item of a stage, and the next stage arrives
- **THEN** the response carries the position of the stage's first item with the reason that the candidate moved

#### Scenario: Section ended during a suspension
- **WHEN** a candidate moves on from the last item of an adaptive section, a client suspends the attempt, the CAT engine ends the section, and the client resumes the attempt
- **THEN** the attempt goes on to what follows the section with the reason `section_ended`

#### Scenario: Last section of a test ended by its engine, or cut short
- **WHEN** a candidate awaits a stage of the last section of a test, and the CAT engine ends the section, or fails for the whole retry period
- **THEN** the attempt is completed with the reason `section_ended` or `section_cut_short`

### Requirement: Attempt version
The kernel SHALL increment an attempt's version with every change that ends a wait: a change of the state, of the position, or of the availability of the next item, the end of a timed unit, and a change of a time limit other than by the passage of time.

#### Scenario: Version after granted time
- **WHEN** a client grants 10 minutes to an attempt at version 5
- **THEN** the attempt is at version 6

#### Scenario: Version after a move
- **WHEN** a candidate moves from the first item to the second of an attempt at version 2
- **THEN** the attempt is at version 3

#### Scenario: Version after a stage arrives
- **WHEN** a candidate has submitted the last item of a stage of an adaptive section at version 7, and the CAT engine's next stage arrives
- **THEN** the attempt is at version 8, and the candidate's waiting request stating version 7 returns with the next item available

### Requirement: Longest wait
The kernel SHALL refuse a candidate's request to wait longer than 55 seconds, 5 seconds less than the 60 seconds after which a proxy closes a connection that carries nothing, by default, in nginx (`proxy_read_timeout`, documentation of `ngx_http_proxy_module`) and in an AWS Application Load Balancer ("Connection idle timeout" in "Edit attributes for your Application Load Balancer").

#### Scenario: Wait longer than allowed
- **WHEN** a candidate requests the attempt's state with a wait of 56 seconds
- **THEN** the kernel refuses the request

### Requirement: Stable presentation
Whatever the kernel has presented to a candidate SHALL be presented identically every time it is retrieved during the attempt: once determined, the items of a section, their order, the order of choices, and template values never change.

#### Scenario: Reloading a shuffled item
- **WHEN** a candidate retrieves the same shuffled item twice
- **THEN** the choices appear in the same order both times

### Requirement: Asset access for candidates
A view of an item SHALL refer to each asset by an expiring URL that a browser can load without credentials from a page on any origin, and that keeps the fragment of the reference it stands for. The URL SHALL open that asset, for the attempt's delivery, and nothing else but "Files that an asset loads". Since a file's name may tell an answer, the URL SHALL hold it only where a browser saves the file under it or resolves references against its path.

#### Scenario: Image in an item
- **WHEN** a candidate's browser loads the image URL from a candidate view
- **THEN** the image is served without an authorisation header

#### Scenario: Asset URL changed to name another file
- **WHEN** the asset of each URL in the view of a first question, which has a rubric block for scorers and feedback, each with an image, is changed to each other file of the package and to each asset that the views of later questions name
- **THEN** the kernel answers 404 for the images of the rubric block, of the feedback until it is shown, and of the later questions, and for their companion files

#### Scenario: Image for scorers
- **WHEN** a client retrieves an item of a result in its `scorer` view, whose rubric block for scorers shows an image
- **THEN** the image loads from its URL in that view

#### Scenario: Name of an image
- **WHEN** an item shows `images/answer-is-mars.png`
- **THEN** the candidate view does not hold `answer-is-mars`

#### Scenario: File of a card that a candidate saves
- **WHEN** a candidate who reads braille is given a catalog card whose file is `braille/moons.brf`
- **THEN** the file's URL ends in `/moons.brf`

#### Scenario: File name that a URL would read otherwise
- **WHEN** an imported package holds `images/mars #1, 100%?.png`, and an item shows it by `src` and by `srcset`, with the reference percent-encoded
- **THEN** each URL of the candidate view loads the image

#### Scenario: Part of a recording
- **WHEN** an item plays the seconds 10 to 20 of a recording, by the reference `talk.mp3#t=10,20` (W3C Media Fragments URI 1.0, section 4.2.1)
- **THEN** the URL of the candidate view ends with `#t=10,20`

#### Scenario: Asset read by script from another origin
- **WHEN** a page whose origin differs from the kernel's fetches an asset URL from script
- **THEN** the browser permits the script to read the response

#### Scenario: Asset of another delivery
- **WHEN** an asset URL of delivery A is changed to name an asset that only delivery B's content holds
- **THEN** the kernel refuses the request

#### Scenario: Asset of a replacement item in another root
- **WHEN** a rescoring of a delivery replaces an item with a version stored in another root, and a candidate's browser loads an image that version refers to
- **THEN** the image is served

### Requirement: Files that an asset loads
Relative to the URL of a stylesheet, the kernel SHALL serve the files that it names, and answer one that is a stylesheet too with a redirect to its own URL. Relative to that of a module or of a web page, whose references it does not know, it SHALL serve each file of the root but one that a document has named, other than as a module or a module resolution file, and one of a resource for no candidate, such as usage data or a template. It SHALL answer 404 for any other.

#### Scenario: Stylesheet referring to an image
- **WHEN** a content stylesheet refers to an image by a relative path
- **THEN** the browser loads the image from the URL that reference resolves to

#### Scenario: Stylesheet that imports another
- **WHEN** an item's stylesheet imports a second, which names a font and imports the first
- **THEN** the first import leads to the second's own URL, relative to which the font loads, and the import of the first to the URL that the view holds

#### Scenario: Reference that spells an accent as a character of its own
- **WHEN** a content stylesheet refers to the image `độ.svg` with each accent as a combining character, and the package's entry or the stored path has the composed letters
- **THEN** the image is served, as `specs/qti/content-packages` "Entry names compared in Normalization Form C" finds it in the package

#### Scenario: Files of a module
- **WHEN** the module `modules/graph.js` of a question loads `modules/graph/marker.png`, and then the module, the image, and the stylesheet of another question
- **THEN** the marker and the module are served, and the image and the stylesheet are not

#### Scenario: Usage data of a question
- **WHEN** a module loads a file that its package declares as usage data, which says how many candidates gave each answer, or as a response processing template, metadata, a control file, or an extension
- **THEN** the kernel answers 404

#### Scenario: Settings of an adaptive section
- **WHEN** a module loads the file that an adaptive section of the test names as the settings of its CAT engine
- **THEN** the kernel answers 404

#### Scenario: Web page among the companion materials
- **WHEN** a companion material is `atlas/index.html`, which loads `map.png` beside it and the image of a question
- **THEN** the map is served, and the image is not

### Requirement: Cacheable assets
Responses to candidate asset requests SHALL be cacheable by a content delivery network while their URL is valid, and an asset's URL SHALL be the same in every item view of a delivery given within the same hour.

#### Scenario: Repeated image request through a content delivery network
- **WHEN** two candidates of one delivery request the same image through a content delivery network within the same hour
- **THEN** the second request is served by the network and reaches no kernel instance

### Requirement: Byte ranges of assets
The kernel SHALL serve the byte range a candidate asset request asks for with a `Range` of one byte range, as RFC 9110 section 14 states, so that a browser can seek in the media of an item, and SHALL answer a range that starts at or beyond the end of the asset with 416 (Range Not Satisfiable) and no body.

#### Scenario: Seeking in a video
- **WHEN** a candidate's browser requests bytes 100 to 199 of a video asset of 1,000 bytes with `Range: bytes=100-199`
- **THEN** the kernel answers 206 (Partial Content) with those 100 bytes and `Content-Range: bytes 100-199/1000`

#### Scenario: Range beyond the asset
- **WHEN** a candidate's browser requests an asset of 1,000 bytes with `Range: bytes=1000-`
- **THEN** the kernel answers 416 (Range Not Satisfiable) with `Content-Range: bytes */1000`

### Requirement: Asset URL lifetime
The kernel SHALL accept an asset URL during the hour it was issued in and the next one, and SHALL state in each item view the seconds left until the end of that next hour as the time its asset URLs remain valid.

#### Scenario: URL used in the next hour
- **WHEN** an asset URL issued at 10:50 is requested at 11:50
- **THEN** the asset is served

#### Scenario: URL after the next hour
- **WHEN** an asset URL issued at 10:50 is requested at 12:00
- **THEN** the kernel refuses the request

#### Scenario: Expired asset URL
- **WHEN** a candidate retrieves an item again after its asset URLs have expired
- **THEN** the new item view carries asset URLs that are served

### Requirement: Navigation follows the test
The kernel SHALL allow a candidate to move between items only as the test's navigation mode, item session control, time limits, pre-conditions, and branch rules permit, and SHALL report at every position which moves are available.

#### Scenario: Available moves in a linear part
- **WHEN** a candidate is at the second item of a linear test part
- **THEN** the kernel reports that moving forward is available and moving back is not

### Requirement: Items the candidate may move to
The kernel SHALL list the items the candidate may move to directly in the order of their numbers, SHALL state the number of the first ("Number of a question"), and SHALL name those that hold a response the candidate gave, the current item among them also where the candidate may move to none. A default value is a response the candidate gave only once they have saved it.

#### Scenario: Items answered
- **WHEN** a candidate answers the items `I1` and `I2` of a nonlinear test part of three, moves to `I3`, and then clears the answer to `I1`
- **THEN** the item view of `I3` first names `I1` and `I2` as answered, and then `I2` alone

#### Scenario: Default that the candidate did not choose
- **WHEN** a candidate is at an item whose response has a default value, then saves that value, and then clears it
- **THEN** the kernel names the item as answered from the save on, until it is cleared

#### Scenario: Other response cleared
- **WHEN** a candidate saves the default value of one response of an item with two, and then clears the other
- **THEN** the kernel still names the item as answered

#### Scenario: Items of a second part numbered
- **WHEN** a candidate goes on from a test part of two items to one navigated in nonlinear mode
- **THEN** the kernel reports that the first of the items the candidate may move to has the number 3

#### Scenario: Default chosen before a stage arrives
- **WHEN** a candidate saves the default of an item of an adaptive section as their response, moves on, and the next stage arrives
- **THEN** the item still counts as one the candidate responded to

### Requirement: Questions an item stands for
An item stands for the questions its `data-questions` counts, or for one (interpretation INT-124). An item's number SHALL be that of its first. Of each item the candidate may move to directly that stands for several, it SHALL give the count and how many are answered: none until the item is, and then as many as the values its interactions hold, plays left out, up to the count.

#### Scenario: Item of ten questions among others
- **WHEN** a nonlinear test part holds an item of one question, one that states 10 questions, and another of one, and the candidate fills 3 of the 10 gaps of the second
- **THEN** the item view says of the second alone that it stands for 10 questions, 3 of them answered, and the third item has the number 12

#### Scenario: More values than questions
- **WHEN** a candidate chooses three options of an item that states 2 questions
- **THEN** the item view says that 2 of its 2 questions are answered

#### Scenario: Recording played
- **WHEN** a candidate plays the recording of an item that states 10 questions, and fills no gap
- **THEN** the item view says that none of the 10 is answered

#### Scenario: Test that states no number
- **WHEN** no item of a test states a number of questions
- **THEN** each item is one question, and the item view gives the number of questions of none

### Requirement: Items that stand for no question
An item whose `data-questions` is 0 (interpretation INT-124) SHALL have no number, and the item view SHALL give the title of each such item among those the candidate may move to directly and the one they are at.

#### Scenario: Page that asks nothing
- **WHEN** the first of the three items of a nonlinear test part, titled "Petunjuk", states 0 questions
- **THEN** the item view of the first gives it no number and the title "Petunjuk", and that of the second gives it the number 1, and both give the last question of the part the number 2

### Requirement: Number of a question
The kernel SHALL number the questions an attempt gives its candidate from 1, in the order it gives them, and SHALL change no number it has stated. It SHALL count none that a pre-condition or a branch rule passed over, and SHALL count those that an end, or the close of a test part before the attempt started, kept from the candidate. The item view SHALL state the numbers of the current item in every test part, and that of the last question of the part where nothing ahead can change it.

#### Scenario: Question of a linear part
- **WHEN** a candidate is at the second item of a linear test part of three whose items and sections have no pre-condition and no branch rule
- **THEN** the item view gives the item the number 2, and the last question of the part the number 3

#### Scenario: Test part passed over
- **WHEN** a test of three parts of two items each passes over its second part by a pre-condition, and the candidate reaches the third
- **THEN** the item view gives the first item of the third part the number 3, and the last question of the part the number 4

#### Scenario: Linear part that may pass over an item
- **WHEN** the second of the three items of a linear test part has a pre-condition, which is false, and the candidate goes from the first to the third
- **THEN** the item view gives the first item the number 1 and no last question of the part, and the third item the number 2, which is that of the last question

#### Scenario: Adaptive section in a linear part
- **WHEN** a CAT engine answers with a stage of one item, and then with one of two, in a linear test part of one adaptive section
- **THEN** the item view gives the items the numbers 1, 2, and 3, and the part no last question

#### Scenario: Stage between questions already listed
- **WHEN** a nonlinear test part holds an item, an adaptive section, and a second item, and the candidate goes on from the first item to a stage of two
- **THEN** the second item keeps the number 2, the items of the stage have the numbers 3 and 4, and the part has a last question once the section has ended

#### Scenario: Test part ended at its first question
- **WHEN** a candidate ends a linear test part of three items at the first, and goes on to the next part
- **THEN** the item view gives the first item of the next part the number 4

#### Scenario: Test part closed before the attempt started
- **WHEN** an attempt starts after a scheduled test part of two items has closed, inside the window of the next
- **THEN** the item view gives the first item of the next part the number 3

### Requirement: Next item waits for an answer
The kernel SHALL say where a move to the next item waits until the candidate has answered the current one: where the item may not be skipped, or where its responses are validated and an interaction declares a constraint that the absence of a response breaks, such as a `min-choices` above 0, or, in a delivery whose end waits for every answer ("End that waits for every answer"), where the move ends the test part or, in a linear one, leaves the last item of a stage.

#### Scenario: Item that may not be skipped
- **WHEN** a candidate is at an item of a linear test part with individual submission whose `allow-skipping` is false, and then at one whose `allow-skipping` is true
- **THEN** the kernel says of the first alone that the next item waits for a response

#### Scenario: Item whose constraints ask for a response
- **WHEN** a candidate is at an item of a linear test part with individual submission whose `validate-responses` is true and whose choice interaction has a `min-choices` of 2
- **THEN** the kernel says that the next item waits for a response, which it says of neither the same item without `validate-responses` nor one whose `min-choices` is 0

#### Scenario: Item closed before it was answered
- **WHEN** the time of an item that may not be skipped runs out in a linear test part before the candidate has answered it
- **THEN** the kernel moves the attempt to the next item, which waits for no answer of the closed one

#### Scenario: Last item of a part whose end waits
- **WHEN** a candidate in a delivery whose `end_waits_for_answers` is true is at the second of the three items of a linear test, and then at the third
- **THEN** the kernel says of the third alone that the next item waits for a response

#### Scenario: Last item of a stage
- **WHEN** a candidate in such a delivery is at the first of the two items of a stage of an adaptive section in a linear test part, and then at the second
- **THEN** the kernel says of the second alone that the next item waits for a response

### Requirement: End of a part and of the test
The kernel SHALL offer the end of the test part only where another part follows, and there also while a minimum time holds it back, which its refusal states, and SHALL say whether the next move ends the test because no item is left.

#### Scenario: End of the last part
- **WHEN** a candidate is in the first of two test parts, and then in the second
- **THEN** the kernel offers the end of the test part in the first alone

#### Scenario: Part held by its minimum time
- **WHEN** a candidate is in the first of two test parts, whose minimum time has not passed
- **THEN** the item view offers the end of the test part and not that of the test, and the kernel refuses that end with the seconds until it is allowed

#### Scenario: Last item of a linear test
- **WHEN** a candidate reaches the last of the three items of a linear test
- **THEN** the kernel says that the next move ends the test, which it said of neither item before, and that move completes the attempt with the reason `ended`

### Requirement: Recording responses
The kernel SHALL validate a candidate's responses against the item, record them durably before acknowledging them, and return them whenever the candidate retrieves the item again, but where "Item that may not be reviewed" leaves them out.

#### Scenario: Response survives a reload
- **WHEN** a candidate saves a response, closes the browser, and resumes the attempt
- **THEN** the item shows the saved response

#### Scenario: Invalid response
- **WHEN** a candidate submits a response the item cannot accept
- **THEN** the kernel refuses it and the previously recorded response is unchanged

### Requirement: Repeated saves are applied once
A save SHALL carry an identifier its sender chooses, and a save sent again with the same identifier SHALL be acknowledged without being applied again, whatever changed the item since, and whichever revision and responses it states: the acknowledgement SHALL carry the item session's current revision, and its responses but where "Item that may not be reviewed" leaves them out.

#### Scenario: Acknowledgement lost
- **WHEN** a save is acknowledged, the acknowledgement does not reach the sender, and the sender sends the same save again
- **THEN** the kernel acknowledges it and the item session's revision does not change a second time

#### Scenario: Save sent again after a newer answer
- **WHEN** the acknowledgement of a save made in one tab does not reach it, the candidate then changes the answer in another tab, and the first tab sends its save again
- **THEN** the kernel acknowledges it with the newer answer, which stays recorded

#### Scenario: Save sent again without its answer
- **WHEN** a file is uploaded, the attempt ends, and the candidate's browser, which no longer holds the file, sends a save of NULL with the identifier of the upload
- **THEN** the kernel acknowledges it with the file, and refuses one with an identifier it does not know as the attempt is not in progress

#### Scenario: Save sent again by a page opened again
- **WHEN** the acknowledgement of a save does not reach a page before it is closed, the candidate changes the answer on another device, and the page is opened again and sends its save, based on the revision it now finds
- **THEN** the kernel acknowledges it with the newer answer, which stays recorded

### Requirement: Repeated submissions are made once
A candidate's submission SHALL carry an identifier its sender chooses, and a submission sent again with the same identifier SHALL be answered with the item as it stands by then, without being made again, whatever changed the item since and whichever revision it states. While the attempt is in progress, a refusal of it SHALL mean that it was not made; once the attempt is suspended or completed, it is refused as any other submission is, so that it shows no item.

#### Scenario: Answer to a submission lost
- **WHEN** the answer to a submission of an item that may be submitted again does not reach the page, the candidate changes the response, and the submission is sent again
- **THEN** the kernel answers with the item's current revision and the changed response, which stays unsubmitted

#### Scenario: Submission sent again once the attempt ended
- **WHEN** a candidate submits an item, and sends the submission again while the attempt is suspended and once it is completed, in a delivery whose review policy is `none`
- **THEN** the kernel refuses each with 409, with the code `attempt_suspended` and then `attempt_not_in_progress`, and without the item

#### Scenario: Submission that never arrived
- **WHEN** a submission does not reach the kernel, the candidate changes the item in another tab, and the submission is sent again
- **THEN** the kernel refuses it as based on a revision that is no longer current, and the item is not submitted

### Requirement: Repeated moves are made once
A candidate's move SHALL carry an identifier its sender chooses, and a move sent again with the same identifier SHALL be answered with the item the candidate is at by then, without moving them again, wherever they have gone since. Once the attempt is no longer in progress, or shows no item, it is refused as any other move is.

#### Scenario: Copy of a move that arrives late
- **WHEN** a candidate moves from `I1` to `I2` and back to `I1`, and a copy of the first move then reaches the kernel
- **THEN** the kernel answers with `I1`, and the candidate stays at it

#### Scenario: Answer to a move lost
- **WHEN** a candidate moves from `I1` to `I2`, the answer is lost, and the move is sent again
- **THEN** the kernel answers with `I2`

### Requirement: Stale candidate writes are refused
A candidate's change to an item SHALL state the revision of the item session it was based on, and a candidate's move SHALL state the position it was made from. The kernel SHALL refuse a change whose revision is no longer current, reporting the current one, and a move whose position is no longer current.

#### Scenario: Two browser tabs
- **WHEN** a candidate answers an item in one tab and then changes the same item from a second tab that has not reloaded
- **THEN** the kernel refuses the second change and reports the item's current revision

#### Scenario: Different items in two tabs
- **WHEN** a candidate answers one item in one tab and a different item in another tab of a nonlinear part
- **THEN** both responses are recorded

### Requirement: Submitting an item
In a test part with individual submission, the kernel SHALL end the current attempt at the item and run response processing when the candidate submits the item, activates an end-attempt interaction, or moves on from the item in a linear test part, and SHALL refuse the submission or the move when the item session control forbids it: when the attempts at the item are exhausted, or when `validate-responses` is enabled and a response violates a constraint.

#### Scenario: Submission computes outcomes
- **WHEN** a candidate submits an item in a part with individual submission
- **THEN** the item's outcomes are computed and the response to the submission carries the item's new state

#### Scenario: Moving on submits in a linear part
- **WHEN** a candidate saves the correct response to an item of a linear test part with individual submission, whose branch rule targets a later item once the item's `SCORE` is at least 1, and moves to the next item without submitting it
- **THEN** the kernel answers with the branch rule's target, the item left having been submitted and scored

#### Scenario: Attempts exhausted
- **WHEN** a candidate submits an item a second time and the effective `max-attempts` is 1
- **THEN** the kernel refuses the submission

#### Scenario: Constraint violated under validate-responses
- **WHEN** a candidate submits a choice item whose interaction has `min-choices="2"` with one choice selected, and the effective `validate-responses` is true
- **THEN** the kernel refuses the submission and the item remains open with its response unchanged

#### Scenario: Item submitted from a tab left behind
- **WHEN** a candidate moves in one tab to another item of a nonlinear part, and submits the item they left, which allows a second attempt, from another tab, twice with the same identifier
- **THEN** the kernel answers each time with the item's one submission and the item open for its next attempt, and the candidate stays where they moved

#### Scenario: Adaptive item
- **WHEN** a candidate submits an adaptive item whose response processing leaves it incomplete
- **THEN** the item remains open for a further attempt at the item and its feedback is returned

#### Scenario: End-attempt interaction
- **WHEN** a candidate names in a submission an interaction of the item that is not an end-attempt interaction, and then submits the item through its end-attempt interaction
- **THEN** the kernel refuses the first submission, and the second ends the attempt at the item with the end-attempt interaction's response true

### Requirement: Submissions refused for their item or part
The kernel SHALL refuse the submission of an item that may not be skipped and has no response, and the submission of one item of a test part with simultaneous submission, whose items are submitted together.

#### Scenario: Item that may not be skipped submitted without a response
- **WHEN** a candidate submits, without a response, an item whose effective `allow-skipping` is false
- **THEN** the kernel refuses the submission, naming no response, since none breaks a constraint of its interaction

#### Scenario: One item of a part that submits its items together
- **WHEN** a candidate submits one item of a test part whose submission mode is simultaneous
- **THEN** the kernel refuses the submission

### Requirement: Refusals name the responses
A save or a submission refused for its responses SHALL name each response refused and, where the response breaks a constraint its interaction declares, every constraint it breaks. A save names of each response the first maximum it passes, since it breaks no other constraint, and where a response holds a value the item does not offer, that response alone.

#### Scenario: Response past a maximum
- **WHEN** a candidate saves three choices as the response to a choice interaction whose `max-choices` is 2
- **THEN** the kernel refuses the save, naming the response and the constraint `max-choices`

#### Scenario: Every violated constraint named
- **WHEN** a candidate submits, under an effective `validate-responses` of true, an item whose choice interaction has `min-choices="2"` with one choice selected and whose text entry interaction has a response its `pattern-mask` does not match
- **THEN** the kernel refuses the submission, naming the choice interaction's response with the constraint `min-choices` and the text entry interaction's response with the constraint `pattern-mask`

### Requirement: Candidate files
The kernel SHALL accept a file as the response to an upload or drawing interaction, and SHALL refuse a file larger than 20 MB, which the 750 kbit/s upload of `specs/player/performance` "Reference device" sends in 3.6 minutes, or of a media type the interaction does not accept. An attempt SHALL keep only the files its responses name: a save that replaces or clears a file response deletes the file it named, so the storage an attempt holds is bounded by its responses.

#### Scenario: Upload within limits
- **WHEN** a candidate uploads a PDF to an upload interaction that accepts PDF
- **THEN** the response is recorded and the candidate can retrieve the file during the attempt

#### Scenario: File replaced
- **WHEN** a candidate uploads a second file to the same upload interaction
- **THEN** the first file is no longer retrievable

#### Scenario: File too large
- **WHEN** a candidate uploads a file of 21 MB
- **THEN** the kernel refuses the upload

#### Scenario: Media type not accepted
- **WHEN** a candidate uploads a PNG image to an upload interaction that accepts only PDF
- **THEN** the kernel refuses the upload

### Requirement: Time for a candidate file
A candidate file SHALL have 27 minutes to arrive, in which one of 20 MB does at 100 kbit/s, which each of 100 candidates has of 10 Mbit/s they share. The kernel SHALL refuse one that is not whole by then with 413 and the code `body_too_slow`, which tells the player that the file is too long for the candidate's connection, and SHALL keep nothing of it.

#### Scenario: File over a slow line
- **WHEN** a candidate uploads a file of 20 MB that arrives at 100 kbit/s
- **THEN** the kernel stores it whole, after 1,600 seconds

#### Scenario: File over a line too slow for it
- **WHEN** a candidate uploads a file of 20 MB that arrives at 80 kbit/s
- **THEN** the kernel refuses it with 413 and `body_too_slow` after 27 minutes, and keeps nothing of it

### Requirement: Memory of files that arrive
An instance SHALL hold at most 5 MiB of a candidate file or an asset that arrives, in however small pieces it does, and at most 256 MiB of all that arrive at once, so that slow senders take no memory from the answers of others. A further one SHALL wait for room, unread: a candidate file at most 25 seconds, within the 30 that the player waits beyond the file's time, and an asset 10. The kernel SHALL then refuse it with 503, the code `temporarily_unavailable`, and a `Retry-After` of 10 seconds.

#### Scenario: Files over slow lines
- **WHEN** 8 candidates upload a file of 2 MB each at once, and each arrives in packets of 1,448 bytes
- **THEN** the kernel stores each, and takes at most 24 MiB for them

#### Scenario: File that waits for room
- **WHEN** 51 files whose length nobody stated are arriving at an instance, and a candidate uploads another of 2 MB
- **THEN** that file waits, and is recorded once one of the 51 has arrived

#### Scenario: File that finds no room
- **WHEN** a candidate uploads a file to an instance that holds 256 MiB of others, and no room comes for 25 seconds
- **THEN** the kernel answers 503 with `temporarily_unavailable` and `Retry-After: 10`

### Requirement: Access to candidate files
The kernel SHALL make a candidate file retrievable only with a candidate session token of the attempt it was uploaded in, and by clients of the tenant holding `results:read`. Its identifier SHALL be random, so that whoever such a client shows the file to, as to a marker, learns nothing from it of when the candidate uploaded it.

#### Scenario: File of another attempt
- **WHEN** a candidate session token is used to retrieve a file uploaded in a different attempt
- **THEN** the kernel refuses

#### Scenario: File retrieved by a reviewer
- **WHEN** a client holding `results:read` retrieves a file uploaded in an attempt of its tenant
- **THEN** the kernel returns the file

#### Scenario: Identifier of a file
- **WHEN** a candidate uploads a file
- **THEN** its identifier is a random UUID, and no part of it is a time

### Requirement: Candidate files are downloaded
The kernel SHALL return a candidate file only as a download, with `Content-Disposition: attachment`, the media type recorded at upload, `X-Content-Type-Options: nosniff`, and `Content-Security-Policy: sandbox`, so that a browser never shows a candidate's file as a page of the kernel's origin, nor runs it with that origin's privileges.

#### Scenario: HTML file retrieved
- **WHEN** a file uploaded as `answer.html` with the media type `text/html` is retrieved
- **THEN** the response carries `Content-Disposition: attachment`, `X-Content-Type-Options: nosniff`, and `Content-Security-Policy: sandbox`, and the browser saves the file instead of showing it

### Requirement: Portable custom interactions
For each portable custom interaction of an item, the item view SHALL carry its properties, the current values of the template and context variables it binds, the asset URLs of its modules' primary and fallback locations, each with the seconds to wait for it ("Module location waits"), and the opaque state string the interaction last reported, which the kernel SHALL store without interpreting it.

#### Scenario: Bound template variable
- **WHEN** an item's portable custom interaction binds the template variable `range`
- **THEN** the item view carries the value of `range` for this attempt and not the template processing that produced it

#### Scenario: State after navigation
- **WHEN** a candidate leaves an item containing a portable custom interaction and later returns
- **THEN** the item view carries the state last reported for that interaction

### Requirement: Module location waits
The seconds the item view gives a module location to wait for it SHALL be the `waitSeconds` of the module resolution file that gives the location, or 7 where that file states none or the item declares the location itself (QTI 3 Best Practices and Implementation Guide, section 3.7.12.2).

#### Scenario: Module waits
- **WHEN** an item's module resolution file sets `waitSeconds` to 15, its fallback module resolution file sets none, and both give a location of the module of its portable custom interaction
- **THEN** the item view gives the module's primary location 15 seconds and its fallback location 7

### Requirement: Interaction state size
The kernel SHALL refuse to store a portable custom interaction's state larger than 64 KiB, which the 750 kbit/s upload of `specs/player/performance` "Reference device" sends in 0.7 seconds with every save of the item.

#### Scenario: Oversized state
- **WHEN** an interaction reports state of 65,537 bytes
- **THEN** the kernel refuses to store it and the previous state is kept

### Requirement: Candidate comments
The kernel SHALL report with each item view whether comments are allowed on the item and any comment the candidate has saved, and SHALL accept a comment, of at most 10,000 bytes of UTF-8, only when the effective item session control allows comments, refusing it otherwise.

#### Scenario: Comment returned with the item
- **WHEN** a candidate saves a comment on an item and later retrieves the item
- **THEN** the item view carries the comment

#### Scenario: Comments not allowed
- **WHEN** a candidate submits a comment on an item whose effective `allow-comment` is false
- **THEN** the kernel refuses the comment

#### Scenario: Comment too long
- **WHEN** a candidate who has saved a comment of 10,000 bytes saves one of 10,001
- **THEN** the kernel refuses with 422, naming `/comment`, and the item keeps the comment saved before

### Requirement: Feedback during an attempt
When an item is submitted in a test part with individual submission, the kernel SHALL return the item feedback its outcomes make visible while a further attempt at the item is allowed, and after the last attempt at the item only if the effective `show-feedback` is true, with the default `specs/kernel/review` "Review bounded by the test" gives, or as "Feedback of an adaptive item after its last attempt" states.

#### Scenario: Further attempt allowed
- **WHEN** a candidate submits an incorrect response to an item with `max-attempts="2"` for the first time
- **THEN** the kernel returns the feedback declared for an incorrect response

#### Scenario: Last attempt with feedback enabled
- **WHEN** a candidate uses the last attempt at an item whose effective `show-feedback` is true
- **THEN** the kernel returns the item's feedback

#### Scenario: Last attempt with feedback not declared
- **WHEN** a candidate uses the last attempt at an item for which no `show-feedback` is declared
- **THEN** the kernel returns no item feedback

### Requirement: Feedback of an adaptive item after its last attempt
After the last attempt at an adaptive item whose effective `allow-review` is true, the kernel SHALL return the item feedback its outcomes make visible, whatever its `show-feedback`: the item session is then in the review state, in which "the setting of show-feedback should be ignored for adaptive items when allow-review is 'true'" (QTI 3.0.1 information model, section 7.19.3).

#### Scenario: Last attempt at an adaptive item
- **WHEN** a candidate's attempt at an adaptive item whose effective `show-feedback` is false and `allow-review` is true sets its `completionStatus` to `completed`
- **THEN** the kernel returns the integrated feedback the item's final outcome values make visible

### Requirement: Item that may not be reviewed
After the last attempt at an item whose effective `allow-review` is false, the item view and the answers to its saves and submission SHALL carry no markup, shared stimulus, portable custom interaction, or catalog card of the item, nor its responses and the labels of its chosen choices: the candidate "can not review the qti-item-body or their responses once they have submitted their last attempt" (QTI 3.0.1 information model, section 7.19.3).

#### Scenario: Last attempt at an item that may not be reviewed
- **WHEN** a candidate submits their last attempt at an item with `allow-review="false"`, sends its save and its submission again, goes on to the next item, and comes back
- **THEN** each answer and item view leaves out the item's content and responses, and the item view states it `closed` and answered

### Requirement: Test feedback during an attempt
The view of an item, and the answer to its submission, SHALL carry the test feedback that the test outcomes make visible: that with access `during`; and, until the attempt has been at another item of the item's test part, that with access `atEnd` of the test part that ended last.

#### Scenario: Test feedback during the test
- **WHEN** submitting an item makes a test feedback with access `during` visible
- **THEN** the kernel returns that test feedback with the response to the submission

#### Scenario: Test feedback at the end of a test part
- **WHEN** each of three test parts declares test feedback with access `atEnd` that the test outcomes make visible, and a candidate ends the first, goes from the first item of the second to its next item and back, and ends the second
- **THEN** the answer to the first end, and the view of the second part's first item until the candidate goes on, carry the feedback of the first part; the later views of the second part carry none; and the first item of the third part carries the feedback of the second alone

### Requirement: Kernel-enforced time
The kernel SHALL measure every time limit by its clock, which runs while the candidate is disconnected and stops only in a suspension, a wait for a CAT engine's stage or a test part's opening, and an outage (`specs/kernel/outages`), and SHALL report the time left in each active timed unit and whether it runs. A timed unit is the test, a test part, a section, or an item reference with a maximum time (`specs/qti/test-processing` "Maximum time limits"); a client names it by its QTI identifier.

#### Scenario: Time while disconnected
- **WHEN** a candidate with 20 minutes remaining in the test disconnects for 5 minutes and reconnects
- **THEN** the kernel reports 15 minutes remaining

#### Scenario: Time while suspended
- **WHEN** an attempt with 20 minutes remaining is suspended for 5 minutes and resumed
- **THEN** the kernel reports 20 minutes remaining

#### Scenario: Time left in each timed unit
- **WHEN** a candidate is in a section that allows 10 minutes, of a test that allows 20, and retrieves the item, saves a response, and follows the attempt
- **THEN** each answer reports the time left in the test and in the section, and none in the test part or the item, which have no maximum time

#### Scenario: Test named as one of its items
- **WHEN** a test that allows 30 minutes has the identifier of the item reference the candidate is at, and the candidate submits that item for the last time
- **THEN** the time left in the test runs on

### Requirement: One clock for every instance
The kernel's clock SHALL be that of its database, which every instance reads, so that an attempt has one time whichever instance answers.

#### Scenario: Instance whose computer's clock is wrong
- **WHEN** the clock of an instance's computer is an hour off the database's, and a candidate works at a test that allows 20 minutes
- **THEN** the attempt has the 20 minutes, and its activity trail gives the time of the database

### Requirement: Timed units named by title
The kernel SHALL report each timed unit with its kind, the test, a test part, a section, or an item, its QTI identifier, and its title: that of the test, of a test part that declares one, of a section, and, for an item reference, of its item; and each test part with its place among those of the test. What the candidate is told SHALL leave out the title of an item, which may tell the answer, and a section whose `visible` is false, whose time limits still apply.

#### Scenario: Timed unit named by its title
- **WHEN** a candidate is in the section `S1`, titled "Warm-up", whose maximum time applies
- **THEN** the remaining times the candidate receives carry the section `S1` with the title "Warm-up"

#### Scenario: Timed test part named by its place
- **WHEN** a candidate is in the second test part, whose time until its close runs
- **THEN** the remaining times the candidate receives carry the test part with the number 2

#### Scenario: Invisible section
- **WHEN** a candidate is in a section whose `visible` is false and whose maximum time applies
- **THEN** the remaining times the candidate receives leave the section out

### Requirement: Maximum time past the clock's range
A maximum time that would end past the latest moment the kernel's clock represents SHALL never elapse.

#### Scenario: Maximum time past the clock's range
- **WHEN** a test whose `max-time` is 1e12 seconds is started and the candidate saves a response
- **THEN** the response is recorded and the attempt has no deadline

### Requirement: Responses after a time limit
The kernel SHALL refuse a response given after the maximum time of a timed unit that holds the item has elapsed, unless the test sets `allow-late-submission` for that timed unit.

#### Scenario: Response after the limit
- **WHEN** a candidate submits a response 1 second after the section's maximum time elapsed
- **THEN** the kernel refuses the response

#### Scenario: Late submission allowed
- **WHEN** a candidate submits a response 1 second after the section's maximum time elapsed, in a section whose time limits set `allow-late-submission` to true
- **THEN** the kernel records the response

#### Scenario: Response that waited past the limit
- **WHEN** a candidate's save reaches the kernel while it still applies their move to the item, which allows 1 second, and the kernel comes to the save after that second
- **THEN** the kernel refuses with 409 and the code `item_not_open`

### Requirement: Elapsed timed units are ended
The kernel SHALL end a timed unit whose maximum time has elapsed, and complete the attempt when that timed unit is the test, whether or not the candidate is connected, and whatever became of the time limits of other attempts. A request that the attempt's state after an elapsed limit refuses SHALL leave that limit applied.

#### Scenario: Request refused after the test's time
- **WHEN** a candidate saves a response after the test's maximum time elapsed and before the kernel has applied the limit
- **THEN** the kernel refuses the save as the attempt is not in progress, and the attempt is completed with its result

#### Scenario: Section ended by the next request
- **WHEN** a candidate retrieves the item after the section's maximum time elapsed and before the kernel has applied the limit
- **THEN** the section is ended, with its items closed

#### Scenario: Candidate who never returns
- **WHEN** a candidate disconnects and the test's maximum time elapses
- **THEN** the attempt is completed and its result produced without any further request from the candidate

#### Scenario: Limit beside an attempt completed at its delivery's end
- **WHEN** a candidate ends an attempt while the kernel applies the end of its delivery, and the maximum time of another attempt then elapses while its candidate is idle
- **THEN** the other attempt is completed as if it were alone

### Requirement: Waiting requests at a time limit
A candidate's waiting request SHALL return within 10 seconds after a time limit of the attempt elapsed, though nothing else applies the limit, unless so many elapse together that `specs/kernel/performance` "Simultaneous end" bounds them.

#### Scenario: Waiting request at a limit no worker applies
- **WHEN** the maximum time of a candidate's test elapses during a waiting request, and the instance that is to apply the limit does not
- **THEN** the request returns within 10 seconds with the attempt completed

### Requirement: End of the delivery reported
Every JSON response to the candidate of an open attempt whose delivery states `ends_at` SHALL carry the seconds remaining until it by the kernel's clock, which no suspension stops. A change of `ends_at` SHALL reach the candidate with the next response the kernel sends, and SHALL NOT end a waiting request. An attempt completed at `ends_at` SHALL report `delivery_ended` as the reason for the last change of its position.

#### Scenario: Seconds until the end
- **WHEN** a candidate saves a response at 12:10:00 in an attempt whose delivery's `ends_at` is 12:30:00
- **THEN** the response carries 1,200 seconds until the delivery's end

#### Scenario: Suspension does not move the end
- **WHEN** an attempt whose delivery's `ends_at` is 12:30:00 is suspended from 12:10 to 12:15, and its candidate reads its state at 12:20:00
- **THEN** the response carries 600 seconds until the delivery's end

#### Scenario: End moved while a request waits
- **WHEN** a client changes a delivery's `ends_at` from 12:30 to 12:45 while a candidate's waiting request is open
- **THEN** the request stays open, and the next response the candidate receives carries the seconds until 12:45

#### Scenario: Attempt completed at the end
- **WHEN** a candidate's waiting request is open as the delivery's `ends_at` passes
- **THEN** the request returns the attempt as completed, with the reason `delivery_ended`

#### Scenario: Delivery without an end
- **WHEN** a candidate saves a response in an attempt whose delivery states no `ends_at`
- **THEN** the response carries no time until a delivery's end

#### Scenario: Attempt completed at the end while a stage is awaited
- **WHEN** a delivery's `ends_at` passes while an attempt of it awaits a stage of an adaptive section, and its candidate then reads its state
- **THEN** the response reports the attempt as completed, with the reason `delivery_ended`

### Requirement: Delivery's end that comes first
With the seconds until `ends_at` a response SHALL say whether that end comes first: before the maximum time of the test, or that of the current test part and of every later one after it, would end the attempt if it ran on without a stop. A scheduled test part begins no earlier than it opens, and ends as it closes. Where neither the test nor each of those parts has a limit that ends it, `ends_at` SHALL be said to come first.

#### Scenario: End weeks after the time limits of the test parts
- **WHEN** a candidate reads the state of an attempt in the first of two test parts of 30 minutes each, 31 days before the delivery's `ends_at`
- **THEN** the response says that the end does not come first

#### Scenario: End before the last test part can end
- **WHEN** a candidate reads the state of such an attempt as it begins, 65 minutes before the delivery's `ends_at`, and again once a client has granted 10 minutes to the second test part
- **THEN** the first response says that the end does not come first, and the second that it does

#### Scenario: End after a test part without a time limit
- **WHEN** the second of three test parts states no time limit, and nor does the test
- **THEN** the responses say that the end comes first until the candidate is in the third part, whose limit ends before it

#### Scenario: End of the last scheduled test part
- **WHEN** a delivery schedules `math` from 01:30 to 02:25 and `english` from 02:25 to 02:55, and a candidate reads the state of an attempt in `math` whose delivery's `ends_at` is 03:30
- **THEN** the response says that the end does not come first

### Requirement: Length of an attempt's responses
The kernel SHALL refuse with 422 and the code `invalid_response` a change by which a candidate makes the responses of an attempt take more than 4 MiB together in the JSON binding, each value of a list or a record counted as 150 bytes more, beyond what the content gives them, and SHALL keep the responses recorded before. It SHALL accept a change that makes them shorter, whatever they take.

#### Scenario: Responses too long together
- **WHEN** a candidate has saved a text of 2,000,000 characters to each of two items, and saves one to a third
- **THEN** the kernel refuses the third and records nothing of it, and accepts it once the candidate has shortened the first to 1,000 characters

#### Scenario: Response of very many values
- **WHEN** a candidate saves 28,000 texts of one letter as the response to an item that takes any number
- **THEN** the kernel refuses them, and accepts 27,000

#### Scenario: End of an attempt of long responses
- **WHEN** an attempt whose responses are nearly as long as they may be ends, whether they are texts or lists
- **THEN** the instance takes no more memory for it than `docs/kernel.md` states

### Requirement: Chosen choices of answered items
Of each item the kernel names as answered ("Items the candidate may move to") whose only interaction is a choice interaction of the class `qti-labels-decimal`, `qti-labels-lower-alpha`, or `qti-labels-upper-alpha`, the kernel SHALL give the labels of the choices the candidate chose, as the item shows them without their suffix, in the order the item presents its choices, but where "Item that may not be reviewed" leaves them out.

#### Scenario: Chosen choice by its label
- **WHEN** a candidate saves the choice `C3` of an item whose choice interaction of the class `qti-labels-upper-alpha` presents its choices in the order `C2`, `C3`, `C1`, `C4`, and moves to another item
- **THEN** the kernel names the item as answered with the label `B`

#### Scenario: Two choices
- **WHEN** a candidate saves the choices `C1` and `C2` of that item, whose `max-choices` is 2
- **THEN** the kernel names the item as answered with the labels `A` and `C`, in that order

#### Scenario: Choices without labels
- **WHEN** a candidate saves a choice of an item whose choice interaction has no class of labels
- **THEN** the kernel names the item as answered, and gives no label

### Requirement: Items that ask for no answer
Of the items the candidate may move to directly ("Items the candidate may move to"), the kernel SHALL name those that hold no interaction, such as a page of instructions.

#### Scenario: Page of instructions
- **WHEN** a nonlinear test part holds 11 items, the first of which holds text and no interaction
- **THEN** the item view names the first item as one that holds no interaction, and no other

### Requirement: Items closed without an answer
Where the delivery's `end_waits_for_answers` is true, the kernel SHALL name, of the items the candidate may move to directly, those that stand for a question, hold an interaction and no response the candidate gave, and are closed, by the end of their time or of their attempts, so that a player offers the end that does not wait for them. In any other delivery it SHALL name none.

#### Scenario: Item submitted without an answer
- **WHEN** a candidate submits the first of the three items of a nonlinear test part of such a delivery without an answer, which its session control allows once, and moves to the second
- **THEN** the item view of the second names the first alone as closed without an answer

#### Scenario: End that waits for nothing
- **WHEN** a candidate does the same in a delivery that states no `end_waits_for_answers`
- **THEN** the item view names no item as closed without an answer

### Requirement: End that waits for every answer
Where the delivery's `end_waits_for_answers` is true, the item view SHALL say so, and the kernel SHALL refuse with 409 and `items_unanswered`, naming the questions, a candidate's end of the test or a test part, also by a move to the next item, and a move past a linear part's stage, while the item they are at, or one they may move to directly, takes an answer still, stands for a question, and holds an interaction and no response they gave.

#### Scenario: End with an item unanswered
- **WHEN** a candidate in a delivery whose `end_waits_for_answers` is true has answered 9 of the 10 items of a nonlinear test part, all but the fourth, and ends the test
- **THEN** the kernel refuses with 409 and the code `items_unanswered`, naming the item 4, and the attempt stays in progress at the same position

#### Scenario: End with an item of several questions unanswered
- **WHEN** a candidate in such a delivery ends the test with its second item, which states 10 questions, not answered, and then with 3 of its gaps filled
- **THEN** the kernel refuses the first end, naming the questions 2 to 11, and completes the attempt with the second

#### Scenario: End with an item of no question unanswered
- **WHEN** a candidate in such a delivery ends the test with one item unanswered, which states 0 questions
- **THEN** the kernel completes the attempt

#### Scenario: End once every item is answered
- **WHEN** that candidate answers the fourth item and ends the test
- **THEN** the kernel completes the attempt

#### Scenario: End with an item closed unanswered
- **WHEN** the maximum time of a section of two items elapses with one unanswered, in a nonlinear test part of such a delivery, and the candidate answers the items of the other section and ends the test
- **THEN** the item view names the unanswered item as closed without an answer from the end of the section on, and the kernel completes the attempt

#### Scenario: Last item of a linear part unanswered
- **WHEN** a candidate in such a delivery passes over the second of the three items of a linear test, and at the third, unanswered, moves to the next item, which ends the test, and then answers it and moves again
- **THEN** the kernel refuses the first move with 409 and the code `items_unanswered`, naming the item 3 alone, with nothing submitted, and completes the attempt with the second

#### Scenario: Last item of a stage unanswered
- **WHEN** a candidate in such a delivery moves on from the last item of a stage of an adaptive section, unanswered, in a linear test, and then answers it and moves again, and the CAT engine ends the section
- **THEN** the kernel refuses the first move with 409 and the code `items_unanswered`, naming the item alone, and completes the attempt after the second

#### Scenario: End of a test part before the next opens
- **WHEN** a candidate in such a delivery ends its first test part with the second of its two items unanswered, two hours before the second part opens, and then answers it and ends the part again
- **THEN** the kernel refuses the first end with 409 and the code `items_unanswered`, naming the item 2, and the attempt awaits the opening of the second part after the second

#### Scenario: Item without an interaction
- **WHEN** a candidate in such a delivery has answered the 10 items of a test part that also holds a page of instructions, and ends the test
- **THEN** the kernel completes the attempt

#### Scenario: Time limit with an item unanswered
- **WHEN** the test's maximum time elapses while the fourth item holds no response
- **THEN** the kernel completes the attempt, as it does at the delivery's end and when a client ends it

#### Scenario: Delivery that states nothing
- **WHEN** a candidate of a delivery created without `end_waits_for_answers` ends the test with an item unanswered
- **THEN** the kernel completes the attempt

### Requirement: End that waits for the questions ahead
Where the delivery's end waits for every answer, the item view SHALL offer no end of the test while questions lie ahead that the candidate has yet to reach, in a later test part, in a stage still to come, or after their item in a part navigated in linear mode, and no end of the test part while one of those is in it. The kernel SHALL refuse either end meanwhile with 409 and `items_unanswered`, naming no question.

#### Scenario: End of the test with questions still to come
- **WHEN** candidates in such deliveries end the test, one at the first of the three questions of a linear test, which is answered, and one in the first of two test parts, whose questions all are
- **THEN** the item view offers neither of them the end of the test, and the kernel refuses both with 409 and the code `items_unanswered`, naming no question, and leaves each attempt in progress at the same position

#### Scenario: End of a test part with questions of it still to come
- **WHEN** a candidate in such a delivery ends the first of two linear test parts at the first of its two questions, which is answered, and again at the second once that is answered
- **THEN** the item view offers the end of the part at the second alone, and the kernel refuses the first with 409 and the code `items_unanswered`, naming no question, and goes on to the second part after the second

#### Scenario: End with a stage still to come
- **WHEN** a candidate in such a delivery has answered the first stage of an adaptive section, and ends the test, and then the test part, though the CAT engine may present another stage
- **THEN** the kernel refuses both with 409 and the code `items_unanswered`, naming no question

#### Scenario: Rule that passes over the questions still to come
- **WHEN** candidates in such deliveries have answered the first of the three questions of a linear test, and move on, one where its branch rule leads out of the test, and one where the pre-conditions of the other two are false
- **THEN** the kernel completes both attempts

#### Scenario: Page of instructions after the last question
- **WHEN** a candidate in such a delivery has answered the last question of a linear test, which a page of instructions follows, and ends the test
- **THEN** the item view offers the end of the test, and the kernel completes the attempt

### Requirement: End before a minimum time
The kernel SHALL refuse a candidate's end of the test, or of a test part, that a minimum time holds back (`specs/qti/test-processing` "Minimum time limits"), with 409 and the code `minimum_time_not_elapsed`, stating the seconds until the minimum time has passed, and leaving the attempt as it was.

#### Scenario: End before the minimum time
- **WHEN** a candidate ends the test 600 seconds into a test whose `min-time` is 1,800 seconds
- **THEN** the kernel refuses with 409 and the code `minimum_time_not_elapsed`, stating 1,200 seconds, and the attempt stays in progress at the same position

#### Scenario: End once the minimum time has passed
- **WHEN** that candidate ends the test 1,800 seconds into it
- **THEN** the kernel completes the attempt

### Requirement: Time warning of the delivery
Every JSON response to a candidate that carries the remaining times SHALL carry the warning minutes of the delivery (`specs/kernel/deliveries` "Time warning minutes").

#### Scenario: Delivery that warns at one minute
- **WHEN** a client creates a delivery whose `time_warning_minutes` is 1, and a candidate of it saves a response
- **THEN** the response carries 1 warning minute

#### Scenario: Delivery that states no warning
- **WHEN** a candidate of a delivery created without `time_warning_minutes` retrieves an item
- **THEN** the item view carries 5 warning minutes

### Requirement: Files of portable custom interactions
The kernel SHALL accept a file whose media type is of the type `audio` as the response of the recording interaction (`specs/player/rendering` "Recorded spoken answer"), bound to a response of base type `file`, within the 20 MB and as the other rules of "Candidate files" state, with the state that the interaction reports with it, and SHALL refuse a file of another type.

#### Scenario: Recording of a portable custom interaction
- **WHEN** a candidate uploads an `audio/webm` file of 400 KB as the response of the recording interaction, bound to a response of single cardinality and base type `file`
- **THEN** the response is recorded and the candidate can retrieve the file during the attempt

#### Scenario: Recording with the state of its interaction
- **WHEN** a candidate uploads a recording with the state `cut 5.0`
- **THEN** the item view carries that state with the recording; an upload to an upload interaction with a state is refused, and records nothing

#### Scenario: File of a portable custom interaction too large
- **WHEN** a candidate uploads a file of 21 MB as the response of that interaction
- **THEN** the kernel refuses the upload

#### Scenario: File that is not audio
- **WHEN** a candidate uploads a `text/html` file as the response of the recording interaction
- **THEN** the kernel refuses the upload, naming its media type

### Requirement: Test part awaiting its opening
In a delivery with a `part_schedule` (`specs/kernel/deliveries` "Schedule of test parts"), an attempt SHALL enter no test part before its `opens_at`: until then, every response to the candidate SHALL say that the attempt awaits the opening of that part, with its title, its place in the test, and its `opens_at`, the kernel SHALL give no item of it, and a waiting request SHALL return as the part opens, with the attempt at the part's first item and the opening as the reason for its position.

#### Scenario: Part ended before the next opens
- **WHEN** a candidate ends the part `math`, scheduled from 01:30:00Z to 02:25:00Z, at 02:10:00Z, and the part `english` opens at 02:25:00Z
- **THEN** the kernel says that the attempt awaits the opening of `english` at 02:25:00Z and gives no item of it, and a waiting request open at 02:24:50Z returns at 02:25:00Z with the attempt at the first item of `english`

#### Scenario: Attempt started before the first part opens
- **WHEN** a candidate starts an attempt of that delivery at 01:20:00Z
- **THEN** the kernel says that the attempt awaits the opening of `math` at 01:30:00Z

#### Scenario: Part opened during a suspension
- **WHEN** an attempt that awaits `english` is suspended at 02:20:00Z and resumed at 02:30:00Z, `english` having opened at 02:25:00Z
- **THEN** the attempt is at the first item of `english`, with the opening as the reason for its position

### Requirement: Test part ended at its close
In a delivery with a `part_schedule`, the kernel SHALL end each test part at its close for every attempt in it, connected or not, or awaiting a stage, keeping the responses recorded before; the attempt then goes on to the next part, awaits its opening, or is completed after the last. A part SHALL close at its `closes_at`, later only as "Test part closed later for additional time" and "Test part closed later for lost or granted time" state, neither of which SHALL move a delivery's `ends_at`.

#### Scenario: Candidate disconnected at the close
- **WHEN** a candidate whose browser is disconnected has saved 20 responses in `math`, and `math` closes at 02:25:00Z
- **THEN** by 02:25:10Z `math` is ended with its 20 responses, and the attempt is at the first item of `english`

#### Scenario: Part opened and closed unnoticed
- **WHEN** an attempt awaits `english`, scheduled from 02:25:00Z to 02:55:00Z, and the kernel comes to it again only at 03:00:00Z
- **THEN** the attempt is completed, with the position change `time_limit_elapsed`

### Requirement: Test part closed later for lost or granted time
In a delivery with a `part_schedule`, a test part SHALL close for an attempt later by each second the attempt was suspended, or stood still in an outage, while in the part, and by each second granted to that part, or to the test while the attempt was in the part (`specs/kernel/attempts` "Granting time"), so that each keeps the candidate's time as it does in a test without a schedule.

#### Scenario: Suspended across the close
- **WHEN** an attempt in `math`, scheduled from 02:00:00Z to 02:25:00Z, is suspended at 02:20:00Z and resumed at 02:30:00Z, `english` being scheduled from 02:25:00Z to 02:55:00Z
- **THEN** the attempt continues in `math` with 300 seconds until it closes for the attempt at 02:35:00Z, and `english` then closes for the attempt at 03:05:00Z

#### Scenario: Time granted in a scheduled part
- **WHEN** a client grants 600 seconds to the part `math` of an attempt at 02:20:00Z, `math` closing at 02:25:00Z
- **THEN** the remaining times carry `math` with 900 seconds, and `math` ends for the attempt at 02:35:00Z

### Requirement: Test part closed later for additional time
In a delivery with a `part_schedule`, a test part SHALL close for an attempt later than its `closes_at` by the attempt's additional time for the part, as WCAG 2.2 success criterion 2.2.1 asks, and by as long as the attempt stayed in the part before after this one's `opens_at`. That additional time SHALL be the seconds the start names for the part (`specs/kernel/accommodations` "Additional time for each timed unit"), or else the PNP document's, applied to the part's scheduled time.

#### Scenario: Additional testing time
- **WHEN** a candidate whose PNP document gives a time multiplier of 1.5 is in `math`, scheduled from 01:30:00Z to 02:25:00Z, at 02:24:00Z
- **THEN** the remaining times carry `math` with 1,710 seconds, and `math` ends for the candidate at 02:52:30Z

#### Scenario: Next part after additional time
- **WHEN** that candidate stays in `math` until it ends for them at 02:52:30Z, `english` being scheduled from 02:25:00Z to 02:55:00Z
- **THEN** the attempt is at the first item of `english`, which ends for the candidate at 03:37:30Z, 2,700 seconds later

#### Scenario: Next part after a gap in the schedule
- **WHEN** that candidate stays in `math` until it ends for them at 02:52:30Z, `english` being scheduled from 02:35:00Z to 02:55:00Z
- **THEN** the attempt is at the first item of `english`, which ends for the candidate at 03:22:30Z, 1,800 seconds later

### Requirement: Time until a test part closes
In a delivery with a `part_schedule`, the remaining times SHALL carry the test part the attempt is in, with the seconds until it closes for the attempt ("Test part closed later for additional time"). Those seconds SHALL run on while the attempt awaits a stage from a CAT engine.

#### Scenario: Time until the close
- **WHEN** a candidate is in the part `math`, which closes at 02:25:00Z, at 02:15:00Z
- **THEN** the remaining times carry `math` with 600 seconds

#### Scenario: Time until the close while a stage is awaited
- **WHEN** a candidate awaits a stage of an adaptive section, which allows 10 minutes, of the part `math`, which closes at 02:25:00Z, from 02:15:00Z to 02:20:00Z
- **THEN** the remaining times carry `math` as running, with 600 seconds at first and with 300 at the end, and the section as standing still, with the same seconds throughout

### Requirement: Attempt started after a test part opened
In a delivery with a `part_schedule`, an attempt started after a test part opened SHALL begin in the part whose times hold the start, or await the next part's opening, and every part that closed before the start SHALL be ended without a response, its items closed as `specs/qti/test-processing` "Session of an item never reached" states, with no time added; the reason for the attempt's first position SHALL name those parts.

#### Scenario: Candidate late for the first part
- **WHEN** a candidate starts an attempt at 02:10:00Z in a delivery whose part `math` is scheduled from 01:30:00Z to 02:25:00Z
- **THEN** the attempt begins at the first item of `math` with 900 seconds until its close

#### Scenario: Candidate who missed a part
- **WHEN** a candidate starts an attempt at 02:30:00Z, `english` being scheduled from 02:25:00Z to 02:55:00Z
- **THEN** the attempt begins at the first item of `english` with 1,500 seconds until its close, the reason for its position names `math` as closed before the start, and once it is completed its result holds no response to an item of `math`

### Requirement: Start after the last test part closed
In a delivery with a `part_schedule`, the kernel SHALL refuse to start an attempt after the `closes_at` of the last test part, as it refuses a start in a closed delivery.

#### Scenario: Start after the last part closed
- **WHEN** a client starts an attempt of that delivery at 02:56:00Z for a candidate with no open attempt
- **THEN** the kernel refuses, as it refuses a start in a closed delivery, and records no attempt

### Requirement: Recording played or hint asked for is no answer
The kernel SHALL count neither the plays of a media interaction nor the choice of an end attempt interaction as an answer of an item that holds an interaction of another kind: the item view does not name the item answered, and an end that waits for every answer waits for it, until another of its responses is given (`conformance/interpretations.md` INT-100). In an item of these two kinds alone, either answers it. Response and outcome processing read both.

#### Scenario: Question listened to
- **WHEN** a candidate plays the recording of a question that asks them to choose an option, and chooses none, in a delivery whose end waits for every answer
- **THEN** the item view does not name the question answered, and the end is refused with `items_unanswered`, naming it

#### Scenario: Hint asked for
- **WHEN** a candidate submits a question of several attempts through its end attempt interaction "Show hint", and writes no answer
- **THEN** the item view does not name the question answered

#### Scenario: Recording alone
- **WHEN** a candidate plays the recording of an item that asks nothing else
- **THEN** the item view names the item answered

#### Scenario: Two recordings alone
- **WHEN** a candidate plays one of the two recordings of an item that asks nothing else, in a delivery whose end waits for every answer
- **THEN** the item view names the item answered, and the end is accepted

### Requirement: End offered at the last item closed by its time
Where the time of the last item of a linear test runs out while a minimum time holds the end back, the item view SHALL offer the end of the test once that minimum time has passed, and say that it waits for no answer.

#### Scenario: Last item closed
- **WHEN** the 45 seconds of the last item of a linear test of 40 items run out before the candidate answers it, while the minimum time of its section holds the end back, and that minimum time then passes
- **THEN** the item view offers the end of the test, and an end requested then completes the attempt

### Requirement: Move on when an item's time ends
When the time of an item of a linear test part runs out, the kernel SHALL move the attempt to the next item, or end the test part or the test where the item is the last, as the candidate's own move would, without waiting for the candidate, as it moves past a section or a test part whose time runs out. An item whose time limits allow late submission stays open, and the candidate at it (`specs/qti/test-processing` "Late submission").

#### Scenario: Item whose time runs out
- **WHEN** the 60 seconds of the third item of a linear part run out
- **THEN** the attempt is at the fourth item, and a candidate who reads the item view then is shown the fourth

#### Scenario: Item open for a late submission
- **WHEN** the time of an item of a linear part runs out, whose time limits set `allow-late-submission` to true
- **THEN** the attempt stays at the item, which still takes a response

#### Scenario: Candidate's own move after the kernel's
- **WHEN** the kernel has moved the attempt on from the third item, and the candidate's move to the next item, sent from the third, arrives
- **THEN** the kernel refuses it with `stale_position`, and the attempt is at the fourth item

#### Scenario: Suspended when the item's time would end
- **WHEN** an attempt is suspended with 2 seconds left of its item, stays suspended for longer, and is resumed
- **THEN** the attempt stays at the item while suspended, and moves on 2 seconds after the resumption

#### Scenario: Last item of a part
- **WHEN** the time of the last item of a linear test part that another follows runs out
- **THEN** the attempt is at the first item of the next part

#### Scenario: Last item of the test
- **WHEN** the time of the last item of the test runs out
- **THEN** the kernel completes the attempt, with the position change `time_limit_elapsed`

### Requirement: Wait of a crowd after a 503
While requests have waited for a connection to the database at every moment of the last 10 seconds, a 503 of a candidate endpoint SHALL ask for a wait of 30 to 60 seconds, a second more each time, since thousands who came again after a second would leave no time to serve anybody.

#### Scenario: Instance asked for more than it serves
- **WHEN** requests have waited for a connection at every moment of the last 10 seconds, a candidate and a client read an attempt, and neither gets a connection
- **THEN** both are refused with 503, the candidate with a `Retry-After` from 30 to 60, and the client with `Retry-After: 1`

#### Scenario: Refused one after another
- **WHEN** 31 candidates are refused while the line stands, and one once nobody waits
- **THEN** each of the 31 is asked to wait for another number of seconds from 30 to 60, and the last for 1
