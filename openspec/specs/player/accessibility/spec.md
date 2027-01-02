# player/accessibility Specification

## Purpose

Defines the accessibility of the player's own interface and how the supports of a candidate's PNP document are delivered by the player or by content.

## Requirements

### Requirement: Conformance to WCAG 2.2 level AA
Everything the player renders itself SHALL meet WCAG 2.2 level AA. The criteria tested automatically are those of the axe-core rules tagged `wcag2a`, `wcag2aa`, `wcag21a`, `wcag21aa`, and `wcag22aa`, less the rules axe-core also tags `experimental` or `deprecated`, which it leaves out of a run by tag.

#### Scenario: Gallery checked against WCAG 2.2
- **WHEN** every gallery entry is checked with the axe-core rules of this requirement
- **THEN** none fails

### Requirement: Keyboard and screen reader operation
The player SHALL make every standard interaction and every control of its own operable by keyboard alone and by screen reader. Where content names a control, a field, or a group, the name SHALL hold the formulas, superscripts, and subscripts of that content, a formula by its `alttext` or else as "Options that text alone shows" of `specs/player/rendering` writes it, and the formula SHALL keep its structure for a screen reader that walks through it.

#### Scenario: Keyboard-only candidate
- **WHEN** a candidate completes an attempt containing every standard interaction using only the keyboard
- **THEN** every response is given and every navigation move is made without a pointing device

#### Scenario: Choice reached by a screen reader user
- **WHEN** a screen reader user moves to a choice in a choice interaction
- **THEN** the choice's content, its position in the set, and whether it is selected are announced

#### Scenario: Cell of a table reached by a screen reader user
- **WHEN** a screen reader user moves by Tab to the row of "Mars has rings" in a table of statements, and by an arrow key from "True" to "False"
- **THEN** they hear the statement as the name of a group, "False" as that of a radio button of two, and that it is chosen, and the next Tab leads to the next row

#### Scenario: Arrow keys from right to left
- **WHEN** a candidate presses the left arrow key on the first of the radio buttons of a match interaction in Arabic
- **THEN** the focus is on the one to its left, the second

#### Scenario: Choices that differ by a formula
- **WHEN** a screen reader user moves through the choices "x = √2 cm" and "x = √5 cm", whose roots are MathML, and 10<sup>2</sup>
- **THEN** they are announced as "x = √2 cm", "x = √5 cm", and "10²", and each root can be walked through where it stands

#### Scenario: Pair reached by a screen reader user
- **WHEN** a screen reader user moves to the control that undoes a pair of an associate or a graphic associate interaction
- **THEN** the control is announced with both choices of the pair, joined by a word of the player's language, so that two choices of several words stay apart

#### Scenario: Tools by Tab
- **WHEN** a candidate who may take a break presses Tab on the tool before it, such as "Display"
- **THEN** the focus is on "Take a break"

#### Scenario: Question after a highlight taken off by the keyboard
- **WHEN** a candidate takes off the highlight of "two moons" by the keyboard, and then presses Tab on the control before the question
- **THEN** the focus is on the first control of the question, as the highlight of "Mars" before those words

#### Scenario: Ring of a hotspot at the edge of a picture
- **WHEN** a candidate reaches by the keyboard a hotspot as large as its picture, of which a stylesheet of the content shows the middle, by `object-fit: cover`, in a box that is wider
- **THEN** the ring around the hotspot shows past the edges that the picture has in common with its box, and nothing of it lies over the text above

### Requirement: Options of a question that takes no answer
While a question takes no answer, as once it is closed or in a review, the player SHALL keep each choice that a candidate selects in the order of focus, and SHALL expose it to assistive technology as unavailable, a radio button as well as a checkbox. The words of the choices, and the outlines of those on a picture, SHALL keep the look they had.

#### Scenario: Options of a closed question
- **WHEN** a screen reader user moves through the radio buttons, or the checkboxes, of a question that takes no more answers
- **THEN** each is announced with its state and as unavailable, and neither the space bar nor an arrow key changes the answer

#### Scenario: Look of a closed question
- **WHEN** a candidate comes back to a closed question in which they judged a statement as true, in a table or on a phone
- **THEN** "True" and "False", and the mark of the answer they gave, have the colours that they had while the question took answers

#### Scenario: Look of a closed question on a picture
- **WHEN** a candidate comes back to a closed question in which they ordered or paired places on a picture, or put words on them
- **THEN** the outline of each place is the one that it had while the question took answers

### Requirement: Arrival at a question
Whenever the player shows another question, or the same one again after a page of its own, it SHALL move the focus to the region of the question, whose first words are the question's number, once the region shows all of the question, and anew where the region has it, since a screen reader says what is there as the focus comes. The name of the region SHALL be the same at every question. Where the candidate has moved the focus elsewhere meanwhile, the player SHALL leave it there.

#### Scenario: Question whose code still loads
- **WHEN** a screen reader user presses Next, and the next question is the first of the attempt that asks for a file
- **THEN** the focus moves to the question once its words and the control that chooses a file are there, and the screen reader says its number and then these

#### Scenario: Question chosen from the list over a slow network
- **WHEN** a candidate chooses question 3 from the list of questions by Enter, and the kernel answers 5 seconds later
- **THEN** the focus is on the control that opens the list meanwhile, and on question 3 once it shows

#### Scenario: Candidate faster than the code of a question
- **WHEN** a candidate presses Next, and goes to the list of questions before the words of the next question are there
- **THEN** the focus stays on the control that opens the list

#### Scenario: Question that the time brings to the region with the focus
- **WHEN** a candidate reads a question without moving the focus from its region, and its time ends in a linear part
- **THEN** the focus leaves the region and comes to it again once the next question is there

### Requirement: Letters of the other alphabets of mathematics
In content in English or Indonesian, the name of a control, a message, and read-aloud SHALL call a letter of a bold, script, fraktur, or double-struck alphabet of mathematics by its alphabet, as "bold v" or "v tebal", so that the 𝐯 of a vector is told from its length v.

#### Scenario: Choices that differ by the alphabet of a letter
- **WHEN** a screen reader user moves through the choices v and 𝐯, a formula whose `mathvariant` is `bold`, in English and then in Indonesian, or through both in the list of an inline choice
- **THEN** they are announced as "v" and "bold v", and as "v" and "v tebal"

#### Scenario: Choice that states its language in lang alone
- **WHEN** a choice of an English question states `lang="id"`, and no `xml:lang`, and shows the 𝐯 of a formula
- **THEN** it is announced as "v tebal"

#### Scenario: Letter of another alphabet put on a picture
- **WHEN** a screen reader user has placed the choices v and 𝐯 of a graphic gap match interaction, in English, on two hotspots, and takes the second out
- **THEN** the hotspots, which show "v" and "𝐯", are announced with "v" and "bold v", and the message says that "bold v" is taken out

#### Scenario: Letter of another alphabet read aloud
- **WHEN** a candidate has the text "the speed 𝐯, of length v" read aloud, in English and in Indonesian
- **THEN** speech synthesis receives "bold v" and "v", and "v tebal" and "v"

#### Scenario: Options that differ by the alphabet of a letter read aloud
- **WHEN** a candidate has an inline choice of v and 𝐯 read aloud, in English and in Indonesian
- **THEN** the player speaks "v, bold v", and "v, v tebal"

#### Scenario: Superscript of another alphabet read aloud
- **WHEN** a candidate has x<sup>𝐧</sup> read aloud in an English text
- **THEN** the player speaks "x to the power of bold n", without brackets

### Requirement: A key pressed twice
Where the player itself moves the focus to a control that a second press would undo, remove, or answer with, as to the next pair once one is undone, a masked choice once revealed, or the panel of a highlight, or back to what opened a dialog, it SHALL leave out Enter and the space bar there for 0.5 seconds, and while one is held down since before. Any other key pressed SHALL end that. Any other control, as one that moves a choice up, or a highlight just made, SHALL take each press.

#### Scenario: Pair undone by a key pressed twice
- **WHEN** a candidate presses Enter twice on the control that undoes the first of two pairs of an associate interaction
- **THEN** the first pair is undone, and the second, whose control has the focus then, is not

#### Scenario: Highlight opened by a key pressed twice
- **WHEN** a candidate presses Enter twice on a highlight that takes no note
- **THEN** its panel is open, with the focus on the control that removes it, and the highlight is still there

#### Scenario: Masked choice revealed by a key pressed twice
- **WHEN** answer masking is active, and a candidate presses the space bar twice at once on the control that reveals a choice, and once more after 0.5 seconds
- **THEN** the second press does not select the choice, and the third does

#### Scenario: Feedback closed by a key held down
- **WHEN** a candidate holds Enter down for a second on the control that closes the feedback of a question
- **THEN** the feedback closes, and the control that opened it, which has the focus again, is not pressed

#### Scenario: Note opened on a highlight just made
- **WHEN** a candidate who takes notes presses Enter twice at once on the words chosen
- **THEN** the words are highlighted, and the note of the highlight is open

#### Scenario: Choice moved up two places
- **WHEN** a candidate presses Enter twice at once on the control that moves the third choice of an order interaction up
- **THEN** the choice is the first

### Requirement: Moved choice told
As a candidate moves a choice of an order interaction, or adds one to the order, the player SHALL tell assistive technology the choice and its place in the order.

#### Scenario: Choice moved up by the keyboard
- **WHEN** a candidate presses Enter on "Up" of "Venus", the third of three choices in an order interaction
- **THEN** a status says "Venus, 2 of 3"

### Requirement: Cursor over a picture heard
As the candidate moves the cursor over the image of a question by the keyboard, a screen reader SHALL hear where it is against the width and the height of the image, and, where points are placed, that one is placed or removed.

#### Scenario: Cursor over a picture
- **WHEN** a candidate moves the cursor by the keyboard to 200 across and 149 down on an image of 400 by 300 units, and then presses Enter twice
- **THEN** a screen reader hears "200 of 400 across, 149 of 300 down.", that a point is placed, and that it is removed

### Requirement: A key held down
A choice, a hotspot, a gap, and an image that takes points SHALL answer Enter or the space bar once, however long the key is held down, so that a hand slow to let go does not take back what it chose.

#### Scenario: Space bar held on a hottext
- **WHEN** a candidate holds the space bar down on a hottext, of which several may be chosen, until the key repeats
- **THEN** the hottext is chosen, and stays so

### Requirement: The second of two presses
Where a press has the player move the focus, as "A key pressed twice" says, leads to another question or page, or changes what the next would do, as on the controls that play and pause media, begin it anew, clear an answer, or flag a question, the player SHALL ignore the second of two presses at once, from when it goes down: Enter or the space bar within 0.5 seconds, the click that the browser counts as the second of a double click, and a tap within 0.5 seconds of the first at the same place.

#### Scenario: Pair undone by a double click
- **WHEN** a candidate double-clicks the control that undoes the first of two pairs of an associate interaction, or taps it twice at once
- **THEN** the first pair is undone, and the second, whose control stands there then, is not

#### Scenario: Two taps at two places
- **WHEN** a candidate taps the control that undoes a pair, and at once a choice elsewhere
- **THEN** the pair is undone, and the choice is picked

#### Scenario: Two keys at two controls
- **WHEN** a candidate has gone on to question 3 by the space bar, goes back by it, and at once on again
- **THEN** question 3 is open

#### Scenario: Two keys at one control, with others between
- **WHEN** a candidate goes on to question 2 by Enter, comes back to the control with Tab, and presses Enter again, all within 0.5 seconds
- **THEN** question 3 is open

#### Scenario: Masked choice revealed by a double click
- **WHEN** answer masking is active, and a candidate double-clicks the control that reveals a choice
- **THEN** the choice is shown, and is not selected

#### Scenario: Question opened by a double click
- **WHEN** a candidate double-clicks question 5 in the list of questions, where the list stands over a choice of question 2
- **THEN** question 5 is opened, and the choice is not selected

#### Scenario: Next question opened by a double click
- **WHEN** a candidate at question 2 of 5 double-clicks the control that leads on
- **THEN** question 3 is opened, and not question 4

#### Scenario: Slider or drawing opened by a double click
- **WHEN** the range of a slider, or the canvas of a drawing, comes to stand under the second press of a double click, or of two taps at once
- **THEN** the question has no answer, and a press half a second later answers it

#### Scenario: Question flagged by a double click
- **WHEN** a candidate double-clicks the control that flags the question on screen
- **THEN** the question is flagged, and stays so

#### Scenario: Media played by a double click
- **WHEN** a candidate double-clicks the control that plays the media of a media interaction
- **THEN** the media plays, and is not paused

#### Scenario: Media begun anew by a double click
- **WHEN** a candidate double-clicks the control that returns the media to its start, of which one play of three is counted
- **THEN** the media plays from its start, and two plays are counted

### Requirement: Name of a gap
Where an item holds several gaps, typed, chosen from a list, or filled with a choice, the player SHALL name each that its content does not name by its place among all of them, in the player's language, and one filled with a choice by that choice too, or as empty. A choice that takes out another as it fills a gap SHALL have a screen reader hear which.

#### Scenario: Several gaps without a name
- **WHEN** a screen reader user moves to the second of four gaps, which its content does not name
- **THEN** it is announced as "Answer 2 of 4", or "Jawaban 2 dari 4" where the player's language is Indonesian

#### Scenario: Gap filled with a choice
- **WHEN** "Phobos" fills the second of two gaps of a gap match, and a screen reader user moves to that gap
- **THEN** it is announced as "Answer 2 of 2 Phobos", and the button of the choice as "Phobos"

#### Scenario: Choice taken out by another
- **WHEN** "Phobos" is placed in the second gap of a gap match that takes one choice, whose first gap holds "Deimos"
- **THEN** a screen reader hears that "Deimos" was taken out

### Requirement: Question with a background of its own
Where a stylesheet of the content gives a question a background and a colour of text, the player SHALL keep the text of its controls and messages at a contrast of at least 4.5:1 with what lies beneath it, in every variant of the theme (WCAG 2.2 success criterion 1.4.3), and that of an unavailable control at one of at least 3:1. It SHALL keep the ring around what the keyboard is on at a contrast of at least 3:1 with a band that lies beside it, whatever the background (success criterion 1.4.11).

#### Scenario: Question on a dark background
- **WHEN** a stylesheet of the content shows a question with a table wider than its column in white on `#0A0C20`, and a candidate has selected a hottext, put a word in a gap, and chosen fewer answers than the question asks for
- **THEN** in the light, the dark, and the high-contrast variant, "Clear my answer", the message, the hottext, the word in the gap, and "There is more to the side. Scroll sideways to read it." each have a contrast of at least 4.5:1 with what lies beneath them

#### Scenario: Ring of the focus on a background of the content
- **WHEN** a candidate goes with the keyboard through every control of a question of each interaction, some of whose choices are selected, on `#0A0C20` that its stylesheet gives it
- **THEN** in the light, the dark, and the high-contrast variant, the ring around each has a contrast of at least 3:1 with the band that it lies on

### Requirement: Forced colours
Where the candidate's system replaces the colours of a page with its own, the player SHALL still show which choice or control is selected and which is unavailable, and SHALL keep the text of each legible.

#### Scenario: Selection in forced colours
- **WHEN** the system forces its colours and a candidate has selected a choice, paired a source with a target of a match interaction, or picked a choice to pair or to put in a gap
- **THEN** it stands apart from the others, and its text, also where the content gives it a colour, has a contrast of at least 4.5:1 with what the browser paints behind it

#### Scenario: Chosen cell in forced colours
- **WHEN** the system forces its colours and a candidate presses the corner of a cell of a table of statements whose checkbox is chosen
- **THEN** that match is undone, as a press on the checkbox undoes it

#### Scenario: Display in forced colours
- **WHEN** the system forces its colours and a candidate whose PNP document offers `text-appearance` opens "Display"
- **THEN** the size chosen is shown in the system's colour of a selected item, and "Display" says that the device sets the colours in the place of those it would offer

#### Scenario: Unavailable hottext in forced colours
- **WHEN** the system forces its colours and a candidate has selected as many hottexts as an interaction allows
- **THEN** the other hottexts have a colour of text apart from that of the selected ones

### Requirement: Content alternatives exposed
The player SHALL expose to assistive technology the alternative text, ARIA attributes, and labels content provides, whether or not the PNP document activates `alternative-text`.

#### Scenario: Alternative text and labels from content
- **WHEN** an item's image carries the alternative text "Mars" and one of its choices carries `aria-label="Red planet"`
- **THEN** the accessibility tree names the image "Mars" and the choice "Red planet"

### Requirement: Letter before a choice
Where a class of the QTI 3 shared vocabulary puts a letter or a number before the choices of a choice interaction, the player SHALL begin the name of each choice's control with it, also where content gives that name with an `aria-label`; one that content gives by reference, with `aria-labelledby`, stands alone. Read-aloud SHALL say it before the choice, and before a choice in an order interaction, where it is the choice's place.

#### Scenario: Option named with its letter
- **WHEN** an interaction of the class `qti-labels-upper-alpha` shows the choices "Mars" and "Venus"
- **THEN** a screen reader names their controls "A. Mars" and "B. Venus", and read-aloud speaks both so

### Requirement: PNP support sets
The player SHALL turn on, when the attempt loads, the supports that `specs/qti/content-inspection` "Supports of a PNP document" reads as active from the start, SHALL offer as options the candidate turns on and off those it reads as offered, and SHALL neither turn on nor offer one it reads as prohibited.

#### Scenario: Support activated at initialisation
- **WHEN** the PNP document activates `line-reader` at initialisation
- **THEN** the line reader is on when the first item is shown, before any action by the candidate

#### Scenario: Support assigned in no support set
- **WHEN** the PNP document holds `answer-masking` and no support set, and the first item holds a choice interaction
- **THEN** its choices are masked when the item is first shown, and the candidate can turn the masking off

#### Scenario: Support offered as an option
- **WHEN** the PNP document offers `line-reader` as an option
- **THEN** the line reader is off when the attempt loads and the candidate can turn it on

#### Scenario: Prohibited support
- **WHEN** the PNP document both offers `spoken` as an option and prohibits it
- **THEN** the player offers no read-aloud control

### Requirement: Supports kept with the attempt
The device SHALL keep which supports the candidate turned on and off, and what they chose in "Display", with the attempt for as long as its flags (`specs/player/shell` "Flagged questions"); it reaches neither the kernel nor anyone else.

#### Scenario: Supports over a reload
- **WHEN** a candidate whose PNP document activates `high-contrast` and offers `text-appearance` and `line-reader` chooses 150 % and "Black on cream" in "Display", turns the line reader on, and reloads the page
- **THEN** the question is shown at 1.5 times its size, in black on cream, with the line reader on

#### Scenario: Supports of an attempt that ended
- **WHEN** a candidate who turned a support on ends the attempt
- **THEN** the device keeps nothing of it

#### Scenario: Supports at a shared computer
- **WHEN** a candidate turns the line reader on and leaves the page, and another candidate opens their attempt on the same computer
- **THEN** the computer keeps nothing of what the first turned on

### Requirement: Supports not requested
The player SHALL neither turn on nor offer a support the PNP document does not mention, nor any support of an attempt without a PNP document, except what content carries for every candidate, the caption tracks of `specs/player/rendering` "Media" where the document does not prohibit `captions` and the alternatives of "Content alternatives exposed", the highlighting of `specs/player/shell` "Highlights", which every candidate has, and the colours that `text-appearance` brings to "Display".

#### Scenario: Support not mentioned
- **WHEN** the attempt's PNP document mentions only `magnification`
- **THEN** the player offers no read-aloud control and no line reader

#### Scenario: Attempt without a PNP document
- **WHEN** an attempt without a PNP document shows an item holding a video with an English caption track and an image with the alternative text "Mars"
- **THEN** the player offers the English captions in the video's controls, exposes "Mars" to assistive technology, offers highlighting, and offers no read-aloud control, line reader, "Display", or note

### Requirement: Catalog supports
For each active support among the predefined supports QTI 3 permits in catalog cards, the player SHALL present, at the element that references the catalog, the content of the card content provides for that support: the card's own content, or, for a card holding card entries, the entry "Card entry by language" chooses. That content SHALL run in the direction of the language declared for it, and otherwise in that of the element.

#### Scenario: Sign language video
- **WHEN** `sign-language` is active for American Sign Language and a prompt references a catalog with a sign-language card entry in that language
- **THEN** the candidate can play that card's video at the prompt

#### Scenario: Card without entries
- **WHEN** `linguistic-guidance` is active and a term references a catalog whose `linguistic-guidance` card holds the content "Accurate means correct." and no card entry
- **THEN** the player presents "Accurate means correct." at the term

#### Scenario: Translation written in the other direction
- **WHEN** `keyword-translation` is active for Arabic, and a term of an English question has an Arabic entry; and for English, where a term of an Arabic question has an English one
- **THEN** the first translation runs from right to left and the second from left to right, each with its full stop at its end

#### Scenario: Glossary entry
- **WHEN** `glossary-on-screen` is active and a candidate activates a term that references a catalog glossary entry
- **THEN** the player shows the entry's definition

#### Scenario: Every predefined card support
- **WHEN** content provides cards for additional directions, audio description, braille, glossary on screen, high contrast, keyboard directions, keyword translation, linguistic guidance, long description, sign language, simplified language portions, simplified graphics, spoken, tactile, and transcript, and the PNP document activates each
- **THEN** the candidate can reach the content of each card at the element that references it

#### Scenario: Support without a card
- **WHEN** `keyword-translation` is active and an item provides no card for it
- **THEN** the item is shown without translation

#### Scenario: Catalog support in modal feedback
- **WHEN** `linguistic-guidance` is active and a term in the modal feedback of an item references a catalog whose `linguistic-guidance` card holds the content "An orbit is the path around a star.", whether the feedback is shown in a dialog during the attempt or after the body of a read-only item
- **THEN** the player presents "An orbit is the path around a star." at the term

### Requirement: Card entry by language
For a card holding card entries, the player SHALL present the entry in the language the PNP document gives for the support, for `sign-language` and `keyword-translation`, and otherwise in the language of the referencing element; when no entry is in that language, the entry marked `default="true"`; and when none is marked, nothing for the support at that element. An entry that declares no language SHALL count as in the language of the referencing element, but as in none that a PNP document gives.

#### Scenario: Card entry in the language of the element
- **WHEN** `linguistic-guidance` is active and a term of a paragraph declaring `xml:lang="fr"` references a catalog whose `linguistic-guidance` card holds entries in English and in French
- **THEN** the player presents the French entry at the term

#### Scenario: No card entry in the language
- **WHEN** `keyword-translation` is active for Spanish and a term's card has entries only in French, none marked `default="true"`
- **THEN** the player presents no translation at that term

#### Scenario: Default card entry
- **WHEN** `sign-language` is active for British Sign Language (`bfi`) and a prompt's card has one entry, in American Sign Language (`ase`), marked `default="true"`
- **THEN** the candidate can play the American Sign Language video at the prompt

#### Scenario: Card entry without a language
- **WHEN** `linguistic-guidance` and, for Spanish, `keyword-translation` are active, and a term's card for each has one entry, which declares no language
- **THEN** the player presents the guidance at the term, and no translation

### Requirement: Card entry by reading type
Of the entries of a `spoken` card, the player SHALL present none whose `data-reading-type` is another than the `reading-type` of the PNP document (QTI 3 Best Practices and Implementation Guide, section 5.2.7.6).

#### Scenario: Card entries for each reading type
- **WHEN** the PNP document sets the `reading-type` `computer-read-aloud`, and a prompt's `spoken` card holds an entry for `computer-read-aloud` and one for `screen-reader`
- **THEN** the player presents the first at the prompt, and not the second

### Requirement: Long description visibility
When `long-description` is active, the player SHALL expose the content of a `long-description` card to assistive technology at the element that references it, and SHALL also show it on screen only when the PNP document gives `long-description` the `hide-visually` value false; `hide-visually` is true by default (AccessForAll PNP 3.0 information model, 5.14.1).

#### Scenario: Long description hidden from view
- **WHEN** the PNP document activates `long-description` without `hide-visually` and an image references a `long-description` card reading "A bar chart of rainfall by month"
- **THEN** the accessibility tree describes the image with "A bar chart of rainfall by month" and the text is not shown on screen

#### Scenario: Long description shown
- **WHEN** the PNP document activates `long-description` with `hide-visually` false and an image references the same card
- **THEN** "A bar chart of rainfall by month" is shown beside the image and exposed to assistive technology

### Requirement: Display chosen by the candidate
Where the PNP document activates or offers `magnification`, `text-appearance`, `high-contrast`, or `invert-display-polarity`, the player SHALL offer one control, "Display", in which the candidate chooses the size, the colours, and, where `text-appearance` has any, its fonts and spacing, while a question is shown. A choice SHALL show in the question at once, with the control still open, and SHALL interrupt nothing there. Each of the three as without a support SHALL be one press away.

#### Scenario: Size and colours chosen
- **WHEN** a candidate whose PNP document offers `text-appearance` without settings opens "Display" and chooses 150 % and "Yellow on blue"
- **THEN** the question behind it is shown at 1.5 times its size, in yellow on dark blue, before the candidate closes it

#### Scenario: Size chosen while a recording plays
- **WHEN** a candidate plays a recording that may be heard once, and chooses 150 % while it plays
- **THEN** the recording plays on, and counts one play

#### Scenario: Support turned off again
- **WHEN** the PNP document offers `text-appearance` with a font size of 18 points and a background colour, and a candidate chooses them, and then 100 % and "Standard"
- **THEN** the item and the player around it look as they did before

#### Scenario: Fonts and spacing of the PNP document
- **WHEN** the PNP document activates `text-appearance` with a `letter-spacing` of 2, and the candidate chooses "Standard" as the font
- **THEN** item text is shown without space between its letters, at the size and in the colours it had

#### Scenario: Display closed
- **WHEN** a candidate who opened "Display" presses Escape, or beside it
- **THEN** it is closed, what they chose stays, and the focus is on the control that opened it

#### Scenario: Display on a phone held sideways
- **WHEN** a candidate opens "Display" in a viewport 640 pixels wide and 320 pixels high
- **THEN** every choice can be reached by scrolling within it, and the question stays in sight beside it

#### Scenario: Display on a laptop
- **WHEN** a candidate opens "Display" on a screen 1280 pixels wide
- **THEN** it covers nothing of the question

#### Scenario: Display without a connection
- **WHEN** the connection drops a moment after the first question is shown, and the candidate opens "Display"
- **THEN** its choices are there

#### Scenario: Display that does not load
- **WHEN** a candidate opens "Display", and its choices do not load, as the connection dropped before they had
- **THEN** it says that they are not there yet, and shows them once they load, without another press

### Requirement: Sizes offered
With `text-appearance` "Display" SHALL offer 100, 125, 150, and 200 %, with `magnification` 300 and 400 % too (QTI 3 Best Practices and Implementation Guide, 5.2.9.6), and the size the PNP document gives where it is another, which is the one chosen at first where its support is active. A size SHALL be that of the text, where the document gives one to both supports that of both together, and `magnification` SHALL magnify to it what the document names, or all content where it names nothing.

#### Scenario: Magnification without a zoom amount
- **WHEN** the PNP document offers `magnification` without a `zoom-amount`, for which the PNP XSD gives no default, and the candidate chooses 400 %
- **THEN** all item content and controls are shown at four times their size

#### Scenario: Size of the PNP document
- **WHEN** the PNP document activates `magnification` with a `zoom-amount` of 1.75 for `all-content`
- **THEN** the first question is shown at 1.75 times its size, and "Display" shows 175 % as chosen, between 150 and 200 %

#### Scenario: Size of both supports
- **WHEN** the PNP document activates `text-appearance` with a `font-size` of 18 and `magnification` with a `zoom-amount` of 2 for `text`, and the candidate, once the first question is shown, chooses 150 %
- **THEN** its text is shown at first at three times its size, which "Display" shows as 300 %, and then at 1.5 times

### Requirement: Colours offered
"Display" SHALL show each of the colours it offers as text in them, with their name: "Standard"; "High contrast" with `high-contrast`, and "Dark" with `invert-display-polarity`; with `text-appearance` both, less those of a support the PNP document prohibits, "Yellow on blue", and "Black on cream"; and "Your colours" where the document gives any, as it gives them. In each but the last, the text and its background SHALL have a contrast of at least 7:1 (section 5.2.9.7.1 of the guide).

#### Scenario: Contrast of the colours offered
- **WHEN** a candidate whose PNP document offers `text-appearance` opens "Display"
- **THEN** the text and the background of each of the five colours it offers have a contrast of at least 7:1

#### Scenario: High contrast alone
- **WHEN** the PNP document offers `high-contrast` and none of the other three
- **THEN** "Display" offers "Standard" and "High contrast", and no size

#### Scenario: Colours of the PNP document
- **WHEN** the PNP document activates `text-appearance` with the `font-color` `#808080` and the `background-color` `#FFFFFF`, whose contrast is less than 7:1
- **THEN** the first question is shown in grey on white, and "Display" shows "Your colours" so, as chosen

### Requirement: Magnification
The player SHALL magnify item content and controls by the `zoom-amount` the PNP document gives `all-content`, or else text by the amount it gives `text` and images and other non-text content by the amount it gives `non-text`, keeping every control reachable and operable.

#### Scenario: Magnification
- **WHEN** magnification of all content is set to 2
- **THEN** all item content and controls are shown at twice the size, and every control remains reachable and operable

#### Scenario: Text and non-text magnified apart
- **WHEN** the PNP document gives `text` a `zoom-amount` of 1.5 and `non-text` a `zoom-amount` of 2, and an item holds a paragraph and an image
- **THEN** the paragraph's text is shown at 1.5 times its size and the image at twice its size

### Requirement: Text appearance
The player SHALL apply the colours, font face, and font size the PNP document gives: `background-color` and `font-color`; of `font-face`, its first `font-name` the device has, else its `generic-font-face`; and `font-size`, below 6 as a multiple of the default size and from 6 in points, of which 12 are the default size. The player around the item SHALL take the same colours, those of `invert-display-polarity` included, so that no other colour surrounds the question.

#### Scenario: Larger yellow text on black
- **WHEN** the PNP document sets `font-size` 18, `font-color` `#FFFF00`, and `background-color` `#000000`
- **THEN** item text is shown at 1.5 times its default size, in yellow on black

#### Scenario: Larger text of the time left
- **WHEN** the PNP document sets `font-size` 18, and a recording interaction counts its preparation down
- **THEN** the time left is shown at 1.5 times its default size, as the words beside it are

#### Scenario: Size as a multiple of the default
- **WHEN** the PNP document sets `font-size` 1.6, as the QTI 3 Best Practices and Implementation Guide does
- **THEN** item text is shown at 1.6 times its default size

#### Scenario: Text appearance of components and modal feedback
- **WHEN** the PNP document sets `font-size` 18, `font-color` `#FFFF00`, and `background-color` `#000000`, and an item holds a choice interaction and modal feedback
- **THEN** the choices and the modal feedback's dialog are shown in yellow on black, the dialog's text at 1.5 times its default size, whether the item renderer or the complete player's `dialogs` region shows the dialog

#### Scenario: Font face
- **WHEN** the PNP document gives `font-face` the `font-name` "Atkinson Hyperlegible", which the device lacks, and the `generic-font-face` `sans serif`
- **THEN** item text is shown in the browser's sans-serif font

#### Scenario: Colours around the question
- **WHEN** the PNP document sets `font-color` `#FFFF00` and `background-color` `#000000`, and the candidate answers a question
- **THEN** the save state, the time, and the moves are shown on black too

### Requirement: Settings at which nothing could be read
The player SHALL count a `font-size`, `line-height`, `line-spacing`, `zoom-amount`, or `speech-rate` of the PNP document that is not above 0 as not given.

#### Scenario: Size at which nothing is seen
- **WHEN** the PNP document sets `font-size` 0 and `line-height` 0
- **THEN** item text is shown at its default size and line height

### Requirement: Text spacing
The player SHALL apply the text spacing the PNP document gives: `letter-spacing` and `word-spacing` in points, their unit in the AccessForAll PNP 3.0 information model (5.18.7, 5.18.9); `line-height`, else `line-spacing`, as a multiple of the default line height of each text (QTI 3 Best Practices and Implementation Guide, 5.2.9.7.6 and 5.2.9.7.7); one font size for all item text under `uniform-font-sizing`; and, as for every candidate, lines broken between words under `word-wrapping`.

#### Scenario: Letter and line spacing
- **WHEN** the PNP document sets `letter-spacing` 2 and `line-height` 1.5
- **THEN** item text is shown with 2 points between letters and lines 1.5 times as far apart as by default

#### Scenario: Uniform font sizing
- **WHEN** the PNP document includes `uniform-font-sizing` and an item holds an `h2` heading and a paragraph
- **THEN** the heading and the paragraph are shown at the same font size

### Requirement: High contrast
When the PNP document's `high-contrast` support is active, the player SHALL render with the high-contrast variant of the theme.

#### Scenario: High-contrast theme
- **WHEN** the PNP document activates `high-contrast` at initialisation
- **THEN** every component is rendered with the high-contrast variant's design token values

### Requirement: Inverted display polarity
When the PNP document's `invert-display-polarity` support is active, the player SHALL show content in the `foreground` colour on the `background` colour the PNP document gives it. Without them it SHALL exchange the two colours of `text-appearance`, or, where that gives none, show light content on a dark background where the theme shows dark content on a light one.

#### Scenario: Inverted polarity
- **WHEN** `invert-display-polarity` is active, without colours, on an item whose text is black on white in the light variant
- **THEN** the item's text is shown light on a dark background

#### Scenario: Inverted polarity with colours
- **WHEN** `invert-display-polarity` is active with the `foreground` `#FFFF00` and the `background` `#000080`
- **THEN** the item's text is shown in `#FFFF00` on `#000080`

#### Scenario: Colours of the text appearance inverted
- **WHEN** the PNP document sets `font-color` `#000080` and `background-color` `#FFFFCC`, and `invert-display-polarity` is active, without colours
- **THEN** the item's text is shown in `#FFFFCC` on `#000080`

### Requirement: Single-column layout
When the PNP document's `layout-single-column` support is active, the player SHALL show item content in one column at every viewport width.

#### Scenario: Two-column item in one column
- **WHEN** `layout-single-column` is active and an item lays out its stimulus and its interaction in two columns, in a viewport 1280 CSS pixels wide
- **THEN** the stimulus is shown above the interaction, in one column

### Requirement: Line reader
When the line reader is active, the player SHALL highlight the line under the candidate's pointer or focus, following it, with a band that multiplies the colours beneath it, in the PNP document's `highlight-color`, or else the colour of the active theme's line reader design token. In the dark variant, whose light text a multiplying band does not mark, the player SHALL mark the line with a band of the theme's colour that screens the colours beneath it.

#### Scenario: Line reader
- **WHEN** the line reader is active with the `highlight-color` `#FFFF00`
- **THEN** the line under the candidate's pointer or focus is highlighted in `#FFFF00` and the highlight follows as they move

#### Scenario: Pointer between two lines
- **WHEN** the line reader is active and the candidate moves the pointer down a passage, between its lines and between its paragraphs too
- **THEN** one line at a time is highlighted, the one nearest to the pointer

#### Scenario: Pointer beside the words of an option
- **WHEN** the line reader is active and the candidate moves the pointer from the question to a place beside the words of an option of a choice, match, order, associate, or gap match interaction
- **THEN** the line of the option's words is highlighted

#### Scenario: Line reader without a highlight colour
- **WHEN** the line reader is active without a `highlight-color` in the light theme variant
- **THEN** the line under the candidate's pointer or focus is highlighted in the light variant's line reader design token value

#### Scenario: Line reader with a highlight colour in the dark variant
- **WHEN** the line reader is active with the `highlight-color` `#FFFF00` in the dark theme variant
- **THEN** the line under the candidate's pointer or focus is marked by a band of the dark variant's screening line reader design token value

### Requirement: Answer masking
When answer masking is active, the player SHALL hide each choice of a choice interaction until the candidate reveals it, keeping the choice's control in its place in the group of choices, and SHALL NOT mask inside a portable custom interaction, which runs in the sandboxed browsing context of `specs/player/portable-custom-interactions` "Isolation".

#### Scenario: Answer masking
- **WHEN** answer masking is active on a choice interaction
- **THEN** each choice is hidden until the candidate reveals it

#### Scenario: Masked choices in their group
- **WHEN** answer masking is active on a choice interaction of four choices bound to a response of single cardinality
- **THEN** the four choices' radio buttons form one group, each announced at its place among four, and a masked choice is not selected until the candidate reveals it

#### Scenario: Portable custom interaction not masked
- **WHEN** answer masking is active on an item holding a portable custom interaction
- **THEN** the portable custom interaction is shown unmasked

### Requirement: Read-aloud
Read-aloud is active while `spoken` is active with the `reading-type` `computer-read-aloud`; the player SHALL then read content aloud through the browser's speech synthesis, at the PNP document's `speech-rate` relative to its default of 180, its `pitch` relative to that of 0.5, and its `volume`. With the `reading-type` `screen-reader`, the default of the PNP XSD, the player SHALL synthesise no speech and offer no read-aloud control, which leaves speech to the screen reader.

#### Scenario: Rate and volume
- **WHEN** the PNP document sets the `reading-type` `computer-read-aloud`, `speech-rate` 270, and `volume` 0.8, and the candidate has a prompt read aloud
- **THEN** speech synthesis receives the prompt's text at 1.5 times its normal rate and at volume 0.8

#### Scenario: Default volume
- **WHEN** the PNP document sets the `reading-type` `computer-read-aloud` and no `volume`, and the candidate has a prompt read aloud
- **THEN** speech synthesis receives the prompt's text at volume 0.5

#### Scenario: Pitch
- **WHEN** the PNP document sets the `reading-type` `computer-read-aloud` and `pitch` 0.75, and the candidate has a prompt read aloud
- **THEN** speech synthesis receives the prompt's text at 1.5 times its default pitch

#### Scenario: Spoken through the screen reader
- **WHEN** the PNP document activates `spoken` with no `reading-type`
- **THEN** the player offers no read-aloud control and passes no text to speech synthesis

#### Scenario: Screen reader offered as an option
- **WHEN** the PNP document offers `spoken` with no `reading-type` as an option, and the candidate turns on "Start recordings myself"
- **THEN** the recordings of the questions they reach from then on wait, as "Recordings that wait for a screen reader" of `specs/player/rendering` states

### Requirement: Reading at a pause
As a client suspends the attempt, the player SHALL end what it reads aloud, and SHALL start it again at the candidate's press alone.

#### Scenario: Reading at a pause
- **WHEN** an invigilator pauses the test while the player reads a question or a feedback aloud
- **THEN** the reading ends, and the control that starts one is offered

### Requirement: Voice for the language read aloud
Where the device lists voices and none in the language of a text, read-aloud SHALL NOT have the text read by a voice of another, and SHALL say beside its control that the device has no voice for that language, by its name in the language of the interface, and to tell whoever gave the test. It SHALL say so too where speech synthesis reports that it has no voice, and SHALL go on with the texts it has a voice for.

#### Scenario: No voice for the language
- **WHEN** a candidate has a question read aloud whose text is in Indonesian and whose option "Mars" is in English, on a device with English voices alone
- **THEN** speech synthesis receives "Mars" alone, and "This device has no voice for Indonesian. Tell whoever gave you the test." stands beside the control

### Requirement: Voices of the device alone
Read-aloud and the typing echo SHALL have text spoken by the voices of the device alone. A voice that the browser lists as one of a service on the network SHALL be given none and count for none, so that neither a question nor an answer goes to whoever runs that service.

#### Scenario: Voice of a service alone
- **WHEN** a candidate has a question in Indonesian read aloud, and types an answer that is echoed, in a browser that lists English voices of the device and an Indonesian one of a service on the network
- **THEN** speech synthesis receives nothing, and "This device has no voice for Indonesian. Tell whoever gave you the test." stands beside the control

#### Scenario: Voice of a service beside one of the device
- **WHEN** the browser lists an Indonesian voice of a service on the network before one of the device
- **THEN** speech synthesis receives the question and the echo with the voice of the device

#### Scenario: Voices of the device listed later
- **WHEN** a candidate presses "Read aloud" while the browser lists voices of a service on the network alone, and those of the device come within 2 seconds
- **THEN** the question is read by a voice of the device, and nothing says that there is none

### Requirement: Text read aloud
Read-aloud SHALL read what is shown in reading order and in its language, each block of text, cell of a table, and choice by itself, and the options of an inline choice where it stands in the text. It SHALL speak the alternative text of an image, the `alttext` of a formula, and the `aria-label` of a part of a line in their place. In a text in English or Indonesian it SHALL say a formula without `alttext`, a superscript, and a subscript in words.

#### Scenario: Choices read aloud
- **WHEN** a candidate has an order interaction of the choices "Mars" and "Venus" read aloud
- **THEN** speech synthesis receives "Mars" and then "Venus", and not one text made of both

#### Scenario: Table of statements read aloud
- **WHEN** a candidate has a table read aloud whose headings are "True" and "False", also where the content hides them, and whose statements are "Mars has two moons" and "Mars has rings"
- **THEN** speech synthesis receives "True", "False", "Mars has two moons", and "Mars has rings", each once

#### Scenario: Alternative text read aloud
- **WHEN** a candidate has the fraction one half, whose `alttext` is "one half", and "TPA", whose `aria-label` is "T, P, A", read aloud
- **THEN** speech synthesis receives "one half" and "T, P, A", and neither the numbers of the fraction nor "TPA"

#### Scenario: Options read aloud
- **WHEN** a candidate has "Mars has" followed by an inline choice of "one moon" and "two moons" read aloud
- **THEN** the player speaks "Mars has one moon, two moons"

#### Scenario: Word of another language read aloud
- **WHEN** a candidate has the Indonesian paragraph "Arti kata كتاب adalah buku", whose third word declares `xml:lang="ar"`, read aloud
- **THEN** speech synthesis receives "Arti kata" in Indonesian, "كتاب" in Arabic, and "adalah buku" in Indonesian

#### Scenario: Formulas read aloud
- **WHEN** a candidate has 10<sup>2</sup>, H<sub>2</sub>O, and in MathML the fraction ½, the root of a+b, and the interval [0,1) read aloud in an English and in an Indonesian text
- **THEN** speech synthesis receives "10 to the power of 2", "H 2 O", "1 over 2", "the square root of open bracket a+b close bracket", and "open square bracket 0,1 close bracket", and then "10 pangkat 2", "H 2 O", "1 per 2", "akar kuadrat dari buka kurung a+b tutup kurung", and "buka kurung siku 0,1 tutup kurung"

#### Scenario: Superscript in a language of its own read aloud
- **WHEN** a candidate has 10<sup>2</sup> m of an Indonesian text, whose superscript declares `xml:lang="en"`, read aloud
- **THEN** speech synthesis receives "10" in Indonesian, "to the power of 2" in English, and "m" in Indonesian

#### Scenario: Options that are powers read aloud
- **WHEN** a candidate has an inline choice of 10<sup>2</sup> and 10<sup>4</sup> read aloud in an English text
- **THEN** the player speaks "10 to the power of 2, 10 to the power of 4"

### Requirement: Content not read aloud
Read-aloud SHALL skip content whose `data-qti-suppress-tts` is `computer-read-aloud` or `all`, or whose author hides it by `aria-hidden`, SHALL skip MathML when the PNP document gives `spoken` the `restriction-type` `skip-math-equations`, and SHALL NOT read inside a portable custom interaction.

#### Scenario: Read-aloud suppression
- **WHEN** read-aloud is active and part of a prompt carries `data-qti-suppress-tts="computer-read-aloud"`
- **THEN** that part is skipped by read-aloud and remains visible

#### Scenario: Content hidden by its author
- **WHEN** read-aloud reads "Mars", a sign its author hides by `aria-hidden="true"`, and "two" with `data-qti-suppress-tts="screen-reader"`
- **THEN** speech synthesis receives "Mars" and "two", and nothing for the sign

#### Scenario: Mathematics skipped
- **WHEN** read-aloud is active with the `restriction-type` `skip-math-equations` and a prompt reads "Simplify" followed by the MathML fraction `<mfrac><mn>1</mn><mn>2</mn></mfrac>`
- **THEN** speech synthesis receives "Simplify" and nothing of the fraction

#### Scenario: Portable custom interaction not read
- **WHEN** read-aloud reads an item holding a portable custom interaction
- **THEN** speech synthesis receives no text from inside the portable custom interaction

### Requirement: Content hidden from screen readers
The player SHALL hide from assistive technology, while showing it, content whose `data-qti-suppress-tts` is `screen-reader` or `all` and that a candidate does not operate. An interaction, a choice, another control, an element that refers to a catalog, and an element holding one of these SHALL keep its accessible name and place in the focus order, as WCAG 2.2 success criterion 4.1.2 requires; for it the attribute SHALL reach only read-aloud ("Content not read aloud").

#### Scenario: Screen reader suppression
- **WHEN** part of a prompt carries `data-qti-suppress-tts="screen-reader"`
- **THEN** that part is visible and absent from the accessibility tree

#### Scenario: Suppression on a choice
- **WHEN** a choice interaction and each of its choices carry `data-qti-suppress-tts="screen-reader"`
- **THEN** each choice is named by its content in the accessibility tree and reached by the keyboard, and the axe-core rules of "Conformance to WCAG 2.2 level AA" find no failure in the interaction

#### Scenario: Suppression around a glossary term
- **WHEN** `glossary-on-screen` is active and a paragraph carrying `data-qti-suppress-tts="screen-reader"` holds a term that references a catalog glossary entry
- **THEN** the control that shows the entry is named in the accessibility tree and reached by the keyboard

### Requirement: Typing echo
When read-aloud is active, the player SHALL speak, in text entry and extended text interactions, each character typed, each word completed, or both, in the order typed, as the PNP document's `typing-echo` is `characters`, `words`, or `characters-and-words`, and nothing when it is `none` or absent.

#### Scenario: Words echoed
- **WHEN** read-aloud is active with the `typing-echo` `words` and the candidate types "red planet " into a text entry interaction
- **THEN** speech synthesis receives "red" and then "planet"

#### Scenario: Characters and words echoed in order
- **WHEN** read-aloud is active with the `typing-echo` `characters-and-words` and the candidate types "red planet " into a text entry interaction as soon as it is shown
- **THEN** speech synthesis receives "r", "e", "d", "red", "p", "l", "a", "n", "e", "t", and "planet", in this order

#### Scenario: Words with apostrophes echoed
- **WHEN** read-aloud is active with the `typing-echo` `words` and the candidate types "don't planets' " into a text entry interaction
- **THEN** speech synthesis receives "don't" and then "planets"

### Requirement: Authored speech
Read-aloud SHALL pass content's text to speech synthesis without applying its SSML or pronunciation hints. In place of the text of an element that references a `spoken` card, it SHALL play the card's recording as authored, or speak the text of a card that holds one. Where the recording does not play, it SHALL speak the element's text and go on.

#### Scenario: SSML in a prompt
- **WHEN** read-aloud is active and a prompt holds `<ssml:say-as interpret-as="characters">ABC</ssml:say-as>`
- **THEN** speech synthesis receives the text `ABC` with no SSML markup

#### Scenario: Spoken card played as authored
- **WHEN** read-aloud is active and a prompt references a `spoken` card holding an audio recording
- **THEN** the player plays the recording for the prompt and synthesises no speech for it

#### Scenario: Recording of a spoken card that does not load
- **WHEN** read-aloud is active, the recording of a prompt's `spoken` card does not load, and the candidate has the question read, and once more after the connection is back
- **THEN** speech synthesis receives the prompt and what follows it, and the second time the player plays the recording for the prompt

#### Scenario: Spoken card of text
- **WHEN** read-aloud is active and the angle "TPA" references a `spoken` card holding the text "Tea Pea A"
- **THEN** speech synthesis receives "Tea Pea A" for the angle, and not "TPA"

### Requirement: Captions
When the PNP document's `captions` support is active, the player SHALL show the caption track of each video from the start of playback, choosing the track in the language of the item, or the first track when none is in that language. When the PNP document prohibits `captions`, the player SHALL offer no caption track of any video, by "PNP support sets".

#### Scenario: Captions on from the start
- **WHEN** `captions` is active and the candidate plays a video of an English item that has English and French caption tracks
- **THEN** the English captions are shown from the start of playback

#### Scenario: Captions prohibited
- **WHEN** the PNP document prohibits `captions`, and an item holds a video with an English caption track
- **THEN** the video is shown, and neither its controls nor those of a media interaction offer the captions

### Requirement: Browser spell checking
The player SHALL let the browser check and correct spelling in text entry and extended text interactions only while `spell-checker-on-screen` is active, and SHALL otherwise give each such field `spellcheck="false"` and `autocorrect="off"`: without `autocorrect="off"`, the HTML Standard lets a browser correct spelling as the candidate types (section 6.8.8, "Autocorrection"). Each SHALL carry `writingsuggestions="false"`, so that no browser offers to finish a sentence (section 6.8.6).

#### Scenario: Spell checking prohibited
- **WHEN** the PNP document prohibits `spell-checker-on-screen`
- **THEN** every text entry and extended text field of the attempt carries `spellcheck="false"` and `autocorrect="off"`

#### Scenario: Spell checking not requested
- **WHEN** an attempt without a PNP document shows a text entry interaction
- **THEN** its field carries `spellcheck="false"` and `autocorrect="off"`

#### Scenario: Spell checking activated
- **WHEN** the PNP document activates `spell-checker-on-screen` at initialisation
- **THEN** every text entry and extended text field of the attempt carries `spellcheck="true"`, `autocorrect="on"`, and `writingsuggestions="false"`

### Requirement: Candidate's colours on either ground
Where the PNP document gives a text colour and a background, the player SHALL take the theme's other colours, such as that of an error and of the line reader, from its light or its dark variant, as the background is the lighter or the darker of the two. Where it gives one of them alone, the player SHALL take the other too from the variant in which the two stand out from one another.

#### Scenario: Candidate's own dark colours
- **WHEN** the PNP document sets `font-color` `#FFFF00` and `background-color` `#000000`, and activates `line-reader`
- **THEN** the band of the line reader marks the line, and an error is shown in the dark variant's colour

#### Scenario: One colour alone
- **WHEN** the PNP document sets `font-color` `#FFFF00` and no background, and the page shows the light variant
- **THEN** the item's text is shown in `#FFFF00` on the dark variant's background

### Requirement: Feedback with supports
The player SHALL show test feedback with the text appearance, the magnification, and the captions the supports turn on, as it shows the item, and SHALL offer with test feedback and in the dialog of modal feedback a control that reads them aloud while read-aloud is active, one reading at a time.

#### Scenario: Test feedback with supports
- **WHEN** the PNP document sets `font-size` 24 and the kernel returns test feedback
- **THEN** its text is shown at twice its default size

#### Scenario: Feedback read aloud
- **WHEN** read-aloud is active, and a candidate has the modal feedback of an item, in its dialog, or test feedback read aloud
- **THEN** speech synthesis receives its text, and the reading of the item or of other feedback ends
