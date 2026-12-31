# player/design-system Specification

## Purpose

Defines the design tokens, themes, component gallery, screen and input rules, and interface strings of the player.

## Requirements

### Requirement: Design tokens
Every visual value of the player (colour, typography, spacing, size, radius, elevation, motion) SHALL be a named design token, organised in three tiers, primitive, semantic, and component design tokens, published in the Design Tokens Community Group format and exposed as CSS custom properties.

#### Scenario: Rebranding through semantic design tokens
- **WHEN** a host overrides the semantic colour and typography design tokens
- **THEN** every component reflects the change with no component-level override

#### Scenario: Component styles
- **WHEN** the styles of any component are inspected
- **THEN** every colour, font, spacing, size, radius, shadow, and duration in them is a reference to a design token, or the colour that the text around it takes from one, but for the font of formulas and the lines and room drawn in them, the height of the viewport, which the frame of a portable custom interaction has, what stays in place as a page of the staff interface scrolls, whose height is measured, and the system's own colours where the system forces them

#### Scenario: Controls of one look
- **WHEN** the button, field, list, dialog, and table elements of the player and of the interfaces of the assessment platform are inspected
- **THEN** each wears the part of the design tokens' package that draws it for all of them

#### Scenario: Published format
- **WHEN** the published design token files are read
- **THEN** each design token has a `$value` and a `$type` as the Design Tokens Community Group format defines, and belongs to the primitive, semantic, or component tier

### Requirement: Themes
The player SHALL ship a default theme that gives every design token a value in light, dark, and high-contrast variants, and SHALL accept a host's theme as a set of design token values.

#### Scenario: Host theme
- **WHEN** the host page supplies a theme
- **THEN** the player renders with that theme's values

#### Scenario: Variants
- **WHEN** the default theme is inspected
- **THEN** each design token has a value in the light, dark, and high-contrast variants

### Requirement: Pictures on a dark page
The player SHALL show each picture of content on white in every variant, in the colours of a candidate's PNP document or choice, and in the system's forced colours: pictures are drawn for a light page, and black lines on a transparent ground would vanish on a dark one. What the player marks on a picture and what a candidate draws on one SHALL have a contrast of at least 3:1 with white (WCAG 2.2 success criterion 1.4.11). A stylesheet of the content that gives its pictures a ground keeps it.

#### Scenario: Picture on a dark page
- **WHEN** an item in the dark variant shows an image drawn in black on a transparent ground in its text, in a choice, under a hotspot, and as an image to drag
- **THEN** each stands on white, also while it is dragged

#### Scenario: Line drawn on a dark page
- **WHEN** a candidate draws a line on the white picture of a drawing interaction in the dark variant, and one in "Yellow on blue"
- **THEN** each line is dark on the picture, and in the response

#### Scenario: Marks on a white picture
- **WHEN** a white picture shows a hotspot, an association, a point, and a place in an order, in each variant and in "Yellow on blue"
- **THEN** each has a line whose contrast with the picture is at least 3:1

#### Scenario: Picture in forced colours
- **WHEN** the system forces white text on black, an item shows an image drawn in black on a transparent ground, and the candidate draws on another
- **THEN** both stand on white, and the line is dark

### Requirement: No Provatia mark
The player SHALL display no Provatia name or mark.

#### Scenario: Default theme without a mark
- **WHEN** the complete player is rendered with the default theme
- **THEN** no text or image names Provatia

### Requirement: Component gallery
Every public component SHALL appear in a gallery with its documentation, in each theme variant, and in each of its states: default, focused, selected, disabled, invalid, right-to-left, and those that few have, such as the held, saved, and refused of the save indicator.

#### Scenario: Looking up a component
- **WHEN** a developer opens the gallery entry of the choice interaction
- **THEN** each of its states is shown, in each theme variant, with its documentation

### Requirement: Minimum width
Every component SHALL need no horizontal scrolling in a viewport 320 CSS pixels wide (WCAG 2.2 success criterion 1.4.10 Reflow), also with its text at 200%, but for an interaction in vertical lines and content wider than its column, which scroll sideways. No text of the interface SHALL be cut short there, also not a title, which may be of any length, and none SHALL lie over a control or another text.

#### Scenario: Gap match on a phone
- **WHEN** a candidate on a touch screen 320 CSS pixels wide answers a gap match interaction
- **THEN** every choice and gap is reachable without scrolling the page horizontally

#### Scenario: Moves with large text
- **WHEN** a candidate whose browser shows text at 200% opens question 7 of 20, with 8 answered, on a screen 320 CSS pixels wide
- **THEN** "7 of 20" and "8 answered, 12 not" stand whole above "Back" and "Next", and nothing lies over a control

#### Scenario: Early end with large text
- **WHEN** such a candidate is at a question of a linear test part that may be ended before its last question
- **THEN** "Next" stands whole on the screen, and "End the test" on a line of its own after it

#### Scenario: Early end on a phone
- **WHEN** a candidate on a screen 320 CSS pixels wide is at question 1 of 100 of a linear test part, whose early end the host calls "End the examination"
- **THEN** "1 of 100" stands whole above "End the examination" and "Next", and nothing lies over a control

#### Scenario: Title of a page on a phone
- **WHEN** such a candidate opens a page titled "Perkenalan diri: jawab dengan berbicara", which stands for no question
- **THEN** the title stands whole above the moves

#### Scenario: Word wider than the screen
- **WHEN** the text of a question, its prompt, a choice, a pair made of two, the button of a hint, a heading or another text of the player, or the title of a page, a test part, or a section beside its time left holds a word that at twice the text size is wider than a viewport of 320 CSS pixels
- **THEN** the word goes on in the next line, and the page does not scroll horizontally

#### Scenario: Time left at twice the text size
- **WHEN** a recording interaction counts its preparation down in a viewport 320 CSS pixels wide, with the text at twice its size
- **THEN** the time left stands within the viewport, on a line of its own where it has no room beside its words

### Requirement: Touch targets
Every control of a component SHALL have a target of at least 44 by 44 CSS pixels, the size of WCAG 2.2 success criterion 2.5.5 Target Size (Enhanced), except a target in a sentence or block of text, such as a hottext or an inline choice in running text, which that criterion's Inline exception admits, and an area of an image whose size its author gives, such as a hotspot, which its Essential exception does.

#### Scenario: Choice on a touch screen
- **WHEN** the choice interaction is rendered in a viewport 320 CSS pixels wide
- **THEN** the target of each choice measures at least 44 by 44 CSS pixels

#### Scenario: Hottext in a sentence
- **WHEN** a hottext interaction marks the word "orbit" as the hottext `W2` inside one of its sentences
- **THEN** the touch target check accepts `W2` at the size of the word

### Requirement: Equivalent without dragging
Every component SHALL be operable by touch and pointer, and every drag operation SHALL have an equivalent without dragging.

#### Scenario: Gap match by tapping
- **WHEN** a candidate on a touch screen taps a choice of a gap match interaction and then a gap
- **THEN** the choice is placed in the gap without any drag

#### Scenario: Drawing by tapping
- **WHEN** a candidate on a touch screen taps one point of the canvas of a drawing interaction and then another
- **THEN** the two points are joined by a straight segment without any drag

### Requirement: Reduced motion
When the candidate's system requests reduced motion, the player SHALL make no animated transition. The word that a part of the content is loading SHALL appear as late as without the request, so that it does not flash on a fast network.

#### Scenario: Reduced motion
- **WHEN** the candidate's system requests reduced motion and the candidate moves to the next item
- **THEN** the player shows the next item with no animated transition

#### Scenario: Word of waiting where less motion is asked for
- **WHEN** the candidate's system requests reduced motion and the font of a formula is still loading
- **THEN** the formula's place says so after 220 milliseconds, with no animated transition, and not before

### Requirement: Interface text in its own direction
On a page, or in content, laid out right to left, the player SHALL show each text of its interface in the order of the language it is written in, with the number it begins with, a name of the content in it, and the punctuation it ends with in their places.

#### Scenario: English on a right-to-left page
- **WHEN** the host page is laid out right to left and the interface is in English
- **THEN** the part schedule reads "15:00 until it opens" from the number on, and "Its first question appears here by itself as it opens." with the full stop after its last word

#### Scenario: Arabic name on a right-to-left page
- **WHEN** the host page is laid out right to left, the interface is in English, and the test part "القراءة" opens
- **THEN** the player tells "The part “القراءة” is open." from "The part" on, with the full stop after "open"

#### Scenario: End of the attempt on a right-to-left page
- **WHEN** the host page is laid out right to left, the interface is in English, and the time of the attempt ends
- **THEN** the player shows "Your time is up." and "All your answers are saved.", each with the full stop after its last word

### Requirement: Localisation
The player SHALL take every interface string from a locale and SHALL provide English and Indonesian locales. It SHALL use the locale the host page supplies; without one, the first interface language of the attempt's PNP document for which a locale exists, unless the document prohibits `language-of-interface`; otherwise the first of the browser's preferred languages for which one exists; and otherwise English.

#### Scenario: Interface language from the PNP document
- **WHEN** the attempt's PNP document declares Indonesian as the interface language and the host page supplies no locale
- **THEN** every interface string is shown in Indonesian

#### Scenario: Host locale over the PNP document
- **WHEN** the host page supplies the English locale and the attempt's PNP document declares Indonesian as the interface language
- **THEN** every interface string is shown in English

#### Scenario: Interface language without a locale
- **WHEN** the attempt's PNP document declares Japanese as the interface language, no Japanese locale exists, the browser prefers English, and the host page supplies no locale
- **THEN** every interface string is shown in English

#### Scenario: Interface language prohibited
- **WHEN** the attempt's PNP document declares Indonesian as the interface language and prohibits `language-of-interface`, the browser prefers English, and the host page supplies no locale
- **THEN** every interface string is shown in English

#### Scenario: Interface language of the browser
- **WHEN** the browser prefers Indonesian, the attempt's PNP document declares no interface language, and the host page supplies no locale
- **THEN** every interface string is shown in Indonesian

#### Scenario: Indonesian interface
- **WHEN** the host page supplies the Indonesian locale
- **THEN** every interface string is shown in Indonesian

#### Scenario: Host-supplied locale
- **WHEN** a host supplies a locale for a language the player does not ship
- **THEN** every interface string is taken from the host's locale

### Requirement: Fonts of Japanese, Korean, and Arabic
The design tokens SHALL hold a font family for text in Japanese, one for Korean, and one for Arabic, each naming the fonts that the systems of the browsers `docs/player.md` supports install for that script, with the source of each name in the token's description, and none downloaded. The player SHALL set content whose declared language is `ja`, `ko`, or `ar` in that family, so that kanji take their Japanese forms, and Hangul and Arabic with its vowel marks are drawn by a font of their script.

#### Scenario: Japanese item
- **WHEN** a choice item shows a paragraph declaring `xml:lang="ja"` that holds "だんだん 日本の しゅうかんに きました。"
- **THEN** the paragraph's computed font family is that of the Japanese token, and the page requests no font file

#### Scenario: Arabic inside an Indonesian item
- **WHEN** a paragraph declaring `xml:lang="id"` holds the words "Bacalah ayat berikut:" and a span declaring `xml:lang="ar"` and `dir="rtl"` that holds "بِسْمِ اللَّهِ"
- **THEN** the span's computed font family is that of the Arabic token, it runs right to left with its vowel marks over and under their letters, and the Indonesian words before it run left to right

#### Scenario: Language that the page alone states
- **WHEN** neither an item nor its body declares a language, and the page declares `lang="ja"`
- **THEN** the item's text has the font family of the Japanese token

#### Scenario: Passage in another language than its item
- **WHEN** an item declares `xml:lang="id"` and the passage shown with it `xml:lang="ar"`
- **THEN** the passage has the font family of the Arabic token, and the item's text that of the body token

#### Scenario: Scripts in the gallery
- **WHEN** a developer opens the gallery entry of the choice interaction
- **THEN** it shows a state with a prompt and options in Japanese, one in Korean, and one in Arabic laid out right to left

### Requirement: Line height of Arabic
The design tokens SHALL hold a line height for text in Arabic, with room for the vowel marks over and under its letters. The player SHALL set content whose declared language is `ar` with it, the prompt of an interaction and the title of feedback included.

#### Scenario: Question and feedback in Arabic
- **WHEN** an item declares `xml:lang="ar"` and shows a paragraph, an interaction with a prompt, and modal feedback with a title
- **THEN** each of the three has the line height of the Arabic token
