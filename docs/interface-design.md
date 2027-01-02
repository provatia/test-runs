# Interface design

How the interfaces of Provatia look and behave, and why: the staff interface, the candidate interface, and the player. A screen that a spec does not settle is settled here.

## Principles

| | Rule | So |
|---|---|---|
| 1 | One screen, one job | The heading says it, and one button does it. What does not serve the job is a step away |
| 2 | Say what needs someone, and hide what does not | A screen with nothing to do says that all is well |
| 3 | Remove the step | What can be known is not asked. What can be undone is not confirmed |
| 4 | Never leave a doubt | What is kept is said to be kept, in words, where the person looks |
| 5 | One colour, one meaning | Ink on white. Yellow, as a highlighter, marks what needs someone now, and the text a candidate highlights, and nothing else |

## Who it is for

| Person | Feels | Holds | Is given |
|---|---|---|---|
| Candidate | Nervous, afraid to lose an answer | Any device, perhaps a poor network | One question, the time left or not as they choose, and "Saved" |
| Invigilator | Busy, on their feet | A phone | Who needs them, and the one button for it |
| Marker | Tired, with hundreds to go | A keyboard | The response and the rubric. A key gives the mark, Enter records it, and the next response is there |
| Administrator | Responsible for all of it | A laptop | What runs now, what is next, and an examination made by completing one sentence |

## Where things are

Everything of an examination is in the examination:

```mermaid
flowchart LR
  staff["Staff interface"] --> examinations["Examinations<br/>now, next, done"]
  staff --> bank["Questions"]
  staff --> candidates["Candidates"]
  staff --> settings["Settings<br/>staff and their assignments,<br/>platform credentials,<br/>photos of candidates, audit trail"]
  staff --> account["One's own name<br/>language, password, signing out"]
  examinations --> one["One examination"]
  one --> prepare["Candidates and codes"]
  one --> room["Invigilation"]
  one --> marking["Marking<br/>who marks it"]
  one --> results["Results"]
```

| Role | Arrives at | Sees |
|---|---|---|
| Marker alone | The examinations with a response to mark, and below them those with only marks of their own to change | The marking of each |
| Invigilator | The examinations | Their candidates, codes, and invigilation, with the start code to announce where the examination asks for one; in an examination with rooms, those of the rooms they are assigned to |
| Coordinator | The examinations | What the invigilator sees, and on the invigilation screen the control that releases the start code |
| Author | The questions | The questions |
| Results alone | The examinations | The results of each, their marks, and the release |
| Administrator | The examinations | All of it |

An examination opens on the stage it is in, and offers that stage's work first:

```mermaid
stateDiagram-v2
  [*] --> Draft
  Draft --> Published: publish
  Published --> Running: opens
  Running --> Marking: closes
  Marking --> Released: release
  note right of Draft: add candidates, publish
  note right of Published: share the codes
  note right of Running: admit who waits
  note right of Marking: mark, then release
```

## The candidate's way

```mermaid
flowchart LR
  code["Code<br/>enters itself<br/>once whole"] --> wait["Waiting<br/>your name, and that<br/>your time has not begun"]
  wait --> start["Start<br/>your details, the start code<br/>the invigilator announces, if asked,<br/>and that the time begins at the press"]
  start --> question["Question<br/>and nothing else"]
  question --> check["Before the end<br/>only what is open"]
  check -- "end" --> done["Done<br/>everything is kept"]
  check --> question
  done -. "after the release" .-> result["Result"]
```

- The time can be hidden, and returns by itself at the minutes the examination warns at.
- A question can be flagged, on the candidate's own device. Its text can be highlighted, by the pointer or by the keyboard from "Highlight", and a highlight holds a note where the candidate has notes; both stay on the device. The number of the question opens the others, each answered, with the label of the option chosen, open, or flagged.
- The tools, what is saved, and the time stand in one bar at the top, and the way on at the foot, on one line on a phone too, also of a long question. What the candidate has to know besides stands at the foot too, where they go on.
- "End" asks once, on a page that lists what is unanswered or flagged. A test without a way back has the same page after its last question. Where such a test may be ended before, "End the test" stands as text in the place of "Back", since no list of questions leads to the page there. Where the examination's end waits for every answer, that page offers no end until each is answered, and says so.
- Where there is no way back, the first question says so, and "Next" asks once when the question has no answer. An answered question goes on at once.
- A question has one number wherever it is named, in the test and in its review: its place among those this candidate is given. What a rule or a choice of parts passes over is not counted, so that no number tells the route, and a number once read does not change. The last number stands beside it where nothing ahead can change it.
- What went wrong with the network is said once it has lasted for 3 seconds, or when an answer was not recorded. Next and "End" pressed meanwhile are carried out by themselves once it is back.
- "All your answers are saved" is said only when the kernel has every one.
- What staff wrote, such as the examination's title, has a language nobody stated, and is marked so, as `lang=""`, so that a screen reader does not read it in the voice of the pages.

## Patterns

| When | Do |
|---|---|
| An operation can be taken back | Do it at once, say what was done, and offer to undo it for 6 seconds. The notice goes as soon as the next action has an answer of its own on the page |
| It cannot | Name what it does and to whom, on the button too: "Release 29 results" |
| It cannot, and someone waits for it, as for an admission | Do it at once, and say that it is done beside the name |
| It is done a hundred times, as a mark | Show it on the button before it is done, and make that press the only one: "Record 3". Name it beside what is next, with the way back to it: "Your last mark was 3. Change" |
| It concerns several | Do it to those the button counted as it was shown, and to nobody who came since |
| Something is entered and not sent | Keep it while the page is open, and what takes long to enter in the browser too, and show it on return |
| A form has usual answers | Fill them in. An examination is a sentence whose blanks are highlighted, and whose other words open when pressed |
| Things are listed | Show each as a row: its name and a line of what is to be known, then a value and the buttons at its end, on one line, divided by hairlines. On a narrow screen the buttons stand under the text, still at the end |
| A row opens something | Put the small arrow after its title, the same in every list. A row without it opens nothing |
| Things are put in order | Number the rows, and end each with an arrow up and one down, named for the row: "Move Moons up". The focus stays on the button, and the new place is said. A form, such as a section, has them on the line of its heading, the form below. Nothing is dragged in the staff interface: the buttons, and a number to move to in a long list, serve a key, a pointer, and a thumb alike |
| A list takes no more rows | Leave the button that adds one where it is, focusable and without effect, and say beside it how many there may be: "There may be 20." |
| A row is taken out of a list | A text button, named for the row: "Remove Moons", before the buttons that move it |
| A person has no photo | The frame of the photo holds the outline of a person and says so: "No photo held" |
| Many faces are compared with their names | Show them side by side, each above its name, as on a contact sheet. The button that stores them stays in view, beside how many are stored |
| What is there did not load | Say that, and never that it is not there, and give the button that loads it again where it would stand: "Photo not loaded", "Try again" |
| What is to be printed did not load | Say before the print how many pages lack what, and let whoever prints it load it again or print anyway |
| A list is long | Show the rows that need someone, and a search for the rest |
| Things are looked for by name | Read their list whole and order it with `byName`, which counts the numbers in names by their value: "X-2" stands before "X-10". Lists that grow without end, as those of candidates and questions, are read a page at a time in the order in which things were made, and have a search |
| Nothing is there | Say so, and give the button that changes it |
| Something is refused | Keep what was entered, and say what to change, beside the field, whose `aria-describedby` names it. A screen reader says it as it comes, also where the focus is in the field already |
| A key would be faster | Give one, and show it on the button |
| The focus goes by itself to what has no undo, or to a dialog | Move it with `moveFocus` of `@provatia/tokens`, which leaves out the second Enter of two. Not in a menu, whose first entry someone who knows it presses at once |
| Words change on a page already shown | Say them in a status region, since the focus has left them |

## Looks

| Part | Value |
|---|---|
| Type | The fonts of the system, which load at once and write every script, and for Japanese, Korean, and Arabic content the system's fonts of that script. A formula takes the system's font for mathematics, or [one that Provatia brings](../packages/tokens/README.md#the-font-of-formulas) where it has none. 16 for text, 14 for what stands beside it, 24 for a question, 18, 20, 24, and 28 for headings, 56 for a code staff read out, 88 for a score. Weights 400, 560, and 640 |
| Headings of the staff interface | Each level a size smaller than the one it is under, all at weight 640: h1 28, h2 24, h3 20, h4 18, h5 16, above a field's label at 16 and 560. One in the middle of a part of a screen has 44 above it and 16 below, so that it reads as the name of what follows |
| Colour | Ink `#18171b` on white, a second ink for what is beside the point, hairlines, and the highlighter `#ffe27a`. Red is an error. The blue of the focus ring is nothing else |
| Space | Steps of 4. A column of text is 620 wide, of work 720, and a question 660 |
| Shape | Radii of 10 for what is pressed and 14 for what floats. A shadow only under what floats |
| Target | At least 44 by 44, except a link in text or alone on its line, which is as high as the line. One alone has no other target within 24 of its middle |
| Motion | 220 ms as a screen arrives, 100 ms as a control answers, none where the system asks for less. What is awaited is told of after 220 ms, and of a whole page after 1.1 seconds, there too, so that a quick answer makes nothing flash |
| Variants | Light, dark, and high contrast, each with every pair of colours at WCAG 2.2 level AA |

The candidate's choice of language stands at the top of a page, at the end of its column, apart from what the page asks. Below it, every page begins at one height, whatever it says.

Why a control did not do its job stands in a notice directly above the control. What is wrong with something typed stands in red under its field.

A dialog asks one thing over a scrim: its title, larger and heavier than its text, the text, and below it the buttons at the start, the filled one first. The staff interface, the candidate interface, and the player's feedback share it, and feedback that stands in the page has the same title.

The ring of the focus is one, round, and clear of what it surrounds: around a control, around the whole row a link opens, and around a choice whose control is not seen. It lies on a band of the surface's colour, so that it stands out also on a question or a picture with colours of its own.

One button of a screen is filled: the job. A screen of a thing that holds several forms, each for a part of it, has no one job, and fills none. The others are outlined, and what is seldom used is text. The filled button stands at the outer edge of its group: first in a group at the start, last in a group at the end of a row. Where every row of a list waits for the same act, as in the room or the marking, that act is filled in each.

A button carries words, always so for the job of a screen and for whatever publishes, releases, ends, deletes, or cannot be undone. An icon is the exception:

| It has | Where |
|---|---|
| An icon beside its words | The same few places are found again by eye: the staff's areas at the foot of a phone, and "Flag" on a wider screen |
| An icon alone | Its shape is known everywhere, what it does is easily undone, and room is short or every row repeats it: "Back" and "Flag" on a phone, and up and down in a list of the staff interface. It has an accessible name, shows it to a pointer that rests on it, and is as large a target as one with words |

A candidate under time is not to guess at a picture, so the tools of the player and the "Up" and "Down", or "Left" and "Right", of a question keep their words. One action has one icon, and one icon one action.

A button, an icon, a field, a dropdown, a check box, a notice, a dialog, the ring of the focus, and the highlighter are drawn once, in `@provatia/tokens`, and worn by every interface. What a control does belongs to the interface that uses it. What looks or behaves differently in two places is mended in the lowest layer that holds it: the tokens, a part of `@provatia/tokens`, a component, and only then a screen.

The player shows no name or mark of Provatia, and a host may give every token a value of its own.

## Words

| Not | But |
|---|---|
| Entry state: waiting | Waiting 4 minutes |
| RESPONSE ChoiceB, SCORE 1 | The question, the answer given, and "Score: 1 of 1" |
| Today, on paper | Wed, 16 Dec 2026, 08:00 |
| Submission successful! | Done. All your answers are saved. |
| Are you sure? | End the examination |
| Invalid access code | This code is not known. Check it, or ask whoever gave you the code. |

The interface speaks to one person, in the words of their work and not of the system, and a button says what it does.
