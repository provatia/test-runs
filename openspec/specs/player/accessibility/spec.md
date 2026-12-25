# player/accessibility Specification

## Purpose

Defines the accessibility of the player's own interface and how the supports of a candidate's PNP document are delivered by the player, by content, or by tools the host supplies.

## Requirements

### Requirement: Conformance to WCAG 2.2 level AA
Everything the player renders itself SHALL meet WCAG 2.2 level AA. The criteria tested automatically are those of the axe-core rules tagged `wcag2a`, `wcag2aa`, `wcag21a`, `wcag21aa`, and `wcag22aa`, less the rules axe-core also tags `experimental` or `deprecated`, which it leaves out of a run by tag.

#### Scenario: Gallery checked against WCAG 2.2
- **WHEN** every gallery entry is checked with the axe-core rules of this requirement
- **THEN** none fails

### Requirement: Keyboard and screen reader operation
The player SHALL make every standard interaction and every control of its own operable by keyboard alone and by screen reader.

#### Scenario: Keyboard-only candidate
- **WHEN** a candidate completes an attempt containing every standard interaction using only the keyboard
- **THEN** every response is given and every navigation move is made without a pointing device

#### Scenario: Choice reached by a screen reader user
- **WHEN** a screen reader user moves to a choice in a choice interaction
- **THEN** the choice's content, its position in the set, and whether it is selected are announced

#### Scenario: Pair reached by a screen reader user
- **WHEN** a screen reader user moves to the control that undoes a pair of an associate or a graphic associate interaction
- **THEN** the control is announced with both choices of the pair, joined by a word of the player's language, so that two choices of several words stay apart

### Requirement: A key pressed twice
Where the player itself moves the focus to a control that a second press would undo, remove, or answer with, as to the next pair once one is undone, a masked choice once revealed, or the panel of a highlight, or back to what opened a dialog, it SHALL leave out Enter and the space bar there for 0.5 seconds, and while one is held down since before. Any other key pressed there SHALL end that. Any other control, as one that moves a choice up, or a highlight just made, SHALL take each press.

#### Scenario: Pair undone by a key pressed twice
- **WHEN** a candidate presses Enter twice on the control that undoes the first of two pairs of an associate interaction
- **THEN** the first pair is undone, and the second, whose control has the focus then, is not

#### Scenario: Highlight opened by a key pressed twice
- **WHEN** a candidate presses Enter twice on a highlight that takes no note
- **THEN** its panel is open, with the focus on the control that removes it, and the highlight is still there

#### Scenario: Masked choice revealed by a key pressed twice
- **WHEN** answer masking is active, and a candidate presses the space bar twice at once on the control that reveals a choice, and once more after 0.5 seconds
- **THEN** the second press does not select the choice, and the third does

#### Scenario: Note opened on a highlight just made
- **WHEN** a candidate who takes notes presses Enter twice at once on the words chosen
- **THEN** the words are highlighted, and the note of the highlight is open

#### Scenario: Choice moved up two places
- **WHEN** a candidate presses Enter twice at once on the control that moves the third choice of an order interaction up
- **THEN** the choice is the first

### Requirement: A key held down
A choice, a hotspot, a gap, and an image that takes points SHALL answer Enter or the space bar once, however long the key is held down, so that a hand slow to let go does not take back what it chose.

#### Scenario: Space bar held on a hottext
- **WHEN** a candidate holds the space bar down on a hottext, of which several may be chosen, until the key repeats
- **THEN** the hottext is chosen, and stays so

### Requirement: The second of two presses
Where a press has the player move the focus, as "A key pressed twice" says, or changes what the next would do, as on the control that plays and pauses media, that begins it anew, or that clears an answer, the player SHALL ignore the second of two presses at once: Enter or the space bar within 0.5 seconds, the click that the browser counts as the second of a double click, and a tap within 0.5 seconds of the first at the same place.

#### Scenario: Pair undone by a double click
- **WHEN** a candidate double-clicks the control that undoes the first of two pairs of an associate interaction, or taps it twice at once
- **THEN** the first pair is undone, and the second, whose control stands there then, is not

#### Scenario: Two taps at two places
- **WHEN** a candidate taps the control that undoes a pair, and at once a choice elsewhere
- **THEN** the pair is undone, and the choice is picked

#### Scenario: Masked choice revealed by a double click
- **WHEN** answer masking is active, and a candidate double-clicks the control that reveals a choice
- **THEN** the choice is shown, and is not selected

#### Scenario: Media played by a double click
- **WHEN** a candidate double-clicks the control that plays the media of a media interaction
- **THEN** the media plays, and is not paused

#### Scenario: Media begun anew by a double click
- **WHEN** a candidate double-clicks the control that returns the media to its start, of which one play of three is counted
- **THEN** the media plays from its start, and two plays are counted

### Requirement: Name of a gap
Where an item holds several gaps, typed or chosen from a list, the player SHALL name each that its content does not name by its place among all of them, in the player's language.

#### Scenario: Several gaps without a name
- **WHEN** a screen reader user moves to the second of four gaps, which its content does not name
- **THEN** it is announced as "Answer 2 of 4", or "Jawaban 2 dari 4" where the player's language is Indonesian

### Requirement: Forced colours
Where the candidate's system replaces the colours of a page with its own, the player SHALL still show which choice or control is selected and which is unavailable.

#### Scenario: Selection in forced colours
- **WHEN** the system forces its colours and a candidate has paired a source with a target of a match interaction, or selected a choice
- **THEN** the pair's control and the choice are shown in the system's colours of a selected item, and the others are not

#### Scenario: Unavailable hottext in forced colours
- **WHEN** the system forces its colours and a candidate has selected as many hottexts as an interaction allows
- **THEN** the other hottexts have a colour of text apart from that of the selected ones

### Requirement: Content alternatives exposed
The player SHALL expose to assistive technology the alternative text, ARIA attributes, and labels content provides, whether or not the PNP document activates `alternative-text`.

#### Scenario: Alternative text and labels from content
- **WHEN** an item's image carries the alternative text "Mars" and one of its choices carries `aria-label="Red planet"`
- **THEN** the accessibility tree names the image "Mars" and the choice "Red planet"

### Requirement: PNP support sets
The player SHALL turn on, when the attempt loads, the supports that `specs/qti/content-inspection` "Supports of a PNP document" reads as active from the start, SHALL offer as options the candidate turns on and off those it reads as offered, and SHALL neither turn on nor offer one it reads as prohibited.

#### Scenario: Support activated at initialisation
- **WHEN** the PNP document activates `line-reader` at initialisation
- **THEN** the line reader is on when the first item is shown, before any action by the candidate

#### Scenario: Support assigned in no support set
- **WHEN** the PNP document holds `answer-masking` and no support set, and the first item holds a choice interaction
- **THEN** its choices are masked when the item is first shown, and the candidate can turn the masking off

#### Scenario: Support offered as an option
- **WHEN** the PNP document offers `magnification` as an option
- **THEN** magnification is off when the attempt loads and the candidate can turn it on

#### Scenario: Support turned off again
- **WHEN** the PNP document offers `text-appearance` with a font size of 18 points and a background colour, and a candidate turns it on and off again
- **THEN** the item and the player around it look as they did before

#### Scenario: Prohibited support
- **WHEN** the PNP document both offers `spoken` as an option and prohibits it
- **THEN** the player offers no read-aloud control

### Requirement: Supports kept with the attempt
The device SHALL keep which supports the candidate turned on and off with the attempt until it ends; it reaches neither the kernel nor anyone else.

#### Scenario: Supports over a reload
- **WHEN** a candidate whose PNP document activates `high-contrast` and offers `line-reader` turns the first off and the second on, and reloads the page
- **THEN** the line reader is on, and high contrast off, when the question is shown

#### Scenario: Supports of an attempt that ended
- **WHEN** a candidate who turned a support on ends the attempt
- **THEN** the device keeps nothing of it

### Requirement: Supports not requested
The player SHALL neither turn on nor offer a support the PNP document does not mention, nor any support of an attempt without a PNP document, except what content carries for every candidate, the caption tracks of `specs/player/rendering` "Media" where the document does not prohibit `captions` and the alternatives of "Content alternatives exposed", and the highlighting of `specs/player/shell` "Highlights", which every candidate has.

#### Scenario: Support not mentioned
- **WHEN** the attempt's PNP document mentions only `magnification`
- **THEN** the player offers no read-aloud control and no line reader

#### Scenario: Attempt without a PNP document
- **WHEN** an attempt without a PNP document shows an item holding a video with an English caption track and an image with the alternative text "Mars"
- **THEN** the player offers the English captions in the video's controls, exposes "Mars" to assistive technology, offers highlighting, and offers no read-aloud control, line reader, magnification, or note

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

### Requirement: Magnification
The player SHALL magnify item content and controls by the `zoom-amount` the PNP document gives `all-content`, or else text by the amount it gives `text` and images and other non-text content by the amount it gives `non-text`, keeping every control reachable and operable.

#### Scenario: Magnification
- **WHEN** magnification of all content is set to 2
- **THEN** all item content and controls are shown at twice the size, and every control remains reachable and operable

#### Scenario: Text and non-text magnified apart
- **WHEN** the PNP document gives `text` a `zoom-amount` of 1.5 and `non-text` a `zoom-amount` of 2, and an item holds a paragraph and an image
- **THEN** the paragraph's text is shown at 1.5 times its size and the image at twice its size

#### Scenario: Magnification without a zoom amount
- **WHEN** the PNP document offers `magnification` as an option and gives none of `all-content`, `text`, and `non-text` a `zoom-amount`, for which the PNP XSD gives no default
- **THEN** the player offers no magnification toggle

### Requirement: Text appearance
The player SHALL apply the colours, font face, and font size the PNP document gives: `background-color` and `font-color`; of `font-face`, its first `font-name` the device has, else its `generic-font-face`; and `font-size`, below 6 as a multiple of the default size and from 6 in points, of which 12 are the default size. The player around the item SHALL take the same colours, those of `invert-display-polarity` included, so that no other colour surrounds the question.

#### Scenario: Larger yellow text on black
- **WHEN** the PNP document sets `font-size` 18, `font-color` `#FFFF00`, and `background-color` `#000000`
- **THEN** item text is shown at 1.5 times its default size, in yellow on black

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
Read-aloud is active while `spoken` is active with the `reading-type` `computer-read-aloud`; the player SHALL then read content aloud through the browser's speech synthesis, at the PNP document's `speech-rate` relative to its default of 180, and its `pitch` and `volume` relative to their defaults of 0.5. With the `reading-type` `screen-reader`, the default of the PNP XSD, the player SHALL synthesise no speech and offer no read-aloud control, leaving speech to the candidate's screen reader.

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

### Requirement: Text read aloud
Read-aloud SHALL read what is shown in reading order, each block of text, cell of a table, and choice by itself, and the options of an inline choice where it stands in the text. It SHALL speak the alternative text of an image, the `alttext` of a formula, and the `aria-label` of a part of a line in their place.

#### Scenario: Choices read aloud
- **WHEN** a candidate has an order interaction of the choices "Mars" and "Venus" read aloud
- **THEN** speech synthesis receives "Mars" and then "Venus", and not one text made of both

#### Scenario: Alternative text read aloud
- **WHEN** a candidate has the fraction one half, whose `alttext` is "one half", and "TPA", whose `aria-label` is "T, P, A", read aloud
- **THEN** speech synthesis receives "one half" and "T, P, A", and neither the numbers of the fraction nor "TPA"

#### Scenario: Options read aloud
- **WHEN** a candidate has "Mars has" followed by an inline choice of "one moon" and "two moons" read aloud
- **THEN** the player speaks "Mars has one moon, two moons"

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
When read-aloud is active, the player SHALL speak, in text entry and extended text interactions, each character typed, each word completed, or both, as the PNP document's `typing-echo` is `characters`, `words`, or `characters-and-words`, and nothing when it is `none` or absent.

#### Scenario: Words echoed
- **WHEN** read-aloud is active with the `typing-echo` `words` and the candidate types "red planet " into a text entry interaction
- **THEN** speech synthesis receives "red" and then "planet"

#### Scenario: Words with apostrophes echoed
- **WHEN** read-aloud is active with the `typing-echo` `words` and the candidate types "don't planets' " into a text entry interaction
- **THEN** speech synthesis receives "don't" and then "planets"

### Requirement: Authored speech
Read-aloud SHALL pass content's text to speech synthesis without applying its SSML or pronunciation hints. In place of the text of an element that references a `spoken` card, it SHALL play the card's recording as authored, or speak the text of a card that holds one.

#### Scenario: SSML in a prompt
- **WHEN** read-aloud is active and a prompt holds `<ssml:say-as interpret-as="characters">ABC</ssml:say-as>`
- **THEN** speech synthesis receives the text `ABC` with no SSML markup

#### Scenario: Spoken card played as authored
- **WHEN** read-aloud is active and a prompt references a `spoken` card holding an audio recording
- **THEN** the player plays the recording for the prompt and synthesises no speech for it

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

### Requirement: Tools are supplied by the host
The player SHALL announce to the host page the companion materials content declares and the on-screen tools the PNP document activates or offers (calculator, dictionary, thesaurus, homophone checker, spell-checker, outliner, visual organiser, peer interaction), with the `calculator-type` the PNP document gives `calculator-on-screen`, SHALL provide a slot in its layout for each tool the host supplies, and SHALL implement none of these tools. It SHALL supply note-taking itself.

#### Scenario: Scientific calculator declared by an item
- **WHEN** the current item's companion materials declare a scientific calculator
- **THEN** the player dispatches an event naming that tool and shows the element the host assigns to the tool's slot

#### Scenario: Calculator from the PNP document
- **WHEN** the PNP document activates `calculator-on-screen` with the `calculator-type` `scientific` at initialisation
- **THEN** the player dispatches an event naming the calculator and the type `scientific` when the attempt loads

#### Scenario: No tool supplied by the host
- **WHEN** content declares a calculator and the host assigns nothing to its slot
- **THEN** the item is shown without a calculator

#### Scenario: Note-taking supplied by the player
- **WHEN** the PNP document activates `note-taking-on-screen` at initialisation
- **THEN** the player dispatches no event naming note-taking, and the candidate can write a note on a highlight when the first item is shown

### Requirement: Tools withdrawn
The player SHALL tell the host page when a tool it announced under "Tools are supplied by the host" no longer applies, as a companion material of an item the candidate has left, or any tool once the player shows the attempt no longer, and SHALL then show nothing in that tool's slot. A companion material whose asset URLs alone change, as when the kernel renews their grant, SHALL stay announced, and the player SHALL give the host its new URLs.

#### Scenario: Asset URLs of a companion material renewed
- **WHEN** the item on screen declares a digital material whose file the kernel serves, and the player retrieves the item again with a renewed grant in the file's URL
- **THEN** the player withdraws nothing, and dispatches an event carrying the digital material with the new URL

#### Scenario: Companion material withdrawn
- **WHEN** the candidate moves from an item whose companion materials declare a scientific calculator to an item that declares none
- **THEN** the player dispatches an event withdrawing the calculator and no longer shows the element the host assigned to its slot

#### Scenario: Tools of an attempt that is closed
- **WHEN** the host page gives the player no candidate session token any more, after the player announced a calculator
- **THEN** the player tells the host page that the calculator is withdrawn

### Requirement: Browser spell checking
The player SHALL let the browser check and correct spelling in text entry and extended text interactions only while `spell-checker-on-screen` is active, beside the spell-checker "Tools are supplied by the host" announces, and SHALL otherwise give each such field `spellcheck="false"` and `autocorrect="off"`: without `autocorrect="off"`, the HTML Standard lets a browser correct spelling as the candidate types (section 6.8.8, "Autocorrection").

#### Scenario: Spell checking prohibited
- **WHEN** the PNP document prohibits `spell-checker-on-screen`
- **THEN** every text entry and extended text field of the attempt carries `spellcheck="false"` and `autocorrect="off"`

#### Scenario: Spell checking not requested
- **WHEN** an attempt without a PNP document shows a text entry interaction
- **THEN** its field carries `spellcheck="false"` and `autocorrect="off"`

#### Scenario: Spell checking activated
- **WHEN** the PNP document activates `spell-checker-on-screen` at initialisation
- **THEN** every text entry and extended text field of the attempt carries `spellcheck="true"` and `autocorrect="on"`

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
