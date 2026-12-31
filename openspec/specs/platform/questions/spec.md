# platform/questions Specification

## Purpose

Defines how questions and passages are written, read, and changed through the assessment platform, whose QTI documents the item bank holds.

## Requirements

### Requirement: Writing a question
A request with `content:write` SHALL create a question by stating its kind, its text, its answers, and what follows from its kind, and the assessment platform SHALL store it in the item bank as an item at version 1, as a QTI 3.0.1 document, and keep no other copy of it. The request and the question as read SHALL name no element or attribute of QTI but the markup of its texts.

#### Scenario: Question of four options
- **WHEN** an author creates a question of the kind `one_answer` with the text "Which planet is known as the red planet?", the options Venus, Mars, Jupiter, and Saturn, and Mars as the right one
- **THEN** the item bank lists an item at version 1, and a candidate of a test that holds it scores 1 for Mars and 0 for Venus

#### Scenario: Creation repeated
- **WHEN** a client creates a question, loses the answer, and repeats the request with the same `Idempotency-Key`
- **THEN** the item bank holds the question once, and both answers name it

### Requirement: Title and identifier of a question
The title of a question SHALL be the first words of its text, cut after a word at 100 characters at most, unless the request states a title of 1 to 200 characters. A formula, a superscript, and a subscript SHALL stand in it as an option of a list shows them (`specs/player/rendering` "Options that text alone shows"), and a gap as "…". A question whose text holds no word SHALL state one. The assessment platform SHALL generate the QTI identifier.

#### Scenario: Title from the text
- **WHEN** an author creates a question whose text is "Which planet is known as the red planet?" and states no title
- **THEN** the item bank lists it under "Which planet is known as the red planet?"

#### Scenario: Formula in the title
- **WHEN** an author creates a question whose text is "Which is more than 12½?", the number written as the formula `12\frac{1}{2}`, and states no title
- **THEN** the item bank lists it under "Which is more than 12 1/2?"

#### Scenario: Power in the title
- **WHEN** an author creates a question whose text is "How many metres are 10<sup>2</sup> cm?", and states no title
- **THEN** the item bank lists it under "How many metres are 10² cm?"

#### Scenario: Gap in the title
- **WHEN** an author creates a question whose text is "Water boils at", a gap, "and freezes at", and another gap, and states no title
- **THEN** the item bank lists it under "Water boils at … and freezes at …."

#### Scenario: Picture alone
- **WHEN** an author creates a question whose text is one picture, without a title
- **THEN** the assessment platform refuses with 422, naming `/title`

### Requirement: Questions answered by choosing
A question SHALL be able to be of one of these kinds:

| Kind | What it states | What a candidate does |
|---|---|---|
| `one_answer` | 2 to 20 options, one of them right | Chooses one |
| `several_answers` | 2 to 20 options, 1 or more of them right | Chooses as many as they think right |
| `statements` | 1 to 20 statements and 2 to 5 columns, with the right column of each statement | Chooses a column for each |

#### Scenario: Statements
- **WHEN** an author creates a question of three statements and the columns "True" and "False", and a candidate puts all three in their right columns
- **THEN** the candidate scores the question's points

#### Scenario: No right option
- **WHEN** an author creates a question of the kind `one_answer` with four options, none of them right
- **THEN** the assessment platform refuses with 422, naming `/right`

### Requirement: Questions answered by typing or speaking
A question SHALL be able to be of one of these kinds, of which markers SHALL score the last two:

| Kind | States | A candidate |
|---|---|---|
| `typed` | Whether a number or a text is typed, and 1 to 20 accepted answers, a text of up to 200 characters, in any case | Types it |
| `essay` | A least and a greatest number of words, each optional | Writes, and sees the number of words |
| `spoken` | The seconds to prepare, 0 to 600, and to speak, 1 to 600 | Records an answer |

#### Scenario: Accepted text with a space after it
- **WHEN** an author creates a typed question that accepts the text "Olympus Mons" with a space after it, and a candidate types "Olympus Mons"
- **THEN** the candidate is given its points, and the question is read back without the space

#### Scenario: Typed text
- **WHEN** an author creates a typed question that accepts the texts "Olympus Mons" and "Mons Olympus", and a candidate types "olympus mons"
- **THEN** the candidate scores the question's points

#### Scenario: Essay
- **WHEN** an author creates an essay of 100 to 250 words and 10 points, and a candidate of an examination answers it
- **THEN** the response waits for a marker, who may give 0 to 10

### Requirement: Numbers that are typed
A typed number SHALL count by its value: with a point or a comma before its decimals, zeros that say nothing, a space after its sign, and its thousands parted by a space or the other of the two marks. A mark that stands twice parts thousands, and one alone stands before decimals. Where every accepted number is whole, the item SHALL take whole numbers alone. An accepted number SHALL have 30 characters at most, and a whole one 15 digits: a longer one, as of an identity card, is a text.

#### Scenario: Number as Indonesian writes it
- **WHEN** an author creates a typed question that accepts the number 1384.74, and three candidates type `1.384,74`, `1384.740`, and `1.384.740`
- **THEN** the first two score the question's points, and the third, whose number is a thousand times as great, scores none

#### Scenario: Whole number beside one with decimals
- **WHEN** an author creates a typed question that accepts 3000000 and 2.5, and four candidates type `3.000.000`, `3 000 000`, `3,000,000.0`, and `3.000000`
- **THEN** the first three score the question's points, and the fourth, whose number is 3, scores none

#### Scenario: Zero beside a number with decimals
- **WHEN** an author creates a typed question that accepts 0 and 2.5, and three candidates type `-0`, `,0`, and `0.01`
- **THEN** the first two score the question's points, and the third scores none

#### Scenario: Space after the sign
- **WHEN** an author creates a typed question that accepts the number -2.5, and three candidates type `-2,5`, `- 2,5`, and `– 2.5`
- **THEN** each scores the question's points

#### Scenario: Whole number of thousands of millions
- **WHEN** an author creates a typed question that accepts 3000000000, and a candidate types `3000000000`
- **THEN** the item takes whole numbers alone, and the candidate scores the question's points

#### Scenario: Whole number of more than 15 digits
- **WHEN** an author states 3201011508990001 as a right answer that is a number
- **THEN** the question is refused with 422, naming the answer and saying that it is accepted as a text

### Requirement: Field for a number with decimals
Where an accepted number has decimals, the response SHALL be the text typed, and its field SHALL state by a `data-takes` of `number` that it takes a number alone, so that the player says how one is written, and gives no other text as an answer (`specs/player/rendering` "Numbers typed as a text"). Each number that the player gives SHALL count by its value. A document whose field does not state it SHALL be read as the same question.

#### Scenario: Answer with a unit in a field for a number
- **WHEN** an author creates a typed question that accepts the number 2.5, and a candidate types `2,5 cm`, reads that this is not saved, and types `2,5`
- **THEN** the candidate scores the question's points

#### Scenario: Number that the player gives
- **WHEN** an author creates a typed question that accepts the number 1234.5, and candidates type it in each form that a field for a number takes, such as `1 234,5`, `001 234.50`, and `1,234٫5`
- **THEN** each scores the question's points

#### Scenario: Imported number whose field does not say so
- **WHEN** an author reads as a question an imported item that accepts 2.5 as the assessment platform writes it, but whose field has no `data-takes`
- **THEN** the question is returned, and stored again its field has one

### Requirement: Digits of a typed number
Where an accepted number has decimals, a number that a candidate types SHALL count the same in full-width digits and marks, as an input method of Japanese or Chinese types them, in those of Arabic, and in those of Persian and Urdu; the Arabic mark `٬` SHALL part thousands alone. Where every accepted number is whole, the item SHALL take the digits of ASCII alone. The accepted numbers of the fields of a question that compare decimals SHALL have 2,000 digits together at most.

#### Scenario: Number in full width
- **WHEN** an author creates a typed question that accepts the number 1384.74, and three candidates type `１３８４．７４`, `١٣٨٤٫٧٤`, and `۱۳۸۴٫۷۴`
- **THEN** each scores the question's points

#### Scenario: Arabic mark of thousands
- **WHEN** an author creates a typed question that accepts 1384 and 2.5, and another that accepts 1.384, and a candidate answers both with `١٬٣٨٤`
- **THEN** the first answer is right, and the second, whose number is a thousand times as great, is wrong

#### Scenario: Numbers of more digits than an item compares
- **WHEN** an author creates a question of 50 gaps that accept 100 numbers of 21 digits, each with decimals
- **THEN** the question is refused with 422, saying that its accepted numbers have more than 2,000 digits

### Requirement: Texts as a keyboard types them
A text SHALL be accepted as it is stated; as a keyboard types it, with straight apostrophes and quotation marks, a hyphen for a dash or a minus sign, and three dots for an ellipsis; and as a word processor or a phone sets what is typed, with curly ones. An author writes with the one, and a candidate with another. A question SHALL be read back with the answers stated, but for each that one before it accepts.

#### Scenario: Apostrophe of a word processor
- **WHEN** an author states `Al-Qur’an` as the one right answer, and a candidate types `Al-Qur'an`
- **THEN** the answer is right, and the question is read back with `Al-Qur’an` alone

#### Scenario: Range of years
- **WHEN** an author states `1945–1949` as the one right answer, and a candidate types `1945-1949`
- **THEN** the answer is right

#### Scenario: Title in quotation marks
- **WHEN** an author states `“Aku”` as the one right answer, and a candidate types `"Aku"`
- **THEN** the answer is right

#### Scenario: Right answer stated twice
- **WHEN** an author states the texts "Straße", "STRASSE", and `Al-Qur’an`, and then `Al-Qur'an`, as right answers
- **THEN** the question is read back with "Straße" and `Al-Qur’an`

### Requirement: Full stop behind a typed text
A text that ends in a letter or a digit SHALL be accepted with a full stop behind it as well, as a candidate ends a sentence, in each of the ways it is accepted. A text stated with a full stop at its end SHALL NOT be accepted without it.

#### Scenario: Full stop behind an answer
- **WHEN** an author states `Jakarta` as the one right answer of one question and `Dr.` as that of another, and a candidate types `jakarta.` and `Dr`
- **THEN** the first answer is right, and the second is wrong

### Requirement: Dashes and apostrophes that look alike
Every way to accept a text SHALL also count with one of the other dashes, or the minus sign, for each hyphen in it, or for each that stands between spaces. The text as a keyboard types it SHALL count with one of the other marks that look like an apostrophe for each apostrophe in it. A backtick and an acute accent that stand alone SHALL be such marks between two letters only, since code is typed with them. The texts that a question accepts SHALL have 10,000 such ways together at most.

#### Scenario: Hyphen that a telephone types as a dash
- **WHEN** an author states `anak-anak` as the one right answer, and three candidates type it with an en dash, an em dash, and a hyphen that does not break
- **THEN** each answer is right, and `anak - anak` is wrong

#### Scenario: Backtick for an apostrophe
- **WHEN** an author states `Jum'at` as the right answer of one question and `'ls'` as that of another, and a candidate types both with backticks
- **THEN** the first answer is right, and the second is wrong

#### Scenario: More ways than an item lists
- **WHEN** an author creates a question of 50 gaps, each of which accepts 20 texts with a hyphen and an apostrophe
- **THEN** the question is refused with 422, saying that its accepted texts have more than 10,000 ways to write them

### Requirement: Characters that show nothing
An accepted text SHALL be kept as a reader sees it, which is how a response is compared with it (`specs/qti/item-processing` "Strings compared as a reader sees them"): with one plain space between two words, none around them, and no character that shows nothing. The ideographic space of Japanese and Chinese is a character of its own, and SHALL be kept.

#### Scenario: Accepted text with a no-break space
- **WHEN** an author creates a typed question that accepts "Olympus Mons" with a no-break space in it, as a page that it was copied from has it, and a candidate types it with a plain one
- **THEN** the candidate scores the question's points, and the question is read back with the plain one

#### Scenario: Accepted text with a soft hyphen
- **WHEN** an author creates a typed question that accepts "fotosintesis" with a soft hyphen in it, as a page that it was copied from has it, and a candidate types it without one
- **THEN** the candidate scores the question's points, and the question is read back without it

### Requirement: Pairs to match
A question of the kind `statements` SHALL be able to state that it is shown as pairs to match, with 2 to 20 columns, how many statements each column takes, and more than one right column of a statement.

#### Scenario: Countries and capitals
- **WHEN** an author creates pairs of three countries and five cities, each city taken once at most, and a candidate matches the three capitals
- **THEN** the candidate scores the question's points, and was offered no second use of a city

### Requirement: Places in a text
A question SHALL be able to mark 1 to 50 gaps or 1 to 300 words of its text:

| Kind | What it states | A candidate |
|---|---|---|
| `gaps` `from_list` | 2 to 20 choices of each gap, one right | Opens a list in each gap |
| `gaps` `from_bank` | 2 to 40 words, how often each is used, and the right one of each gap | Puts words in the gaps |
| `gaps` `typed` | The accepted answers of each gap, as `typed` does | Types in each gap |
| `words` | Which marked words are right | Marks words |

#### Scenario: Words to put in gaps
- **WHEN** an author creates a text of three gaps and a bank of five words, each used once, and a candidate puts the right three
- **THEN** the candidate scores the question's points

#### Scenario: List in a gap
- **WHEN** a gap offers "is", "are", and "were", gives 1 point for each gap, and a candidate answers two of three gaps right
- **THEN** the candidate scores 2

#### Scenario: Wrong word in a sentence
- **WHEN** an author marks four words of a sentence, one of them right, and a candidate marks that one
- **THEN** the candidate scores the question's points

#### Scenario: Every word of a transcript to mark
- **WHEN** an author marks each of the 300 words of a transcript, five of them right, and stores one question with them and another with one word more
- **THEN** the first is stored, and the second is refused with 422, naming the text

#### Scenario: Gap that no answer names
- **WHEN** a client creates a question whose text holds the gap `g3` and whose answers name none for it
- **THEN** the assessment platform refuses with 422, naming the gap

### Requirement: Lines that read the same
The assessment platform SHALL refuse with 422 an option, a statement, a column, a choice of a gap, or a word of a bank that reads the same as one before it in its list, naming its `text`, since no candidate can tell them apart. Two lines read the same that differ in nothing but white space, characters that show nothing, or how an accent is written; one in bold, in another language, or with another picture does not. How often one column or one word may be chosen, its `takes` or its `uses` says.

#### Scenario: Word needed in two gaps
- **WHEN** an author stores a question whose bank holds the word "are" twice, once for each of two gaps
- **THEN** the assessment platform refuses with 422, naming the `text` of the second, and says that its `uses` says how often one word may be used

#### Scenario: Same word with another picture
- **WHEN** an author stores a question whose options are the word "x", the same word in bold, the same word in Spanish, two pictures described as "x", and the formula *x*
- **THEN** the question is stored

#### Scenario: Imported question with the same option twice
- **WHEN** an author reads as a question an imported choice item of which both options read "Mars", stores it unchanged, and then with "Venus" as the second
- **THEN** it is returned with both options, the first request is refused with 422, naming `/options/1/text`, and the second stores a version

### Requirement: Lines that say nothing
The assessment platform SHALL refuse with 422 an option, a statement, a column, a choice of a gap, or a word of a bank that holds neither words nor a formula nor a picture with a description, naming its `text`, and a word to mark that holds none of them, naming the text it stands in, since a candidate who listens would not hear what there is to choose.

#### Scenario: Option that only decorates
- **WHEN** an author creates a question of which one option is a picture that only decorates, and another a character without a width
- **THEN** the assessment platform refuses with 422, naming the `text` of both

#### Scenario: Imported option that only decorates
- **WHEN** an author reads as a question an imported choice item of which one option is a picture with an empty description, stores it unchanged, and then with a description
- **THEN** it is returned with the picture, the first request is refused with 422, naming the `text` of the option, and the second stores a version

### Requirement: Sounds before the places in a text
The text of a question of the kind `words`, or of `gaps` `from_bank`, SHALL hold its sounds and videos before the first place. The assessment platform SHALL refuse another with 422, naming the text.

#### Scenario: Sound after a gap
- **WHEN** an author creates a text whose gaps are filled from a bank, and whose sound stands after the first of them
- **THEN** the assessment platform refuses with 422, naming `/text`

### Requirement: Dashes for missing characters
Gaps to type in SHALL be able to show a dash for each character that is not typed yet, for which each gap states its number of characters, 1 to 20.

#### Scenario: Letters missing from a word
- **WHEN** an author creates the text "The pla", a gap, and " is red.", in which "net" is right and typed, with dashes and 3 characters, and a candidate opens it
- **THEN** the candidate sees three dashes in the gap, and scores the question's points for "net"

#### Scenario: Dashes without their number
- **WHEN** a client creates a question whose gaps show dashes and whose second gap states no number of characters, or 21
- **THEN** the assessment platform refuses with 422, naming `/gaps/1/width`

### Requirement: Places on a picture
A question SHALL be able to state 1 to 50 places on one picture, each a rectangle, a circle, or an outline of 3 to 100 corners, within the picture and with a name of 1 to 200 characters, which is what a screen reader says, for the kind `places`, whose candidate chooses places, or `labels`, whose candidate puts words or pictures of a bank on them.

#### Scenario: Country on a map
- **WHEN** an author creates a question of the kind `places` with a map and four places, "Java" the right one, and a candidate chooses it with the keyboard alone
- **THEN** the candidate scores the question's points

#### Scenario: Parts of a flower
- **WHEN** an author creates a question of the kind `labels` with three places and five words, and a candidate puts the right word on each
- **THEN** the candidate scores the question's points

#### Scenario: Place without a name
- **WHEN** an author creates a question whose second place has no name
- **THEN** the assessment platform refuses with 422, naming `/places/1/name`

#### Scenario: Outline without an area
- **WHEN** a client states an outline whose three corners lie in one line
- **THEN** the assessment platform refuses with 422, naming its `corners`

#### Scenario: Place outside the picture
- **WHEN** a client states a rectangle that ends 10 pixels to the right of the picture
- **THEN** the assessment platform refuses with 422, naming the place

### Requirement: Question in parts
A question of the kind `parts` SHALL state 2 to 20 parts, and before them a text where they share one, each a question of another kind, but no `essay` and no `spoken`, with its own text, answers, and points. Its points SHALL be the sum of its parts', unless it states points that a candidate gets only where every part is right.

#### Scenario: Wrong part of a sentence and its correction
- **WHEN** a question gives 1 point only where both its parts are right, one of the kind `words` and one of the kind `one_answer`, and three candidates have both right, the first alone, and the second alone
- **THEN** they score 1, 0, and 0

#### Scenario: Essay as a part
- **WHEN** a client creates a question whose second part is an essay
- **THEN** the assessment platform refuses with 422, naming `/parts/1/kind`

### Requirement: How many to choose
Questions of the kinds `several_answers`, `words`, `places`, and `statements` SHALL be able to state the least and the greatest number a candidate chooses, and a text of at most 200 characters that says so. By default they SHALL allow as many as there are and require none. The assessment platform SHALL refuse with 422 a least number above that of the right ones and a greatest number below it, since the right answer would break either.

#### Scenario: Two of five
- **WHEN** a question of five options states at most 2, and a candidate who has chosen two chooses a third
- **THEN** the candidate is told that 2 is the most, in the question's text for it where it states one

#### Scenario: More to choose than are right
- **WHEN** an author creates a question of four options, two of them right, that states at least 3
- **THEN** the assessment platform refuses with 422, naming `/choose/least`

### Requirement: Help with words
A question and a passage SHALL be able to attach to words of its text, at 50 places at most, an explanation, translations into 20 languages at most, and a video in a sign language, each offered only to candidates whose access needs or whose examination allow that help.

#### Scenario: Word explained
- **WHEN** a question explains "orbit" as "The path around a star", its examination offers `glossary-on-screen`, and a candidate who has turned it on activates the word
- **THEN** the candidate reads the explanation, and a candidate of an examination that does not offer it sees the word as any other

#### Scenario: Directions in the candidate's language
- **WHEN** the directions of a question in Japanese have a translation into Indonesian, and a candidate asks for translations into Indonesian
- **THEN** the candidate reads the translation beside the directions

### Requirement: Instructions of a question
A question SHALL be able to state instructions to candidates apart from its text, shown before it.

#### Scenario: Instructions read
- **WHEN** a question states the instructions "Use a pencil and paper for your working", and a candidate opens it
- **THEN** the candidate reads them before the question

### Requirement: Look of a question
A question SHALL be able to state how its answers look, by the shared vocabulary of QTI, each with a default: the letters, numbers, or nothing before its options; in how many columns they stand, 1 to 5; on which side of a text or a picture its words stand; the width of a typed answer in characters; and the height of an essay in lines. A setting of that vocabulary that the members do not name SHALL be kept, 20 of them at most.

#### Scenario: Options in two columns with letters
- **WHEN** an author creates a question of four options in two columns with capital letters
- **THEN** candidates see the options lettered A to D in two columns

#### Scenario: Setting without a member
- **WHEN** an author reads an imported choice item whose interaction has the class `qti-input-control-hidden`, changes a word of it, and stores it
- **THEN** the new version has the class still

### Requirement: Points of a question
A question SHALL give 1 point unless it states another number, from 0 to 1,000 with at most 2 decimals, and an answer left blank SHALL give 0. Of several right options and of statements, all SHALL have to be right for the points.

#### Scenario: Several right options
- **WHEN** a question of the kind `several_answers` with two right options of four states no points, and three candidates choose one right option, both, and both and a wrong one
- **THEN** they score 0, 1, and 0

### Requirement: Points stated otherwise
A question SHALL be able to state these in the place of the default:

| Stated | For | Default |
|---|---|---|
| The points of each option | `one_answer` | The question's points for the right one, 0 for the others |
| What a wrong answer costs | `one_answer`, `typed` | 0 |
| Points for each right answer, in the place of all or nothing | `several_answers`, `statements`, `gaps`, `words`, `places`, `labels` | All or nothing |

#### Scenario: Wrong answer that costs a point
- **WHEN** a question gives 4 points and a wrong answer costs 1, and three candidates answer it right, answer it wrong, and leave it blank
- **THEN** they score 4, -1, and 0

#### Scenario: Points of each option
- **WHEN** a question gives its five options 5, 4, 3, 2, and 1 points, and a candidate chooses the third
- **THEN** the candidate scores 3, and the question's maximum is 5

### Requirement: Right option of those with points
Where each option has points, the right one SHALL be one that gives the most, as a review shows it as the correct answer; another SHALL be refused with 422, naming `/right`.

#### Scenario: Right option that gives fewer points
- **WHEN** an author gives the options "Ignore it" and "Report it" 1 and 5 points, and marks the first as right
- **THEN** the question is refused, and the author is told to mark one that gives the most points

### Requirement: Wrong options among several
Where a question of several right options, words, or places, or of pairs with several right columns of one statement, gives points for each, a wrong one chosen SHALL take away what a right one gives, to no less than 0 for the question, so that choosing everything earns nothing by itself, unless the question states that wrong ones take nothing away.

#### Scenario: Points for each right option
- **WHEN** a question of the kind `several_answers` with two right options of four gives 1 point for each, and three candidates choose one right option, both right and one wrong, and all four
- **THEN** they score 1, 1, and 0

### Requirement: Wrong options that take nothing away
A question of the kind `several_answers`, `words`, or `places` SHALL be able to give its points for each right answer and take nothing away for a wrong one, `each_right`, where it lets a candidate choose at most as many as are right, so that choosing everything is not possible. Without that limit it SHALL be refused with 422, naming `/choose/greatest`.

#### Scenario: Choose two
- **WHEN** a question of five options, two of them right, lets a candidate choose at most two and gives 1 point for each right one with nothing taken away, and three candidates choose both right ones, one right and one wrong, and two wrong ones
- **THEN** they score 2, 1, and 0, and the question's maximum is 2

#### Scenario: Any number may be chosen
- **WHEN** a client creates that question without the greatest number a candidate chooses
- **THEN** the assessment platform refuses with 422, naming `/choose/greatest`

#### Scenario: Imported question scored so
- **WHEN** an author opens an imported question of two right options whose QTI mapping gives each 1 and every other option 0, and which lets a candidate choose two
- **THEN** the editor shows it with points for each right option and nothing taken away, and saving it unchanged leaves its scores as they were

### Requirement: Texts of a question
The texts of a question and a passage SHALL hold paragraphs, bold, italic, underlined, raised, and lowered words, lists, tables with header cells, formulas, pictures, sounds, and videos; an option and a statement SHALL hold one line of them without lists, tables, sounds, and videos. Other markup of the QTI HTML subset, and the classes of QTI's shared vocabulary, SHALL be kept as sent. Markup outside it SHALL be refused, naming the text, and nothing SHALL be removed unseen.

#### Scenario: Script in a text
- **WHEN** a client creates a question whose text holds a `script` element, or a picture with an `onerror` attribute
- **THEN** the assessment platform refuses with 422, naming `/text`, and stores nothing

#### Scenario: Quotation in a box
- **WHEN** a client creates a question whose text holds a `blockquote` with the class `qti-bordered`, and reads it
- **THEN** the text holds both, and candidates see the quotation in a border

#### Scenario: Underlined words
- **WHEN** a client creates a question with a word of its text and one of each option in a `span` with the class `qti-underline`, and reads it
- **THEN** the texts are as sent, and candidates see these words underlined

#### Scenario: Formula
- **WHEN** an author creates a question whose text holds the formula of a fraction, and a candidate opens it
- **THEN** the candidate sees the fraction, and a screen reader is given it as mathematics

### Requirement: Descriptions of pictures and sounds
Each picture of a question or a passage SHALL state a description, or that it only decorates, and each sound a transcript, or that the question tests listening. The assessment platform SHALL refuse a question without one, naming the picture or the sound. A sound that tests listening SHALL be marked so for whoever assigns access needs.

#### Scenario: Picture without a description
- **WHEN** an author creates a question whose text holds two pictures, the second without a description
- **THEN** the assessment platform refuses with 422, naming the second picture

#### Scenario: Question that tests listening
- **WHEN** an author creates a question whose sound states that the question tests listening
- **THEN** the question is stored, and its candidates are shown no transcript

### Requirement: Captions of a video
Each video of a question or a passage SHALL state captions, a WebVTT file with its language, or that nothing is said in it. A video without either SHALL be refused, naming the video, and captions SHALL be offered to candidates as `specs/player/accessibility` "Captions" states. What stands for the videos, and for the sounds, SHALL be taken in any order.

#### Scenario: Video with captions
- **WHEN** an author creates a question whose video has captions in Indonesian, and a candidate plays it
- **THEN** the candidate can turn the captions on, and those of a candidate whose access needs ask for captions are on from the start

#### Scenario: Video without captions
- **WHEN** an author creates a question whose video states neither captions nor that nothing is said in it
- **THEN** the assessment platform refuses with 422, naming the video

#### Scenario: Second of two videos described first
- **WHEN** an author creates a question with two videos, and states what is said in the second before what is said in the first
- **THEN** the question is stored, and each video keeps what was stated of it

### Requirement: One place for each sound and video
A question, with its parts and its explanation, and a passage SHALL play each sound and each video in one place, since what is stated of the file stands for it there. The assessment platform SHALL refuse another place with 422, naming the text.

#### Scenario: Recording in two parts
- **WHEN** an author creates a question in two parts whose texts both play the same recording
- **THEN** the assessment platform refuses with 422, naming the text of the second

### Requirement: Playing of a sound
A sound of a question SHALL be played as often as the candidate wants unless the question states 1 to 10 times, and SHALL start by itself, and be played again by itself, only where the question states so.

#### Scenario: Sound heard twice
- **WHEN** a question states that its sound is played twice, and a candidate has played it twice
- **THEN** the candidate cannot play it again

### Requirement: Files of a question
A request with `content:write` SHALL upload a file of one of these kinds, recognised by its bytes, for a question or a passage, and a request with `content:read` SHALL read it. Any other file SHALL be refused with 422.

| Kind | Format | At most |
|---|---|---|
| Picture | JPEG or PNG | 10 MiB, 10,000 pixels on a side |
| Sound | MP3, M4A, or WAV | 50 MiB |
| Video | MP4 | 95 MiB |
| Captions | WebVTT | 1 MiB |

#### Scenario: Drawing that can run a script
- **WHEN** a client uploads an SVG file named `mars.png`
- **THEN** the assessment platform refuses with 422 and stores nothing

### Requirement: Memory of a picture
The assessment platform SHALL refuse with 422, before it reads any of its pixels, a picture of which its decoder holds more than 96 MiB at once, and SHALL state its size and how many pixels are taken in its format. It SHALL take a JPEG whose first scan holds the whole picture, as cameras write it, up to the bounds of "Files of a question".

#### Scenario: Picture that takes too much memory
- **WHEN** an author uploads a PNG of 300 kB that says it has 10,000 by 10,000 pixels and transparency
- **THEN** the assessment platform refuses with 422, stating that size and that at most 25 million pixels are taken

### Requirement: Pictures stored
Of a picture the assessment platform SHALL store a copy whose longer side is at most 2,000 pixels and that holds none of the file's metadata.

#### Scenario: Photograph with a place in it
- **WHEN** an author uploads a JPEG of 4,000 by 3,000 pixels whose metadata holds where it was taken
- **THEN** the file stored is 2,000 by 1,500 pixels and holds no metadata

### Requirement: Explanation and guide for markers
A question SHALL be able to state an explanation, which candidates read only where their review shows it (`specs/kernel/review` "Explanation of each question"), and an essay or a spoken question a guide for markers, which is shown with each response to mark and to no candidate.

#### Scenario: Explanation after the test
- **WHEN** a question explains "Iron oxide colours its soil", its test shows explanations after the end, and a candidate reviews a completed attempt whose solutions are shown
- **THEN** the review holds the explanation, and nothing sent to the candidate during the attempt did

#### Scenario: Guide for markers
- **WHEN** an essay states a guide, a candidate answers it, and a marker takes the response
- **THEN** the marker reads the guide beside the response, and nothing the candidate was sent holds it

### Requirement: Question that stands for several
A question SHALL be able to state how many questions of a paper it stands for, 1 to 999, as `specs/kernel/candidate-session` "Questions an item stands for" reads it. The staff interface SHALL offer an author that each right answer is a question of its own, which a new question does not choose, and SHALL then count the answers as it saves. Any other number above 1 it SHALL show beside that of the answers, and keep until the author chooses so.

#### Scenario: Gap taken out of notes
- **WHEN** an imported question of notes stands for 10 questions, one for each of its 10 gaps, and an author takes one gap out in the staff interface
- **THEN** its next version stands for 9 questions

#### Scenario: Text whose gaps are one question
- **WHEN** an author writes a text with 3 gaps and does not choose that each answer is a question of its own
- **THEN** the question stands for one

#### Scenario: Number that is not that of the answers
- **WHEN** an imported question with 2 right answers stands for 10 questions, and an author changes its explanation alone
- **THEN** the staff interface says that it is 10 questions for 2 answers, and its next version stands for 10 still

### Requirement: Language of a question
A question and a passage SHALL state their language, and its text SHALL be shown to candidates in that language and its direction of writing.

#### Scenario: Question in Arabic
- **WHEN** an author creates a question whose language is Arabic, and a candidate whose interface is in English opens it
- **THEN** the question and its options run from right to left, marked as Arabic

### Requirement: Changing a question
A request with `content:write` SHALL store a changed question as a new version of its item, and SHALL state the version it changes. Where the item has a later version, the assessment platform SHALL store the new one after it, at its place and about its passage, with the files that its texts name, and answer with its number. A file that the import put another in the place of SHALL go with the change under a name of its own, which its texts then hold. A test, an examination, and an attempt SHALL keep the version they hold.

#### Scenario: Question of a published examination corrected
- **WHEN** an author stores version 2 of a question whose version 1 a published examination presents
- **THEN** its candidates are still presented version 1, and an administrator can rescore the examination with version 2

#### Scenario: Two authors at once
- **WHEN** two authors read a question at version 1 and each stores a change of it
- **THEN** the question has the versions 2 and 3, the second author is answered 3, and both changes can be read

#### Scenario: Question changed while a later one was imported
- **WHEN** an author reads a question at version 1, a colleague imports a package in which its passage is another, and the author stores a change of version 1 with a picture added
- **THEN** the question has a version 3, which a candidate is shown with that picture beside the passage imported

#### Scenario: Another picture imported under the same name
- **WHEN** an author reads a question whose picture `image1.png` is a map of Mars, a colleague imports a package in which the question has an `image1.png` of the Moon, and the author stores a change of the title of version 1
- **THEN** version 3 shows the map of Mars, version 2 the Moon still, and the answer names the picture as version 3 does

### Requirement: Identifiers across versions
An option, a statement, or an accepted answer that stays in a change of a question SHALL keep its identifier, and what the staff interface adds SHALL have one that nothing of any version of the question has had.

#### Scenario: Option moved
- **WHEN** an author moves the last option of a question to the top and marks another option right, and an examination answered with version 1 is rescored with version 2
- **THEN** each response counts for the option the candidate chose

#### Scenario: Option replaced
- **WHEN** an author removes the first option of a question and adds another, and an examination answered with version 1 is rescored with version 2
- **THEN** no response that chose the removed option counts as the added one

#### Scenario: Option removed in one version, and another added in the next
- **WHEN** an author removes the last option of a question in version 2 and adds another in version 3, and an examination answered with version 1 is rescored with version 3
- **THEN** no response that chose the removed option counts as the added one

### Requirement: Reading a question
The assessment platform SHALL return a version of an item as a question, to a request with `content:read`, where that question written again would give an equal document, wherever the item was written. One without a title, a language, or what stands for a sound or a video SHALL be returned as a question that lacks it, and one with a title above 200 characters or lines that read the same as it is, so that its author can add the one and mend the other.

#### Scenario: Question read as it was written
- **WHEN** an author reads a question of each kind and stores each unchanged
- **THEN** each new version's document equals the one before it

#### Scenario: Imported choice item
- **WHEN** an author imports an item that holds one choice interaction of a single right option and response processing by the standard template `match_correct`, and reads it as a question
- **THEN** the question is of the kind `one_answer`, with the options and the right one

#### Scenario: Imported item without a language
- **WHEN** an author reads as a question an imported choice item that states no language, and stores it unchanged
- **THEN** the question is returned without a language, and storing it is refused with 422, naming `language`

### Requirement: Documents that say the same
Two documents SHALL count as equal where they differ only in comments, in white space that separates nothing, in a paragraph alone in a prompt in place of its words, in the way a number, a truth value, or the URL of a template of QTI is written, and in the order of attributes, of classes, of the declarations of responses, of the entries of a mapping, of the values of a response without an order, and of catalogs and their cards.

#### Scenario: Item in another hand
- **WHEN** an author reads as a question an imported choice item that has its attributes in another order, and writes its default score as `0.0`
- **THEN** the question is returned, and stored again it is scored as before

### Requirement: What an item need not state
Two documents SHALL count as equal where one alone states what holds without it: a default, on the body the direction in which the language of the item is written, an entry of a mapping that gives what a value without one gets, or that is another way to type an accepted text, a number of matches that nothing can exceed, the greatest score, or the name and the version of the tool that wrote the item.

#### Scenario: Item that states what holds without it
- **WHEN** an author reads as a question an imported choice item that names the tool that wrote it, states `shuffle="false"`, and declares no greatest score
- **THEN** the question is returned, and stored again it is scored as before

#### Scenario: Imported answer that is typed
- **WHEN** an author reads as a question an imported item that accepts `Al-Qur’an`, and no other way to type it
- **THEN** the question is returned with that answer, and stored again it accepts `Al-Qur'an` as well

#### Scenario: Arabic item that states no direction
- **WHEN** an author reads as a question an imported item whose language is Arabic and whose body states no direction
- **THEN** the question is returned, and stored again its text runs from right to left

### Requirement: Pace of a spoken question
A spoken question SHALL be able to state that a candidate may end the preparation and speak at once, and that they may end the recording and hear it (`specs/player/rendering` "Recording begun by the candidate" and "Recording heard by the candidate"). One that states neither SHALL allow neither.

#### Scenario: Spoken question at the candidate's own pace
- **WHEN** an author ticks in one question that candidates may start recording before the time to prepare is over, and in another that they may stop the recording and hear it
- **THEN** the recording interaction of the first has a `data-begin-early` of `true`, that of the second a `data-playback` of `true`, and each question is read back as it was written

### Requirement: Module of a spoken question
The document of a spoken question SHALL name the module that records by a digest of the module, for a player that does not run its own, so that questions with different modules are exported together. A question SHALL be read whichever release of the assessment platform wrote its module.

#### Scenario: Spoken questions of two origins exported
- **WHEN** an author exports together a spoken question written in the item bank and one imported with a different module at `modules/recording.js`
- **THEN** the response is a content package that holds both questions, each with its own module

#### Scenario: Spoken question of another release
- **WHEN** an author changes a spoken question that names the module of an earlier release
- **THEN** the question is read, and the new version names the module of this release

### Requirement: Spoken question in another player
In a player that does not run its own, the module of a spoken question SHALL record the answer once, when the candidate starts it and the browser gives the microphone: it counts down the seconds to prepare, records for the seconds to speak at 32 kbit/s, as the player does, and gives the recording as a file. It SHALL restore the answer from its state or, in a player that kept none, from the value of the response. Without a recorder or a microphone, it SHALL say so and give no answer.

#### Scenario: Spoken question answered in another player
- **WHEN** a candidate presses Start by the keyboard in a player that runs the module of a question with 1 second to prepare and 1 to speak, and allows the microphone
- **THEN** the module counts both down, gives the player a response of base type `file` that a browser plays, frees the microphone, and, shown again with its state, shows the answer as recorded

#### Scenario: Answer kept without a state by another player
- **WHEN** a player shows the question again, or for review, with the value of its response and no state
- **THEN** the module shows the answer as recorded, offers no start, and gives that value back

#### Scenario: Microphone refused in another player
- **WHEN** the candidate refuses the microphone, or it is unplugged while they prepare
- **THEN** the module says at once, in English and Indonesian, that nothing was recorded and what to do, and offers to start again

#### Scenario: Microphone gone while another player records
- **WHEN** the microphone is unplugged while the module records
- **THEN** the module stops, and gives what it recorded until then

#### Scenario: Spoken question left while another player records
- **WHEN** the candidate goes to another question while the module records, or while the browser asks for the microphone
- **THEN** the module frees the microphone, and gives no answer

#### Scenario: Another player that cannot record
- **WHEN** the browser of the candidate has no recorder, or the page of the player allows no microphone
- **THEN** the module says that the player cannot record a spoken answer, and offers no start

### Requirement: Items that cannot be changed here
Where a version of an item cannot be read as a question without loss, or has more of something than a question can state, such as options, the assessment platform SHALL refuse with 409 and the code `question_not_editable`, SHALL name in `errors` each thing that stands in the way, and SHALL change nothing. The item SHALL be previewed, assembled, exported, and given a new version by an import as any other.

#### Scenario: Slider item
- **WHEN** an author reads as a question an imported item with a slider interaction
- **THEN** the assessment platform refuses with 409, names the slider interaction, and the document of the item is unchanged

#### Scenario: Style sheet of an imported item
- **WHEN** an author reads as a question an imported choice item that refers to a style sheet of its package
- **THEN** the assessment platform refuses with 409 and names the style sheet

#### Scenario: More options than a question can state
- **WHEN** an author reads as a question an imported choice item of 21 options
- **THEN** the assessment platform refuses with 409, and says that the options are more than 20

#### Scenario: Picture of an imported item without its size
- **WHEN** an author reads as a question an imported hotspot item whose picture states neither width nor height
- **THEN** the assessment platform refuses with 409 and names the width and the height of the picture

#### Scenario: Table with two right columns of a statement
- **WHEN** an author reads as a question an imported match item that is shown as a table and has two right columns of one statement
- **THEN** the assessment platform refuses with 409 and names the class that shows it as a table, since only pairs to match have several

#### Scenario: Weights of an item
- **WHEN** an author reads as a question an imported item that declares the outcome `IRT_B` with the value 0.7, by which a test weighs its score
- **THEN** the assessment platform refuses with 409, and says that the item holds a weight measured for it, which a change would make false

### Requirement: Passages
A request with `content:write` SHALL create a passage with a title of 1 to 200 characters and a text, stored in the item bank as a stimulus, and store changes of it as new versions; a request with `content:read` SHALL read it, under the same rules as a question. A question SHALL be able to state the passage it is about, when it is created, and a candidate SHALL be shown the passage with each question about it.

#### Scenario: Passage with two questions
- **WHEN** an author creates the passage "The rivers of Mars" and two questions about it, and assembles a test of both
- **THEN** a candidate is shown the passage beside each of the two

#### Scenario: Passage corrected
- **WHEN** an author stores version 2 of a passage that a published test holds
- **THEN** the candidates of that test read version 1, and a test assembled afterwards of its questions shows version 2

#### Scenario: Passage changed while a later one was imported
- **WHEN** an author reads a passage at version 1, a colleague imports a package with a changed passage and the question about it, and the author stores a change of version 1
- **THEN** the passage has a version 3, and a test assembled afterwards of its question shows it

### Requirement: A question is stored whole
A question the assessment platform refuses, or whose storing fails half-way, SHALL leave no item, and a refusal SHALL name every member it is about, by JSON pointer.

#### Scenario: Two things missing
- **WHEN** an author creates a question with a picture without a description and no right option
- **THEN** the refusal names both, and the item bank is unchanged

#### Scenario: One id in two texts
- **WHEN** an author creates a question whose text and first option each hold an element with the `id` `moon`
- **THEN** the refusal names the text of the option, and says that the `id` names something else

#### Scenario: Kernel gone half-way
- **WHEN** the kernel fails after a question's place was made and before its item was stored, and the client repeats the request with the same `Idempotency-Key`
- **THEN** the item bank holds the question once
