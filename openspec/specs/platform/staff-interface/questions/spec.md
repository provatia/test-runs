# platform/staff-interface/questions Specification

## Purpose

Defines the screens of the item bank on which authors write, paste, correct, find, and preview questions and passages.

## Requirements

### Requirement: Name of the area of questions
The area of the item bank SHALL be named "Questions" in English and "Soal" in Indonesian, and its link, the heading of its page, the title of the page, and every link back to it SHALL have that name. The page SHALL list questions first, then passages, question sets, and tests, and a screen of the staff interface SHALL say "item bank" nowhere.

#### Scenario: Way back
- **WHEN** an author whose interface is in Indonesian opens a question and follows the link back
- **THEN** the link, the heading of the page it leads to, and the area marked in the navigation all read "Soal"

### Requirement: Question named in a sentence
A sentence or a control that names a question SHALL hold its title in the quotation marks of the language of the interface, since that is its first words, which often end as a sentence does.

#### Scenario: Question that ends with a question mark
- **WHEN** an author whose interface is in Indonesian deletes the question "Berapa setengah dari lima?"
- **THEN** the dialog asks "Hapus “Berapa setengah dari lima?”?"

### Requirement: Finding questions
The item bank and the picker of a test SHALL show each question by its title and its kind, let an author narrow them by words, by kind, and by topic, and let the picker preview a question before it is added.

#### Scenario: Question previewed from the picker
- **WHEN** an author assembling a test previews a question in the picker and returns
- **THEN** the test holds what it held, and the picker shows the same questions

### Requirement: First question of an organisation
An empty item bank SHALL offer writing a question first, and pasting questions, writing a passage, and importing a package beside it. From there an author SHALL reach a saved question by stating its text, its options, and the right one alone, and from the saved question a new test that holds it.

#### Scenario: From an empty item bank to an examination
- **WHEN** an administrator of a new organisation writes a question of four options, previews it, saves it, puts it in a new test, and publishes an examination of that test
- **THEN** each step is offered on the screen the one before it ends on, and a candidate answers the question

### Requirement: Words of the editor
The screens on which questions and passages are written SHALL use none of the words QTI, item, interaction, stimulus, response, outcome, identifier, and rubric, and SHALL say of each setting that has a default what the default does.

#### Scenario: Question with nothing opened
- **WHEN** an author opens the screen of a new question
- **THEN** it shows the kind "Multiple choice, one answer", the question, four options, and 1 point, and says that wrong answers cost nothing

### Requirement: More kinds of question
The choice of a kind SHALL offer the six kinds of "Questions answered by choosing" and "Questions answered by typing or speaking" of `specs/platform/questions` first, and the others behind one step that shows each by a name in plain words, one line of what candidates do, and a drawing. While these are looked at, what was entered SHALL stay as it is, and SHALL take a file that is on its way.

#### Scenario: Author who needs none of them
- **WHEN** an author opens the kinds of a new question
- **THEN** six kinds are listed, and "More kinds" after them

#### Scenario: Gaps in a text
- **WHEN** an author chooses "More kinds" and then "Gaps in a text"
- **THEN** the text of the question is kept, and the screen says to select a word and make it a gap

#### Scenario: Further kind chosen while a picture is stored
- **WHEN** an author chooses a picture for the text of a question, chooses "More kinds", and, once the picture is stored, multiple choice with several answers
- **THEN** the text shows the picture, and the rows that were open are open

### Requirement: Kind changed while writing
When an author changes the kind of a new question, the interface SHALL keep what the two kinds share, and SHALL bring back the rest when the author returns to the first kind before saving.

#### Scenario: To an essay and back
- **WHEN** an author who has written a text and four options changes the kind to an essay, and back
- **THEN** the text was kept throughout, and the four options are there again

#### Scenario: Second right option found
- **WHEN** an author who has marked option B right finds that C is right as well, and changes the kind to several right answers
- **THEN** B is marked, and the author marks C

### Requirement: Words that a tick leaves out
Where an author states that a picture only decorates, that the question tests listening, or that nothing is said in a video, the interface SHALL leave out the description of the picture, the transcript of the sound, or the captions of the video, and SHALL have them again when the author takes that back before saving.

#### Scenario: Listening ticked by mistake
- **WHEN** an author who has written the transcript of a sound ticks "The question tests listening", and unticks it
- **THEN** the transcript is there as it was

### Requirement: Lines that read the same
Where two options, statements, columns, choices, or words of a bank read the same, the interface SHALL say so beside the later one, or beside the pasted question, before it is saved, since candidates cannot tell which of them counts. It SHALL NOT save them.

#### Scenario: Two options that read the same
- **WHEN** an author writes "Mars" as the first and as the third option of a question
- **THEN** the interface says beside the third that it reads the same as the first, and saves the question once the third reads otherwise

### Requirement: Names of options and words
Where the editor names an option, a column, a word of a bank, or a place in a text, in a list or beside a button, it SHALL name it by its words, with each picture in it by its description, and each formula and script as in a title (`specs/platform/questions` "Title and identifier of a question").

#### Scenario: Columns that are a picture and a formula
- **WHEN** the columns for the statements of a question are a picture described as "The sun" and the formula 12½
- **THEN** a screen reader names the two answers beside each statement "The sun" and "12 1/2"

### Requirement: Question whose text holds no word
The interface SHALL ask for no title of a question. It SHALL title one whose text holds no word by the first of these that is there: what its pictures show, a word of its parts or of its pasted options, and the signs it is written in.

#### Scenario: Pattern of signs
- **WHEN** an author writes the question "○ △ □ ○ △ …" with the options "○", "△", and "□", and saves it
- **THEN** it is saved, and the item bank lists it under "○ △ □ ○ △ …"

### Requirement: Lists that are full
Where a list of the editor holds as many entries as it may, the interface SHALL say how many that is beside the button that adds one, and a screen reader SHALL say it as the last is added. The button SHALL keep the focus and SHALL add nothing more.

#### Scenario: Twentieth option
- **WHEN** an author adds the twentieth option of a question, and presses Add an option again
- **THEN** "There may be 20." stands beside the button, which has the focus, and the question has 20 options

### Requirement: Range of words of an essay
Beside the fields for the least and the greatest number of words of an essay, the interface SHALL say that candidates see how many words they have written and do not see the range, so that the text of the question has to state it.

#### Scenario: Range that a candidate has to be told
- **WHEN** an author opens the fields for the range of words of an essay
- **THEN** the interface says beside them that candidates read the range only in the text of the question

### Requirement: Marking places in a text
Every kind that marks places in a text SHALL do so in one way: the author selects words and presses one button, and each place is listed below the text, in the order of the text, with what the kind asks of it. A place whose words are deleted SHALL leave the list, and return with them when the deletion is undone.

#### Scenario: Gap made with the keyboard
- **WHEN** an author selects a word with Shift and the arrow keys, moves to the button with Shift+Tab, and presses it
- **THEN** the word is a gap, its former word is the right answer, and the focus is in the list at that gap

#### Scenario: Word with help made a gap
- **WHEN** an author asks for help with a word, and then makes a gap of it
- **THEN** its former word is a choice of the gap without that help, nothing more is asked of the help, and the question can be saved

#### Scenario: Word deleted by mistake
- **WHEN** an author deletes a sentence with a gap that has three choices, and undoes it
- **THEN** the gap and its three choices are there again

### Requirement: Marking places on a picture
Every kind that marks places on a picture SHALL do so in one way: the author draws a rectangle or a circle, or adds one with a button, and each place is numbered on the picture and listed below it with its name. Every place SHALL be moved and sized by pointer, by the arrow keys, and by entering its position and size in percent of the picture.

#### Scenario: Place without a pointer
- **WHEN** an author presses "Add a rectangle", moves it with the arrow keys, enlarges it with Shift and the arrow keys, and names it, by keyboard alone
- **THEN** the question holds the place where the picture shows it, and a screen reader was told its position after each move

#### Scenario: Place without dragging
- **WHEN** an author on a phone enters 40, 25, 10, and 10 percent for the left, the top, the width, and the height of a place
- **THEN** the place stands there on the picture

#### Scenario: Circle on a low picture
- **WHEN** an author sizes a circle by the keyboard on a picture 600 pixels wide and 140 high, with Shift and the arrow down, and then with Shift and the arrow up
- **THEN** each press makes the circle larger, and then smaller

### Requirement: Right answers that are numbers
The interface SHALL save a right answer that is a number with every digit its author wrote but zeros that say nothing, and SHALL read the minus sign of a word processor as a hyphen. Of a whole number with more than 15 digits, which the assessment platform refuses, it SHALL say to accept it as a text.

#### Scenario: Whole number of 16 digits
- **WHEN** an author writes a whole number of 16 digits as the right one, and saves
- **THEN** nothing is sent, and the field says to write at most 15 digits, or to choose "A word or a few"

#### Scenario: Number of many digits
- **WHEN** an author writes "−3,14159265358979323846" as the right number, with the minus sign of a word processor
- **THEN** the question is saved with the right answer `-3.14159265358979323846`

### Requirement: Right answers that count as one
The interface SHALL show and save as one the right answers that are the same number, or texts that the assessment platform scores alike, which differ in nothing but capitals, how an accent is written, or a form that the platform adds (`specs/platform/questions` "Texts as a keyboard types them"). It SHALL say beside the field that capitals and the form of an apostrophe make no difference, and that a hyphen can be typed for a dash.

#### Scenario: Right answer written twice
- **WHEN** an author writes "2.5" and "2,50" as the right answers of a question, both numbers
- **THEN** the question is saved with one right answer

#### Scenario: Right answer in two spellings
- **WHEN** an author writes "Straße" and "STRASSE" as the right answers of a question, both texts
- **THEN** the question is saved with "Straße" as its one right answer

#### Scenario: Right answer with an apostrophe
- **WHEN** an author saves `Al-Qur'an` as the one right answer, which the assessment platform accepts in both forms, and opens the question again
- **THEN** one right answer is shown

#### Scenario: Right answers with two dashes
- **WHEN** an author writes `1945–1949` and `1945—1949` as the right answers of a question, both texts
- **THEN** the question is saved with `1945–1949` as its one right answer

### Requirement: Dashes for the characters of a gap
For gaps to type in, the interface SHALL offer one choice that shows a dash for each missing character in all of them, off at first, and SHALL say of each gap how many candidates see: the characters of its first right answer as it is saved, spaces and punctuation included. A number of dashes that was saved SHALL stay until that answer changes. A gap with more than 20 SHALL be named as what keeps the question from being saved.

#### Scenario: Letters left out of a word
- **WHEN** an author selects "net" in "planet", makes it a gap to type in, and ticks "Show a dash for each missing character"
- **THEN** the gap is said to have 3 dashes, and the question saved shows candidates three dashes after "pla"

#### Scenario: Number with dashes
- **WHEN** an author writes "2.50" as the right number of a gap with dashes
- **THEN** the gap is said to have 3 dashes, those of "2.5"

#### Scenario: Dashes that a client counted
- **WHEN** a client created a gap that accepts "net" and "nets" with 4 dashes, and an author changes the explanation of the question alone
- **THEN** the question saved has 4 dashes in that gap

### Requirement: Order that candidates find
The interface SHALL draw by chance the order in which candidates find the choices of a gap, the matches of pairs, and the words of a bank, as an author writes them, so that the right one stands at each place about equally often. It SHALL show that order, and let the author change it. An order that was saved, or that the author chose, SHALL stay when something else of the question changes.

#### Scenario: Right choice of many gaps
- **WHEN** authors make the words of many texts gaps, each with two other choices, and order none of them
- **THEN** the right choice stands first, second, and third about equally often

#### Scenario: Saved list of a gap
- **WHEN** an author changes the explanation, a word, and the right choice of a question whose gap offers "were", "are", and "is" in this order
- **THEN** the gap of the question saved offers its choices in the same order

#### Scenario: Order chosen by the author
- **WHEN** an author moves "are" before "is" in the list of a gap, and adds "were"
- **THEN** "are" stands before "is" in the question saved

### Requirement: Match of one pair
What an author types as the match of one entry SHALL change the match of that entry alone, also where another entry has the same. The match of the others SHALL keep its name, by which the answers already given name it, so that a rescoring counts them as before.

#### Scenario: Match of one pair of two that share it
- **WHEN** an author opens a question that pairs Indonesia and Japan with "Asia", and types "East Asia" as the match of Japan
- **THEN** Indonesia is matched with "Asia" as before, and an answer that matched Indonesia with it is right in the question saved

### Requirement: Nothing sent tells what is right
A candidate who reads the source of the page SHALL learn nothing of what is right from how the interface states a question. It SHALL draw by chance the name of each choice of a gap, match, entry, word of a bank, place in a text, and place on a picture, SHALL state the places of a picture row by row from its top, each from the left, and SHALL let every word or match be used as often as the one that is right most often, where the author gives all the same number.

#### Scenario: Names of the choices of many gaps
- **WHEN** authors make the words of many texts gaps, each with two other choices
- **THEN** the name of the right choice comes first, second, and third in the order of the alphabet about equally often

#### Scenario: Right place drawn first
- **WHEN** an author draws the right place at the foot of a picture, and then a wrong one above it
- **THEN** the question saved states the upper place first

#### Scenario: Word right in two gaps
- **WHEN** a word of a bank is right in two gaps, and the author lets each word be used once
- **THEN** each word of the question saved may be used twice

### Requirement: Part of a text that is kept
What a text holds and the text editor has no button for SHALL be shown as candidates see it, named as kept, and able to be moved and deleted whole, and SHALL be saved as it was.

#### Scenario: Two columns of an imported question
- **WHEN** an author changes the last sentence of an imported question whose text begins with two columns side by side, and saves it
- **THEN** the new version holds the two columns as they were

#### Scenario: List in a cell of an imported table
- **WHEN** an author changes the first sentence of an imported question whose table has a list in one of its cells, and saves it
- **THEN** the new version holds the table as it was, with the list in its cell

### Requirement: Text pasted into a question
When text is pasted into a field of the editor, the interface SHALL keep the markup that "Texts of a question" of `specs/platform/questions` admits, take the rest as plain text, and say so when a picture, a table, or the colour or strike-through of some words was left out. What holds nothing that the field takes SHALL change nothing, pasted or dropped. Cells pasted into a table SHALL stand there in their rows and columns, merged ones included, and those around them SHALL keep their words.

#### Scenario: Paragraph of a word processor
- **WHEN** an author pastes a red paragraph with a bold word and an embedded picture from a word processor
- **THEN** the text holds the paragraph with its bold word and no colour, and the interface says that the picture has to be inserted

#### Scenario: Underlined word and one in red
- **WHEN** an author pastes "the word rapid", with "rapid" underlined, and then "the word slow", with "slow" in red
- **THEN** the text holds "rapid" underlined, and after the second the interface says that a colour was left out

#### Scenario: Screenshot pasted over chosen cells
- **WHEN** an author chooses two cells of a table and pastes a screenshot
- **THEN** the cells hold their words, and the interface says that the picture has to be inserted

#### Scenario: Merged cells pasted into a table
- **WHEN** an author pastes two rows of two columns, the second one merged cell, over the last two columns of a table
- **THEN** the table holds them with the merged cell, and the words of its first column

### Requirement: Formula being written
What an author writes of a formula SHALL belong to its text from the first letter, in its place there, without being confirmed, in whatever is saved, previewed, or kept by the browser meanwhile. Going on in the text SHALL close the formula and leave the cursor where the author put it, and one undo SHALL take the formula away whole. The Escape key and "Cancel" alone SHALL give up what was written since the formula was opened.

#### Scenario: Question saved within a formula
- **WHEN** an author writes "x+1" as a formula in the text of a question or a passage, and presses the button that saves it, without Enter or "Put it in the text"
- **THEN** what is saved holds the formula in its place

#### Scenario: Words written behind a formula
- **WHEN** an author begins a formula behind "Half" in "Half is less", writes "x+1", presses behind "less", and writes "!"
- **THEN** the formula stands behind "Half" and "!" behind "less", and two undos take away "!" and then the formula

#### Scenario: Second formula begun within one
- **WHEN** an author who has written "x" as a formula begins another with "Insert" and writes "y"
- **THEN** the text holds both, the first where it was begun

#### Scenario: Command typed and left
- **WHEN** an author writes "x+\alpha" as a formula and presses Tab or anywhere else at once
- **THEN** the text holds x+α

#### Scenario: Picture stored within a formula
- **WHEN** a picture that an author has chosen is stored while the author changes a formula of an option
- **THEN** the picture stands behind the formula, in which the author writes on

#### Scenario: Browser closed within a formula
- **WHEN** the browser is closed while an author writes "1/2" as a formula in a new question, and the page is opened again
- **THEN** the text holds the formula, which opens as it was written

#### Scenario: Formula given up
- **WHEN** an author changes the formula "x" to "x+1", and presses Escape or "Cancel"
- **THEN** the text holds "x" as before

#### Scenario: Formula of another program opened
- **WHEN** an author opens a formula that another program wrote, and leaves it with nothing written
- **THEN** it stays as it was

### Requirement: Formula that cannot be read
A formula with a part that is missing or not known SHALL be kept as it is written and say so in its place. A question, a passage, or instructions that hold one SHALL NOT be saved or previewed before the formula is completed or taken out.

#### Scenario: Formula with a part that is not known
- **WHEN** an author writes "x+\unknown" as a formula, and presses "Save the question" or "Preview"
- **THEN** neither happens, what is missing leads to the formula, which says that a part of it is missing or not known, and a draft opened again holds it as it was written

#### Scenario: Instructions with a formula that cannot be read
- **WHEN** a test or a question set is saved whose instructions hold such a formula
- **THEN** nothing is sent, and the row of the instructions opens and says so

### Requirement: What a picture shows
Below a text that holds pictures the editor SHALL ask what each of them shows, or that it only decorates, in the language of the text and in its direction. Spaces alone SHALL be no description. Once an author has inserted a picture, the focus SHALL be on what it shows.

#### Scenario: Spaces for a description
- **WHEN** an author enters two spaces as what the picture of a question shows, and saves
- **THEN** nothing is sent, and the summary leads to that field

#### Scenario: Picture put before another
- **WHEN** an author puts the cursor before the picture that a paragraph of an Arabic question holds, and inserts another
- **THEN** the field for what the new picture shows has the focus, holds nothing yet, and runs from right to left

#### Scenario: Picture of what is heard
- **WHEN** an author puts a picture into the transcript of a sound, says nothing of it, and saves
- **THEN** nothing is sent, and the summary leads to the field for what the picture shows

### Requirement: Pictures of a question on a dark page
The editor SHALL show each picture of a question on white in every variant and in the system's forced colours, as candidates see it ("Pictures on a dark page" of `specs/player/design-system`), and the places that it draws on one in the colours of a light page.

#### Scenario: Black drawing in a dark editor
- **WHEN** an author whose system is dark puts an image drawn in black on a transparent ground into a text, and marks places on another
- **THEN** both stand on white, and the lines and the numbers of the places are dark

### Requirement: Writing in any script
The text fields of the editor SHALL take text composed by an input method without losing or repeating a character, and SHALL show a text in the direction of the question's language, and words of another in that of theirs. They SHALL state each language to a screen reader, and that of the interface for the words by which it calls a part of the text. Words of a question that name a row or a choice of the interface SHALL state their language too.

#### Scenario: Japanese composed
- **WHEN** an author composes "火星" with an input method in the text of a question and confirms it with Enter
- **THEN** the text holds "火星" once, in one paragraph

#### Scenario: Arabic question
- **WHEN** an author chooses Arabic as the language of a question
- **THEN** its text and its options run from right to left, and the rest of the screen as before

#### Scenario: Sound in an Arabic question
- **WHEN** a screen reader reads the text of an Arabic question that holds a sound, in the English interface
- **THEN** it is told that the word "Sound" there is English, and all else Arabic

#### Scenario: Rows of an Arabic question
- **WHEN** a screen reader reads the row of a gap, of a marked word, or of a word with help of an Arabic question, in the English interface
- **THEN** it is told that the word is Arabic, and the rest of the row English

#### Scenario: Menu of Arabic words
- **WHEN** an author opens the menu of the right word of a gap in an Arabic question, in the English interface
- **THEN** the page states Arabic for each word there, and not for the choice of none

#### Scenario: Language that only a school knows
- **WHEN** an author opens an imported question whose language is `x-school`, a tag of private use, and marks a word of it
- **THEN** the text runs from left to right, and the word is marked

### Requirement: Language of words in a text
An author SHALL be able to give the words chosen in a text of the editor each language that a question can have, or the paragraph of the cursor where none are chosen, and that of the question again. A paragraph chosen whole SHALL have the language itself. The name of a language SHALL stand behind its words on the screen alone. The text saved SHALL state the language and its direction. Words SHALL keep their language when they are corrected, cut apart, moved, joined to others, or made a gap.

#### Scenario: English word in an Indonesian question
- **WHEN** an author chooses "book" in the Indonesian text "Arti kata book adalah buku." and gives it English
- **THEN** the text states English for "book" alone, whose name stands behind the word and is neither saved nor copied

#### Scenario: Paragraph in Arabic
- **WHEN** an author gives the paragraph of the cursor, "زرت UIN." after an Indonesian one, Arabic, with no words chosen
- **THEN** it is aligned to the right, with its full stop left of "UIN", and the first to the left as before, and the text states Arabic for the second alone

#### Scenario: Language taken away again
- **WHEN** an author chooses the Arabic word of an Indonesian sentence and "Same as the whole text", and then undoes that
- **THEN** the text states no language for the word at first, and Arabic again after one undo, with each letter in its place

#### Scenario: English option
- **WHEN** an author gives the option "book" of an Indonesian question English behind "More"
- **THEN** the option saved states it, and opened again shows English there

#### Scenario: English word corrected
- **WHEN** an author puts the letters that are missing before and behind the English word "rai" of an Indonesian sentence, and then writes " itu"
- **THEN** "Trains" is English, and "itu" is not

#### Scenario: Paragraphs of two languages joined
- **WHEN** an author joins the English paragraph "It rains." to the Indonesian "Artikan:" before it
- **THEN** "It rains." is still English, and "Artikan:" Indonesian

#### Scenario: Gap in an Arabic sentence
- **WHEN** an author makes a gap of the second of three Arabic words that stand in an Indonesian sentence
- **THEN** the three are still one part in Arabic, with the gap in it, and the word of the gap is Arabic in its answer

#### Scenario: Arabic item of a list
- **WHEN** the one paragraph of an item in a numbered list of an Indonesian question is Arabic
- **THEN** the item states the language itself, and its number stands at its right end, as candidates see it

#### Scenario: Marked words in two languages
- **WHEN** an author marks "kata كتاب" as one place, in which the second word is Arabic
- **THEN** the text saved holds one place of that `id`, and states no language within it

### Requirement: Words in Arabic letters
Words typed or pasted in Arabic letters SHALL have the language Arabic by themselves where the text around them is in a language of other letters, and so SHALL a paragraph that begins and ends in such letters, unless another word of it begins with a small letter, as no name does. The interface SHALL guess no other language, and SHALL give none to what stood there before, nor to what an author gave another. One undo SHALL take away what the author did last, with the language that it brought.

#### Scenario: Arabic word typed in an Indonesian sentence
- **WHEN** an author types "كِتَابٌ dan قلم" in an Indonesian question, letter by letter, as each key or an input method gives them
- **THEN** the text states Arabic for "كِتَابٌ", with its vowel signs, and for "قلم", and nothing for "dan"

#### Scenario: Arabic sentence with a name in Latin letters
- **WHEN** an author types "هل زُرْتَ UIN، في عام 2026؟" in an Indonesian question
- **THEN** the paragraph is Arabic as a whole, with its first word at the right and its question mark at the left end

#### Scenario: Verse pasted from another program
- **WHEN** an author pastes two verses of the Quran from a word processor that calls them `AR-SA`, or from a page of the web that calls them English
- **THEN** each paragraph is Arabic, and the text states nothing else of that program

#### Scenario: Persian words in an Indonesian question
- **WHEN** an author gives "کتاب", which was taken for Arabic, Persian, and types a second Persian word behind it
- **THEN** both words are Persian

#### Scenario: Arabic word that stood there before
- **WHEN** an author opens a question whose text holds "كتاب" without a language, and corrects the Indonesian word beside it
- **THEN** the text holds "كتاب" without a language as before

#### Scenario: Indonesian word in an Arabic question
- **WHEN** an author types "كلمة buku" in an Arabic question
- **THEN** the text states no language for either word until the author gives "buku" Indonesian

### Requirement: Editor operated without a pointer
Every operation of the editor SHALL be possible with the keyboard alone and by touch on a screen 320 CSS pixels wide. Its text fields SHALL have names, SHALL tell a screen reader which formatting is on, SHALL be left with Tab, and SHALL leave the Escape key to what stands over them. An option SHALL be moved with buttons. A button that goes as it is pressed SHALL leave the focus to what comes in its place.

#### Scenario: Menu left open over a text
- **WHEN** an author opens "Insert" above a text, goes past its last entry into the text with Tab, and presses Escape
- **THEN** the menu closes, and the author writes on in the text

#### Scenario: Video in a sign language
- **WHEN** an author chooses the video in which a word is signed, has it shown, and removes it, by keyboard alone
- **THEN** the focus stays on the button that chooses while the file is stored, goes to the video, and is on that button again

#### Scenario: Question written with the keyboard
- **WHEN** an author writes a question with a superscript, a picture, and four options, moves the last option up, marks it right, and saves it, by keyboard alone
- **THEN** the saved question holds all of it

#### Scenario: Question written on a phone
- **WHEN** an author opens a new question in a viewport 320 CSS pixels wide
- **THEN** every control is at least 44 CSS pixels high and wide, and the page needs no horizontal scrolling

### Requirement: Preview from the editor
The interface SHALL show an author the question as it stands, saved or not, in the player candidates use, and SHALL bring them back to what they were writing, unchanged.

#### Scenario: Preview of an unsaved question
- **WHEN** an author previews a new question, answers it, and returns
- **THEN** everything entered is there, and the focus is on the button that opened the preview

### Requirement: Refused preview
Where a preview is refused, the interface SHALL say why. It SHALL ask for context variables, an environment identifier, and the credentials of CAT engines where the refusal names what the preview was given or lacks, or where the author asks to enter them, and for the credentials in the preview of a test alone. It SHALL offer to enter them where the content declares a context variable, and otherwise once some were given.

#### Scenario: Preview while the kernel is out of reach
- **WHEN** an author previews a test, and the kernel does not answer
- **THEN** the screen says so and offers to start the preview again, and asks for nothing else

#### Scenario: Preview of content that declares no context
- **WHEN** an author previews an essay that declares no context variable, and then a test with an item that declares `COHORT`
- **THEN** the first preview offers to start again, and the second to set the context too

### Requirement: End of the preview of a test
At the end of the preview of a test the interface SHALL say that candidates read what the test itself says there above their answers, and only where the examination lets them read these.

#### Scenario: Test that says at its end who has passed
- **WHEN** an author comes to the end of the preview of a test, and of one of a question
- **THEN** the first says when candidates read what the test says there, and the second says only that the end is reached

### Requirement: Preview of a test whose parts are chosen
The interface SHALL begin the preview of a test with every part that candidates choose among, which would otherwise be left out, and SHALL offer the author the context variables that name them, with these parts entered, so that the author can take some out.

#### Scenario: Test of two parts to choose from
- **WHEN** an author previews a test whose parts `LISTENING` and `READING` are each chosen by `CHOSEN_PARTS`, and then asks to set the context
- **THEN** the preview begins with both parts, and the form holds `LISTENING READING` as the identifiers of `CHOSEN_PARTS`

### Requirement: Refused question
When a question cannot be saved, the interface SHALL keep what was entered, say at the top how many things are missing with a link to each, and say beside each what to do.

#### Scenario: Picture without a description and no right option
- **WHEN** an author saves a question whose picture has no description and none of whose options is marked right
- **THEN** the focus goes to a summary with two links, and each leads to its field, which says what to enter

#### Scenario: Recording in two parts
- **WHEN** an author saves a question in two parts whose texts both play the same recording
- **THEN** the summary leads to the text of the second part, which says that the recording is there already, and nothing is sent

#### Scenario: Range that no essay has
- **WHEN** an author asks for an essay of at least 200 and at most 100 words, and saves it
- **THEN** the summary leads to the two fields, and a screen reader says with them that the greater number comes last

### Requirement: What a correction reaches
The page of a question SHALL list each examination that holds it, with its version of the question, when it opens or how many have started, and whether results are released, and apart from them the tests and the question sets that hold it, each with its version. For an examination with an earlier version than the latest it SHALL lead a staff member with `results:write` to using the latest there, and say to anyone else that an administrator does so.

#### Scenario: Wrong key found after an examination
- **WHEN** an administrator marks another option right in a question of the test "Planets", which one closed examination offered, and gives "Planets" the corrected question
- **THEN** the page names that examination with version 1 of the question, leads to rescoring it, and says that everyone can get the points of a question without a right answer

#### Scenario: Correction read by its author
- **WHEN** an author without `results:write` opens a question that an examination holds in an earlier version
- **THEN** the page names the examination and its version, says that an administrator scores it again, and offers no button beside it

#### Scenario: Colleague saved meanwhile
- **WHEN** an author saves a change of version 1 of a question of which a colleague has saved version 2
- **THEN** the interface says that theirs is version 3, that version 2 is kept, and leads to it

### Requirement: What a corrected passage reaches
The page of a passage SHALL list each examination that presents it, as that of a question does, with the version that whoever begins next reads. For a published one with an earlier version than the latest it SHALL say that whoever begins from now on can read the latest, that whoever has begun keeps theirs, and that no score changes, and SHALL lead a staff member with `results:write` to using it, and say to anyone else that an administrator does so. A closed one it SHALL name without either.

#### Scenario: Passage of an open and of a closed examination
- **WHEN** an administrator opens the page of a passage that was corrected after two examinations were published, one of which is closed, and again once the test holds the corrected passage
- **THEN** both times the page names both with version 1, and leads from the open one alone to using version 2

### Requirement: Points for everyone where candidates are compared
Before everyone is given the points of a question in an examination that ranks its candidates or computes cohort scores, the staff interface SHALL say that whoever had the question right can fall in these, and whoever had it wrong can rise.

#### Scenario: Points given where candidates are compared
- **WHEN** an administrator wants to give everyone the points of a question in an examination with a standardised score
- **THEN** the dialog says that whoever had the question right can fall in it, and whoever had it wrong can rise

### Requirement: Points of a faulty question for everyone
Beside each examination that somebody has started, the page of a question SHALL offer a staff member with `results:write` to give everyone its points. It SHALL first say how many people get how many points, whatever they answered, that they see their new score at once where results are released, how many still write, and, beside its latest version, that only its points change, and SHALL ask why. Where it cannot, it SHALL say what to do instead, and where it is done, that everyone has its points.

#### Scenario: Two right answers found in a released examination
- **WHEN** an administrator gives everyone the points of a question worth 5, which 640 people were given in the closed and released examination "Tryout SKB 3", and enters why
- **THEN** the dialog asks "Give everyone 5 points in “Tryout SKB 3”?", its button says "Give 5 points to 640 people", and afterwards the page says beside the examination that the question is annulled there

#### Scenario: Points given while people still write
- **WHEN** an administrator wants to give everyone the points of a question in an examination that holds its latest version, in which 2 of 30 people still write
- **THEN** the dialog says that 2 are still writing and will have them once done, and that nothing of the question changes, only its points

#### Scenario: Reason left empty
- **WHEN** the administrator confirms without a reason
- **THEN** the dialog asks for one beside the field, and nothing changes

#### Scenario: Points given by a colleague meanwhile
- **WHEN** two administrators are asked at once why everyone gets the points of a question, and the second confirms after the first
- **THEN** the second is told that everyone was given them already, and the page says beside the examination that the question is annulled there

#### Scenario: Question that a marker scores
- **WHEN** an administrator wants to give everyone the points of an essay
- **THEN** the interface says that a marker gives its points, and that each mark is corrected in the results

### Requirement: Points of parts given together
A saved question in parts whose points are for all of them together SHALL open for a change without points for any option. Once its author has each part give its own, a part SHALL give 1 point until they enter others.

#### Scenario: Parts that are to give points of their own
- **WHEN** an author opens a question of two parts with 2 points for both together, and has each part give points of its own
- **THEN** each part gives 1 point, and the question can be saved without points for an option

### Requirement: Change of what holds a question
Beside each test and each question set that holds an earlier version of a question, the interface SHALL lead an author to changing it. A test that holds the question through a set whose latest version holds an earlier one SHALL name that set, and SHALL be offered once the set holds the latest, since a test takes from a set what the set holds.

#### Scenario: Question of a set corrected
- **WHEN** an author corrects a question that the set "Ratios" holds, through which the test "Planets" holds it
- **THEN** the page leads to changing "Ratios" and says beside "Planets" that "Ratios" is changed first, and, once "Ratios" is saved with the correction, leads to changing "Planets"

### Requirement: Question that is not changed here
For an item that cannot be read as a question, the interface SHALL say in plain words what keeps it from being changed here and how a corrected one is brought in. The page of the item SHALL also say that it works in tests as it is, unless something in it will not ("What will not work in a question") or is another system's ("Item written for another system").

#### Scenario: Imported slider item
- **WHEN** an author opens an imported item with a slider interaction
- **THEN** the page says that candidates answer it by moving a slider and that it cannot be changed here, and offers its preview

### Requirement: Package of names that are in use
Where names of a package are in use here by content that is not the same, the interface SHALL say that nothing is imported yet and how many there are, show the first 10 with their titles in the package and here, and ask whether they are the same questions in another version, or others. For others it SHALL ask for a name of the package, proposing the file's, and say why where the package takes none. The file SHALL stay chosen. Where names are in use under that name too, it SHALL ask again.

#### Scenario: Questions of another seller
- **WHEN** an author imports `Kings.zip`, whose question `q1`, "First king", is "Red planet" here, and says that these are other questions
- **THEN** the page has shown both titles, proposes the name `Kings`, and imports the package with the prefix `Kings-`

#### Scenario: Correction of another seller's package
- **WHEN** an author imports the corrected `Kings.zip`, says that these are other questions, of the name `Kings`, and then that they are the same
- **THEN** the page has asked again, with what is here under `Kings`, and imports the package with that prefix as one of new versions

#### Scenario: Name that another package has
- **WHEN** the questions here under the name `Kings` are others too, and the author says so
- **THEN** the page asks for another name, and sends nothing under `Kings` again

#### Scenario: Package that takes no name
- **WHEN** an author says that the questions of a package are others, and its test counts the questions of a section by the identifier of the section's own document
- **THEN** the page says that the package cannot take a name and why, names the file and the line, and what its maker has to change, and the author can still say that the questions are the same

#### Scenario: Same questions with a fault of their own
- **WHEN** an author says that the questions of a package are the same, and the package is refused for a file in it that is too large
- **THEN** the page names the file and what is wrong with it, and does not say that the package cannot take a name

### Requirement: Packages that titles do not tell apart
Of the names in use, the interface SHALL show those first whose titles in the package and here differ, tests before the rest. Each title here SHALL open that version in a new tab, so that the file and the answer stay. Where the titles of every pair shown are the same, the interface SHALL say that they do not tell whether the questions are, and to open what is here.

#### Scenario: Questions titled by their numbers
- **WHEN** an author imports "Sejarah kelas 11", whose questions are titled "Soal 1" to "Soal 12", and the test "Kimia kelas 10" and its questions have the same names and titles here
- **THEN** the page shows both tests before the first 9 questions, and what is here opens in a new tab

#### Scenario: Titles that tell nothing
- **WHEN** the tests of both packages have names of their own, so that the questions alone have names in use
- **THEN** the page says that the titles are the same and do not tell, and to open what is here

### Requirement: What an import has to check
Where an import stored a question on which nobody can score, whose key holds an answer that nobody can give, or whose companion materials Provatia does not show, the interface SHALL list those questions before the rest, say how many they are, and say of each what is wrong. Each SHALL lead to the version that was imported.

#### Scenario: Two of three questions to check
- **WHEN** an author imports a package of three questions, one with a key that names no option and one that declares a calculator
- **THEN** the page lists two under "2 to check", each with what is wrong, and the third under "The rest"

#### Scenario: Nothing to check
- **WHEN** an author imports a package of questions with nothing to check
- **THEN** the page lists all under one heading

### Requirement: What was here before an import
Where an import put content back to an earlier version, the interface SHALL list it before all else, say which version it is again, and lead to the version it replaced. It SHALL list last what the package holds as it was here already, and SHALL say how many versions were stored, or that nothing was new.

#### Scenario: Older package imported
- **WHEN** an author imports a package of three questions, of which one was here in the same version, one is changed, and one has the document of version 1, which version 2 had replaced
- **THEN** the page lists the third first, as version 1 again, with a link to version 2, then the second, and then the first as unchanged

#### Scenario: Package of what is here
- **WHEN** an author imports a package whose content is all here in the same versions
- **THEN** the page says that nothing is new

### Requirement: What will not work in a question
The page of a question SHALL say, without being asked, that nobody can score on it, and where and how its key is wrong: the options it names that the question does not have, the pairs nobody can make, or the number of answers a candidate may give. It SHALL name each companion material, and say that Provatia does not show it to candidates, and that it is to be handed out in the room or put into the question. One notice SHALL say this and how the question is corrected, here or where it came from.

#### Scenario: Key that names no option
- **WHEN** an author opens an imported question of the options `A` and `B` whose key is `C`
- **THEN** the page says that nobody can score on it, that its key names `C` while its options are `A` and `B`, with the line and column, and that it is corrected by changing it and saying which answer is right

#### Scenario: Key of a pair the wrong way round
- **WHEN** an author opens an imported question that pairs the text `T1` with the gap `G1`, and whose key is `G1 T1`
- **THEN** the page says that nobody can score on it, and that `G1 T1` is a pair that cannot be made and may be the wrong way round

#### Scenario: Key of three answers where two may be given
- **WHEN** an author opens an imported question of whose options a candidate may choose 2, and whose key is three of them
- **THEN** the page says that nobody can score on it, that its key has more answers than the 2 a candidate may give, and that it is corrected by letting more be chosen or marking fewer as right

#### Scenario: Calculator that no candidate gets
- **WHEN** an author opens an imported question that declares a calculator
- **THEN** the page names the calculator, says that Provatia does not show it to candidates, and does not say that the question works as it is

### Requirement: Page of an earlier version
The page of a version that is not the latest SHALL say so and lead to the latest. It SHALL NOT offer to change the content, to write a question about it, or to use it in an examination, each of which takes the latest version.

#### Scenario: Earlier version of a test opened
- **WHEN** an author opens version 1 of a test of which version 3 is the latest
- **THEN** the page leads to version 3 and offers the preview of version 1, and neither a change nor an examination of it

### Requirement: Deleting what is previewed
While only a preview, or an examination already deleted, holds up the deletion of a question or a test, its page SHALL say that one of these is being removed first and SHALL ask for the deletion again by itself for 15 seconds, before it asks the author to delete it again. The page of a preview that a deletion ended SHALL say so, and SHALL offer no other start.

#### Scenario: Question deleted while a colleague previews it
- **WHEN** an author confirms the deletion of a question that a colleague previews, and the preview is gone 3 seconds later
- **THEN** the page says that a preview or a deleted examination is being removed first, the question is deleted without another press, and the colleague's page says that the preview has ended because the question is being deleted

#### Scenario: Preview that does not end
- **WHEN** a preview still holds up a deletion after 15 seconds
- **THEN** the page says that the question is not deleted yet, and asks for no more deletion by itself

### Requirement: Topic of a question
The editor of a question SHALL file the question, as it is saved, under the topic entered, and under none where the topic it had was emptied.

#### Scenario: Topic taken off a question
- **WHEN** an author changes a question filed under "Algebra", empties the topic, and saves the question
- **THEN** the question is stored and filed under no topic

### Requirement: Another like a question
The page of a question that can be changed SHALL offer to make another like it, which opens a new question with everything the first holds, its files, its topic, and its passage included, and says which question it starts from. What is saved SHALL be a question of its own, which a change of the first leaves as it is.

#### Scenario: Variant with another right answer
- **WHEN** an author opens a question about a passage, presses Make another like this, marks another option as right, and saves it
- **THEN** a second question about that passage is stored with the text, the options, the points, and the topic of the first, and the first has no new version

#### Scenario: Picture of a question from a package
- **WHEN** an author makes another like a question that a package brought in a directory, with a picture in the directory beside it
- **THEN** the new question is stored in the same root and shows the picture

### Requirement: What a version asks and scores
The page of a version of a content object SHALL name its kinds of question in plain words, and never by a name of a QTI element alone, and its outcomes with their ranges and who scores them. It SHALL say, without being asked, which entries of the table of an outcome no score reaches, and of the mapping of a response no answer, and why, and of a question or a passage whose sound tests listening, that nothing stands for the sound.

#### Scenario: Question that tests listening opened
- **WHEN** a staff member opens a question whose author stated that its sound tests listening
- **THEN** the page says that a candidate who cannot hear the sound gets nothing in its place

#### Scenario: Kinds of question of a test
- **WHEN** an author opens a test that holds choice questions and an essay
- **THEN** the page names both kinds under its title, in the words the list of questions names them by

#### Scenario: Grades from the lowest bound up
- **WHEN** an author opens a test whose table gives `GRADE` a value from 0, from 50, and from 80, in this order
- **THEN** the page says that the table never uses what it gives for 50 and 80, since an earlier entry takes every such score

#### Scenario: Exact spelling after any
- **WHEN** an author opens a question whose mapping gives 0.5 for `York` in any case, and after it 1 for `York` in its exact case
- **THEN** the page says that the mapping never gives its points for the second, since an earlier entry takes every such answer

### Requirement: What a version holds that only a vendor can run
Of a version that holds a vendor-defined extension (`specs/qti/content-inspection` "Vendor-defined extensions are identified"), itself or in a document that it pins, the page SHALL say, without being asked, where each stands, in which question or section document, and that Provatia keeps and exports it, cannot run it, and publishes no examination with it, and SHALL offer neither a preview nor an examination.

#### Scenario: Item written for another system
- **WHEN** an author opens an item whose response processing holds a `qti-custom-operator`
- **THEN** the page says that a step of the scoring, at its line and column, cannot be run, and that an examination with it cannot be published, and offers no preview

#### Scenario: Test with a question written for another system
- **WHEN** an invigilator who is an author too opens a test whose question "Map" holds a `qti-custom-interaction`
- **THEN** the page says that a question, at its line and column in "Map", cannot be run, and offers neither a preview nor to use the test in an examination

### Requirement: Pasted questions
The interface SHALL read from a pasted text the questions of up to 200 blocks, each a text with an optional number, 2 to 20 options that begin with a letter and a full stop or a closing parenthesis, and a line with the letter of each right one; or the cells of a spreadsheet, one question to a row, of the text, the options, and these letters, under their headings. The numbers and letters that a document shows before the items of a list SHALL stand in the text, whatever a program copies for them.

#### Scenario: Rows of a spreadsheet
- **WHEN** an author pastes the headings "Soal", "A", "B", "C", "D", and "Kunci", and two rows of a question, four options, and `B`
- **THEN** the interface shows two questions, each with its second option as the right one

#### Scenario: Lines broken within a paragraph
- **WHEN** an author copies a question from a presentation, where Shift and Enter broke the line before each option, and pastes it
- **THEN** each option is read as one of its own

#### Scenario: List of a web page
- **WHEN** an author copies from a web page a list whose items 6 and 7 are questions, each with a list of options that it letters A and B, and pastes it
- **THEN** the text has "6." and "7." before the questions and "A." and "B." before the options, and the page shows questions 6 and 7 with two options each

#### Scenario: Letters that a program copies as numbers
- **WHEN** a document letters the options of question 7 A and B, and its program copies them as plain text with "1." and "2." before them
- **THEN** the text has "A." and "B." before the options

#### Scenario: Passage of counted sentences
- **WHEN** beneath "2. Read this:" stand a paragraph of the sentences (1) to (3), another of (4) and (5), a line that asks about them, and two options
- **THEN** the page shows question 2 with both paragraphs in its text, and no question 4

#### Scenario: Number on a line of its own
- **WHEN** a line before a pasted question reads "Soal nomor 5", "No. 5", or "No. Soal: 5", or its first line begins with "Question 5:"
- **THEN** the page shows it as question 5

### Requirement: Columns of a pasted spreadsheet
The headings of a pasted spreadsheet SHALL say which column holds the number, the text, each option, the answer, and the explanation. A column that they name otherwise SHALL be left out and named, and so SHALL one without a heading where others name the options. No row SHALL be read where one without a heading may hold options, two headings say the same, an option is missing between others, or none name the questions and what answers them: the page SHALL say so once, with headings to copy.

#### Scenario: Sheet with a column for the level
- **WHEN** an author pastes the headings "No", "Level", "Soal", "A", "B", and "Kunci", and a row of "1", "C1", "Red?", "Venus", "Mars", and "B"
- **THEN** the page shows question 1, "Red?", with the options "Venus" and "Mars", of which the second is right, and names "Level" as not read

#### Scenario: Sheet without headings
- **WHEN** an author pastes two rows such as "1", "C1", "Which is red?", "Venus", "Mars", and "B" alone
- **THEN** the page shows no question, says once that no headings name the columns, and offers a row of them to copy

#### Scenario: Column without a heading
- **WHEN** the headings of a pasted sheet are "Soal", "A", "B", "C", an empty cell, and "Kunci", and a row has "Saturn" beneath the empty one
- **THEN** the page shows the question with three options, and names "Saturn" as not read

### Requirement: Rows of a pasted table
A pasted spreadsheet, or table of a document, SHALL be read by its columns wherever its headings stand, also with two columns and with rows that lack their last cells. What stands alone in a row of a spreadsheet above the headings SHALL be passed over, and lines above a table SHALL be named. A row not read SHALL be named by its number and first words. Numbers without a question SHALL be named together where questions follow, and else not. Questions in lines SHALL be read as such beside a table.

#### Scenario: Title above the headings
- **WHEN** a row that holds "Ulangan Harian 1" alone, and an empty one, stand above the headings of a pasted sheet
- **THEN** the page shows the questions beneath the headings, and nothing of the title

#### Scenario: Table of a document beneath a title
- **WHEN** an author pastes the line "Ulangan Harian 1", and beneath it a table with the headings "Soal" and "Kunci" and the row "Why?" and "Dust."
- **THEN** the page shows the essay "Why?" with "Dust." as its guide for markers, and names the line as not read

#### Scenario: Row without its question
- **WHEN** a row beneath "No", "Soal", "A", "B", and "Kunci" holds "2", an empty cell, "Venus", "Mars", and "B"
- **THEN** the page names "2 Venus Mars B" as not read

#### Scenario: Numbers written beforehand
- **WHEN** the rows of a pasted sheet are numbered to 40, and those from 26 on hold nothing else
- **THEN** the page shows 25 questions, and says nothing of the other rows

#### Scenario: Letters in a picture as options
- **WHEN** beneath the headings "Soal", "A", "B", "C", and "Kunci" the first row holds a question about a picture, the options "A", "B", and "C", and the answer "B"
- **THEN** the page shows it with these three options, and the questions beneath it

#### Scenario: Table of keys beside questions in lines
- **WHEN** two questions stand in lines, with a tab behind each number and each letter, and beneath them a table with the headings "Soal" and "Kunci" and the rows "1" and "B", and "2" and "A"
- **THEN** the page shows both questions, the first with its second option as the right one, and the second with its first

### Requirement: Numbered options of a pasted spreadsheet
Where the headings of a pasted spreadsheet number the options, as "Opsi 1" does, an answer SHALL be the number of an option or its letter. A row whose number is also the words of another option, or whose answer is neither letter nor number, SHALL be named as not read, and the page SHALL say there that the answer is what heads the column of the right option.

#### Scenario: Number as the answer
- **WHEN** beneath the headings "Soal", "Opsi 1", "Opsi 2", "Opsi 3", and "Kunci" the answer to a question is "3"
- **THEN** the page shows its third option as the right one

#### Scenario: Number that is the words of another option
- **WHEN** the options there are "3", "4", and "5", and the answer is "3"
- **THEN** the page names the row as not read

#### Scenario: Words as the answer
- **WHEN** beneath the headings "Soal", "A", "B", and "Kunci" the answer to a question is "Mars", its second option
- **THEN** the page names the row as not read, and says that the answer in a row of a table is what heads the column of the right option

### Requirement: Rows that repeat the options of others
Rows of a pasted spreadsheet that repeat the options, the answer, or the points of one another SHALL each be a question, and no statement of a table.

#### Scenario: Answers alike in succession
- **WHEN** an author pastes the headings "Soal", "A", "B", and "Kunci", and four rows with "Benar" and "Salah" whose answers are "A", "A", "B", and "B"
- **THEN** the page shows four questions with these two options, of which the first is right twice, and then the second

### Requirement: Answers by the first letters of options
A pasted answer of one letter SHALL be that of an option. Where it is also the first letter of another option, the page SHALL name it as not clear if an answer to the same options, or in the same sheet, can only be a first letter, or one in the sheet is the words of an option. So SHALL it where several rows of a sheet have these options, or they are "Benar" or "Betul" and "Salah", unless another answer to them shows that letters are meant, as "A" does.

#### Scenario: "B" and "S" beside "Benar" and "Salah"
- **WHEN** of two pasted questions with the options "Benar" and "Salah", in rows or in lines, one has the answer "B", and the other "S"
- **THEN** the page shows both, names their answers as not clear, and saves neither until the right option is chosen there

#### Scenario: "B" alone beside "Benar" and "Salah"
- **WHEN** each of two such questions has the answer "B"
- **THEN** the page names both answers as not clear, and with "A" as the answer of one it reads "Salah" as right in the other

#### Scenario: Scale in several rows
- **WHEN** two rows of a pasted sheet have the options "Baik", "Cukup", and "Kurang", and the answers "B" and "C"
- **THEN** the page names both answers as not clear, and with "A" as the answer of a third it reads "Cukup" and "Kurang" as right

#### Scenario: Scale in several questions of a document
- **WHEN** two questions pasted from a document have the options "A. Baik", "B. Cukup", and "C. Kurang", and the lines "Jawaban: B" and "Jawaban: C"
- **THEN** the page reads "Cukup" and "Kurang" as right

#### Scenario: Sheet with an answer in words
- **WHEN** one row of a pasted sheet has the answer "Mars", which is its second option, and another the answer "B" beside "Bumi", "Io", and "Venus"
- **THEN** the page names the first as not read, and the answer of the second as not clear

### Requirement: Answers that are the words of another option
Where an answer of one letter in a pasted sheet is also all that another option says, the page SHALL name it as not clear, unless another answer in the sheet can only be the letter of an option.

#### Scenario: Blood groups as options
- **WHEN** the only row of a pasted sheet has the options "O", "A", "B", and "AB", and the answer "A"
- **THEN** the page names the answer as not clear, and with "C" as the answer to a question about planets beneath it reads "O" as right

### Requirement: Letters in some cells of a pasted row
Where two options of a pasted row or more, but not all, begin with the letter of their column, the letters SHALL stay in their words, and the page SHALL say which options have their letter twice. One alone SHALL be read as an initial. A row in which several options have letters, and one that of another column, SHALL be named as not read.

#### Scenario: Row with a letter forgotten
- **WHEN** beneath headings a row holds "Which is red?", "A. Venus", "B. Mars", "Jupiter", "D. Saturn", and "B"
- **THEN** the page shows the question with these four options as they stand, and says that A, B, and D have their letter twice

#### Scenario: Options with the letters of other columns
- **WHEN** beneath the headings "A", "B", and "C" the options of a row are "C. Venus", "A. Mars", and "B. Jupiter"
- **THEN** the page names the row as not read

#### Scenario: Question that begins with an initial
- **WHEN** beneath the headings "Soal", "A", "B", and "Kunci" one of the questions is "B. J. Habibie was born in?"
- **THEN** the page shows it with its two options and its answer, and the questions beside it with theirs

### Requirement: Options of pasted questions
The options of a pasted question SHALL be read wherever their letters stand: each on a line, several on one, also behind the question, or in columns that are read downwards or across. A line that goes on from an option, as a PDF copies it, SHALL be of it. Letters in a sentence above them SHALL be none, and neither the foot of a page nor a bullet or a box SHALL be of one. What else stands behind the options, and those from a letter on that stands twice or is left out, SHALL be named as not read.

#### Scenario: Options in columns
- **WHEN** beneath a pasted question stand "A. Venus" and "C. Jupiter" on one line, with a tab or spaces between them, and "B. Mars" and "D. Saturn" on the next
- **THEN** its options are A. Venus, B. Mars, C. Jupiter, and D. Saturn

#### Scenario: Options behind the question
- **WHEN** a pasted line reads "1. Which is red? A. Venus B. Mars C. Jupiter D. Saturn", or has a comma behind each option but the last
- **THEN** the page shows the question "Which is red?" with these four options

#### Scenario: Boxes to tick
- **WHEN** a box or a bullet stands before the letter of each option of a pasted question, or a box behind its words
- **THEN** the options read as they do without it

#### Scenario: Letters in a sentence
- **WHEN** a pasted question reads "1. Compare the pictures (a), (b), and (c).", and "A. (a) is red." and "B. (b) is red." stand beneath it
- **THEN** its text is this sentence, and it has these two options

#### Scenario: Options that are signs
- **WHEN** beneath a pasted question stand "A. ,", "B. ;", and "C. :", each on a line, or beside one another with a tab or two spaces between them
- **THEN** its options are these three signs

#### Scenario: Option broken off in a PDF
- **WHEN** the option "B. Mars, the soil of" of a text from a PDF goes on in the next line with "which rusts", and "II. Essay" stands behind the last option
- **THEN** option B reads "Mars, the soil of which rusts", and "II. Essay" is named as not read

#### Scenario: Letter that stands twice
- **WHEN** the options of a pasted question are "A. Venus", "B. Mars", "C. Jupiter", and "C. Saturn"
- **THEN** the page shows the first three, and names "C. Saturn" as not read

#### Scenario: Foot of a page
- **WHEN** "Halaman 2 dari 4", or the address of a website that stands on every page, comes between two options in a text from a PDF
- **THEN** the options read as in the PDF

### Requirement: Letters that mark words of a pasted sentence
Where three letters or more, from A on, stand before, behind, or beneath words of a pasted sentence that are underlined or have another look, the question SHALL have the whole sentence as its text, and these words as its options. Where no look shows the words, and the letters may either mark some or begin options, the sentence SHALL stay whole, its options SHALL be the letters alone, and the page SHALL say beside it that nothing shows which words they mark.

#### Scenario: Underlined words with letters
- **WHEN** a pasted question reads "Guppies are sometimes call (A) rainbow fish because of (B) the males' bright (C) colors (D).", with "call", "because of", "bright", and "colors" underlined, and "Answer: A" beneath it
- **THEN** its text is this sentence with these words underlined, its options are A. call, B. because of, C. bright, and D. colors, and A is right

#### Scenario: Letters beneath the underlined words
- **WHEN** a line "A B C" stands beneath a pasted sentence that has three underlined words
- **THEN** each letter stands in brackets behind its word in the text, and the three words are the options

#### Scenario: Letters that nothing shows the words of
- **WHEN** a pasted question reads "Guppies are sometimes call (A) rainbow fish (B) because of (C) the males' bright (D) colors.", without a look, and "Answer: A" stands beneath it
- **THEN** its text is this sentence, its options are the letters A to D with no others before them, A is right, and the page says that nothing shows which words the letters mark

#### Scenario: List behind the words of a question
- **WHEN** a pasted question reads "The capital is (A) Paris (B) London (C) Rome (D) Berlin"
- **THEN** its text is "The capital is", and its options are these four cities

#### Scenario: List beneath its question
- **WHEN** beneath a pasted question that ends in "....", "?", ":", or "adalah" stands the line "a) merah b) putih c) biru d) hijau"
- **THEN** its options are these four colours

#### Scenario: List behind adalah
- **WHEN** a pasted question reads "Warna bendera adalah (a) merah (b) putih (c) biru"
- **THEN** its text is "Warna bendera adalah", and its options are these three colours

### Requirement: What may be of no pasted option
A line between or behind the options of a pasted question that holds a number alone, or that stands at least three times in the text, SHALL be of no option, unless the letter of one stands alone before it. A question SHALL be named as not read where such a line stands between its options, or a tick or a cross beside one of them, since it may mark that option or the next.

#### Scenario: Number of a page between two options
- **WHEN** "3" stands in a line between "A. 12" and "B. 15" in a text from a PDF, or behind the last option
- **THEN** the page names the question as not read in the first case, and "3" in the second, and shows no option "12 3"

#### Scenario: Tick beside an option
- **WHEN** the options of a pasted question read "☐ A. Venus", "☒ B. Mars", and "☐ C. Jupiter", or "B. Mars ✓" among others without a tick
- **THEN** the page names the question as not read, and shows no option "Venus ☒" or "Mars ✓"

### Requirement: Letters within the words of pasted options
A letter with a full stop within the words of an option, as in "E. coli", SHALL be of these words where the options begin their lines or stand behind a gap. A pasted question whose letters leave open which of them begin an option SHALL be named as not read, with all its options, and the question behind it SHALL be read as one of its own.

#### Scenario: Initial within an option
- **WHEN** the options of a pasted question stand on lines of their own as "A. bacteria E. coli", "B. a virus", "C. yeast", and "D. a worm"
- **THEN** it has these four options, the first of which reads "bacteria E. coli"

#### Scenario: Letter that may be of an option
- **WHEN** a pasted line reads "A. Block B. Floor 2 B. Station Road C. Mill Lane", or "C. bacteria E. coli" stands before "D. a virus"
- **THEN** the page names the question as not read, and shows no options of it

#### Scenario: Letter that ends an option beside another
- **WHEN** beneath a pasted question stand "A. Vitamin A." and "C. Vitamin C." on one line, with a tab between them, and "B. Vitamin B." and "D. Vitamin E." on the next
- **THEN** it has these four options

#### Scenario: Columns that a name may stand in
- **WHEN** beneath a pasted question stand the lines "A. bacteria E. coli D. yeast", "B. a virus E. a worm", and "C. a mould", with a single space before each letter
- **THEN** the page names the question as not read, and shows no options of it

#### Scenario: Question behind one whose options are not read
- **WHEN** question 3 counts (1) to (3) and its last option reads "C. bacteria E. coli", question 4 with two options stands behind it, and then "Kunci: 3. A 4. B"
- **THEN** the page names question 3 and "Kunci: 3. A" as not read, and shows question 4 with its own two options, of which B is right

### Requirement: Raised and lowered characters of a pasted text
What a document raises or lowers SHALL stand in the pasted text in the characters that Unicode has for it, and otherwise between `[sup]` and `[/sup]` or `[sub]` and `[/sub]`, and candidates SHALL see it raised or lowered.

#### Scenario: Powers and molecules
- **WHEN** an author pastes from a word processor "3,2 x 10-4 m2 of H2O at 30oC", in which "-4", "2", and "o" are raised and the "2" of H2O is lowered
- **THEN** the text reads "3,2 x 10⁻⁴ m² of H₂O at 30°C"

### Requirement: Looks of pasted words
Words and punctuation that a document sets bold, italic, or underlined SHALL stand in the pasted text between marks, such as `[u]` and `[/u]`, and SHALL have that look in the question, unless the whole of its text, or of an option or a statement, has it. Such marks SHALL change nothing else that is read. The page SHALL name beside a question the colour or strike-through of a part of a line, and a look it could not keep. Underlined spaces SHALL stand as `____`.

#### Scenario: Underlined word of a document
- **WHEN** an author pastes from Word, from Google Docs, from LibreOffice, and from a cell of Excel the question "The word closest to rapid in line 2", with "rapid" underlined
- **THEN** each time the text reads "The word closest to [u]rapid[/u] in line 2", and candidates see "rapid" underlined

#### Scenario: Underlined punctuation
- **WHEN** a pasted question reads "Ibu membeli apel, jeruk; dan mangga.", with the comma, the semicolon, and the full stop alone underlined
- **THEN** candidates see these three underlined, and where a letter in brackets stands behind each, they are the options

#### Scenario: Underlined room for a word
- **WHEN** a pasted question reads "Mars is", a row of underlined spaces, and "."
- **THEN** its text reads "Mars is ____."

#### Scenario: Words in a colour
- **WHEN** an author pastes "Kata merah berarti?", with "merah" in red, and two options
- **THEN** the text has "merah" between `[colour]` and `[/colour]`, and the page says beside the question that a colour or a highlight was left out

#### Scenario: Right option in bold
- **WHEN** of the options of a pasted question "B. Mars" alone is bold, and no line states an answer
- **THEN** candidates would see no option in bold, and the page names the question as without an answer

#### Scenario: Look that could not be kept
- **WHEN** the text of a pasted question ends in the line "Jawaban yang benar:", with "benar" underlined
- **THEN** its options and its text are read as without the underline, and the page says beside the question that a look was left out

#### Scenario: Bold words that a line begins with
- **WHEN** the number of a pasted question, the letters of its options, and the line "Jawaban: B" are bold
- **THEN** the question is read as it is without them, B is right, and nothing is named as left out

### Requirement: Signs and hidden words of a pasted document
A sign that only its font draws, as Symbol and Wingdings do, SHALL stand in the pasted text as the character that Unicode has for it, and a question SHALL be named as one with a formula where Unicode has none. What a review deletes, what is hidden, and comments SHALL be left out of the text.

#### Scenario: Signs of the font Symbol
- **WHEN** an author pastes from a word processor "Hambatannya 10 Ω, dan 5 ≤ 7?", whose "Ω" and "≤" are the letters "W" and "£" in the font Symbol
- **THEN** the text has "Ω" and "≤" there

#### Scenario: Words deleted in a review
- **WHEN** an author pastes "Bumi tidak bulat.", of which a review deletes "tidak", with "(Benar)" hidden behind it and a comment beside it
- **THEN** the text reads "Bumi bulat."

### Requirement: Pasted tables of statements
The page of pasted questions SHALL read a question whose text a table of statements follows as one question of statements: a row for each of 1 to 20 statements, behind its number where it has one, whose 2 to 5 other cells hold a tick, nothing, or what candidates are to tick or to circle, beneath headings unless each row names what they choose from. What the heading of the statements says of them SHALL be of the text. The table SHALL stand in the text as lines that the author can change.

#### Scenario: Table of a word processor
- **WHEN** an author pastes from Word, from Google Docs, and from LibreOffice "7. Tentukan benar atau salah setiap pernyataan.", a table with the headings "Pernyataan", "Benar", and "Salah" and three statements, and the line "Jawaban: Benar, Salah, Benar"
- **THEN** each time the page shows question 7 as three statements with the columns "Benar" and "Salah", and saves it with the first and the third true and the second false

#### Scenario: Column of numbers
- **WHEN** the table has the headings "No", "Pernyataan", "Sesuai", and "Tidak sesuai", and its rows begin with 1, 2, and 3
- **THEN** the statements have no number in their text, and the columns are "Sesuai" and "Tidak sesuai"

#### Scenario: Cells to tick or to circle
- **WHEN** each statement has a box, a drawn one also, beneath both "Benar" and "Salah", or "B" and "S" there, or "Benar / Salah" in the one column beside it, and the answer reads "Kunci: B, S"
- **THEN** each time the columns are "Benar" and "Salah", the first statement is true, and the second false

#### Scenario: Table without headings
- **WHEN** the first of two rows reads "1.", "Bumi bulat.", and "Benar / Salah", and the second "2.", "Mars panas.", and "Benar / Salah"
- **THEN** the question has these two statements, and the columns "Benar" and "Salah"

#### Scenario: Heading that says more
- **WHEN** beneath "1. Tentukan!" stands a table with the headings "Larutan di dapur", "Asam", and "Basa"
- **THEN** the text of the question is "Tentukan!" and, in a line of its own, "Larutan di dapur"

#### Scenario: Table of a sheet
- **WHEN** an author pastes the cells of a sheet in which "2. Mana?", its options, and its answer stand in the rows beneath a table of two statements
- **THEN** the page shows a question of two statements, and question 2 with its options and its answer

#### Scenario: Options in a row of a sheet
- **WHEN** the cells of a row read "A. Bogor", "B. Bandung", and "C. Bekasi", and stand between "1. Mana?" and "Kunci: B"
- **THEN** the page shows a question with these three options, of which B is right

### Requirement: Tables that are not read as statements
A table that holds more than statements and their answers, that a row breaks off, that options follow, or that the words behind it ask about SHALL be none of statements: the page SHALL name it as left out of its question, or the question as not read. An answer that only judges, such as "Benar, Salah", SHALL be no model answer.

#### Scenario: Table of figures
- **WHEN** a question with four options is pasted with a table of the headings "Tahun", "Ekspor", and "Impor" whose cells hold numbers
- **THEN** the question has its four options, and the page says that a table was left out of it

#### Scenario: Table that a question with options asks about
- **WHEN** beneath the text of a question stand a table of animals with ticks under "Bertulang" and "Tidak bertulang", "Yang bertulang adalah …", and the options "A. ikan" and "B. cacing"
- **THEN** the question has its two options, and the page says that a table was left out of it

#### Scenario: Table that an essay asks about
- **WHEN** beneath "1. Perhatikan!" stand a table with ticks under "Larut" and "Tidak larut", "Bagaimana memisahkan keduanya?", and "Jawaban: Dengan air."
- **THEN** question 1 is an essay with this model answer, and the page says that a table was left out of it

#### Scenario: Column for reasons
- **WHEN** a table has the headings "Pernyataan", "Benar", "Salah", and "Alasan"
- **THEN** the page names the question as not read, and offers no column "Alasan" to candidates

#### Scenario: Table that breaks off
- **WHEN** a line without cells stands between two rows of a table, since a statement was broken in two, or a cell beneath "Benar" reads "mungkin"
- **THEN** the page names the question as not read, with all its statements

#### Scenario: Judgements without a table
- **WHEN** a pasted question counts "(1) Es dingin." and "(2) Uap dingin." and ends with "Jawaban: Benar, Salah"
- **THEN** the page names it as not read, and shows no essay

#### Scenario: Table for several questions
- **WHEN** "Tabel ini untuk soal nomor 6-8." and a table with ticks stand before question 6
- **THEN** the page names both as not read, and reads question 6 as it does without them

### Requirement: Answers of pasted questions
The page of pasted questions SHALL read as a question's answer a line after its options in which "Answer", "Answers", "Ans", "Key", "Jawaban", "Jawabannya", "Jawab", or "Kunci" stands before a colon or the letter, that names the letter in a sentence, or that is their capital letter alone, and SHALL keep it out of them. The words of exactly one option SHALL be the letter of that, also before the options. What follows the letters SHALL be of the explanation, unless it repeats the option.

#### Scenario: Answer in a short word or in a sentence
- **WHEN** an author pastes four questions of the options A and B, whose last lines are "Jawab: B", "Key: B", "Ans: B", and "Jawaban yang benar adalah B"
- **THEN** B is right in each of them, and reads as it was written

#### Scenario: Answer without a colon
- **WHEN** the options A and B of a pasted question are followed by "Jawaban B. Mars", which repeats the option B, and by "Pembahasan: Berkarat."
- **THEN** B is right, its last option reads as it was written, and "Berkarat." is its explanation

#### Scenario: Answer in the words of an option
- **WHEN** a pasted question of the options "Tokyo", "Kyoto", and "Nara" has the line "Jawaban: Kyoto" before or behind them
- **THEN** the second option is right, and the question is no essay

#### Scenario: Letter alone behind the options
- **WHEN** the line behind the options A and B of a pasted question reads "B"
- **THEN** B is right, and its last option reads as it was written

#### Scenario: Instruction that begins as an answer does
- **WHEN** the line "Jawab soal berikut:" stands between the answer B of question 1 and question 2
- **THEN** B stays the right option of question 1, and the line is named as not read as a question

#### Scenario: Reason on the line of the answer
- **WHEN** the answer of a pasted question reads "Jawaban: B. Its dust is rust."
- **THEN** B is right, and "Its dust is rust." is its explanation

### Requirement: Pasted answers that may not be the right ones
A word beside the name of a pasted answer SHALL leave it the right one only from a closed list, such as "benar", "paling tepat", "the", or "final". With any other, as in "Jawaban siswa: B" or "Wrong answer: B", the page SHALL mark no option, and SHALL say beside the question that this line is not clear; and a column of a spreadsheet that is headed so SHALL be left out.

#### Scenario: Answer that may not be the right one
- **WHEN** a pasted question with the options A and B ends with "Jawaban siswa: B"
- **THEN** the page says beside it that the answer "Jawaban siswa: B" is not clear, and saves it once the author has chosen its right option

### Requirement: Pasted answers above their questions
The interface SHALL read the answer of a pasted question beneath it, or in the keys of its part behind it. Where an answer or keys stand before the first question, and neither behind the last, all may stand above their own: the interface SHALL read none of them, SHALL list each among what it did not read, and SHALL say there that an answer stands beneath its question.

#### Scenario: Answers above their questions
- **WHEN** an author pastes "Jawaban: B", question 1 with its options, "Jawaban: A", and question 2 with its options
- **THEN** neither question has a right option, and the page lists "Jawaban: B" and "Jawaban: A" as not read, and says that an answer stands beneath its question

### Requirement: Lines of no pasted question
Each line of a pasted text SHALL stand in a question, or be named as not read, but for the foot of a page, the headings of keys, and, in a text that begins with it, what WhatsApp Web copies before each message of a chat: when it was sent, and by whom. A line that states a letter as the answer SHALL be in the text of none, and SHALL be named where no options stand above it. What is named of a question that is not read SHALL go on with its answer and its explanation.

#### Scenario: Answer beneath a title
- **WHEN** an author pastes "ULANGAN HARIAN", "Jawaban: C", question 1, "Jawaban: B", question 2, and "Jawaban: A"
- **THEN** the page names "ULANGAN HARIAN" as not read, and "Jawaban: C" beside it

#### Scenario: Messages of a chat
- **WHEN** an author pastes two messages of a chat, each a question with its options and its answer behind "[19.10, 2/1/2027] Ibu Sari: " or "[7:10 PM, 1/2/2027] +62 812-3456: "
- **THEN** the page shows the two questions, and the sender and the time stand in neither

#### Scenario: Line between the options and the answer
- **WHEN** behind the options of pasted question 1 stand an empty line, "SOAL IPA KELAS 7", "Jawaban: B", and "Pembahasan: Karat.", and then questions 2 to 4 without answers
- **THEN** the page shows four questions, and names "SOAL IPA KELAS 7" and "Jawaban: B Karat." as not read

### Requirement: Letters of a pasted answer
Letters with a comma, a semicolon, "&", "+", "and", or "dan" between them SHALL all be right, in a question with several answers. An answer that names no option, names one twice, leaves open which, or may be those of several questions SHALL be shown beside its question.

#### Scenario: Answer that names two letters
- **WHEN** the answer of a pasted question of the options A to D reads "Answer: A and C", "Jawaban: C, A", or "The right answers are A and C, because both hold iron."
- **THEN** the page says beside it that A and C are right, shows both chosen, and saves a question with several answers, of which these two are right

#### Scenario: Answer that leaves open which option it names
- **WHEN** the answer of a pasted question reads "Answer: A or C", "Answer: A/C", or "Answer: C. Mars" where Mars is the option A
- **THEN** the page says beside it that this answer is not clear, and saves the question once its right option is chosen

#### Scenario: Answers of several questions in one line
- **WHEN** "Kunci: B, A, C" stands behind the last of three pasted questions, none of which has another answer, or "Kunci: l. B 2. A 3. A", whose first number was scanned as a letter
- **THEN** the page says beside the last that this answer is not clear, and beside the others that they have no answer, and nothing of it is an explanation

### Requirement: Keys at the end of pasted questions
Where answers stand together after pasted questions, each behind the number of its question or in a table beneath it, such as `1. A 2. C` or a row of a table, the interface SHALL read each as the answer line of the question with that number, of those behind the keys before. It SHALL match none by its place, and SHALL name as not read a key whose number none of these has, or one whose options are not read.

#### Scenario: Keys at the end of a document
- **WHEN** an author pastes questions 1 to 3 without a line for their answers, and after them "Kunci: 1. B 2. A 3. A"
- **THEN** B, A, and A are right in these questions, and none lacks an answer

#### Scenario: Key that differs from the answer line
- **WHEN** question 3 has the line "Jawab: B", and the keys at the end hold "3. A"
- **THEN** the page says beside question 3 that the answer "B / A" is not clear

#### Scenario: Key of a question that is not there
- **WHEN** an author pastes questions 1 to 3 and "Kunci: 1. B 2. A 4. A"
- **THEN** the page says that question 3 has no answer, and names "Kunci: 4. A" as not read

#### Scenario: Key that may be of a question not read
- **WHEN** part I of a pasted text holds question 1, whose options are not read, and question 2, part II holds another question 1, and "Kunci: 1. B 2. A" stands behind them
- **THEN** A is right in question 2, and the page says that question 1 of part II has no answer, and names "Kunci: 1. B" as not read

#### Scenario: Two parts, each with its keys
- **WHEN** a pasted text holds two parts whose questions each count from 1, each part followed by its keys
- **THEN** the keys of a part are the answers of its own questions

#### Scenario: Keys beneath the headings of the parts
- **WHEN** a pasted text has "A. PILIHAN GANDA" with questions 1 and 2 and "B. URAIAN" with two essays, and then "KUNCI JAWABAN", "A. PILIHAN GANDA", "1. A", "2. B", "B. URAIAN", and the model answers of the essays
- **THEN** A and B are right in the two questions, and what is beneath "B. URAIAN" is named as not read

#### Scenario: Keys of one of several papers
- **WHEN** "KUNCI JAWABAN PAKET A" stands between questions 1 to 3 without a line for their answers and "1. B 2. A 3. A"
- **THEN** B, A, and A are right in these questions

#### Scenario: Keys with their points
- **WHEN** beneath questions 1 to 3 without a line for their answers stand "KUNCI JAWABAN" and a table with the headings "No", "Jawaban", and "Skor" and the rows "1, B, 2", "2, A, 2", and "3, A, 1"
- **THEN** B, A, and A are right in these questions

#### Scenario: Keys in a table of a document
- **WHEN** an author pastes from a document questions 1 to 3 without a line for their answers, and beneath them a table that holds B, A, and C: in a row for each behind its number, with or without headings, in rows of two numbers and two letters, or in a row of letters beneath the row of the numbers
- **THEN** B, A, and C are right in these questions, and where the cell beneath a number is empty, the page names the table as left out

#### Scenario: Statements answered by their numbers
- **WHEN** questions 1 to 3 without a line for their answers are followed by question 4, which counts "1. Mars is red." and "2. Venus is cold." and ends with "Jawaban: 1. B 2. S"
- **THEN** the page names question 4 and this line as not read, and says of the other three that they have no answer

#### Scenario: Statements that look like keys
- **WHEN** a pasted question lists "1. C", "2. N", and "3. O" before it asks which of them are gases
- **THEN** the three lines are of its text

### Requirement: Keys of a pasted text with several parts
Where the numbers of a pasted text begin again, a list of keys SHALL go whole to the one part that has all its numbers, counting numbered lines that are no question, such as statements to judge. A heading above it names its part by label, or by words where no other part holds questions. The list SHALL be named as not read where several parts have its numbers, or the named one lacks some. Where none has them all, a key SHALL be of the question whose number stands there once.

#### Scenario: Statements to judge before the questions
- **WHEN** a pasted text has "A. BENAR SALAH" with statements 1 to 3, "B. PILIHAN GANDA" with questions 1 to 3, and then "KUNCI JAWABAN", "BAGIAN A", "1. B 2. S 3. B", "BAGIAN B", and "1. A 2. B 3. A"
- **THEN** A, B, and A are right in the questions, and the keys beneath "BAGIAN A" are named as not read

#### Scenario: Keys that fit two parts
- **WHEN** questions 1 to 3 are followed by essays 1 to 3 and by "Kunci: 1. B 2. A 3. A"
- **THEN** the page says of the three questions that they have no answer, and names these keys as not read

#### Scenario: Keys that fit one part alone
- **WHEN** questions 1 to 3 are followed by "1. Ibu kota Bali adalah …" and "2. Ibu kota Aceh adalah …", and by "Kunci: 1. B 2. A 3. A"
- **THEN** B, A, and A are right in the questions

#### Scenario: Heading that may be of two parts
- **WHEN** a pasted text has "A. Pilihan Ganda" and "B. PG", each with questions 1 and 2, and then "KUNCI JAWABAN", "PG", and "1. A 2. B"
- **THEN** the page says of the four questions that they have no answer, and names these keys as not read

#### Scenario: Heading of a part that lacks a key
- **WHEN** a pasted text has "A. PG" with questions 1 and 2, "B. PG KOMPLEKS" with questions 1 to 3, and then "KUNCI JAWABAN", "A. PG", and "1. B 2. A 3. A"
- **THEN** the page says of the five questions that they have no answer, and names these keys as not read

### Requirement: Parts of a pasted text that ask to match
A part of a pasted text whose heading asks to match, such as "B. Menjodohkan" or "Matching", SHALL be named as not read, with its items, and SHALL be no question. Keys beneath a heading that asks to match SHALL be of no question.

#### Scenario: Keys of a matching part alone
- **WHEN** a pasted text has "A. PILIHAN GANDA" with questions 1 to 3, "B. MENJODOHKAN" with items 1 to 3 and what they match under a, b, and c, and then "KUNCI JAWABAN" and "1. B 2. A 3. B", with or without "B. JODOH" above them
- **THEN** the page says of the three questions that they have no answer, and names the matching part and these keys as not read

#### Scenario: Matching part before the questions
- **WHEN** a pasted text has "A. MENJODOHKAN" with three items and "B. PILIHAN GANDA" with questions 1 to 3, and then "KUNCI JAWABAN", "A. JODOH", "1. B 2. A 3. A", "B. PG", and "1. A 2. B 3. A"
- **THEN** A, B, and A are right in the questions, and the keys beneath "A. JODOH" are named as not read

#### Scenario: Numbers that run on through a matching part
- **WHEN** questions 1 to 3 are followed by "B. MENJODOHKAN" with items 4 and 5, and by "KUNCI JAWABAN" and "1. B 2. A 3. B 4. b 5. a"
- **THEN** B, A, and B are right in the questions, and "4. b 5. a" is named as not read

#### Scenario: Matching part without a heading
- **WHEN** a pasted text without headings has questions 1 to 3 with options, "1. Capital of Bali" and "2. Capital of Aceh" without any, and then "KUNCI JAWABAN" and "1. B 2. A"
- **THEN** the page says of the three questions that they have no answer, and names these keys as not read

#### Scenario: Matching part behind the model answers
- **WHEN** a pasted text has questions with options, essays, "Kunci jawaban:" with the model answers of these, and then "III. MENJODOHKAN" with items 1 and 2 and "Kunci jawaban:" with "1. B" and "2. A"
- **THEN** these keys are the answers of no question, and are named as not read

#### Scenario: Question about a list of pairs
- **WHEN** a pasted text without a number reads "Look at the matching pairs:", counts two pairs, and asks "Which is right?" above its options, or has "Answer: B" beneath them, or a numbered one asks to match and has the options "1-a, 2-b" and "1-b, 2-a"
- **THEN** it is a question

### Requirement: Answers of pasted statements
The answer of each statement SHALL be the column of the tick in its row, or what the line of the answer or the key of the question names, for the statements in their order or by their numbers: a heading, its first letter, or the first letters of its words, where no other heading has the same. A statement whose answer is missing, or stated in two ways, SHALL be named beside the question, which SHALL be saved once the author has chosen its column on the page.

#### Scenario: Ticks in the cells
- **WHEN** the rows of three statements hold "√" under "Benar", "v" under "Salah", and "✓" under "Benar", and no line states an answer
- **THEN** the first and the third are true and the second false

#### Scenario: Letters of the headings
- **WHEN** the answer of three statements under "Benar" and "Salah" reads "Kunci: B, S, B", "Jawaban: B-S-B", "Jawaban: 1. B 2. S 3. B", or "Jawaban: (1) Benar (2) Salah (3) Benar"
- **THEN** the first and the third are true and the second false in each of the four

#### Scenario: Key at the end
- **WHEN** question 1 has options, question 2 has a table of two statements under "Benar" and "Salah", and "Kunci: 1. B 2. B, S" stands behind both
- **THEN** B is right in question 1, and in question 2 the first statement is true and the second false

#### Scenario: One answer missing
- **WHEN** three statements have the line "Jawaban: Benar, Salah"
- **THEN** the page names the third as without an answer, saves nothing until its column is chosen there, and then saves the three

#### Scenario: Letter that two headings begin with
- **WHEN** the headings are "Setuju" and "Sangat setuju" and the answer of one statement reads "S", and that of another "SS"
- **THEN** the first is named as without an answer, and the second is "Sangat setuju"

### Requirement: Marks and keys of pasted statements
A tick SHALL answer the statement of its row, and so SHALL a letter in its place or a word in a column of answers, which candidates SHALL not be offered. A cross SHALL answer it only where the table has no tick, since beside ticks it may say the contrary. Numbered keys behind a table SHALL be of the questions before it that have these numbers and no answer, and of none where its statements have no answer either.

#### Scenario: Ticks and crosses
- **WHEN** three rows hold "✓", "✗", and "✓" under "Benar"
- **THEN** the first and the third statement are true, and the page names the second as without an answer

#### Scenario: Answers in a column of their own
- **WHEN** a table has the headings "Pernyataan", "Benar", "Salah", and "Kunci", and its rows hold "B" and "S" under the last
- **THEN** the first statement is true, the second is false, and the columns are "Benar" and "Salah"

#### Scenario: Key that may be of questions or of statements
- **WHEN** questions 1 and 2 have options and no answer, question 3 has a table of two statements without a tick, and "Kunci: 1. B 2. B" stands behind it
- **THEN** the page says of each of the three that it has no answer, and names the keys as not read

### Requirement: Pasted questions are checked first
The interface SHALL show each question it read of a pasted text before anything is saved, once its row is opened, as candidates will see it, with its right option and its explanation. It SHALL name each block it could not read by its first words, let the author mark a right option that is missing, and save each question on its own. It SHALL save none while two options or two statements of one read the same, and SHALL name both.

#### Scenario: Three questions, one without an answer
- **WHEN** an author pastes three numbered questions with lettered options, the third without an answer line
- **THEN** the interface shows three questions, marks the third as without an answer, and saves the three once its right option is chosen

#### Scenario: Question opened before it is saved
- **WHEN** an author pastes questions 7 and 8, the second with the options "a) Mars" and "b) Venus", the answer `b`, and an explanation, and opens "Question 8"
- **THEN** the page shows its text, "a." and "b." before its options, the second of them chosen, and its explanation

#### Scenario: What was not read, told as it was found
- **WHEN** an author pastes a title, three questions, and a question with one option
- **THEN** a screen reader says that 3 questions were found and that 2 parts were not read

#### Scenario: Pasted options that read the same
- **WHEN** the second of two pasted questions has the options "A. Mars", "B. Venus", and "C. Mars", and the author presses Save
- **THEN** nothing is saved, and the page says at the text that options A and C of question 2 read the same, until one is changed

#### Scenario: Saving interrupted
- **WHEN** the network fails after 40 of 100 pasted questions are saved, and the author saves again once it is back
- **THEN** the item bank holds the 100 questions once each

### Requirement: Right answers of pasted questions beside a key
Above the button that saves pasted questions, the interface SHALL state their right answers in one sentence, as a key has them, and SHALL ask the author to compare them with their own key. Each SHALL stand behind the number of its question in the text, or behind its place where not each question has a number, and one that is missing or not clear SHALL be said to be. The columns of statements SHALL be named one by one where they are short, and else counted.

#### Scenario: Right answers in one sentence
- **WHEN** an author pastes questions 1 to 4 with the options A to C, of which the first is answered B, the second "A, C", the third by no line, and the fourth "A or B", and question 5 with a table of two statements, answered "True, False"
- **THEN** above "Save 5 questions" stands "Compare the right answers with your own key: 1 B, 2 A and C, 3 none, 4 not clear, 5 (True, False).", and "3 C" once the author has chosen C in question 3

#### Scenario: Right answers of parts that each count from 1
- **WHEN** the pasted questions 1 and 2 of a part are answered B, and question 1 of the next is answered A
- **THEN** the page states "1 B, 2 B; 1 A"

### Requirement: Pasted questions changed after they were saved
A question that an author changes on the page of pasted questions after it was saved from there SHALL count as not saved, and saving it SHALL give the same item its next version. Where only the topic was changed, saving SHALL file the item under that, or under none, without another version.

#### Scenario: Key corrected after a part was saved
- **WHEN** the network fails after 40 of 100 pasted questions are saved, and the author corrects the answer of the twelfth in the text and saves the others
- **THEN** 61 questions are sent, the item bank holds the 100 once each, and the twelfth has the corrected answer in version 2

#### Scenario: Topic changed after a part was saved
- **WHEN** the network fails after 11 of 30 pasted questions are saved, and the author enters another topic and saves again
- **THEN** the item bank holds the 30 under that topic, each in version 1

### Requirement: Pasted questions that stand twice
The interface SHALL show and save once a question that a pasted text holds more than once, and say so beside it, with the answer, the points, the guide for markers, and the explanation that any of its copies states. An answer, or the points of an option, that two copies state otherwise SHALL count as not stated, and the interface SHALL name both answers.

#### Scenario: Question that stands twice
- **WHEN** an author pastes a text that holds the same three questions twice
- **THEN** the page shows three questions, says of each that it is saved once, and saves three

#### Scenario: Questions again with their answers
- **WHEN** a pasted document holds its questions without answers, and before or after them each question again with its answer and its explanation
- **THEN** the page shows each question once, with its answer and its explanation

#### Scenario: Two answers to one question
- **WHEN** question 1 of a pasted text is answered B, and stands there again as question 3, answered A
- **THEN** the page says beside it that the answer "B / A" is not clear, and saves it once the author has chosen one

### Requirement: Letters of pasted options
The options of a pasted question SHALL keep the kind of letters they were written with, capital or small, and those of a spreadsheet's row SHALL have capital ones, so that candidates find the option that an explanation names by its letter.

#### Scenario: Explanation that names a letter
- **WHEN** an author pastes and saves a question with the options "A. evaluasi", "B. formulasi", and "C. agenda", the answer C, and the explanation "B baru dikerjakan setelah masalahnya masuk agenda."
- **THEN** candidates read the letters A, B, and C before the options of the saved question

### Requirement: Explanations of pasted questions
The page of pasted questions SHALL read as the explanation of a question the lines from one that begins with "Pembahasan", "Penjelasan", or "Explanation", before or after the line of the answer, up to the next number, or up to an empty line where questions have none. It SHALL read a column beside that of the answer in a spreadsheet as the explanations, and no question from a row of headings, and SHALL show each explanation before anything is saved.

#### Scenario: Explanation before the answer, over two lines
- **WHEN** the options of a pasted question are followed by the lines "Pembahasan: Its dust holds iron oxide,", "as rust does.", and "Kunci: B"
- **THEN** its last option reads as it was written, B is right, and its explanation holds both lines

#### Scenario: Explanation with steps and letters of its own
- **WHEN** the explanation of question 2 holds lines that begin with "A.", "B.", "1.", and "2." in this order, and question 3 follows it
- **THEN** the interface shows two questions, the first with each of these lines in its explanation

#### Scenario: Exercises behind a worked question
- **WHEN** behind a pasted question with its answer and its explanation stand "LATIHAN" and the questions 1 and 2 with their options and without answers
- **THEN** the page shows three questions, and neither exercise in the explanation of the first

#### Scenario: Column of explanations under a heading
- **WHEN** an author pastes two rows of the cells question, two options, letter, and explanation, under a row that names these columns
- **THEN** the interface shows two questions, each with its explanation, and nothing of the row of headings

#### Scenario: Explanation of a question without an answer line
- **WHEN** a pasted question has an explanation and no line with its answer, and the author chooses its right option and saves it
- **THEN** the page shows the explanation before the question is saved, and the saved question holds it

### Requirement: Points of pasted questions
The page of pasted questions SHALL ask, before the questions are saved, for the points each of them gives and for one topic, both applied to every question read, and SHALL let an author change the points of one. It SHALL ask what a wrong answer costs only when it was opened from a section of a template in which wrong answers cost points, and SHALL give that cost to each question with one right option.

#### Scenario: Thirty questions of five points
- **WHEN** an author pastes 30 questions, enters 5 points and the topic "Sejarah", and saves them
- **THEN** the item bank holds 30 questions of that topic, each of 5 points

#### Scenario: Section in which a wrong answer costs a point
- **WHEN** an author opens the page from a section whose template gives 4 points and takes 1 away for a wrong answer, and pastes one question
- **THEN** the page shows 4 points and a cost of 1, and a candidate who answers the saved question wrong scores -1

### Requirement: Pasted questions that score otherwise than their section
Opened from a section of a template, the page of pasted questions SHALL say beside each question whose answers would give other than the section asks for (`specs/platform/test-templates` "Points of an answer") what they must give, before it is saved. Where the options give points of their own there, it SHALL say from how many to how many, and how a pasted text states them.

#### Scenario: Section whose options give points of their own
- **WHEN** an author opens the page from TKP of the template of SKD CPNS
- **THEN** the page says that each option gives points of its own here, from 1 to 5, with a line that states them

#### Scenario: One right option where each gives points
- **WHEN** an author opens the page from TKP of the template of SKD CPNS, and pastes a question that ends with "Answer: B" and one that ends with "Answer: A1 B5"
- **THEN** the page says beside the first that each option must give points of its own, from 1 to 5, and nothing of the kind beside the second

#### Scenario: Several right options in a section with a cost
- **WHEN** an author opens the page from a section whose template gives 4 points and takes 1 away for a wrong answer, and pastes a question whose answer names two letters
- **THEN** the page says beside it what a right and a wrong answer must give in the section, and saves it when asked

### Requirement: Points of each option pasted
The page of pasted questions SHALL read points for each option from the line, or the last cell of a spreadsheet's row, that otherwise states the right letter, as each option's letter and its points, with or without a space or an equals sign between them. A question that leaves out an option there SHALL be shown as unfinished, naming the letter, and SHALL not be saved until its points are entered. Points that contradict others SHALL count as none and, as those of no option, be shown beside it.

#### Scenario: Five options from five points to one
- **WHEN** an author pastes a question of the options A to E with the line "Jawaban: A5 B4 C3 D2 E1", and saves it
- **THEN** a candidate who chooses C scores 3, and the question's maximum is 5

#### Scenario: Letter left out
- **WHEN** the line of a pasted question of the options A to E reads "Jawaban: A5 B4 C3 E1"
- **THEN** the page names D as the option without points, and saves the question once they are entered

#### Scenario: Two different points for an option
- **WHEN** the line of a pasted question of the options A and B reads "Jawaban: A5 B4 A3"
- **THEN** the page says beside it that "A5 B4 A3" is not clear, and names A as the option without points

#### Scenario: Points of a letter without an option
- **WHEN** the line of a pasted question of the options A to E reads "Jawaban: A5 B4 C3 D2 E1 F0"
- **THEN** the page shows the points of the five options, and says that "A5 B4 C3 D2 E1 F0" is not clear

### Requirement: Test of pasted questions
The page of the questions SHALL offer to paste questions beside writing one. The page of pasted questions SHALL offer, once they are saved, a new test that holds them in their order, unless it was opened from a section or a passage, to which it leads back.

#### Scenario: Question paper of a class test
- **WHEN** an author opens "Questions", which holds some, presses "Paste questions", pastes 21 questions, saves them, and presses "Put them in a new test"
- **THEN** the form of a test from scratch holds the 21 in the order of the text, and creates the test once its title is entered

### Requirement: Pasted questions about a passage
The page of a passage SHALL offer to paste questions beside adding one. The page of pasted questions that it opens SHALL name the passage, SHALL save every question read as one about it, SHALL keep its text apart from what is pasted elsewhere, and SHALL lead back to the passage once they are saved.

#### Scenario: Seven questions about a passage
- **WHEN** an author opens the passage "The rivers of Mars", presses Paste questions, pastes seven questions, and saves them
- **THEN** the page names "The rivers of Mars" before anything is pasted, and each of the seven is about that passage

### Requirement: Pasted essays
The page of pasted questions SHALL read a question without options as an essay where the line or the cell of its answer states words in place of a letter or leaves room with dots, or where it has an explanation. Those words, with the lines after them up to the explanation or the next question, SHALL be its guide for markers, which no candidate reads. The page SHALL say that it is an essay, and SHALL name as not read any other, and one whose answer is letters or the number of a line in its text.

#### Scenario: Essays with a model answer
- **WHEN** an author pastes "1. Why is Mars red?", "Answer: Its dust holds iron oxide.", "Explanation: Iron rusts.", "2. Why is it cold?", and "Answer: It is far from the Sun."
- **THEN** the page shows two essays, and the first is saved with "Its dust holds iron oxide." as its guide for markers and "Iron rusts." as its explanation

#### Scenario: Room for an answer
- **WHEN** an author pastes "1. Why is Mars red?" and "Jawab: ........"
- **THEN** the page shows an essay without a guide for markers

#### Scenario: Model answer that lists
- **WHEN** the line "Answer:" of the first of two pasted essays is followed by "1. Iron" and "2. Oxygen", or by "a. Iron" and "b. Oxygen", and the second essay begins with "2."
- **THEN** both lines are of the guide of the first essay, and the second essay is a question of its own

#### Scenario: Essay in a spreadsheet
- **WHEN** a pasted row holds "Why is Mars red?", no options, and "Its dust holds iron oxide." where the other rows hold a letter
- **THEN** it is an essay, with those words as its guide for markers

#### Scenario: Question that lost its options
- **WHEN** a pasted question has no options and its answer reads "Answer: B", or it lists "1. Iron" and "2. Gold" and its answer reads "Answer: 1"
- **THEN** the page names it as not read

### Requirement: Pictures of pasted questions
The page of pasted questions SHALL take a JPEG or PNG picture that comes with a text, and one pasted or dropped on its own, as the editor takes one from a file, and SHALL show it with its question where the document has it, or where the cursor was. In the text a mark with its number SHALL stand for it. The page SHALL ask what each picture shows, beginning with what the document says of it, and SHALL save no question while one has no description.

#### Scenario: Picture between a question and its options
- **WHEN** an author pastes from a word processor three questions, the second with a picture between its text and its options
- **THEN** `[picture 1]` stands there on a line of its own, and the second question shows the picture between its text and its options and is saved with it

#### Scenario: Picture that stands small on its page
- **WHEN** an author pastes from Word a question with a photo that stands small on the page
- **THEN** the page takes the photo as large as the document holds it, and names it as left out where the browser hands over the small one alone

#### Scenario: Options that are pictures
- **WHEN** each option of a pasted question holds a picture and no word, on a line of its own, beside another, or in the cell of a table
- **THEN** each picture stands behind the letter of its option

#### Scenario: Picture that a browser copies as its description
- **WHEN** an author copies a question from a web page, whose browser puts "A red dot", the description of its picture, in the place of the picture
- **THEN** its mark stands there in the text without these words, and they are the description of the picture

#### Scenario: Picture pasted on its own
- **WHEN** an author copies a picture alone and pastes it behind the words "1. Which is this?", or drops its file on the field with the cursor there
- **THEN** its mark stands behind these words, and the rest of the text stays as it was

#### Scenario: Picture that nobody described
- **WHEN** an author saves pasted questions, one of them with a picture of which the document says nothing
- **THEN** none is saved, and the field for the description of that picture has the focus and says what to enter

### Requirement: What pasting cannot take
A formula SHALL stand in the pasted text on one line. The page of pasted questions SHALL name each question that has one, and each from which a table or a picture that it cannot read was left out. Each such question SHALL lead, once saved, to its editor, where it can be added. It SHALL stay in a list on the page, also after the browser was closed, until the author has opened it or put it aside.

#### Scenario: Picture that cannot be read
- **WHEN** the second of three pasted questions has a picture of which the clipboard holds the address alone
- **THEN** the page shows three questions and says beside the second that a picture was left out

#### Scenario: Formula of a word processor
- **WHEN** the option A of a pasted question is a third, which Word has as a formula, or a web page in MathML
- **THEN** it reads "1/3", and the page says beside the question that a formula stands as plain text

#### Scenario: A picture that was left out is not forgotten
- **WHEN** an author saves a pasted question without its picture, closes the browser, and opens the page of pasted questions again
- **THEN** the question is listed with what was left out, and is listed no longer once the author has opened it or put it aside
