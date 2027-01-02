# player/rendering Specification

## Purpose

Defines how the player renders QTI 3.0.1 content and each standard interaction, and the response each interaction produces.

## Requirements

### Requirement: Content structure and language
The player SHALL render the QTI HTML subset, MathML, and composite items, honouring the language and direction content declares. Inside MathML or SSML, it SHALL render of the QTI content only inline HTML that holds no element named `qti-` and no element that may name a file, the content entry INT-079 of the interpretation record admits there.

#### Scenario: Right-to-left content
- **WHEN** an item body declares `dir="rtl"`
- **THEN** the item is laid out right to left

#### Scenario: Declared language
- **WHEN** a paragraph of an item body declares `xml:lang="id"`
- **THEN** the rendered paragraph carries `lang="id"`

#### Scenario: MathML
- **WHEN** a prompt holds the MathML fraction `<mfrac><mn>1</mn><mn>2</mn></mfrac>`
- **THEN** the player renders it as a fraction with 1 over 2

#### Scenario: QTI content inside SSML or MathML
- **WHEN** a paragraph holds `<ssml:emphasis>The moon <b>Phobos</b></ssml:emphasis>`, an `ssml:sub` holding an `img`, an `ssml:sub` holding a `span` that holds a `qti-choice-interaction`, and a MathML `annotation-xml` holding a `div`
- **THEN** the player shows the text and the `b`, and none of the `img`, the `span`, the interaction, or the `div`

#### Scenario: Composite item
- **WHEN** an item holds a choice interaction and a text entry interaction, and the candidate answers both
- **THEN** both interactions are shown in the item and the responses sent hold the answer to each

### Requirement: Direction of content that states none
Where they state no direction, or `auto`, the body of an item or a stimulus SHALL run in that of its language, which it states or takes from its item or stimulus, and any other element of HTML or QTI that states a language SHALL run in that of the language (INT-139). A language not known to be written from right to left SHALL run from left to right. Content that states neither SHALL run in the direction of what holds it.

#### Scenario: Arabic question that begins with a Latin word
- **WHEN** an item whose `xml:lang` is `ar`, and whose body states no direction or `auto`, holds the paragraph "DNA هو الحمض النووي."
- **THEN** the paragraph runs from right to left, with its full stop at its left end

#### Scenario: Indonesian question that begins with an Arabic word
- **WHEN** an item whose `xml:lang` is `id` holds the paragraph "كتاب artinya buku.", on a page that runs from right to left
- **THEN** the paragraph runs from left to right, with its full stop at its right end

#### Scenario: Passage in another language than its item
- **WHEN** an Arabic item references a stimulus whose `xml:lang` is `id` and which reads "كتاب artinya buku.", and neither body states a direction
- **THEN** the passage runs from left to right, and the question from right to left

#### Scenario: Arabic words in an Indonesian sentence
- **WHEN** a paragraph of an Indonesian item reads "Kata كتاب, قلم", each Arabic word in a `span` that states `xml:lang="ar"` alone
- **THEN** "كتاب" stands to the left of "قلم", in the order of the sentence

#### Scenario: Arabic items of an Indonesian list
- **WHEN** an Indonesian item holds a numbered list whose items state `xml:lang="ar"` alone
- **THEN** each number stands at the right end of its item, within the width of the question

#### Scenario: Language that only a school knows
- **WHEN** an item whose `xml:lang` is `x-school` is shown on a page that runs from right to left
- **THEN** its body runs from left to right

### Requirement: Direction of what a candidate writes
An answer in text, a comment, and a note on a highlight SHALL run in the direction of their first letter, as they are written and as they are read. A text that holds no letter, or that begins with a letter of a script written from left to right and holds one of a script written from right to left, SHALL run in the direction of what holds it.

#### Scenario: Arabic answer to an Indonesian question
- **WHEN** a candidate writes "هذا كتاب." in a text field of an Indonesian question
- **THEN** the field shows it from right to left, with its full stop at its left end, and so does the answer once it takes no change

#### Scenario: Arabic answer that begins with a Latin word
- **WHEN** a candidate writes "DNA هو الحمض النووي." in a text field of an Arabic question
- **THEN** the field shows it from right to left

#### Scenario: Field of an Arabic question before a word is written
- **WHEN** a text field of an Arabic question is empty, or holds "-5"
- **THEN** it runs from right to left

#### Scenario: Arabic comment in an English interface
- **WHEN** the interface is in English, and a candidate writes "هذا كتاب." as a comment
- **THEN** the field shows it from right to left, also once the comment is saved

#### Scenario: Arabic note in an English interface
- **WHEN** the interface is in English, and a candidate writes "هذا كتاب." in the note of a highlight
- **THEN** the field shows it from right to left

### Requirement: Time that counts for the score
Where the item's `time-dependent` attribute says that the time spent on the item is taken into account for its score, which a delivery engine "should provide a clue to the student" of (QTI 3 Best Practices and Implementation Guide, section 4.3), the item renderer SHALL say so in one sentence above the question, before anything else of it is read, for as long as the item takes an answer.

#### Scenario: Question whose time counts
- **WHEN** an item whose `time-dependent` attribute is true is shown, answered, and closed
- **THEN** a sentence above the question says that the time spent on it counts towards its score, which a screen reader reads once, before the question; it goes as the item closes, and an item whose attribute is false never shows it

### Requirement: Closed item
Once the kernel states an item closed, as after the last attempt it allows or as its time ends, the player SHALL show the item with the answers the kernel holds, and SHALL take no other: its options, fields, and controls keep the focus and refuse input, and nothing more of it is sent. A control that goes then, as the one that clears an answer and the one that asks for the microphone again, SHALL leave the focus to what holds the answer or says how it stands.

#### Scenario: Focus on a control that goes
- **WHEN** the time of a question ends while the focus is on "Clear my answer", beneath a choice interaction whose option `B` is chosen
- **THEN** the focus is on `B`, from where Tab goes on

#### Scenario: Order that the kernel holds
- **WHEN** the time of a question ends while the focus is on "Down" of a choice of an order interaction, and the kernel has refused the last move as late
- **THEN** the choices stand in the order that the kernel holds, and the control keeps the focus

#### Scenario: Answer that came too late
- **WHEN** the time of a question ends while the focus is on "Remove" of a pair that the kernel has refused as late
- **THEN** the pair goes, and the focus is on the first choice of the question

#### Scenario: Line drawn as the time ends
- **WHEN** the time of a question ends while a candidate draws a line on the canvas of a drawing interaction, and they draw on without lifting
- **THEN** the canvas takes nothing more of the line, and shows the drawing that the kernel holds

#### Scenario: Return to a closed question
- **WHEN** a candidate returns to a question of a part with individual submission whose only attempt they submitted with the choice `A`, and activates the choice `B`
- **THEN** the question shows `A` chosen, and the player sends no response

### Requirement: Item kept while its asset URLs are renewed
When the host gives the item on screen again and nothing but its asset URLs' grants differ, the player SHALL keep the item as shown, with the focus and what the candidate is doing in it, and SHALL use the new URLs for what is still to be loaded. An item that holds a portable custom interaction that runs in a frame, which loads files by the grant it was made with, is rendered again.

#### Scenario: Asset URLs renewed while the candidate types
- **WHEN** a candidate types into an extended text interaction beside an image and a recording, and the item is given again with a renewed grant in both URLs
- **THEN** the field keeps the focus and the text, and the recording is played from its new URL

#### Scenario: Asset URLs renewed while the candidate records
- **WHEN** a candidate records an answer to a recording interaction beside an image, and the item is given again with a renewed grant in the image's URL
- **THEN** the recording goes on

### Requirement: Shared stimuli
The player SHALL show a shared stimulus alongside each item that references it, and SHALL keep it, as it plays, while the candidate moves between items that reference it, also where one of them references another stimulus before it. Once the candidate moves to an item that does not reference it, the stimulus SHALL leave, and its media stop; when they return to one that does, it SHALL be as they left it, and a recording that plays once SHALL go on from where it stopped.

#### Scenario: Shared stimulus
- **WHEN** the consecutive items `item-1` and `item-2` reference the stimulus `passage-1`
- **THEN** `passage-1` is shown alongside each of them

#### Scenario: Recording that plays on
- **WHEN** the items `item-1` to `item-3` reference the stimulus `listening-1`, `item-2` after a map, and its recording is playing at 0:40 as the candidate moves from `item-1` to `item-3`
- **THEN** the recording plays on from 0:40 without a break, and the focus is on the question of `item-3`

#### Scenario: Stimulus left
- **WHEN** the candidate moves from `item-3` to `item-4`, which references no stimulus, while the recording of `listening-1` plays
- **THEN** the recording stops, and `listening-1` is no longer shown

#### Scenario: Return to a recording that plays once
- **WHEN** the candidate returns from `item-4`, which references `listening-2`, to `item-3`, after 40 seconds of the recording of `listening-1`, which has `autoplay` and no `controls`, and again once it has ended
- **THEN** the recording goes on from 0:40 at the first return, and does not play at the second

### Requirement: Content wider than its column
Where a table, a formula, or preformatted text of the content is wider than the column it stands in, the player SHALL show it in a region of its own that scrolls sideways, also by the keyboard, and SHALL say beneath it that there is more to the side. It SHALL lie under nothing, and the page SHALL be no wider for it. Columns that content sets by the shared vocabulary SHALL stand one beneath another where they have less room than 30 times the size of their text.

#### Scenario: Table beside a question
- **WHEN** a passage holds a table of ten columns beside its question on a screen 1024 CSS pixels wide
- **THEN** no cell lies beneath the question, and the table scrolls sideways to its last column

#### Scenario: Table on a phone
- **WHEN** a question holds a table of eight columns on a screen 360 CSS pixels wide
- **THEN** the page is as wide as the screen, and the candidate reaches the last column by the arrow keys once the focus is on the table

#### Scenario: Long formula in an answer to choose
- **WHEN** a candidate goes by Tab to a formula wider than its column, which stands in a choice of a match or a hottext question, and presses each of the four arrow keys
- **THEN** the formula scrolls sideways, and no answer is given or changed

#### Scenario: Long formula in running text
- **WHEN** a formula of nine terms in a sentence is wider than its column, which then becomes wide enough
- **THEN** it stands on a line of its own and scrolls, and then stands in the sentence

#### Scenario: Columns of the content at twice the size
- **WHEN** a question sets two texts side by side by `qti-layout-col6` on a screen 900 CSS pixels wide, and the candidate has the text at twice its size
- **THEN** the second stands beneath the first, each over the whole width

### Requirement: Tables of the content
The player SHALL draw a line around each cell of a table of the content and leave room within it, as the author sees it in the text editor of a question. A stylesheet of the content SHALL decide otherwise where it does, and a table of the role `presentation` SHALL have neither.

#### Scenario: Numbers beside each other
- **WHEN** a question holds a table with a row of the numbers 1 234, 2 469, and 3 703
- **THEN** a line stands between each two of them

### Requirement: Size of pictures
The player SHALL draw a picture and a video of the content in their proportions, no wider than the column they stand in, and otherwise as wide or as high as the content states.

#### Scenario: Small drawing of which the height alone is stated
- **WHEN** the content states the height 40, and no width, of a drawing in a sentence that has proportions and no size of its own
- **THEN** it is 40 CSS pixels high, and as wide as its proportions make it

### Requirement: Least width of a picture beside words
A cell of a table and a choice to put in order SHALL leave a picture, a video, and the controls of an audio at least 140 CSS pixels, or their own width where that is less, whatever the words beside them and the magnification, so that they can be read and two have room beside each other on a phone. What the content puts around a picture there, such as a choice, a column, or a box of a given width, takes its part of them. A greater least width that a stylesheet of the content gives a cell stays.

#### Scenario: Diagram beside words in a table
- **WHEN** a question on a screen 390 CSS pixels wide holds a table with a picture of 300 by 200 in one cell and six sentences in the next
- **THEN** the picture is at least 140 CSS pixels wide and two thirds as high, no word lies over it, and the page is as wide as the screen

#### Scenario: Two pictures beside each other on a phone
- **WHEN** the two cells of a table hold such a picture each, on a screen 360 CSS pixels wide
- **THEN** both are wholly in sight beside each other, and one of 30 by 20 in their place is drawn 30 wide

#### Scenario: Row of small pictures
- **WHEN** ten cells of a row hold a picture of 30 by 20 each
- **THEN** each is drawn 30 wide, and the table is no wider than they need

#### Scenario: Least width of a cell in a stylesheet
- **WHEN** a stylesheet of the content gives the cells of a table a least width of 200 pixels, and one holds a picture of 300 by 200 beside six sentences, on a screen 390 CSS pixels wide
- **THEN** the picture is 200 CSS pixels wide

#### Scenario: Pictures magnified on a phone
- **WHEN** a question with pictures in a table or in an order is magnified to twice its size on a screen 320 CSS pixels wide
- **THEN** they are at least 140 CSS pixels wide as they are seen, and stay within the question

### Requirement: Nothing over a picture
Neither words nor another picture SHALL lie over a picture of the content. Where a table is wider than its column for the width its pictures need, it scrolls as "Content wider than its column" says; choices to put in order that lack the room side by side for it SHALL stand one under another.

#### Scenario: Row of pictures wider than a phone
- **WHEN** the five cells of a row hold a picture of 300 by 200 each, on a screen 390 CSS pixels wide
- **THEN** each is at least 140 CSS pixels wide, none lies over another, and the table scrolls sideways within the page

#### Scenario: Picture in a box of the content's own in a cell
- **WHEN** a cell of a table holds a picture of 300 by 200 in an element of the class `qti-width-20`, beside a cell with six sentences
- **THEN** the picture is as wide as that element, and the words of the next cell stand beside it

#### Scenario: Pictures put in order on a phone
- **WHEN** an order interaction, of the class `qti-orientation-horizontal` or without it, has three pictures of 300 by 200 as its choices, on a screen 390 CSS pixels wide
- **THEN** they stand one under another, each at least 140 CSS pixels wide

#### Scenario: Pictures put in order side by side
- **WHEN** the horizontal one is shown 1280 CSS pixels wide
- **THEN** the three stand side by side

#### Scenario: Pictures as the headings of a table of statements
- **WHEN** a match interaction of the class `qti-match-tabular` has two pictures of 300 by 200 as its second set, on a screen 1280 CSS pixels wide and then 390
- **THEN** they stand side by side above their cells, and then, without room for the table, one under another beneath the statement, each at least 140 CSS pixels wide

### Requirement: Rubric blocks
The player SHALL show with an item the rubric blocks the kernel returns for the item's position, and SHALL keep one that the next item shows too, as "Shared stimuli" states.

#### Scenario: Rubric block
- **WHEN** the kernel returns a rubric block reading "Use a pencil" for the current item's section
- **THEN** the player shows "Use a pencil" with the item

#### Scenario: Directions that are heard
- **WHEN** a rubric block of a section holds a recording of its directions with `autoplay` and without `controls`, and the candidate moves to the section's next item as it plays
- **THEN** the recording plays on, and does not start again

### Requirement: Variable content
The player SHALL render printed variables with the values the kernel returns, and SHALL show template blocks and inlines as the kernel's presented content includes them.

#### Scenario: Printed variable
- **WHEN** an item prints the template variable `N` and the kernel returns its value 4
- **THEN** the player shows 4 where `N` is printed

#### Scenario: Template block
- **WHEN** the kernel's presented content includes the template block for `METRIC` and omits the one for `IMPERIAL`
- **THEN** the player shows only the `METRIC` block

### Requirement: Feedback
The player SHALL present the modal, inline, and block feedback of an item and the test feedback the kernel returns.

#### Scenario: Modal feedback
- **WHEN** the kernel returns the modal feedback "Review the units of your answer" after an item is submitted
- **THEN** the player presents "Review the units of your answer" to the candidate before the candidate continues

#### Scenario: Inline feedback
- **WHEN** the kernel returns the inline feedback "Correct" for a choice after an item is submitted
- **THEN** the player shows "Correct" at that choice

#### Scenario: Block feedback
- **WHEN** the kernel returns the block feedback "Speed is distance divided by time" after an item is submitted
- **THEN** the player shows "Speed is distance divided by time" as a block in the item body, where the item places it

#### Scenario: Test feedback
- **WHEN** the kernel returns test feedback reading "Part 1 complete" at the end of a test part
- **THEN** the player shows "Part 1 complete"

### Requirement: Media
The player SHALL render an audio or a video of content as its attributes ask (INT-105), with the browser's controls where it has `controls`, starting by itself where it has `autoplay` and no support has it wait, and with the browser's controls where it has neither, as an `object` of an audio or a video type is, since nothing else would start it; and SHALL offer the caption tracks content declares for a video, each by its `label`, or else by its language.

#### Scenario: Video with captions
- **WHEN** an item holds a video with `controls` and an English caption track
- **THEN** the player shows the video with controls and offers English captions

#### Scenario: Two caption tracks in one language
- **WHEN** the video of a media interaction has two English caption tracks, of which one has the label "English, simplified"
- **THEN** the player offers "English" and "English, simplified"

#### Scenario: Recording with controls
- **WHEN** a shared stimulus holds an audio with `controls` beside one with `autoplay` and without `controls`
- **THEN** the player shows the browser's controls of the first, which play it as often as the candidate asks

#### Scenario: Recording that names no way to start it
- **WHEN** an item holds an audio with neither `controls` nor `autoplay`
- **THEN** the player shows it with the browser's controls

### Requirement: Recording that plays once
Media of content with `autoplay` and without `controls` SHALL play once, also where it has `loop`, with no control that plays it again, and none of the browser or the device that moves it: once for all the questions that show its stimulus or rubric block, and once each time the question is shown whose own it is.

#### Scenario: Recording that plays once
- **WHEN** a shared stimulus holds an audio with `autoplay` and without `controls`, and its play has ended
- **THEN** the player shows no control that plays it, and the control of its volume

#### Scenario: Return to a question with a recording of its own
- **WHEN** a candidate returns to a question whose body holds an audio with `autoplay` and without `controls`, which they heard to its end
- **THEN** the audio plays once more

### Requirement: Recording that stands still
Wherever media that plays once stands still before its end, as where the browser refuses to start it, it does not load, or the device takes the sound for a call, the player SHALL offer a control that plays it on, which the keyboard reaches and assistive technology names. The control SHALL keep the focus as the media plays, and go once the focus is elsewhere or the media ends. Where the browser refused to start it, the player SHALL say so under the control until it plays, and announce it.

#### Scenario: Recording that starts by itself, refused
- **WHEN** the browser refuses to start an audio of a shared stimulus with `autoplay` and without `controls`
- **THEN** the player offers a control named "Play" that starts it, says that the audio did not start by itself and to press "Play", until the audio plays

#### Scenario: Focus as a recording plays on
- **WHEN** the candidate presses "Play" of an audio in the body or the stimulus
- **THEN** the focus stays on that control, whose name stays too, so that a screen reader says nothing over the audio; another press neither stops the audio nor starts it anew; and as the audio ends the focus goes to the control of its volume, or keeps its place where there is none, or where an answer is recorded next

#### Scenario: Recording that starts by itself on a slow network
- **WHEN** an audio with `autoplay` and without `controls` loads for some seconds
- **THEN** no control to start it is shown meanwhile, since it starts by itself

#### Scenario: Recording that starts by itself, not loaded
- **WHEN** an audio of a shared stimulus with `autoplay` and without `controls` does not load, and the candidate presses "Play" once it can
- **THEN** the audio loads and plays, and the focus goes to the control of its volume as the audio ends

#### Scenario: Recording played on by the keyboard on a phone
- **WHEN** a candidate presses "Play" by the keyboard on an iPhone, whose browser lets no page set the volume, and then Tab
- **THEN** the focus goes to the first control after the audio

#### Scenario: Recording whose connection is lost
- **WHEN** the connection is lost while an audio with `autoplay` and without `controls` plays at 1:00, its asset URL is renewed, and the candidate presses "Play"
- **THEN** the audio plays on from 1:00, loaded from its new URL

#### Scenario: Recording that the device stops
- **WHEN** a call pauses an audio with `autoplay` and without `controls` at 0:40
- **THEN** the player offers a control named "Play", which plays the audio on from 0:40

### Requirement: Media autostart
The player SHALL start a media interaction's media on its own, as `autostart` asks, only where the interaction offers the candidate a control that pauses it, and none of the supports has it wait; otherwise the media SHALL wait for the candidate to play it, as WCAG 2.2 success criteria 1.4.2 and 2.2.2 ask of audio and of moving information that start automatically.

#### Scenario: Autostart with a pause control
- **WHEN** a media interaction with `autostart="true"` offers the control that plays and pauses its media
- **THEN** the player starts the media when the item is shown

#### Scenario: Autostart without a pause control
- **WHEN** a media interaction with `autostart="true"` names only `rewind`, or `none`, in `data-qti-media-player-controls`
- **THEN** the player does not start the media until the candidate starts it

#### Scenario: Autoplay of the media element
- **WHEN** a media interaction whose `data-qti-media-player-controls` is `none` holds an audio element that declares `autoplay`
- **THEN** the player does not start the media

### Requirement: Media autostart that waits
Where the media of an interaction with `autostart` waits for the candidate, as "Media autostart" states, or the browser refuses to start media that no person started, the player SHALL offer the candidate a control that starts it, which the keyboard reaches and assistive technology names, until its play begins, and again where that play stops before its end, and SHALL count the play it starts as the one `autostart` asked for, adding none.

#### Scenario: Autostart that waits for the candidate
- **WHEN** a media interaction with `autostart="true"` and `max-plays="1"` names `none` in `data-qti-media-player-controls`, in a browser that refuses to start media no person started
- **THEN** the player offers a control that plays the media, and once the candidate presses it the media plays and its response counts 1 play, after which the control starts no other

#### Scenario: Play that the device pauses
- **WHEN** a call pauses the media of a media interaction with `autostart="true"` and `max-plays="1"` that names `none` in `data-qti-media-player-controls`, at 0:40
- **THEN** the player offers the control again, by which the media goes on from 0:40, and its response counts 1 play

### Requirement: Control under the focus as media plays
Where a media interaction offers no control that pauses its media, the control that plays it SHALL NOT become unavailable while it has the focus and the media plays, since a screen reader would say so over the media, and a press of it meanwhile SHALL do nothing. Between two plays that `loop` adds, neither the name nor the state of the control that plays the media SHALL change.

#### Scenario: Focus on the control of media without a pause
- **WHEN** a candidate presses "Play" of a media interaction with `autostart="true"`, `loop="true"`, and `max-plays="2"` that names `none` in `data-qti-media-player-controls`, and presses it again as the media plays
- **THEN** both plays are heard whole, and the control becomes unavailable only as the second ends, or once the focus leaves it before

#### Scenario: Loop of media that may be paused
- **WHEN** a candidate presses "Play" of a media interaction with `loop="true"` and `max-plays="2"` that offers the control that plays and pauses it
- **THEN** the control is named "Pause" from the start of the first play to the end of the second

### Requirement: Recordings of a question looked back on
In a review, and wherever staff are shown a question outside an attempt, the media of its text, its passages, and its media interactions SHALL NOT start by itself, and SHALL have the browser's controls, which play it as often as anybody likes, whatever plays it allowed the candidate. A media interaction SHALL show the plays that the candidate made, and count no other.

#### Scenario: Recording heard again by a marker
- **WHEN** a marker takes a response to a question whose recording the candidate played once, which is as often as they might
- **THEN** the recording is silent until the marker plays it, plays as often as they start it, and the plays counted stay "1 / 1"

#### Scenario: Recordings in a review
- **WHEN** the kernel returns for review two questions, each with an audio with `autoplay` and without `controls`
- **THEN** neither audio starts, and the candidate plays each again with the browser's controls

### Requirement: Recordings that wait for a screen reader
While `spoken` is on with the `reading-type` `screen-reader`, whose voice says where the candidate is as a question or feedback is shown, media that would start by itself SHALL wait, at first and after it stood still, until they press the control that plays it, as "Media autostart that waits" and "Recording that stands still" have it. What `loop` adds SHALL follow without a press. The player SHALL NOT say that the media did not start by itself.

#### Scenario: Recording that waits for a screen reader
- **WHEN** a candidate for whom `spoken` is on with no `reading-type` reaches a question whose media interaction has `autostart="true"` and `max-plays="1"`, or whose stimulus or body holds an audio with `autoplay` and without `controls`
- **THEN** nothing plays, and the player offers a control named "Play" and says nothing of a start that failed; once the candidate presses it, the recording plays from its beginning, and the media interaction counts 1 play

#### Scenario: Recording with the browser's controls that waits
- **WHEN** the body holds an audio with `autoplay` and `controls`
- **THEN** nothing plays until the candidate plays it by the browser's controls

#### Scenario: Recording without a screen reader
- **WHEN** a candidate without that support reaches the same question, in a browser that lets the page start media
- **THEN** the recording starts by itself

#### Scenario: Recording that waits, heard twice
- **WHEN** the media interaction has `loop` and a `max-plays` of 2, and the candidate presses "Play" once
- **THEN** both plays are heard, and the response counts 2

#### Scenario: Recording that waits after a break
- **WHEN** the candidate takes a break at 0:40 of the recording, and returns
- **THEN** it stands at 0:40 until they press "Play", and no further play is counted

#### Scenario: Recording that waits, page loaded anew
- **WHEN** the page is loaded anew at 0:40 of the only play of a media interaction, as "Media in a page loaded anew" has it for every candidate
- **THEN** the count of plays is 1, nothing plays, and no other play is offered

#### Scenario: Recordings held from the middle of a question on
- **WHEN** a candidate turns on "Start recordings myself" while an audio in the body, a prompt, or a stimulus plays, and takes a break or meets a pause
- **THEN** the audio plays until then, and afterwards stands where it stopped until they press "Play"

### Requirement: Media autostart refused
Where the browser refuses to start the media of an interaction with `autostart`, the player SHALL say, until the media plays, that it did not start by itself and which control starts it, and announce it.

#### Scenario: Autostart the browser refuses
- **WHEN** the browser refuses to start the media of a media interaction with `autostart="true"` that offers the control that plays and pauses it
- **THEN** the media waits, the player says that it did not start by itself and to press "Play", and once the candidate presses that control it plays, the words go, and its response counts 1 play

### Requirement: Media while the attempt stands still
On a break, while a client has the attempt suspended, and while the dialog of a feedback lies over the question, its media SHALL stand still, and that of a feedback SHALL while its own dialog is closed. Nothing SHALL play it then, the browser's controls included. Afterwards it SHALL go on from the same position: by the control of its interaction or of the browser, or, where it has none that stops it and no support has it wait, on its own. That SHALL count as no further play.

#### Scenario: Recording played once
- **WHEN** a candidate takes a break at 0:40 of a recording whose `max-plays` is 1, and returns
- **THEN** the recording goes on from 0:40, and its count of plays is 1

#### Scenario: Pause during the break of a recording played once
- **WHEN** a candidate takes a break at 0:40 of a recording whose `max-plays` is 1, a client suspends the attempt meanwhile and resumes it, giving the break back or not, and the candidate returns
- **THEN** the recording goes on from 0:40, and its count of plays is 1

#### Scenario: Pause during the break of a recording that starts by itself
- **WHEN** a candidate takes a break while a recording of the text plays that starts by itself, and a client suspends the attempt meanwhile and resumes it
- **THEN** the recording is silent until the candidate asks for the question, and then goes on from where it stopped: by itself, or, while `spoken` is on with the reading type `screen-reader`, once they press "Play"

#### Scenario: Recording that plays as the attempt is paused
- **WHEN** a client suspends the attempt while a recording plays in a media interaction, the body, a prompt, or a stimulus, and resumes it later
- **THEN** the recording stops as the player learns of it, its control is unavailable and nothing else plays it meanwhile, and it goes on from where it stopped, with the count of plays that it had

#### Scenario: Recording with the browser's controls at a pause
- **WHEN** the recording that plays has the browser's controls, and the candidate presses them during the pause, and again after it
- **THEN** it plays nothing during the pause, and goes on from where it stopped at the press after it

#### Scenario: Question opened during a pause
- **WHEN** the page is opened while a client has the attempt suspended, at a question whose recording starts by itself
- **THEN** the recording is not heard until the attempt goes on, and then plays from its start

#### Scenario: Recording beneath the dialog of a feedback
- **WHEN** the dialog of a feedback opens while a recording of the question plays, and the candidate closes it
- **THEN** the recording stands still while the dialog is open, and goes on from there afterwards

#### Scenario: Recording taken out of the page as a pause begins
- **WHEN** a client suspends the attempt while its question is out of the page, and the question comes back before the attempt goes on
- **THEN** its recording stands where it stopped, with its control unavailable, and goes on from there after the pause

#### Scenario: Recording of a feedback at a pause
- **WHEN** the feedback in that dialog holds a recording of its own, and a client suspends the attempt and resumes it
- **THEN** the feedback's recording plays while the dialog is open, stops at the pause, and goes on from there after it

#### Scenario: Feedback closed while its recording plays
- **WHEN** the candidate closes the dialog of a feedback while the feedback's recording plays, and a later submission opens the dialog again
- **THEN** the recording stops as the dialog closes, nothing plays it meanwhile, and it goes on from where it stopped

### Requirement: Media in a page loaded anew
A page loaded anew does not know the position that media had reached, during a break as at any other time: the media SHALL be at its start, and the play that was stopped SHALL stay counted.

#### Scenario: Page loaded anew during a break
- **WHEN** the page is loaded anew during a break taken in the only play of a recording whose `max-plays` is 1, and the candidate returns
- **THEN** the count of plays is 1 and no other play is offered, as after the page is loaded anew without a break

### Requirement: Media of a question that stays open
Where a submission leaves the question open, as with a hint or an answer checked with tries left, the media of the question SHALL play on, or stay where it stands, without a further play and without starting again, and a recording interaction SHALL go on with its preparation or its recording. The same SHALL hold as the kernel renews the addresses of the question's files.

#### Scenario: Hint while a recording plays
- **WHEN** a recording plays in a media interaction with a `max-plays` of 1, the body, a prompt, or a stimulus, and the candidate asks for a hint and then has an answer checked
- **THEN** the hint and the feedback are shown, and the recording plays on through both, with the count of plays that it had

#### Scenario: Check, dialog, and pause at once
- **WHEN** a recording has played for 3 seconds as the candidate has an answer checked whose feedback is a dialog, a client suspends the attempt and resumes it meanwhile, and the candidate then closes the dialog
- **THEN** the recording has stood still at 3 seconds since the dialog opened, and goes on from there, at one press where it has a control, with the count of plays that it had

#### Scenario: Submission after a recording was heard
- **WHEN** the candidate has an answer checked once the recording has ended
- **THEN** the recording does not play again

#### Scenario: Hint in the prompt of a recording
- **WHEN** the hint stands in the prompt of the media interaction whose recording plays
- **THEN** the prompt shows it, and the recording plays on

#### Scenario: Feedback with the same recording
- **WHEN** the submission shows a feedback above the recording that plays, which offers the same file again
- **THEN** the question's recording plays on in its own place, and the feedback has one of its own

#### Scenario: Other recording after a submission
- **WHEN** the question has another recording after the submission than before
- **THEN** the first falls silent, and the question shows the other

#### Scenario: Next question with the same recording
- **WHEN** the candidate moves on to a question whose own body holds the same recording
- **THEN** the recording of the question left falls silent, and that of the next is at its start

#### Scenario: Addresses renewed while a recording plays
- **WHEN** the kernel renews the addresses of the files of a question that holds a portable custom interaction, whose frame is built anew for it, and a recording that plays
- **THEN** the recording plays on

#### Scenario: Hint while an answer is recorded
- **WHEN** the candidate asks for two hints while their spoken answer is recorded
- **THEN** it is recorded on through both, and the response holds what was said before, between, and after them

#### Scenario: Hint during the preparation
- **WHEN** the candidate asks for a hint 5 seconds into a preparation of 20 seconds
- **THEN** the preparation counts on from 15

### Requirement: Content stylesheets
The player SHALL apply a stylesheet content declares to that item's content and to nothing outside it, the player's own controls included, also those it shows within the content. It SHALL apply one that a modal feedback, a test feedback, or a rubric block of the test declares to that block alone, after those of the item that holds it.

#### Scenario: Content stylesheet
- **WHEN** an item declares a stylesheet whose rule `.slice-backdrop { background-color: rgb(10, 12, 32); }` matches an element of the item, and an element of the host page also has the class `slice-backdrop`
- **THEN** the item's element has the background colour `rgb(10, 12, 32)` and the host page's element does not

#### Scenario: Font of a content stylesheet in an Arabic item
- **WHEN** an item in Arabic declares a stylesheet whose rule `.passage { font-family: Georgia; line-height: 3; }` matches a box that holds a paragraph
- **THEN** the box and the paragraph have that font and that line height, as in an item in Indonesian

#### Scenario: Content stylesheet and the player's controls
- **WHEN** an item that holds modal feedback declares a stylesheet whose rule is `button { display: none !important; }`, and read-aloud, the glossary, and braille are turned on for a term whose cards hold a definition and a braille file
- **THEN** the player shows its read-aloud control, the button that closes the modal feedback, the control that shows the definition, and the one that downloads the file

#### Scenario: Stylesheet of feedback
- **WHEN** a modal feedback, a test feedback, and a rubric block of the test each declare a stylesheet with a rule for `.mark`, and each holds an element of that class, as does the item
- **THEN** each of the three has the look of its own stylesheet, and the item's element that of none

### Requirement: Objects in content
The player SHALL show an `object` of content that declares an `image/*` type other than `image/svg+xml` as an `img` whose alternative text is the object's fallback text, one that declares an `audio/*` or `video/*` type as an `audio` or `video` element with controls, and any other `object` as its fallback content: a browser renders an `object` by whatever media type its server sends, a web page included, and an SVG image can run script.

#### Scenario: Object embedding a web page
- **WHEN** an item body holds an `object` with `data="https://example.org/page"`, the `type` `text/html`, and fallback text
- **THEN** the player shows the fallback text and loads nothing from `https://example.org`

#### Scenario: Object showing an image
- **WHEN** an item body holds an `object` with the `type` `image/png`, `data` naming a PNG asset of its package, and the fallback text "An orbit"
- **THEN** the player shows the image as an `img` whose alternative text is "An orbit"

#### Scenario: Object with an SVG image
- **WHEN** an item body holds an `object` with the `type` `image/svg+xml`, `data` naming an SVG asset of its package, and fallback text
- **THEN** the player shows the fallback text and loads nothing from `data`

#### Scenario: Object with audio
- **WHEN** an item body holds an `object` with the `type` `audio/mpeg` and `data` naming an MP3 asset of its package
- **THEN** the player shows an `audio` element with controls playing that asset

### Requirement: Content loads from the kernel alone
The player SHALL load no file that content names at another origin than the kernel's, and SHALL show the content without it: an item created through the API may name one, which no package holds, and another site would learn who is shown the item. What a stylesheet names is loaded by the browser, and is left to `specs/qti/content-packages` "Stylesheets load files of the package", which an uploaded one keeps too.

#### Scenario: Content that names a file at another site
- **WHEN** an item names `https://other.example/file` as a stylesheet, and in each element of its body by which a browser loads a file
- **THEN** the player gives the page no element that names `other.example`

### Requirement: Links in content
The player SHALL show an `a` element of content as its content, neither following nor exposing its `href`: following a link would take the candidate out of the attempt into a browsing context no sandbox contains.

#### Scenario: Link in an item body
- **WHEN** an item body holds `<a href="https://example.org/mercury">Mercury</a>`
- **THEN** the player shows the text "Mercury", which is no link and carries no `href`

### Requirement: Simple interactions
The player SHALL render the choice, order, associate, match, and gap match interactions, each honouring its declared constraints and producing the response its response declaration defines.

#### Scenario: Choice
- **WHEN** a candidate selects two choices of a choice interaction with `max-choices="2"`
- **THEN** the response sent holds those two identifiers and a third choice cannot be selected

#### Scenario: Order
- **WHEN** a candidate arranges the choices `A`, `B`, and `C` of an order interaction as `C`, `A`, `B`
- **THEN** the response sent is the ordered list `C`, `A`, `B`

#### Scenario: Associate
- **WHEN** a candidate pairs the choices `A` and `B` of an associate interaction
- **THEN** the response sent holds the pair `A B`

#### Scenario: Match
- **WHEN** a candidate associates `M` with `R1` and `L` with `R2` in a match interaction with `max-associations="2"`
- **THEN** the response sent holds the directed pairs `M R1` and `L R2`, and a third association cannot be made

#### Scenario: Gap match
- **WHEN** a candidate places the choice `G1` in the gap `GAP2`
- **THEN** the response sent holds the directed pair `G1 GAP2`

### Requirement: Text-based interactions
The player SHALL render the inline choice, text entry, extended text, and hottext interactions, each honouring its declared constraints and producing the response its response declaration defines. A text entry SHALL give the text without the white space around it, which a candidate does not see and the keyboard of a phone adds after a word it suggests, and with one space for the spaces, tabs, and no-break spaces between two words. An ideographic space SHALL stay as typed.

#### Scenario: Inline choice
- **WHEN** a candidate picks the option `Y` of an inline choice interaction
- **THEN** the response sent holds `Y`

#### Scenario: Text entry
- **WHEN** a candidate types into a text entry interaction with `expected-length="10"`
- **THEN** the field is sized for ten characters and the response sent is the text typed

#### Scenario: White space around a text entry
- **WHEN** a candidate types " Olympus Mons " into a text entry
- **THEN** the response sent is "Olympus Mons", and the field shows the text as typed

#### Scenario: White space between the words of a text entry
- **WHEN** a candidate types "Olympus Mons" into a text entry with two spaces between the words, or with a no-break space
- **THEN** the response sent has one plain space there, and the field shows the text as typed

#### Scenario: Extended text
- **WHEN** a candidate types several paragraphs into an extended text interaction
- **THEN** the response sent is the text with its line breaks

#### Scenario: Hottext
- **WHEN** a candidate selects the hottext `W2`
- **THEN** the response sent holds `W2`

### Requirement: Options that text alone shows
An option of an inline choice and a text placed on a hotspot SHALL give an image by its alternative text, and a formula on one line, a fraction as `1/2`, a cube root as `∛8`, and the bold letter of a vector as `𝐯`. They SHALL write a superscript and a subscript in the characters that Unicode names so, as in `10²` and `H₂O`, and one that these cannot write after `^` or `_`, as in `2^x` and `x^(n/2)`. The raised end of an ordinal or an abbreviation, as of 1st, SHALL keep its letters.

#### Scenario: Options that are a picture and a formula
- **WHEN** the options of an inline choice are a picture with the alternative text "a full cup" and the formula 12½ before "ml"
- **THEN** the list offers "a full cup" and "12 1/2 ml"

#### Scenario: Options that differ by the alphabet of a letter
- **WHEN** two options of an inline choice are the formula of a plain v, and that of a v whose `mathvariant` is `bold`
- **THEN** the list offers "v" and "𝐯"

#### Scenario: Options that are powers
- **WHEN** the options of an inline choice are 10<sup>2</sup>, 10<sup>−4</sup>, 2<sup>x</sup>, and 1<sup>st</sup>
- **THEN** the list offers "10²", "10⁻⁴", "2^x", and "1st"

#### Scenario: Options that are roots
- **WHEN** the options of an inline choice are the square root, the cube root, and the fifth root of 8 in MathML
- **THEN** the list offers "√8", "∛8", and "8^(1/5)"

#### Scenario: Option that is a sum in columns
- **WHEN** an option of an inline choice is an `mstack` of 424 and an `msrow` of + and 33
- **THEN** the list offers "424; +33"

### Requirement: Dashes in a text entry
In the field of a text entry interaction whose `data-length-hint` is `dashes` and whose `expected-length` is from 1 to 20, the player SHALL show a dash for each of those characters that is not typed yet, a space or a punctuation mark included, and SHALL give their number as the field's description for assistive technology. White space that the response leaves out counts for no character. The field SHALL take a text of any length.

#### Scenario: Dashes for missing characters
- **WHEN** the text "blo" stands before a text entry interaction with dashes and `expected-length="5"`, and a candidate types "sso" into it
- **THEN** the field showed five dashes before, and shows "sso" and two dashes after

#### Scenario: More characters than dashes
- **WHEN** a candidate types "ssoms" into a text entry interaction with dashes and `expected-length="2"`
- **THEN** the field shows no dash, and the response sent is "ssoms"

#### Scenario: Dashes read by a screen reader
- **WHEN** a screen reader user reaches an empty text entry interaction with dashes and `expected-length="5"`
- **THEN** the field is described as "5 characters", and no dash is read

### Requirement: Room for dashes
Where the dashes of a text entry have no room in its field, the player SHALL say the number of characters beside the field in their place.

#### Scenario: Dashes without room
- **WHEN** a text entry interaction with dashes and `expected-length="20"` is shown 320 CSS pixels wide with its text at twice its size
- **THEN** "20 characters" stands beside the field, and no dash is shown

### Requirement: Graphical interactions
The player SHALL render the hotspot, select point, graphic order, graphic associate, graphic gap match, and position object interactions over their images, each honouring its declared constraints and producing the response its response declaration defines. Where hotspots overlap, the one listed first SHALL hide the others. A point marked where one is marked already SHALL change nothing.

#### Scenario: Hotspot
- **WHEN** a candidate selects the hotspot `H3`
- **THEN** the response sent holds `H3`

#### Scenario: Overlapping hotspots
- **WHEN** an interaction lists the hotspot `H1`, a circle, before `H2`, whose shape is the whole image, and a candidate points inside the circle
- **THEN** the response sent holds `H1`

#### Scenario: Select point
- **WHEN** a candidate marks the point 120 pixels from the left and 80 pixels from the top of a 400 by 300 image shown at 800 by 600 CSS pixels
- **THEN** the response sent holds the point `60 40` in the image's coordinate space

#### Scenario: Point marked by a double click
- **WHEN** a candidate double-clicks one place of the image of a select point interaction whose `max-choices` is 3
- **THEN** the response sent holds that point once

#### Scenario: Graphic order
- **WHEN** a candidate orders the hotspots `H1`, `H2`, and `H3` of a graphic order interaction as `H2`, `H1`, `H3`
- **THEN** the response sent is the ordered list `H2`, `H1`, `H3`

#### Scenario: Maximum of an order without a minimum
- **WHEN** a graphic order interaction of three hotspots declares `max-choices="2"` and no `min-choices`
- **THEN** the candidate orders all three

#### Scenario: Graphic associate
- **WHEN** a candidate connects the hotspots `H1` and `H3`
- **THEN** the response sent holds the pair `H1 H3`

#### Scenario: Graphic gap match
- **WHEN** a candidate places the gap choice `IMG1` on the hotspot `H2`
- **THEN** the response sent holds the directed pair `IMG1 H2`

#### Scenario: Position object
- **WHEN** a candidate places the object at 200 pixels from the left and 150 pixels from the top of a stage image shown at its natural size
- **THEN** the response sent holds the point `200 150`

#### Scenario: Objects of several interactions on one stage
- **WHEN** two position object interactions share one stage, and the candidate has placed the object of each
- **THEN** each interaction shows both objects where they stand

### Requirement: Points of a picture where it is drawn
A point that a candidate marks, the point under an object that they drop, and a hotspot SHALL be those of the pictures where they are drawn, whatever size, place, or `object-fit` a stylesheet of the content gives these, and whenever that stylesheet loads.

#### Scenario: Image that a stylesheet sets apart
- **WHEN** a stylesheet of the content gives an image of 400 by 300 units a margin of 8 CSS pixels, and a candidate presses it at its point 80, 290
- **THEN** the response sent holds the point `80 290`, and the mark stands where the candidate pressed, as also in an item in Arabic, whose lines are higher

#### Scenario: Picture drawn in a part of its box
- **WHEN** a stylesheet of the content shows an image of 400 by 300 units with `object-fit: contain` in a box of 600 by 300 CSS pixels, and a candidate presses it where its point 80, 120 is drawn
- **THEN** the response sent holds the point `80 120`, and the mark stands where the candidate pressed

#### Scenario: Drawing of another shape than its declared size
- **WHEN** an image declares 400 by 300 units, its file is a drawing twice as wide as high, which a browser shows in the middle of that box, and a candidate presses the box at its point 300, 210
- **THEN** the response sent holds the point `300 210`

#### Scenario: Stylesheet that loads after the picture
- **WHEN** that stylesheet loads once the picture is shown in its box, whose size stays, and the candidate then presses it where its point 80, 120 is drawn
- **THEN** the response sent holds the point `80 120`, and the mark stands where the candidate pressed

#### Scenario: Object whose picture is drawn in a part of its box
- **WHEN** a stylesheet of the content draws the picture of an object of 40 by 40 units at the left end of a box of 80 by 40 CSS pixels, and a candidate drops it with its centre on the point 100, 100 of the stage
- **THEN** the response sent holds the point `100 100`

### Requirement: Answer that the next replaces
Where an interaction takes one choice, hotspot, hottext, or point at most, whatever the cardinality of its response (INT-130), the next that a candidate chooses SHALL take the place of the last, and its choices SHALL be radio buttons. So SHALL the next match of a choice of the first set whose `match-max` is 1, the next choice placed in a gap that takes one, and, where the interaction takes one pair in all, the next pair, once its second choice is pressed.

#### Scenario: One choice replaced
- **WHEN** a candidate selects `A` and then `B` in a choice interaction whose `max-choices` is 1 and whose response has multiple cardinality
- **THEN** the response sent holds `B` alone

#### Scenario: Match changed
- **WHEN** a candidate matches the statement `S1`, whose `match-max` is 1, with `TRUE` and then with `FALSE`, in a match interaction that has as many matches as its `max-associations` allows
- **THEN** the response sent holds `S1 FALSE` in place of `S1 TRUE`

#### Scenario: Choice of a filled gap replaced
- **WHEN** a candidate places the choice `G3` in the gap `GAP1`, which holds `G1`, in a gap match interaction that has as many gaps filled as its `max-associations` allows
- **THEN** the response sent holds `G3 GAP1` in place of `G1 GAP1`

#### Scenario: One pair replaced
- **WHEN** a candidate pairs `A` with `B`, and then `C` with `D`, in an associate interaction whose `max-associations` is 1
- **THEN** the response sent holds `A B` until they press `D`, and then `C D` alone

### Requirement: Choice already used
An interaction SHALL refuse a choice that takes part in as many matches, pairs, or gaps as it may, changing nothing, and SHALL say so, of a match or a pair with the name of what holds it. The candidate SHALL be able to free it: by pressing the match again, by the control beside the pair, or by pressing the gap, which gives back the choice placed last and tells a screen reader its name. Where choices of the first set compete for one of the second, the arrow keys SHALL move the focus alone.

#### Scenario: Match with a choice taken elsewhere
- **WHEN** a candidate matches `S2` with `C1`, whose `match-max` is 1 and which `S1` holds
- **THEN** nothing changes, and the interaction says that `C1` is already matched with `S1`, which gives it back at a second press on that match

#### Scenario: Arabic choice named by an English message
- **WHEN** the interface is in English and a candidate pairs the choice "المريخ" again, which may be matched once and is matched with "فوبوس"
- **THEN** the interaction says "The choice “المريخ” is already matched with “فوبوس”.", which reads from left to right however the question is laid out

#### Scenario: Arrow keys over a choice already used
- **WHEN** a candidate moves by the arrow keys from `C1`, which `S1` holds, to `C2` in the row of `S2`, and presses the space bar
- **THEN** the interaction refuses nothing on the way, and the response sent holds `S2 C2` beside `S1 C1`

#### Scenario: Last of several choices taken out
- **WHEN** a candidate presses a hotspot of a graphic gap match interaction that holds `IMG1` and then `IMG2`
- **THEN** the response sent holds `IMG1` there alone, and a screen reader hears that `IMG2` was taken out

### Requirement: Answer taken back
An interaction whose answer a candidate replaces but cannot undo, being a choice, hottext, hotspot, or match interaction answered by radio buttons, a slider, an order of every choice, a drawing, or an upload, SHALL offer a control beneath it, once it has an answer, that gives the response no value. Its place SHALL be kept while it does not show. It SHALL NOT be offered where a minimum asks for an answer, or once the item takes none.

#### Scenario: Answer cleared
- **WHEN** a candidate chooses `B` of a choice interaction whose `max-choices` is 1, and then presses Enter twice on "Clear my answer"
- **THEN** the response sent is NULL, the list of questions shows the question as not answered, a screen reader hears that the answer is cleared, and the focus is on `B`, which is not chosen

#### Scenario: Place of the control that clears
- **WHEN** a candidate answers a match interaction whose choices of the first set take one match each, and clears the answer
- **THEN** what stands beneath the question stays where it was before the answer, with it, and after it

#### Scenario: Answer that a minimum asks for
- **WHEN** a choice interaction declares `min-choices="1"` and `max-choices="1"`
- **THEN** it offers no control that clears the answer

#### Scenario: Answer that is taken no more
- **WHEN** the time of an item runs out after the candidate has chosen an option, and the attempt is reviewed later
- **THEN** the control that clears the answer goes as the item closes, its place kept, and the review has neither

### Requirement: Order that nobody has moved
While the response to an order interaction without `min-choices` is NULL, the player SHALL say beneath the choices that the order shown is not the candidate's answer yet, and SHALL offer a control that gives it as it stands, or, once the answer is cleared, the one that restores it.

#### Scenario: Order that is right as it is presented
- **WHEN** the choices of an order interaction are presented in an order that the candidate finds right, and they press "Answer with this order"
- **THEN** the response sent is the order as presented, and the player says that it is their answer

### Requirement: Cleared answer restored
Where giving an answer again takes more than one press, being a match interaction, an order, a drawing the canvas shows, or an upload whose file the page holds, the control that cleared it SHALL keep the focus and offer to restore it, until the next answer. Elsewhere the focus SHALL move to what held the answer. The second of two presses that belong together SHALL do nothing.

#### Scenario: Statements cleared by a slip
- **WHEN** a candidate has judged ten statements of a match interaction, and presses "Clear my answer" and then "Bring my answer back"
- **THEN** the response sent holds the ten judgements again

#### Scenario: Order cleared
- **WHEN** a candidate moves a choice of an order interaction without `min-choices`, and clears the answer
- **THEN** the response sent is NULL, and the choices stand in the order in which they were presented

#### Scenario: Drawing cleared by a slip
- **WHEN** a candidate clears a drawing of two lines, and presses the control again
- **THEN** the canvas shows the two lines again, and so does the file of the response

#### Scenario: File cleared
- **WHEN** a candidate clears an upload, and restores it, on the page where they chose the file
- **THEN** the kernel no longer holds the file once it is cleared, and holds it again once it is restored

### Requirement: Other interactions
The player SHALL render the slider, media, drawing, upload, and end-attempt interactions, each honouring its declared constraints and producing the response its response declaration defines. A drawing SHALL be a file in the format of the canvas's image or, where the browser does not write that format, in PNG.

A slider SHALL name the two ends of its range, each step where `step-label` asks for it and the labels have room as shown and at 320 CSS pixels, and the value chosen, or that there is none.

#### Scenario: Scale of a slider
- **WHEN** an item holds a slider from 0 to 10 whose step is 2 and whose `step-label` is true
- **THEN** the player shows 0, 2, 4, 6, 8, and 10 at their places along the range, and says that there is no answer until the candidate chooses a value

#### Scenario: Slider with more steps than its scale has room for
- **WHEN** an item holds a slider from 0 to 1,000 whose step is 1 and whose `step-label` is true
- **THEN** the player names 0 and 1,000 alone

#### Scenario: Labels of a scale in larger text
- **WHEN** a slider from 100 to 900 whose step is 100 and whose `step-label` is true is shown at 360 CSS pixels in text of twice the size
- **THEN** the player names 100 and 900 alone, and each step again once the text has its own size

#### Scenario: Negative number in a right-to-left question
- **WHEN** a question laid out right to left has a slider from -10 to 10, the interface is in English, and the candidate chooses -5
- **THEN** the slider shows "-5", its sign left of the number, and names the lower end "-10"

#### Scenario: Pointer released over a slider
- **WHEN** a candidate selects words of a question with the pointer, and releases it over the range of a slider that has no answer
- **THEN** the slider has none still

#### Scenario: Page scrolled past a slider
- **WHEN** a finger lands on the range of a slider and moves up, so that the page scrolls
- **THEN** the slider has no answer still, or the one that it had

#### Scenario: Slider
- **WHEN** a candidate moves a slider whose step is 2 to the value 6
- **THEN** the response sent is 6 and values between steps cannot be chosen

#### Scenario: Media with a play limit
- **WHEN** a media interaction declares `max-plays="2"` and the candidate has played it twice
- **THEN** the player offers no further play and the kernel records 2 plays

#### Scenario: Recording taken back by the phone's own controls
- **WHEN** a candidate moves a recording that may be heard once from 0:17 to 0:00, by the bar that the phone shows on its locked glass
- **THEN** the recording goes on from 0:17

#### Scenario: Loop of the media element
- **WHEN** a media interaction declares `max-plays="1"`, its audio element declares `loop`, and the candidate plays it
- **THEN** the media plays once to its end and the player offers no further play

#### Scenario: Drawing
- **WHEN** a candidate draws on the canvas of a drawing interaction
- **THEN** the response sent is an image file in the format of the original canvas image

#### Scenario: Drawing on an image no browser writes
- **WHEN** a candidate draws on the canvas of a drawing interaction whose image is an SVG
- **THEN** the response sent is a PNG file of the image and the lines, which the kernel records

#### Scenario: Upload
- **WHEN** a candidate chooses a file for an upload interaction
- **THEN** the file is uploaded and the response sent refers to it

#### Scenario: File of a type that the browser does not know
- **WHEN** a candidate chooses "moons.ipynb", for which the browser knows no type, in an upload interaction that accepts `application/x-ipynb+json`
- **THEN** the file is uploaded as one of that type

### Requirement: Line of a drawing taken back
A drawing interaction SHALL offer a control that takes back the last line drawn on the canvas as it is shown, and SHALL say so. Once nothing is left of a drawing, the response SHALL have no value.

#### Scenario: Line drawn by a swipe
- **WHEN** a candidate who has drawn two lines draws a third by a swipe that was meant to scroll the page, and presses "Take back the last line"
- **THEN** the canvas and the file of the response hold the two lines alone

### Requirement: End attempt and the submission mode
An end-attempt interaction SHALL submit the item only in a test part with individual submission, as the item view's `submission_mode` states; in a test part with simultaneous submission, whose responses are processed when it ends, activating it SHALL submit nothing. Two presses at once SHALL submit once.

#### Scenario: End attempt
- **WHEN** a candidate activates an end-attempt interaction in a test part with individual submission
- **THEN** the response sent for its response variable is `true` and the item is submitted

#### Scenario: End attempt pressed twice
- **WHEN** a candidate double-clicks an end-attempt interaction that shows a hint, or presses Enter twice at once on it
- **THEN** the item is submitted once

#### Scenario: End attempt in a part that submits simultaneously
- **WHEN** a candidate activates an end-attempt interaction in a test part with simultaneous submission
- **THEN** the player sends no submission and the item stays open

### Requirement: QTI shared vocabulary and CSS classes
The player SHALL apply the presentation defined by the QTI 3 shared interaction vocabulary and shared CSS classes when content uses them. It SHALL refuse a selection past an interaction's maximum, showing beside the interaction the message content declares in `data-max-selections-message`.

#### Scenario: Stacked choice orientation
- **WHEN** a choice interaction carries the class `qti-choices-stacking-3`
- **THEN** its choices are laid out in three columns, or in as many as there is room for on a narrower screen

#### Scenario: Underlined comma
- **WHEN** a comma or a semicolon has the class `qti-underline`
- **THEN** its underline is seen beneath it from one side to the other

#### Scenario: Message past the maximum
- **WHEN** a candidate tries to select a third choice of a choice interaction whose `max-choices` is 2 and whose `data-max-selections-message` is "Choose at most two answers"
- **THEN** the choice stays unselected and the player shows "Choose at most two answers" beside the interaction

### Requirement: Statements shown as a table
The player SHALL show a match interaction of the class `qti-match-tabular` as a table while its columns have room: the choices of its second set as headings, which `qti-header-hidden` leaves to a screen reader and the read-aloud, `data-first-column-header` above those of the first, and in each cell a radio button where the row takes one match, or else a checkbox. A press anywhere in a cell SHALL reach its control. Without room, the player SHALL show it as one without the class.

#### Scenario: Statements in a table
- **WHEN** a match interaction of the class `qti-match-tabular`, whose `data-first-column-header` is "Pernyataan", asks of four statements whether each is "Benar" or "Salah", on a screen 1280 CSS pixels wide
- **THEN** "Pernyataan", "Benar", and "Salah" stand once, side by side above the statements, and each statement has a radio button beneath "Benar" and one beneath "Salah"

#### Scenario: Statements without room for a table
- **WHEN** the same question is shown on a phone, 390 or 320 CSS pixels wide
- **THEN** each statement has "Benar" and "Salah" beneath it, and nothing scrolls sideways

#### Scenario: Statements in a box as wide as its content
- **WHEN** a table of four answers stands in a cell of an HTML table, on a phone 390 CSS pixels wide that is then turned to a width of 844
- **THEN** the statements have their answers beneath them, within the width of the question, and are a table once the phone is turned

#### Scenario: Table that loses its room
- **WHEN** a candidate has pressed "Salah" beside the second statement, and the text grows until the table has no room
- **THEN** the second statement shows "Salah" chosen beneath it, with the focus still on it, and the table is back once the text shrinks again

#### Scenario: Table that brings the scrollbar that takes its room
- **WHEN** a table makes the page higher than the screen, and has no room beside the scrollbar that comes
- **THEN** each statement has its answers beneath it, though the scrollbar goes, and the table is back once it has room beside one

#### Scenario: Statements that take several answers
- **WHEN** a choice of the first set of such a table has a `match-max` of 2, and a candidate presses the cells of two columns in its row
- **THEN** both checkboxes are checked, and the response sent holds the two pairs

#### Scenario: Headings hidden by the content
- **WHEN** the table is of the class `qti-header-hidden` too
- **THEN** no line of headings is seen, and a screen reader still names each cell by its column

### Requirement: Headings of a table kept in sight
The headings of such a table SHALL stay in sight while its rows are scrolled, below what the host keeps in sight above the question, which the player states for its bar. They SHALL hide no control that has the focus (WCAG 2.2 success criterion 2.4.11): headings higher than three lines of text SHALL go by with the rows, and so SHALL all on a screen less than 480 CSS pixels high.

#### Scenario: Headings of a table longer than the screen
- **WHEN** a candidate scrolls through a table of thirty statements in the player, whose headings have one line or three, in text of the usual size or twice as large, or the whole question magnified to 200 %, and moves the focus back up from row to row
- **THEN** the headings stay in sight below the player's bar, and the control that has the focus is beneath neither

#### Scenario: Headings too high to keep in sight
- **WHEN** a heading of the same table has four lines, and the candidate does the same
- **THEN** the headings go by with the rows, and the control that has the focus is in sight

#### Scenario: Headings on a low screen
- **WHEN** the same table with headings of one line is scrolled on a screen 400 CSS pixels high
- **THEN** the headings go by with the rows

### Requirement: Side of the choices to match
In a match interaction that is no table, each choice of the first set SHALL stand above its controls, or on the side of them that the class `qti-choices-<side>` names where both have room, and SHALL be read before them.

#### Scenario: Choices to the right of what they match
- **WHEN** a match interaction without `qti-match-tabular` is of the class `qti-choices-right`, on a screen 1280 CSS pixels wide
- **THEN** each choice of its first set stands to the right of its controls, and comes before them for a screen reader

### Requirement: Choices put in order side by side
The player SHALL show the choices of an order interaction side by side where its class `qti-orientation-horizontal`, or without a class of an orientation its `orientation`, asks for it, while all have room on one line. The controls that move a choice SHALL then be named for the sides they move it to, and a choice dragged SHALL go before or after the one it is dropped on by the side of it. Without room, the choices SHALL stand one under another, and move up and down.

#### Scenario: Order side by side
- **WHEN** a candidate presses "Left" twice on "Venus", the last of "Earth", "Mars", and "Venus", which stand side by side
- **THEN** the response sent is "Venus", "Earth", "Mars", and the focus stays on that control

#### Scenario: Order without room side by side
- **WHEN** the same question is shown 320 CSS pixels wide
- **THEN** the choices stand one under another, and "Up" and "Down" move them

#### Scenario: Order side by side from right to left
- **WHEN** a question in Arabic shows three choices side by side in an interface in English
- **THEN** the first stands at the right, and "Left" moves it to the second place

### Requirement: Answer that is only read shown as text
The player SHALL show a response to an extended text interaction that is read-only from the first, as in a review or to a marker, as text of the page: whole, with its line breaks, selectable, named by the interaction's prompt for assistive technology, with a line along its start that tells it from the question, and with no look of a field. Where there is no response it SHALL say so. A field SHALL stay a field of its height while the attempt is suspended.

#### Scenario: Answer that is only read
- **WHEN** a response of 60 paragraphs to an extended text interaction of 3 expected lines is shown read-only
- **THEN** the whole text stands on the page beside its line, with neither a frame, a corner to resize it, nor a scroll bar of its own

### Requirement: What is typed is given once for a pause
The player SHALL give the attempt controller the text a candidate types once no key has followed for 1 second, and at least every 5 seconds while they type, so that what is typed is held on the device at most 5 seconds later. It SHALL give a drawing as a dragged line ends, and points added to a line in the same way as text, and at once as their line ends.

#### Scenario: Typing without a pause
- **WHEN** a candidate types 200 characters into an extended text interaction at 4 a second, and then stops
- **THEN** the response is given 10 times, every 5 seconds, and the last one holds the 200 characters

#### Scenario: Pause in typing
- **WHEN** a candidate types two characters and then none for a second
- **THEN** the response is given once, with both

#### Scenario: Line drawn by points
- **WHEN** a candidate adds two points to a line of a drawing interaction and then none for a second, adds a third, and ends the line
- **THEN** the drawing is given once after the pause, and once as the line ends

### Requirement: Nothing given that the candidate did not see
A drawing interaction SHALL take no line until the canvas shows its image and the drawing the response holds, without either of which the drawing would be recorded. An upload interaction SHALL say, as a status, that a file is being read. A text entry SHALL have the keyboard of the device capitalise nothing by itself, as its text may be scored by its case.

#### Scenario: Drawing over a file still to come
- **WHEN** a candidate returns to a drawing whose file has not arrived from the kernel, and draws
- **THEN** the canvas takes no line until it shows the drawing, and then records the drawing with the line

#### Scenario: Drawing on an image that does not load
- **WHEN** the image of a canvas does not load, and the candidate draws on it
- **THEN** the canvas takes no line, and the player reports the image

#### Scenario: File being read
- **WHEN** a candidate chooses a file that takes a moment to read
- **THEN** the interaction says that it reads the file, and the player that an answer is being saved, until the file is given

#### Scenario: Text entry on a phone
- **WHEN** an item shows a text entry interaction on a device whose keyboard starts each field with a capital
- **THEN** its field carries `autocapitalize="off"`

### Requirement: Numbers that a candidate types
A text interaction bound to a number SHALL give no answer for a text that is no such number, nor for one that may be two: a decimal of the form 1.500 where the language of the content or of the interface marks thousands with a point. It SHALL say beside the field that the text is not saved, and how to write it, until the candidate changes it. It SHALL take a dash as the minus sign, and a space after it. The first field of an item for a decimal SHALL say from the start how a number is written.

#### Scenario: Text that is no number
- **WHEN** a candidate types "3,7" into a text entry bound to a float
- **THEN** the interaction says that this is not saved, and to write the number alone, as in 1500 or 3.7, without a unit or a mark for thousands, until the candidate changes it

#### Scenario: Whole number written with a mark of thousands
- **WHEN** a candidate types "1.540" into a text entry bound to an integer
- **THEN** the interaction says that this is not saved, and to write a whole number in its digits alone, as in 1500, until the candidate changes it

#### Scenario: Minus sign of a phone
- **WHEN** candidates type `−5`, `–5`, and `- 5` into a text entry bound to an integer
- **THEN** each response is -5

#### Scenario: Whole number of a question in another number base
- **WHEN** a candidate types "12" into a text entry bound to an integer whose `base` is 2
- **THEN** the interaction says that this is not saved, and to write a whole number in its digits alone, as in 10111011100, which it takes

#### Scenario: Number whose point may mark thousands
- **WHEN** a candidate types "1.500", and then "3.142", into a text entry bound to a float in an Indonesian question
- **THEN** the interaction gives no answer, and asks for 1500 or 1.5, and then for 3142 or 3.1420, and takes each of the four

#### Scenario: How a number is written
- **WHEN** a question holds two text entries bound to floats
- **THEN** the first says from the start that a number is written as in 1500 or 3.7, within the width of the question at 320 CSS pixels, and describes its field by it

### Requirement: Numbers typed as a text
A text entry bound to a string whose `data-takes` is `number` SHALL do as one bound to a decimal does, but SHALL give the text itself, and SHALL take a comma before decimals as well, thousands parted by a space, by `٬`, or by the other of the two marks, but not after zeros alone, and the digits of full width, of Arabic, and of Persian and Urdu. It SHALL ask which of two numbers is meant by 1.500 and by 1,500, whatever the language. Another value SHALL change nothing.

#### Scenario: Answer with a unit in a field for a number
- **WHEN** a candidate types "2,5 cm", "½", and "50%" into such a text entry, and then "2,5"
- **THEN** the interaction says of the first three that they are not saved, and to write the number alone, as in 1500 or 3.7, without a unit or a mark for thousands, and gives the response "2,5"

#### Scenario: Number that the question would not read
- **WHEN** a candidate types into such a text entry "0 002,5", "1.234٫5", and "1 234,5" with a thin space for its space
- **THEN** the interaction says of each that it is not saved, and how to write it, and gives no response

#### Scenario: Mark that may part thousands
- **WHEN** candidates type "1.500" and "1,500" into such a text entry of an English question, and of an Indonesian one
- **THEN** the interaction gives no answer, asks each for 1500 or 1.5, and takes either of the two

### Requirement: Drawing that the kernel holds
Where the response of a drawing interaction names a file without its bytes, as the kernel gives a drawing recorded before, the interaction SHALL ask its host for them, and SHALL say that the drawing is loading until the canvas shows it. A drawing recorded by another page of the attempt SHALL take the place of the lines drawn on this one, except where one of them is still to be recorded, which is the later answer.

#### Scenario: Drawing on its way
- **WHEN** a response names a drawing whose bytes take a moment to come
- **THEN** the interaction says that the drawing is loading, and then shows it

#### Scenario: Drawing of another page
- **WHEN** a candidate has drawn a line, another page of the attempt records a drawing of its own, and the candidate then draws a second line
- **THEN** the canvas shows the other page's drawing without the first line, and the response holds that drawing with the second line

#### Scenario: Line under way as another page records
- **WHEN** another page's drawing comes before a line drawn on this one is recorded
- **THEN** the canvas keeps the line, and the response becomes the canvas of this page

#### Scenario: Drawing under a policy of the page
- **WHEN** the content security policy of the page allows images of its own origin alone
- **THEN** the canvas shows the drawing

### Requirement: Drawing that does not come
Where the bytes of a recorded drawing do not come, or are no image, the drawing interaction SHALL say so, since a canvas without the drawing looks like an answer never given, to the candidate as to a marker. It SHALL offer a control that asks for them again, and SHALL ask again itself once the connection is back. The candidate SHALL be able to clear the canvas instead, and to draw anew.

#### Scenario: Drawing asked for again
- **WHEN** the bytes of a drawing do not come, and the candidate tries again once they can
- **THEN** the interaction says that part of the question cannot be shown, and then shows the drawing, with the focus on the canvas

#### Scenario: Drawing given up
- **WHEN** the bytes of a drawing do not come, and the candidate clears the canvas and draws
- **THEN** the response is what they drew

### Requirement: Feedback told again
The player SHALL open the modal feedback of an item after each submission that the kernel answers with feedback, also where it is the same as before, with the focus on the title of the dialog, which is the feedback's own where it has one, and its start in sight. It SHALL describe the dialog by a feedback of one paragraph, in the item's language, and leave any other, such as one with a table or a formula, to be read part by part.

#### Scenario: The same feedback again
- **WHEN** a candidate submits a second wrong answer, and the kernel answers with the same modal feedback
- **THEN** the dialog opens again

#### Scenario: Feedback longer than the screen
- **WHEN** the kernel answers with modal feedback that holds a table and is longer than the screen
- **THEN** the dialog shows its start, with the focus on its title, in sight, and Tab leads to the button that closes it
- **AND** a screen reader is told no description of the dialog, and reads the table as a table

### Requirement: Files on a poor network
Once the connection was lost and is back, the player SHALL ask again for the images, the recordings, the videos, and the captions that failed to load of the item on screen, its passages, its rubric blocks, its feedback, the test feedback, the review, and their catalog cards, and for those of a passage that had left as the candidate comes back to it.

#### Scenario: Files asked for again
- **WHEN** an image, a recording, and a video with its captions fail to load without a connection in a question, in its passage, and in its rubric block, and the connection returns
- **THEN** the player asks again for each of them, and for no file that had loaded

#### Scenario: Feedback and review asked for again
- **WHEN** an image of modal feedback, of test feedback, and of a reviewed item fails to load without a connection, and the connection returns
- **THEN** the player shows each of them

### Requirement: Question that does not load
Where the code of an interaction, or another part of an item, does not load, the player SHALL say so in the question's place, with a control that asks for it again, and SHALL ask for it again itself once the connection is back. What comes then SHALL take its place in the item, and SHALL leave the rest as it is: what the candidate has typed, what has the focus, and a recording that plays. Meanwhile the candidate SHALL be able to go on to another question.

#### Scenario: Question whose code does not load
- **WHEN** the code of an item's interaction does not load, and the candidate tries again once it can
- **THEN** the player says that part of the question did not load, and then shows the interaction, with the focus on the question

#### Scenario: Question left before its code has loaded
- **WHEN** the code of a portable custom interaction does not load, and the candidate goes on to the next question
- **THEN** the player shows the next question

#### Scenario: Part that comes while the candidate is at work
- **WHEN** a recording of a shared stimulus plays, the control of its volume has not loaded, and the connection returns while the candidate types an answer
- **THEN** the control appears beside the recording, which plays on, and the candidate types on

#### Scenario: Part of an interaction's own content that does not load
- **WHEN** the control that starts a recording in the prompt of a choice interaction does not load, twice, and does the third time the candidate asks for it
- **THEN** the player says each time that part of the question did not load, and then shows the control

#### Scenario: Catalog card that does not load
- **WHEN** a formula in a catalog card that a candidate is shown, or the code that shows cards, does not load, and the candidate tries again once it can
- **THEN** the player says that part of the question did not load, and then shows the card with its formula

#### Scenario: Catalog card of a stimulus after a question that did not load
- **WHEN** the code of an interaction does not load in the first question that shows a stimulus with a catalog card, and the candidate goes on to the next question that shows it
- **THEN** the card is shown with the next question

#### Scenario: Catalog card whose code comes once the candidate has gone on
- **WHEN** a candidate leaves a question whose shared stimulus has a catalog card before the code that shows cards has come, and later comes to a question that shows the stimulus again
- **THEN** the card is shown there

#### Scenario: Connection lost while a question's code loads
- **WHEN** the connection drops after a part of the code of an item's interaction has arrived, and the candidate tries again once it is back
- **THEN** the player shows the interaction, without the page loading anew

### Requirement: Content kept to its place
The player SHALL keep what an item's content lays over the page, by the styles it declares, in the question's region and beneath the player's own controls, and SHALL show and answer a response whatever name QTI allows it.

#### Scenario: Content fixed to the screen
- **WHEN** an item's stylesheet fixes an element to the whole screen with a `z-index` of 9999
- **THEN** the candidate presses Next, and the player goes on

#### Scenario: Name that every object inherits
- **WHEN** an item's response is named `constructor`
- **THEN** the player shows its interaction, and gives its response under that name

### Requirement: Keys of an image told
Once a candidate operates by the keyboard the image on which they place points or draw lines, the player SHALL show below it what its keys do, until they press it with the pointer. It SHALL move nothing on the page as they leave the image, so that a press meant for a control reaches it.

#### Scenario: Image reached by the keyboard
- **WHEN** a candidate moves the focus by the keyboard to the image of a select point interaction, goes on to the next control, and then presses the image with the pointer
- **THEN** what the arrow keys and Enter do stands below the image from the first of these to the last

### Requirement: Media that does not play
A media interaction SHALL count a play once the media goes on from where it began, and neither while it loads nor where the device gives the play up. It SHALL say beside its controls, until the media plays, that it did not load, or that the device could not play it and that headphones or speakers have to be connected.

#### Scenario: Media loaded anew
- **WHEN** the browser loads the recording of a media interaction anew while it plays, which stops it
- **THEN** the control that pauses it plays it again

#### Scenario: Media that does not load
- **WHEN** a candidate without a connection presses Play on a recording that may be played once, and presses it again once the connection is back
- **THEN** the interaction says that the recording could not be loaded, counts no play, and then plays it and counts one

#### Scenario: Recording on a device without headphones or speakers
- **WHEN** a candidate presses Play on a recording that may be played once, on a computer whose browser gives the play up as it finds nothing to hear it by
- **THEN** the interaction says to connect headphones or speakers, counts no play, and still offers to play the recording

### Requirement: Font of formulas
The player SHALL draw a formula with a font that has mathematics tables: the device's, or where it has none, one that the player brings, which it loads with the first formula and at no other time.

#### Scenario: Formula on a device without a font for mathematics
- **WHEN** an item shows a root over a fraction on a device without a font for mathematics
- **THEN** the sign of the root is at least as tall as the fraction

#### Scenario: Formula in a Japanese item
- **WHEN** an item in Japanese shows a root over a fraction
- **THEN** the sign of the root is at least as tall as the fraction

#### Scenario: Formula on a slow network
- **WHEN** the font that the player brings is still loading as the item is shown
- **THEN** the candidate reads the rest of the item, sees in the formula's place that it is loading, and answers

#### Scenario: Formula whose font does not load
- **WHEN** the connection is lost before the font that the player brings has loaded
- **THEN** the player says that part of the question did not load, and shows the formula once its font has loaded

### Requirement: Mathematics that browsers do not draw
The player SHALL draw what MathML 3 has and browsers leave out, or draw each otherwise: the fences and the separators of an `mfenced`, the lines and strikes of a `menclose`, the lines and alignments of an `mtable`, the label of an `mlabeledtr` after its row, the rows of an `mstack` under one another, what follows the `linebreak` `newline` of an `mspace` on a line of its own, and the letters and digits of a `mathvariant`, in whichever element it states them.

#### Scenario: Fences of an expression
- **WHEN** content holds `<mfenced open="[" close=")"><mi>a</mi><mi>b</mi></mfenced>`, and so does an option of an inline choice
- **THEN** the player shows "[a,b)", in the content and in the list

#### Scenario: Number struck out or in a box
- **WHEN** content holds the number 12 in a `menclose` of the notation `updiagonalstrike`, in one of `box`, and in one of `longdiv`
- **THEN** a line runs through the first, a box stands around the second, and the third stands after a bracket and under a line

#### Scenario: Sum in columns
- **WHEN** content holds an `mstack` of 424, an `msrow` of + and 33.5, an `msline`, and 457.5
- **THEN** the three numbers stand under one another, their units aligned, with a line above 457.5

#### Scenario: Long multiplication
- **WHEN** an `mstack` holds the partial products 369, 246, and 123 in an `msgroup` whose `shift` is 1
- **THEN** each stands one digit further to the left than the one above it

#### Scenario: Equations on lines of their own
- **WHEN** a formula holds x = 2, an `mspace` whose `linebreak` is `newline`, and y = 30
- **THEN** the second equation stands under the first, and "2y" is nowhere to be read

#### Scenario: Vector and set in letters of their own
- **WHEN** content holds the letter v and the letter R in an `mi`, once plain, and once with the `mathvariant` `bold` and `double-struck`
- **THEN** the player shows "v" and "R", and "𝐯" and "ℝ"

#### Scenario: Letters of every alphabet of mathematics
- **WHEN** content holds each Latin and Greek letter and each digit in an `mi` of each `mathvariant`
- **THEN** the player shows the one that Unicode has for it in that alphabet, such as "𝓛" and "𝟙", and the plain one where Unicode has none

#### Scenario: Vector and operator outside an identifier
- **WHEN** content holds, with the `mathvariant` `bold`, the letter v in an `mtext`, the operator ∇ in an `mo`, and the word "jika" in an `mtext`
- **THEN** the player shows "𝐯", "𝛁", and "jika" in bold type

#### Scenario: Augmented matrix and numbered equation
- **WHEN** content holds an `mtable` of three columns with the `columnlines` "none solid", and one whose row is an `mlabeledtr` with the label "(1)"
- **THEN** a line stands between the second and the third column of the first, and "(1)" after the equation of the second

### Requirement: What is typed is given before it can be lost
The player SHALL give the attempt controller at once the text it has not given when the candidate leaves the field, when the page is hidden or about to be left, when the host removes the player, before a move, a submission, or the end of the attempt, as it learns that a client has suspended the attempt, and at each whole second of the last 5 seconds of a time limit or until the delivery's end.

#### Scenario: Next pressed while typing
- **WHEN** a candidate types 200 characters and presses Next at once
- **THEN** the player sends one save that holds them all, and then the move

#### Scenario: Time ending while the candidate types
- **WHEN** a candidate types without a pause until the delivery's end
- **THEN** the response is given at each of the last 5 seconds, and the attempt's result holds what was typed

#### Scenario: Page reloaded while typing
- **WHEN** a candidate types a sentence and reloads the page at once, confirming that they leave it
- **THEN** the player shows the sentence in the field

#### Scenario: Page left by Back while typing
- **WHEN** a candidate types a sentence, leaves the page at once with the browser's Back, and opens the attempt there again
- **THEN** the player shows the sentence in the field

#### Scenario: Line still being drawn
- **WHEN** a candidate draws a line by dragging as the delivery ends
- **THEN** the drawing is given at each of the last 5 seconds, with the line as far as it goes

#### Scenario: Suspended while typing
- **WHEN** a client suspends the attempt within a second of the candidate's last key, and the candidate opens it on another computer before a client resumes it
- **THEN** the text stays in its field, the kernel records it during the suspension, and the other computer shows it once the attempt resumes

#### Scenario: Page closed while the attempt is suspended
- **WHEN** a candidate types a sentence, a client suspends the attempt at once, the page is closed before the sentence has arrived, and the attempt is opened again on the same device and resumes
- **THEN** the player shows the sentence in the field, and the kernel records it

### Requirement: Counter of an extended text
For an extended text interaction of the class `qti-counter-up` or `qti-counter-down`, the player SHALL show beside the field the number of characters typed, or how many of its `expected-length` remain and, past it, how many it is over, as the QTI 3 shared vocabulary, section 1.2.3.2, defines the two classes: each character the candidate sees counts, spaces included, and no markup of a response of the format `xhtml` does.

#### Scenario: Characters counted down
- **WHEN** a candidate types "Mars has two moons" into an extended text interaction of the class `qti-counter-down` whose `expected-length` is 200
- **THEN** the counter shows that 182 characters remain

#### Scenario: Characters past the expected length
- **WHEN** a candidate types 205 characters into that interaction
- **THEN** the counter shows that the text is 5 characters over, and the response holds the 205 characters

#### Scenario: Markup not counted
- **WHEN** the response to an extended text interaction of the format `xhtml` and the class `qti-counter-up` is `<p>Hello</p>`
- **THEN** the counter shows 5 characters

#### Scenario: Interaction without a counter
- **WHEN** an extended text interaction has neither `qti-counter-up` nor `qti-counter-down`
- **THEN** the player shows no counter

### Requirement: Words counted
Where an extended text interaction of the class `qti-counter-up` has the `data-counter-unit` `words`, its counter SHALL count words, a word being what stands between spaces and line breaks.

#### Scenario: Words counted up
- **WHEN** a candidate types "Mars has  two", a line break, and "moons." into an extended text interaction of the class `qti-counter-up` whose `data-counter-unit` is `words`
- **THEN** the counter shows 4 words

### Requirement: Counter read and hidden
A counter SHALL be its field's description for assistive technology, announced 1 second after the last key, and the candidate SHALL be able to hide it and show it again.

#### Scenario: Counter read by a screen reader
- **WHEN** a screen reader user types "Mars has two moons" into an interaction whose counter counts words, and pauses
- **THEN** the screen reader announces "4 words" once, and reads it again as the field's description

#### Scenario: Counter hidden
- **WHEN** a candidate hides the counter, types a word, and shows it again
- **THEN** no count is shown or announced while it is hidden, and the count of what was typed is shown once it is shown again

### Requirement: Volume of media
Where the browser lets a page set the volume, the player SHALL offer with the controls of each audio and video it shows a control that sets its volume from 0 to 100% in steps of 10%, which the arrow keys move and which is named with its value for assistive technology; it SHALL show 0% while the media is muted, and setting it SHALL have the media heard. The player SHALL play the media that follow in the attempt at the volume the candidate last set.

#### Scenario: Volume set by the keyboard
- **WHEN** a candidate moves the volume control of a recording from 100% down by 5 presses of the down arrow key
- **THEN** the recording plays at 50%, and a screen reader reads the control as volume 50%

#### Scenario: Page scrolled past the volume
- **WHEN** a finger lands on the volume control of a recording at 70%, near its lower end, and moves up, so that the page scrolls
- **THEN** the recording plays on at 70%

#### Scenario: Volume of the next recording
- **WHEN** a candidate has set the volume to 50% at one item, and moves to an item that holds another recording
- **THEN** the other recording plays at 50%

#### Scenario: Recording that its content mutes
- **WHEN** a recording whose `muted` is true starts, and the candidate moves its volume control up by 3 presses of the up arrow key
- **THEN** the control shows 0% before, and the recording is heard at 30% after

#### Scenario: Recording on a phone that sets the volume by its buttons alone
- **WHEN** a candidate opens an item with a recording on an iPhone, whose browser lets no page set the volume of a sound
- **THEN** the player shows the recording's other controls, and no control of its volume

### Requirement: Recorded spoken answer
Once the microphone is granted, the recording interaction, a portable custom interaction of the type identifier `urn:provatia:interaction:recording` bound to a single `file` response, SHALL count down the seconds of its `data-preparation-seconds`, play a short tone, then record for the seconds of its `data-response-seconds`, and give the recording as the response, in a format the browser records.

#### Scenario: Preparation and response
- **WHEN** a candidate whose microphone is granted reaches a recording interaction whose `data-preparation-seconds` is 15 and whose `data-response-seconds` is 45
- **THEN** the interaction counts down 15 seconds, records for 45, and the kernel records an audio file as the response

#### Scenario: Tone before a recording
- **WHEN** the preparation ends in a browser that plays sound
- **THEN** a tone of 0.2 seconds sounds, and the recorder starts once it has ended, so that the answer holds none of it; where the browser plays none, the recorder starts within a second all the same

#### Scenario: Question left as the tone sounds
- **WHEN** a candidate goes on to the next question, ends the test, or confirms a break as the preparation ends or the tone sounds, and the kernel takes 2 seconds to answer
- **THEN** nothing is recorded meanwhile, the microphone is freed, and the kernel holds no answer of a moment

### Requirement: Spoken question without time to prepare
Where the `data-preparation-seconds` of a recording interaction is 0 or missing, the interaction SHALL say that there is no time to prepare, as the browser asks for the microphone and while it waits for the media of its item, and SHALL then record at once.

#### Scenario: Spoken question without a preparation
- **WHEN** a candidate reaches an item whose media interaction starts by itself and whose recording interaction has a `data-preparation-seconds` of 0
- **THEN** the interaction says that there is no time to prepare before it has the microphone, and again until the media has been heard, and then records

### Requirement: Short preparation with a screen reader
Where recordings wait for a screen reader, the interaction SHALL tell a preparation of 15 seconds or less, or that there is none, and for how long to speak, before it starts: with its request to play the media, or, where no media came before, with a control that starts it. As it starts, nothing SHALL be said, since the voice would still be speaking as the answer is recorded.

#### Scenario: No time to prepare, with a screen reader
- **WHEN** a candidate for whom recordings wait for a screen reader reaches an item without media whose recording interaction has no preparation
- **THEN** nothing is recorded until they press "Start recording now", and then the tone sounds and the interaction records

#### Scenario: Short preparation with a screen reader
- **WHEN** that candidate reaches one with a preparation of 3 seconds and a response time of 2
- **THEN** the interaction says that they have 3 seconds to prepare and may speak for up to 2, and counts nothing down until they press "Start the preparation"; a screen reader is then given nothing until the answer is recorded

#### Scenario: Short preparation after a recording that waits
- **WHEN** that candidate plays the recording of such a question
- **THEN** the interaction has told both times beforehand, and the preparation starts in silence as the recording ends

### Requirement: Recording brought into sight
Where a preparation, or a recording without one, starts by itself, and where an answer may be given again or nothing can be recorded, the interaction SHALL bring what it says of it into sight, with the time left where there is room for both, and SHALL leave the focus where it is. It SHALL NOT scroll again as the seconds pass or the preparation ends.

#### Scenario: Preparation that starts out of sight
- **WHEN** the recording of a question ends in a window 320 pixels wide and 256 high, as one enlarged to 400% has, and the preparation starts by itself below it
- **THEN** what the interaction says and the time left come into sight, and a candidate who scrolls back to the question stays there

#### Scenario: Answer cut short out of sight
- **WHEN** a pause that cut an answer short is over, and the interaction is below that window
- **THEN** that the answer was cut short comes into sight

### Requirement: Nothing said into an answer
From the start of a recording to its end, the words that the interaction shows of it SHALL be kept from assistive technology, also where the focus is on them. The control that played the media before it SHALL change neither its name nor its state while it has the focus, and where it goes, the focus SHALL keep its place. The time left SHALL be there to be read.

#### Scenario: Media that ends before an answer
- **WHEN** a candidate for whom recordings wait presses "Play" of an audio of the text, or of a media interaction with or without a control that pauses it, after which an answer is recorded
- **THEN** a screen reader is given nothing where the focus is from the end of the audio until the answer is recorded

### Requirement: Microphone asked for before what is heard
Media of a question with a recording interaction that starts by itself, and of its stimulus, SHALL wait until the browser has answered for the microphone.

#### Scenario: Question for the microphone over a recording
- **WHEN** a phone asks a candidate for the microphone at an item whose recording starts by itself and is heard once
- **THEN** the recording starts once they have answered, whether they allow the microphone or refuse it

### Requirement: Preparation after what is heard
Where media of the item starts by itself, in an interaction, the text, or a passage, the recording interaction SHALL say that it waits, and SHALL start its preparation once the media has played to its end, as often as `loop` and `max-plays` have it play, or once where they set no end. It SHALL start the preparation all the same once the media has stood still for 20 seconds, multiplied as its counts are, as where it does not load, may not start, or is paused. Time limits run on meanwhile.

#### Scenario: Question heard before the answer
- **WHEN** a candidate reaches an item whose media interaction starts a recording of 12 seconds by itself and whose recording interaction has a `data-preparation-seconds` of 15
- **THEN** the recording interaction says that the preparation starts after the recording, and counts down 15 seconds once the 12 have been heard

#### Scenario: Question asked in the text
- **WHEN** the recording is an audio with `autoplay` in the item's body or in a shared stimulus, with the browser's controls or without
- **THEN** the recording interaction waits for it as for that of a media interaction

#### Scenario: Question whose media loads late
- **WHEN** the browser allows the microphone before it has the code that plays the recording
- **THEN** the recording interaction waits all the same

#### Scenario: Question that the candidate may play
- **WHEN** the item holds an audio that does not start by itself
- **THEN** the preparation starts at once

#### Scenario: Question heard twice
- **WHEN** the media interaction has `loop` and a `max-plays` of 2
- **THEN** the preparation starts once the second play has ended

#### Scenario: Question that does not play
- **WHEN** the media does not load, or is paused, and does not go on for 20 seconds
- **THEN** the preparation starts

#### Scenario: Question already heard
- **WHEN** a candidate whose play of the media is counted, and who may start no other, loads the page anew before they recorded
- **THEN** the preparation starts at once

#### Scenario: Item left while the question is heard
- **WHEN** a candidate leaves the item while its media plays, before the preparation
- **THEN** the recording interaction frees the microphone, and records nothing

### Requirement: Preparation after a recording that waits
Where the media of the item waits as "Recordings that wait for a screen reader" states, the recording interaction SHALL ask the candidate to press the control that plays it, and SHALL NOT count the time until they do towards the 20 seconds of "Preparation after what is heard". Its words SHALL NOT change as the media starts, so that nothing is announced over it.

#### Scenario: Question that waits for a screen reader
- **WHEN** a candidate for whom the media waits reaches the item, and presses "Play" after 30 seconds
- **THEN** the recording interaction says until then, and while the media plays, to press "Play" and that the preparation starts after the recording, and starts the preparation once the media has played to its end

### Requirement: Counts stretched by additional time
The recording interaction SHALL multiply both its counts by the time multiplier of the additional testing time the attempt's PNP document declares, and SHALL leave them as stated where it declares additional minutes, which give no ratio.

#### Scenario: Additional testing time
- **WHEN** a candidate whose PNP document declares additional testing time with a `time-multiplier` of 1.5 reaches a recording interaction whose `data-preparation-seconds` is 20 and whose `data-response-seconds` is 40
- **THEN** the interaction counts down 30 seconds and records for 60

#### Scenario: Additional minutes
- **WHEN** a candidate whose PNP document declares 15 additional minutes reaches that interaction
- **THEN** the interaction counts down 20 seconds and records for 40

### Requirement: Recording before a time limit
Before a time limit the kernel tells of, or the delivery's end, a recording SHALL end in time to reach the kernel from the reference device of `specs/player/performance`: 3 seconds before, and as long as that device's upload takes to send it. The interaction SHALL say before the preparation, and as it starts, the seconds it truly takes. With less than a second for it, before the preparation or on either side of the tone, it SHALL record nothing and say so, until time is granted.

#### Scenario: Time limit while recording
- **WHEN** a candidate reaches a recording interaction whose `data-response-seconds` is 45, without a preparation, 40 seconds before the end of the time of their question, which takes no late submission
- **THEN** the interaction says that it records for up to 36 seconds and counts those down, and the kernel records them as the response before the question's time ends

#### Scenario: Long recording before a time limit
- **WHEN** a candidate reaches a recording interaction whose `data-response-seconds` is 100, without a preparation, 90 seconds before the end of the test's time
- **THEN** the interaction says that it records for up to 84 seconds, and the recording ends between 6 and 7 seconds before the test's time does

#### Scenario: Seconds told before the preparation
- **WHEN** a candidate reaches a recording interaction with a preparation of 15 seconds and a response time of 45, 40 seconds before the end of the test's time
- **THEN** the interaction says as the preparation starts that they may then speak for up to 21 seconds

#### Scenario: Time up as the tone sounds
- **WHEN** the tone takes so long that less than a second is left to record as it ends
- **THEN** nothing is recorded, and an answer cut short before stays the response

#### Scenario: Time left too short to record
- **WHEN** a candidate reaches a recording interaction 3 seconds before the end of the test's time, and a client grants them 5 minutes
- **THEN** the interaction says that no answer was recorded, and starts to record once the time is granted

### Requirement: Preparation before a time limit
Where the time before such a limit does not hold the preparation and the response time, the preparation SHALL take no more than half of it, so that the candidate can prepare and speak in what is left.

#### Scenario: Time left too short for the preparation
- **WHEN** a candidate reaches a recording interaction with a preparation of 12 seconds and a response time of 45, 14 seconds before the end of the test's time, whether or not they may begin early
- **THEN** the interaction says that the recording starts in 5 seconds and that they may then speak for up to 5, and records as it says

### Requirement: Recording cut short
When the candidate leaves the item, submits it for the last time, or ends the test, the microphone is gone, a client suspends the attempt, or a time limit ends that the kernel does not tell of, as that of a section whose `visible` is false, the interaction SHALL stop the recording and give it. The kernel records it as any response that arrives then (`specs/kernel/candidate-session` "Responses after a time limit").

#### Scenario: Item left while recording
- **WHEN** a candidate moves to the next item 20 seconds into a recording of 45 seconds
- **THEN** the recording ends, and the kernel records the 20 seconds recorded as the response

#### Scenario: Last try while an answer is recorded
- **WHEN** a candidate who has one try left has their answers checked 20 seconds into a recording of 45 seconds
- **THEN** the kernel records the 20 seconds recorded as the response, and then the submission

#### Scenario: Time up while the recording of the last try ends
- **WHEN** the time of a question ends, and the kernel moves the candidate on, while the recording that their last try ended is still being saved
- **THEN** the next question is shown, and no try of it is used

#### Scenario: Test ended while recording
- **WHEN** a candidate ends the test 20 seconds into a recording of 45 seconds
- **THEN** the kernel records the 20 seconds recorded as the response, and then the end

#### Scenario: Test ended by another while recording
- **WHEN** a client ends the attempt 20 seconds into a recording of 45 seconds
- **THEN** the player tells the candidate and the host that not every answer was saved

#### Scenario: Time limit of a hidden section while recording
- **WHEN** the time limit of a section whose `visible` is false and that allows late submission ends 20 seconds into a recording of 45 seconds
- **THEN** the recording ends, the kernel records the 20 seconds recorded as the response, and the candidate may answer again only where time is granted

#### Scenario: Microphone lost while recording
- **WHEN** the microphone is unplugged 20 seconds into a recording of 45 seconds
- **THEN** the recording ends, the kernel records the 20 seconds recorded as the response, and the candidate may answer again

#### Scenario: Attempt suspended while recording
- **WHEN** a client suspends the attempt 20 seconds into a recording of 45 seconds, and resumes it
- **THEN** the recording ends, the kernel records the 20 seconds recorded as the response while the attempt is suspended, and once it resumes the candidate may answer again

#### Scenario: Attempt suspended as a break ends the recording
- **WHEN** another page of the candidate starts a break 20 seconds into a recording of 45 seconds, a client suspends the attempt before the recorder has stopped, and later resumes it
- **THEN** the kernel records the 20 seconds recorded as the response, and the interaction says that the answer is recorded and offers no other recording

### Requirement: Answer again after one cut short
Where neither the candidate nor a time limit it was told of ended a recording, but a suspension, the loss of the microphone, or a move that waited since before it began, the interaction SHALL keep what was said, say so once the item takes an answer, and let the candidate answer again from the start of the preparation. The first SHALL stay the response until another is given, and where that one holds nothing; of the first and one cut short or left for a break or a move, the longer SHALL stay.

#### Scenario: Answer again after a pause
- **WHEN** a candidate whose recording a pause ended reads, once it is over, that their answer was cut short, and presses "Answer again"
- **THEN** the interaction counts down the whole preparation, records for the whole response time, and the kernel holds the new recording alone

#### Scenario: Answer begun while a move waits
- **WHEN** a candidate presses "Next" during the preparation, and, while the kernel takes its time to answer, asks to be recorded again and speaks for 2 seconds before the next question comes
- **THEN** the kernel holds the 2 seconds, and the candidate who returns may answer again

#### Scenario: Another answer suspended before it is recorded
- **WHEN** a client suspends the attempt again, or the candidate leaves the item, during the preparation of that second answer
- **THEN** the first stays the response, and the interaction offers to answer again once the item takes an answer

#### Scenario: Another answer that is lost
- **WHEN** the second answer is under way, and the page is loaded anew, or the recorder hands nothing over
- **THEN** the first stays the response, and the interaction offers to answer again, and says, where the second held nothing, that nothing was recorded and that the first still is

#### Scenario: Another answer cut short too
- **WHEN** a client suspends the attempt 2 seconds into a second answer, whose first took 20 seconds
- **THEN** the 20 seconds stay the response, and the candidate may answer again

#### Scenario: Another answer left before its end
- **WHEN** a candidate whose first answer took 7 seconds presses "Next", or confirms a break, 2 seconds into the second
- **THEN** the 7 seconds stay the response, and the candidate who returns may answer again

#### Scenario: Microphone refused for another answer
- **WHEN** the browser finds no microphone once the candidate has pressed "Answer again"
- **THEN** the interaction says so, and that what they said before is still recorded

### Requirement: Time for another answer
Where a time limit leaves less than the response time for another answer after its preparation, the interaction SHALL say beside "Answer again" for how long the candidate could speak, and SHALL offer no other answer where it leaves less than a second.

#### Scenario: Another answer before a time limit
- **WHEN** a pause has cut an answer short, and the time of the test leaves 12 seconds to record after the preparation, and later less than a second
- **THEN** the interaction says beside "Answer again" that the candidate could speak for up to 12 seconds, and later offers no other answer and says that no time is left for one

### Requirement: Preparation cut short
A candidate who leaves the item, or whose attempt is suspended, during the preparation SHALL meet it again from its start.

#### Scenario: Item left during the preparation
- **WHEN** a candidate leaves the item 10 seconds into a preparation of 20 seconds, and returns
- **THEN** the interaction counts down 20 seconds again before it records

#### Scenario: Attempt suspended during the preparation
- **WHEN** a client suspends the attempt 10 seconds into a preparation of 20 seconds, and later resumes it
- **THEN** the interaction counts down 20 seconds again before it records

#### Scenario: Attempt suspended before the preparation
- **WHEN** a client suspends the attempt as a recording interaction is still loading, and resumes it
- **THEN** the interaction counts the whole preparation down, and records

### Requirement: Recording that holds nothing
Where the browser's recorder does not start, or hands nothing over when it ends by itself, at the end of the response time, or as the candidate leaves the item or ends the test, the recording interaction SHALL give no response, say that nothing was recorded, and offer a control that asks for the microphone again. A recording that a time limit, a break, or a suspension stops before it holds anything SHALL give none either, and start again with the preparation once the item takes answers again.

#### Scenario: Nothing recorded
- **WHEN** the browser's recorder does not start as the preparation ends
- **THEN** the interaction gives no response and says that nothing was recorded, and it records once the candidate uses its control

#### Scenario: Test ended as the recording starts
- **WHEN** a candidate ends the test as the recording starts, before the recorder holds anything
- **THEN** the interaction gives no response and records nothing more, and the player tells of no answer that was not saved

#### Scenario: Attempt suspended as the recording starts
- **WHEN** a client suspends the attempt as the recording starts, before the recorder holds anything, and later resumes it
- **THEN** the interaction gives no response, and counts the whole preparation down again before it records

#### Scenario: Break as the recording starts
- **WHEN** another page of the candidate starts a break as the recording starts, before the recorder holds anything, and the candidate returns
- **THEN** the interaction counts the whole preparation down again and records, and the player tells of no answer that was not saved

### Requirement: Microphone that hears nobody
Where nothing louder than an empty room has come from the microphone for the first 5 seconds of a recording, the recording interaction SHALL say so beside the recording that goes on, once to assistive technology, with what the candidate can do, until something is heard. A recording in which not a sound came SHALL hold nothing. Where the browser does not measure the sound, the interaction SHALL claim no silence. What is measured SHALL be neither kept nor sent.

#### Scenario: Nobody heard
- **WHEN** a candidate says nothing for the first 6 seconds of a recording, and then speaks
- **THEN** the interaction says after 5 seconds that nothing is heard, and to speak up or check the microphone, says it no longer once they speak, and gives the recording as the response

#### Scenario: Voice heard at once
- **WHEN** a candidate speaks as the recording starts, and then thinks for 7 seconds
- **THEN** the interaction says nothing of silence

#### Scenario: Microphone that gives nothing
- **WHEN** a microphone that is switched off gives no sound for a whole recording
- **THEN** the interaction gives no response and says that nothing was recorded, and it records once the candidate uses its control

#### Scenario: Silence that the browser does not measure
- **WHEN** the browser holds the measuring of sound back until the candidate presses something, or a page held up misses a second of it
- **THEN** the interaction says nothing of a silence it has not measured for 5 seconds, and gives what it recorded as the response

#### Scenario: Sound output that is slow to open
- **WHEN** the browser measures nothing for more than the first second of a recording, or for most of a shorter one, as while it opens the sound output, and no sound after that
- **THEN** the interaction gives the recording as the response

### Requirement: Break during a recording
Where a recording interaction is recording, or sounds the tone before, the control for a break SHALL first say that the recording ends and is kept as the answer, and SHALL start the break once the candidate confirms and the recording is saved. A break during the preparation SHALL have the candidate meet the preparation again from its start, as "Recording cut short" states of a suspension.

#### Scenario: Break confirmed
- **WHEN** a candidate asks for a break 20 seconds into a recording of 45 seconds, and confirms it
- **THEN** the kernel records the 20 seconds as the response and then the break, and the interaction says on return that the answer is recorded

#### Scenario: Break not confirmed
- **WHEN** the candidate keeps recording instead
- **THEN** the recording has gone on meanwhile, and no break starts

#### Scenario: Break during the preparation
- **WHEN** a candidate takes a break 10 seconds into a preparation of 20 seconds, and returns
- **THEN** the interaction counts down 20 seconds before it records

#### Scenario: Break while the microphone is asked for
- **WHEN** a candidate takes a break before they have answered the browser's request for the microphone, and returns
- **THEN** the interaction asks for the microphone again

### Requirement: Recording lost with the page
A recording still under way when the page is closed or reloaded is lost, and the recording interaction SHALL then say that the earlier recording was not saved, visibly and to assistive technology before it asks for the microphone, and start again with the preparation. One that has ended is held on the device as any answer.

#### Scenario: Page reloaded while recording
- **WHEN** a candidate reloads the page 20 seconds into a recording of 45 seconds, before any recording is saved
- **THEN** the interaction says that the earlier recording was not saved, and starts again with the preparation

#### Scenario: Page closed after a suspension ended the recording
- **WHEN** a client suspends the attempt 20 seconds into a recording of 45 seconds, the page is closed, and the attempt is opened again on the same device and resumes
- **THEN** the kernel records the 20 seconds recorded as the response, and the interaction says that the answer was cut short, and offers to answer again

### Requirement: One recording, told as it goes
The recording interaction SHALL show each countdown, SHALL say what happens as each starts and ends, visibly and to assistive technology, and before the recording for how long to speak, and SHALL have the tone alone announce that one, so that no screen reader speaks into the answer. It SHALL need no pointer, and SHALL record once: while the response holds a recording, saved or on its way, it offers no other, but for one cut short. One lost with the page, or that holds nothing, is recorded again.

#### Scenario: Recording followed by a screen reader
- **WHEN** a screen reader user reaches a recording interaction whose microphone is granted, and waits
- **THEN** the screen reader announces that the preparation starts, that a tone then starts the recording, and for how long the candidate may speak; nothing while they do; and that the answer is recorded, with no action of the candidate

#### Scenario: Recorded answer met again
- **WHEN** a candidate whose recording was saved returns to the item
- **THEN** the interaction says that the answer is recorded, and neither counts down nor records again

### Requirement: Recording begun by the candidate
Where the `data-begin-early` of a recording interaction is true, it SHALL offer a control during the preparation that starts the recording at once. Where a control goes that has the focus, the focus SHALL move to what the interaction says. For half a second after the preparation has ended, a press SHALL not end the recording, as it was meant to start it.

#### Scenario: Recording begun early
- **WHEN** a candidate 10 seconds into a preparation of 420 seconds, whose interaction has a `data-begin-early` of `true`, presses "Start recording now" by the keyboard
- **THEN** the interaction records at once, and the focus is on what it says, of which a screen reader is given nothing until the answer is recorded

#### Scenario: Preparation that ends by itself
- **WHEN** the preparation ends while the focus is on that control
- **THEN** the control goes, and the focus is on what the interaction says

#### Scenario: Press as the preparation ends
- **WHEN** a candidate presses "Start recording now" just after the preparation has ended, or twice in quick succession, where "Stop recording" now stands
- **THEN** the recording goes on

### Requirement: Recording heard by the candidate
Where the `data-playback` of a recording interaction is true, it SHALL offer a control that ends the recording, and, once the answer is recorded, one that plays the recording and stops it, with its volume, as often as the candidate likes; it falls silent as the test is paused. Where the recording cannot be played, it SHALL say so, and that the answer is recorded all the same. One without it SHALL offer none of these.

#### Scenario: Recording ended and heard by its candidate
- **WHEN** a candidate ends a recording by the keyboard, plays it, and stops it as it plays
- **THEN** a screen reader announces that the answer is recorded, the recording is heard until then, and the interaction offers to play it again and records no other

#### Scenario: Recorded answer heard on return
- **WHEN** a candidate returns to an item whose recording the kernel holds, plays it, and moves to another item as it plays
- **THEN** the recording is heard, and falls silent as they move

#### Scenario: Recorded answer heard as the test is paused
- **WHEN** the test is paused as a candidate plays their recording
- **THEN** the recording falls silent, and the interaction offers to play it again

#### Scenario: Recorded answer that cannot be played
- **WHEN** a candidate without a connection plays a recording that the kernel alone holds
- **THEN** the interaction says that it could not be played and that the answer is recorded all the same, and offers to play it again

#### Scenario: Recording that states neither
- **WHEN** a candidate prepares and records an answer to an interaction with neither attribute
- **THEN** no control starts, ends, or plays the recording

### Requirement: Microphone refused
Where the browser refuses the microphone or finds none, or the microphone is gone during the preparation, the recording interaction SHALL say so, counting nothing down, with what the candidate can do, and a control that asks for it again, and SHALL start the preparation once the microphone is granted.

#### Scenario: Microphone refused
- **WHEN** a candidate refuses the browser's request for the microphone at a recording interaction, then allows the microphone in the browser and uses the control that asks again
- **THEN** the interaction first says that it cannot record without the microphone and how to allow it, starting no countdown, and then starts the preparation

#### Scenario: Microphone lost during the preparation
- **WHEN** the microphone is unplugged 10 seconds into a preparation of 20 seconds, and the candidate connects it and uses the control that asks again
- **THEN** the interaction first says that no microphone was found, and then counts down 20 seconds before it records

### Requirement: Microphone for the recording interaction alone
The player SHALL run the recording interaction with a component of its own, loaded from the player's own assets in place of any module the content names for it, and SHALL ask for the microphone as the page itself, as a browser that grants it to one frame alone, such as Safari on an iPhone, then asks the candidate once in a test. The frames of the content have opaque origins, to which a browser grants no microphone.

#### Scenario: Second spoken question on an iPhone
- **WHEN** a candidate has allowed the microphone at the device check, and reaches the second spoken question of a test in Safari on an iPhone
- **THEN** its preparation starts, with no question of the browser over it

#### Scenario: Interaction of the content asking for the microphone
- **WHEN** the module of a portable custom interaction of another type identifier asks the browser for the microphone
- **THEN** the browser refuses it without asking the candidate

#### Scenario: Module the content names for the recording interaction
- **WHEN** a package names a module of its own for a portable custom interaction of the type identifier `urn:provatia:interaction:recording`
- **THEN** the player loads nothing of that module, and runs its own

### Requirement: Page that cannot record
On a host page whose permissions policy keeps the microphone from it, or where its `data-response-seconds` is no number above 0, the recording interaction SHALL say before any preparation that this page cannot record, and give no response.

#### Scenario: Host page that does not allow the microphone
- **WHEN** a candidate reaches a recording interaction on a host page whose permissions policy allows the microphone to no origin
- **THEN** the interaction says that this page cannot record, starts no countdown, and the browser does not ask for the microphone

#### Scenario: Recording without a length
- **WHEN** a candidate reaches a recording interaction without a `data-response-seconds`
- **THEN** the interaction says that this page cannot record, and the browser does not ask for the microphone

### Requirement: Written answer kept in its box
An extended text interaction whose `data-clipboard` is `interaction` SHALL take no text pasted or dropped from outside its box, the prompt and other items included, and SHALL let no text cut, copied, or dragged from its box reach anything outside it, the system's clipboard included; when a candidate pastes or drops text from outside, the player SHALL show, as a status message, that only text of this answer can be pasted.

#### Scenario: Paste from outside refused
- **WHEN** a candidate copies "Dear Sir" in another application and presses Control and V in such a box that holds "Hello"
- **THEN** the box still holds "Hello", and a message beneath it, which a screen reader announces, says that only text of this answer can be pasted

#### Scenario: Copy kept inside the box
- **WHEN** a candidate selects "the meeting" in such a box, presses Control and C, and pastes into the box of another item and into another application
- **THEN** neither receives "the meeting", and the system's clipboard holds what it held before

#### Scenario: Interaction without the attribute
- **WHEN** a candidate pastes "Dear Sir" from another application into an extended text interaction without `data-clipboard`
- **THEN** the box holds "Dear Sir"

### Requirement: Editing controls of a written answer
An extended text interaction whose `data-clipboard` is `interaction` SHALL offer above its box the controls Cut, Copy, Paste, Undo, and Redo, each operable by keyboard alone and by screen reader, and the keys Control or Command with X, C, V, Z, and Y, and with Shift and Z, and the menu of the browser SHALL do in the box what those controls do.

#### Scenario: Cut and paste by the keyboard
- **WHEN** a candidate whose box holds "first second " selects "first ", moves by Tab to Cut and presses Enter, moves the caret to the end of the text, and presses Control and V
- **THEN** the box holds "second first "

#### Scenario: Copy and paste by the menu of the browser
- **WHEN** a candidate selects "the meeting" in the box, and copies it and pastes it at the end of the box by the menu of the browser
- **THEN** the box ends with "the meeting", and the system's clipboard holds what it held before

#### Scenario: Controls on a narrow screen
- **WHEN** such an interaction is rendered 320 CSS pixels wide
- **THEN** the five controls are in sight above the box without scrolling sideways, each with a target of at least 44 by 44 CSS pixels

### Requirement: What the editing controls of a written answer do
Of an extended text interaction whose `data-clipboard` is `interaction`, Paste SHALL insert the text last cut or copied in that box, and Undo SHALL take back the last cut, paste, deletion, or run of typing that a pause of 1 second ends, and up to 100 of them in turn. A control with nothing to do, Paste before a cut or a copy, Undo before a change, or Redo before an undo, SHALL say so to assistive technology and leave the box as it is.

#### Scenario: Paste undone and done again
- **WHEN** a candidate pastes "the meeting" with the control Paste into a box that held "We moved ", activates Undo, and then Redo
- **THEN** the box holds "We moved ", and then "We moved the meeting"

#### Scenario: More changes than Undo keeps
- **WHEN** a candidate cuts the letter "a", pastes it 102 times, and activates Undo until it has nothing to do
- **THEN** the box holds "aa", as after the second paste

#### Scenario: Paste with nothing cut or copied
- **WHEN** a screen reader user moves to Paste before cutting or copying any text of the box, and activates it
- **THEN** the screen reader announces Paste as unavailable, and the box is unchanged

### Requirement: Reading of ruby
The player SHALL give assistive technology the text of the annotations of a `ruby` element after its base, once, so that a candidate with a screen reader hears the reading, such as the furigana over a kanji, that a sighted candidate reads. Where text alone can stand for content, as in an option of an inline choice, the player SHALL give each annotation in brackets after its base, in those of the `rp` of the ruby where it has any.

#### Scenario: Furigana read after the kanji
- **WHEN** a paragraph in Japanese holds `<ruby>本<rt>ほん</rt></ruby>`, and a screen reader reads it
- **THEN** the screen reader says 本 and then ほん, and says ほん once

#### Scenario: Options that are kanji with furigana
- **WHEN** the options of an inline choice are `<ruby>本<rt>ほん</rt></ruby>` and `<ruby>月<rp>【</rp><rt>つき</rt><rp>】</rp></ruby>`
- **THEN** the list offers "本(ほん)" and "月【つき】"

#### Scenario: Picture whose fallback text has furigana
- **WHEN** an `object` of the type `image/png` holds `<ruby>本<rt>ほん</rt></ruby>`
- **THEN** the alternative text of the picture is "本(ほん)"

#### Scenario: Term with furigana
- **WHEN** `glossary-on-screen` is active, and a term that references a catalog glossary entry is 本 with the furigana ほん
- **THEN** the control that shows the definition names the term "本(ほん)"
