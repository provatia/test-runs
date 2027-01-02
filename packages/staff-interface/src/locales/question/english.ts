/**
 * The strings in English of the screens on which a question is written,
 * which load with them. They use none of the words of QTI
 * (`specs/platform/staff-interface/questions` "Words of the editor").
 */
import { counted, shown } from "../english.ts";
import { SIGN_LANGUAGES } from "../sign-languages/english.ts";

/** What a summary says before it names the `count` things missing. */
function missing(count: number): string {
  return `${counted(count, "thing")} ${count === 1 ? "is" : "are"} missing:`;
}

export const ENGLISH = {
  title: "New question",
  changeTitle: "Change the question",
  /** Beside the button that adds to a list, once that is full. */
  atMost: (count: number) => `There may be ${String(count)}.`,
  atMostMatches: (count: number) =>
    `There may be ${String(count)} matches, those of none included.`,
  likeness: (title: string) =>
    `It starts as “${title}”. A change of one leaves the other as it is.`,
  kind: "Kind of question",
  moreKinds: "More kinds",
  moreKindsDescription: "Choose one. What you have written is kept.",
  /** What candidates do in a question of each further kind. */
  kindDescriptions: {
    pairs: "Candidates match each entry on the left with one on the right.",
    gaps: "Candidates fill gaps, from a list, from a bank of words, or by typing.",
    words: "Candidates mark words of a text, such as the wrong one.",
    places: "Candidates choose a place on a picture, such as a city on a map.",
    labels: "Candidates put words on the places of a picture.",
    parts: "Candidates answer several questions that belong together.",
  },
  text: "Question",
  textBefore: "Text before the parts",
  emptyForNone: "Leave it empty for none.",
  /** The text of a kind that marks places in it, and how they are marked. */
  markedText: "Text",
  makeGap: "Make a gap",
  markWords: "Mark words",
  marking: {
    gap: "Select a word and press \u201cMake a gap\u201d.",
    word: "Select each word that candidates may mark, and press \u201cMark words\u201d.",
  },
  filled: {
    label: "Candidates fill the gaps",
    fromList: "From a list in each gap",
    fromBank: "From one bank of words",
    typed: "By typing",
    dashes: "Show a dash for each missing character",
    dashesDescription:
      "Select only the characters to leave out, and make them a gap. Its first right answer has a dash for each character, spaces and punctuation included.",
  },
  gaps: "Gaps",
  gap: "Gap",
  choices: "Choices in this gap",
  choicesDescription:
    "Mark the right one. Candidates find them mixed. Choices left empty are left out.",
  isRightChoice: (number: number) => `Choice ${String(number)} is right`,
  choicesOf: (count: number) => counted(count, "choice"),
  fromBank: "From the bank",
  typedIn: "Typed",
  typedWithDashes: (count: number) =>
    count === 1 ? "Typed, 1 dash" : `Typed, ${String(count)} dashes`,
  needsChoice: "Needs another choice",
  needsAnswer: "Needs its answer",
  unmakeGap: "Make it a word again",
  bank: "Words to choose from",
  bankDescription:
    "The word of each gap is here. Add others that fit in none. Words left empty are left out.",
  word: (number: number) => `Word ${String(number)}`,
  addWord: "Add a word",
  rightWord: "Right word",
  noWord: "None chosen",
  shownWords: "Order of the words",
  usedWords: "Each word is used",
  marked: "Marked words",
  markedDescription: "Tick each right one.",
  unmark: "Unmark",
  unmarkOf: (words: string) => `Unmark: ${words}`,
  /** A picture with places on it, and the names and the position of each. */
  onPicture: {
    picture: "Picture",
    choose: "Choose a picture",
    another: "Choose another picture",
    taken: "A JPEG or a PNG of at most 10 MB.",
    placesStay: "The places stay where they are.",
    hint: "Add a place, or draw one with the mouse. Drag it, move it with the arrow keys, and size it with Shift and them, or enter its position below.",
    bankDescription:
      "Write the word of each place, and others that fit in none. Words left empty are left out.",
    addRectangle: "Add a rectangle",
    addCircle: "Add a circle",
    places: "Places",
    placesDescription:
      "Mark the right one. A name is read to candidates who cannot see the picture, so it should not tell the answer.",
    placesOfSeveral:
      "Mark every right one. A name is read to candidates who cannot see the picture, so it should not tell the answer.",
    placesToLabel:
      "Name each place, and choose its word. A name is read to candidates who cannot see the picture, so it should not tell the answer.",
    placeCalled: (number: number, name: string) =>
      name === ""
        ? `Place ${String(number)}`
        : `Place ${String(number)}, ${name}`,
    nameOf: (number: number) => `Name of place ${String(number)}`,
    isRight: (number: number) => `Place ${String(number)} is right`,
    wordOf: (number: number) => `Right word of place ${String(number)}`,
    removePlace: (number: number) => `Remove place ${String(number)}`,
    positionOf: (number: number) =>
      `Position of place ${String(number)}, in percent of the picture`,
    left: "From the left",
    top: "From the top",
    width: "Width",
    height: "Height",
    /** Where a place is once it was moved or sized, in percent. */
    standsAt: (
      number: number,
      left: number,
      top: number,
      width: number,
      height: number,
    ) =>
      `Place ${String(number)}: ${String(left)} from the left, ${String(top)} from the top, ${String(width)} wide, ${String(height)} high.`,
  },
  parts: "Parts",
  part: (number: number) => `Part ${String(number)}`,
  addPart: "Add a part",
  removePart: (number: number) => `Remove part ${String(number)}`,
  removedPart: (number: number) => `Part ${String(number)} is removed.`,
  options: "Options",
  optionsDescription: "Mark the right one. Options left empty are left out.",
  optionsOfSeveralDescription:
    "Mark every right one. Options left empty are left out.",
  option: (number: number) => `Option ${String(number)}`,
  isRight: (number: number) => `Option ${String(number)} is right`,
  /** Beneath the later of two lines, such as options, of the same text. */
  readsAs: (name: string) =>
    `Reads the same as ${name}. Candidates cannot tell them apart.`,
  pointsOf: (number: number) => `Points of option ${String(number)}`,
  moreAbout: (name: string) => `More: ${name}`,
  moveUp: "Move up",
  moveDown: "Move down",
  remove: "Remove",
  add: "Add an option",
  /** What statements are judged as unless the author writes others. */
  trueAndFalse: ["True", "False"],
  statements: "Statements",
  statementsDescription:
    "Choose what is right of each. Statements left empty are left out.",
  statement: (number: number) => `Statement ${String(number)}`,
  addStatement: "Add a statement",
  judged: (number: number) => `Right of statement ${String(number)}`,
  columns: "Candidates choose from",
  column: (number: number) => `Choice ${String(number)}`,
  addColumn: "Add a choice",
  typed: "Candidates type",
  typedNumber: "A number",
  typedText: "A word or a few",
  typedNumberDescription:
    "2.5 and 2,5 count as the same number, as do 1384.5 and 1,384.5.",
  /** Beneath a number that may be meant as thousands, such as 1,500. */
  countsAs: (value: number, thousands: number) =>
    `Counts as ${String(value)}. For ${String(thousands)}, write the digits alone.`,
  typedTextDescription:
    "Capitals, the form of an apostrophe, and a full stop typed after the answer make no difference, and a hyphen can be typed for a dash. Add every spelling you accept.",
  accepted: (number: number) =>
    number === 1 ? "Right answer" : `Right answer ${String(number)}`,
  addAccepted: "Accept another",
  removeAccepted: (number: number) => `Remove right answer ${String(number)}`,
  lengthOfEssay: "Length of the essay",
  leastWords: "At least, in words",
  greatestWords: "At most, in words",
  wordsDescription:
    "Candidates see how many words they have written, but not this range. State it in the question. Leave both empty for no range.",
  entry: (number: number) => `Entry ${String(number)}`,
  shown: "How candidates find them",
  picture: "A picture",
  pairs: "Pairs",
  pairsDescription:
    "Write each entry with what belongs to it. Candidates find the second ones mixed. Pairs left empty are left out.",
  matchOf: (number: number) => `Match of entry ${String(number)}`,
  addPair: "Add a pair",
  addMatch: "Add another match",
  extra: (number: number) => `Match of none ${String(number)}`,
  addExtra: "Add one that matches nothing",
  used: "Each match is used",
  usedOnce: "Once",
  usedOften: "As often as candidates like",
  usedVariously: "Each as often as it was given",
  choose: "How many are chosen",
  anyNumber: "Any number",
  chosen: (least: string, greatest: string) =>
    least === ""
      ? `${greatest} at most`
      : greatest === ""
        ? `${least} at least`
        : least === greatest
          ? least
          : `${least} to ${greatest}`,
  chosenOfRight: "At most as many as are right",
  chooseLeast: "At least",
  chooseGreatest: "At most",
  chooseDescription: "Leave both empty for any number.",
  chooseText: "What candidates are told who choose fewer or more",
  chooseTextDescription: "Leave it empty for the usual words.",
  guideDescription: "What a good answer has. Only markers read it.",
  prepareSeconds: "Seconds to prepare",
  speakSeconds: "Seconds to speak",
  beginEarly:
    "Candidates may start recording before the time to prepare is over",
  playback: "Candidates may stop the recording and hear it",
  points: "Points",
  pointsFor: "Points are for",
  forAll: "The whole answer",
  forEach: "Each right one",
  forEachDescription:
    "Each wrong one marked takes as much away, never below 0.",
  forEachRight: "Each right one, and wrong ones cost nothing",
  forEachRightDescription: "Candidates choose at most as many as are right.",
  forEachStatement: "Each statement",
  forEachPair: "Each pair",
  forEachGap: "Each gap",
  forEachPlace: "Each place",
  forEachPart: "Each part",
  forAllParts: "All parts right together",
  pointsOfGap: "Points for each gap",
  inAll: (points: number) => `${points.toLocaleString("en")} in all.`,
  explanation: "Explanation",
  explanationDescription:
    "Why the answer is right. Candidates read it only where a test shows it.",
  instructions: "Instructions",
  instructionsDescription: "Candidates read them before the question.",
  standsFor: {
    title: "Counts as",
    questions: (count: number) => counted(count, "question"),
    questionsFor: (questions: number, answers: number) =>
      `${counted(questions, "question")}, for ${counted(answers, "answer")}`,
    each: "Each answer is a question of its own",
    eachDescription:
      "Candidates then read a number for each, such as Questions 11\u201320.",
    keeps: (questions: number) =>
      `It stays ${counted(questions, "question")} until you choose this.`,
  },
  look: {
    title: "Look",
    isUsual: "As usual",
    labels: "Before each option",
    labelled: {
      none: "Nothing",
      numbers: "1, 2, 3",
      small_letters: "a, b, c",
      capital_letters: "A, B, C",
    },
    columns: "Columns of options",
    columnsDescription: "A small screen shows fewer.",
    inColumns: (count: number) => counted(count, "column"),
    wordsSide: "The words stand",
    sides: {
      top: "Above",
      bottom: "Below",
      left: "On the left",
      right: "On the right",
    },
    wordsAt: {
      top: "Words above",
      bottom: "Words below",
      left: "Words on the left",
      right: "Words on the right",
    },
    width: "Width of the field, in characters",
    characters: (count: string) =>
      `${count} ${count === "1" ? "character" : "characters"}`,
    lines: "Height of the field, in lines",
    high: (count: string) => `${count} ${count === "1" ? "line" : "lines"}`,
    usual: "Leave it empty for the usual one.",
  },
  none: "None",
  isWritten: "Written",
  wrongAnswers: "Wrong answers",
  costNothing: "Cost nothing",
  cost: (points: string) => `Cost ${points}`,
  wrongCosts: "Points a wrong answer costs",
  optionsGive: "Points of their own",
  optionPoints: "Each option gives points of its own",
  optionPointsDescription:
    "Such as 1 for the right one and 0.5 for a near one.",
  sounds: {
    sound: (number: number, count: number) =>
      count === 1 ? "Sound" : `Sound ${String(number)}`,
    transcript: "What is heard",
    transcriptDescription:
      "For candidates who cannot hear it. Others do not see it.",
    testsListening: "The question tests listening",
    testsListeningDescription:
      "Then nothing stands for the sound, also for candidates who cannot hear it. Tell whoever assigns access needs.",
    playing: "Candidates may play it",
    plays: "How often",
    asOften: "As often as they like",
    times: (count: number) => (count === 1 ? "Once" : `${String(count)} times`),
    starts: "It starts by itself",
    repeats: "It repeats by itself",
  },
  videos: {
    video: (number: number, count: number) =>
      count === 1 ? "Video" : `Video ${String(number)}`,
    show: "Show the video",
    showOf: (video: string) => `Show the video: ${video}`,
    choose: "Choose a video",
    rule: "Take a video that is an MP4 of at most 95 MB.",
    captions: "Captions",
    captionsDescription:
      "A WebVTT file, whose name ends in .vtt. Candidates turn them on.",
    chooseCaptions: "Choose captions",
    captionsRule:
      "Take captions that are a WebVTT file of at most 1 MB, whose name ends in .vtt.",
    captionsLanguage: "Language of the captions",
    saysNothing: "Nothing is said in it",
    isChosen: "Chosen",
  },
  help: {
    title: "Help with words",
    purpose:
      "Candidates get it where their access needs ask for it. An examination can offer the explanations to every candidate.",
    make: "Help with words",
    needs: "Needs an explanation",
    explanation: "What it means",
    explained: "Explained",
    translations: "Translations",
    translated: (count: number) => counted(count, "translation"),
    language: "Language",
    translationIn: (language: string) => `Translation into ${language}`,
    add: "Add a translation",
    signed: "Video in a sign language",
    isSigned: "Signed",
    signs: "Sign language",
    signLanguages: SIGN_LANGUAGES,
    noSigns: "None chosen",
    removeSigned: "Remove the video",
    unmake: "Remove the help",
  },
  language: "Language",
  languageDescription:
    "The language the question is written in, which also sets the direction it is read in.",
  kept: "Kept in this browser until you save.",
  keptOfChange: "Kept only while this page is open.",
  saveChange: "Save the change",
  save: "Save the question",
  saving: "Saving.",
  saved: "The question is saved.",
  savedWithoutTopic:
    "The question is saved, but not under its topic. State it here again.",
  notSaved: (count: number) =>
    `The question is not saved yet. ${missing(count)}`,
  notShown: (count: number) =>
    `The question cannot be previewed yet. ${missing(count)}`,
  /** What the part with a number lacks. */
  missingIn: (part: number, what: string) => `part ${String(part)}: ${what}`,
  /** What is missing, as a link to where it is entered. */
  missing: {
    title: "a title",
    text: "the text itself",
    description: "what a picture shows",
    formula: "a complete formula",
    long: "a shorter text",
    playedTwice: "one place for each sound and video",
    playedLate: "the sounds and videos before what is marked",
    manyGaps: "fewer gaps",
    manyWords: "fewer marked words",
    transcript: "what is heard",
    captions: "the captions of a video",
    help: "what stands for words that have help",
    signs: "the sign language of a video",
    options: "at least two options",
    right: "which option is right",
    marked: "what the option marked right says",
    rights: "which options are right",
    optionPoints: "the points of an option",
    best: "the right option among those that give the most points",
    twin: "a difference between two lines that read the same",
    twinWord: "one word in place of two that read the same",
    columns: "at least two choices for the statements",
    statements: "a statement",
    statement: "what is right of a statement",
    accepted: "the right answer",
    dashes: "an answer short enough for dashes",
    number: "a right answer that is a number",
    digits: "a whole number of at most 15 digits",
    words: "a range of words that is possible",
    entry: "an entry that a match belongs to",
    pairs: "a pair, and two to match with",
    match: "what an entry is matched with",
    gaps: "a gap in the text",
    choices: "another choice for a gap",
    choice: "which choice of a gap is right",
    bank: "at least two words to choose from",
    word: "the right word of a gap",
    marks: "a marked word in the text",
    rightWords: "which marked words are right",
    picture: "the picture",
    pictureShows: "what the picture shows",
    places: "a place on the picture",
    placeName: "the name of a place",
    rightPlace: "which place is right",
    placeWord: "the right word of a place",
    choose: "numbers to choose that are possible",
    prepare: "the seconds to prepare",
    speak: "the seconds to speak",
    points: "the points",
    wrongCosts: "what a wrong answer costs",
    look: "the size of the field",
    topic: "a shorter topic",
  },
  /** What to do about it, beside where it is entered. */
  rules: {
    title: "Write a title.",
    text: "Write the question.",
    long: "Write at most 200 characters.",
    playedTwice: "This sound or video is there already. Delete it here.",
    playedLate: "Put each sound and video before the first gap or marked word.",
    manyGaps: "Make at most 50 gaps in the text.",
    manyWords: "Mark at most 300 words in the text.",
    transcript:
      "Write what is heard, or say that the question tests listening.",
    captions: "Choose captions, or say that nothing is said in it.",
    help: "Write an explanation or a translation, or choose a video.",
    signs: "Choose the sign language.",
    options: "Write at least two options.",
    right: "Mark the right option.",
    marked: "Write this option, or mark another one.",
    rights: "Mark every right option.",
    optionPoints: "Enter 0 to 1000, with 2 decimals at most.",
    best: "Another option gives more points. Mark one that gives the most.",
    twin: "Write another text, or nothing.",
    twinWord: "One word can be right in several places. Leave this one empty.",
    columns: "Write at least two choices.",
    statements: "Write a statement.",
    statement: "Choose what is right of it.",
    accepted: "Write the right answer.",
    dashes: "Write at most 20 characters, or show no dashes.",
    number: "Enter a number, such as 2.5.",
    digits: "Write at most 15 digits, or choose \u201cA word or a few\u201d.",
    words: "Enter whole numbers, the greater one last.",
    entry: "Write this entry, or remove the pair.",
    pairs: "Write a pair, and at least two to match with.",
    match: "Write what the entry is matched with.",
    gaps: "Select a word, and press \u201cMake a gap\u201d.",
    choices: "Write another choice.",
    choice: "Mark a choice that is written.",
    bank: "Write at least two words.",
    word: "Choose the right word.",
    marks: "Select a word, and press \u201cMark words\u201d.",
    rightWords: "Tick each right word.",
    picture: "Choose a picture.",
    pictureFile: "Take a picture that is a JPEG or a PNG of at most 10 MB.",
    pictureShows: "Say what it shows, for those who cannot see it.",
    places: "Add a place.",
    placeName: "Write a name of at most 200 characters.",
    rightPlace: "Mark the right place.",
    placeWord: "Choose the right word.",
    choose:
      "Enter whole numbers, the greater one last, that allow the right answer.",
    prepare: "Enter 0 to 600 seconds.",
    speak: "Enter 1 to 600 seconds.",
    points: "Enter 0 to 1000, with 2 decimals at most.",
    wrongCosts: "Enter 0 to 1000, with 2 decimals at most.",
    look: "Enter a whole number, or nothing.",
    topic: "Shorten the topic.",
  },
  passage: {
    one: "Passage",
    newTitle: "New passage",
    purpose:
      "A text that several questions are about. Write it first, then its questions.",
    changeTitle: "Change the passage",
    title: "Title",
    titleDescription: "To find it by. Candidates do not see it.",
    textRule: "Write the passage.",
    save: "Save the passage",
    saved: "The passage is saved.",
    notSaved: (count: number) =>
      `The passage is not saved yet. ${missing(count)}`,
  },
  preview: "Preview",
  previewPurpose: "This is what candidates will see.",
  back: "Back to the question",
  notWhole: "There is no finished question here to preview. Go back to it.",
  paste: {
    title: "Paste questions",
    about: (passage: string) =>
      `All of these questions are about the passage ${passage}.`,
    purpose:
      "Copy them from a document or a spreadsheet. Each has options with letters or a table of statements, and a line with its answer. A picture is pasted in its place.",
    field: "Your questions",
    exampleTitle: "For example",
    /** Two questions, the second with a table, as a document has them. */
    example: {
      before:
        "1. Which planet is red?\nA. Venus\nB. Mars\nC. Jupiter\nAnswer: B\nExplanation: Its dust holds iron oxide.\n2. Judge each statement.",
      heads: ["Statement", "True", "False"],
      rows: [
        ["Mars has two moons.", "[ ]", "[ ]"],
        ["Venus has a moon.", "[ ]", "[ ]"],
      ],
      behind: "Answer: True, False",
    },
    fromSpreadsheet:
      "From a spreadsheet, each row holds a question. Copy the headings above them too, such as \u201cQuestion\u201d, \u201cA\u201d, \u201cB\u201d, \u201cC\u201d, and \u201cAnswer\u201d: they say what each column holds.",
    exampleOfSeveral:
      "Where several options are right, name them all, such as \u201cAnswer: A, C\u201d.",
    exampleOfStatements:
      "In place of its answer line, a table may have a tick in the right cell of each statement.",
    exampleOfExplanation:
      "An explanation may be left out, stand before the answer, and take several lines. It ends at the next number, or at an empty line where questions have no numbers.",
    exampleOfKeys:
      "The answers may also stand together after the questions, each with its number, such as \u201cAnswers: 1. B 2. A\u201d.",
    ownPoints: (least: number, most: number) =>
      `In this section each option gives points of its own, from ${shown(least)} to ${shown(most)}.`,
    scoresOtherwise: (must: string) =>
      `Scores another way than its section: ${must}. Change its answer line above, or take the question out`,
    exampleOfPoints:
      "Where each option gives points of its own, end with a line such as \u201cAnswer: A5 B4 C3\u201d.",
    exampleOfEssay:
      "A question without options is an essay. Write its model answer in place of the letter, such as \u201cAnswer: Its dust holds iron oxide.\u201d Only markers read it.",
    points: "Points for each question",
    /**
     * What stands in the text for what was left out of it, and, with a number,
     * for a picture that came along.
     */
    marks: {
      picture: "[picture]",
      formula: "[formula]",
      table: "[table]",
      strike: "strike",
      color: "colour",
    },
    found: (count: number) => `${counted(count, "question")} found`,
    asSeen: "As candidates see them.",
    numbered: (number: number) => `Question ${String(number)}`,
    areRight: (letters: string, count: number) =>
      `${letters} ${count === 1 ? "is" : "are"} right`,
    rightOfStatements: (count: number, columns: string) =>
      `${counted(count, "statement")}: ${columns}`,
    unansweredStatements: (numbers: string, count: number) =>
      `No clear answer for ${count === 1 ? "statement" : "statements"} ${numbers}`,
    withGuide: ", with a guide for markers",
    withExplanation: ", with an explanation",
    isUndescribed: "A picture has no description",
    isRepeated: "Stands more than once in the text, and is saved once",
    noAnswer: "No answer line",
    unclearAnswer: (stated: string) => `Answer not clear: ${stated}`,
    haveLetterTwice: (letters: string) => `${letters} have their letter twice`,
    optionPoints: (given: string) => `Points: ${given}`,
    lacksPoints: (letter: string) => `No points for ${letter}`,
    pointsFor: (letter: string) => `Points for ${letter}`,
    readsAs: (name: string, other: string) =>
      `${name} reads the same as ${other}`,
    twinRule: (number: number, name: string, other: string) =>
      `In question ${String(number)}, ${name} and ${other} read the same. Change one of them.`,
    leftOut: {
      picture: "A picture was left out",
      formula: "A formula stands as plain text",
      table: "A table was left out",
      strike: "A strike-through was left out",
      color: "A colour or a highlight was left out",
      look: "Bold, italic, or underlined words stand plain",
      marked: "Nothing shows which words the letters mark",
    },
    losses: "Saved without a part",
    lossesPurpose:
      "Candidates read these without what was left out. Open each to see whether it is whole without it, or put it aside.",
    putAside: "Put aside",
    putAsideOf: (text: string) => `Put aside: ${text}`,
    choose: "Choose the right one",
    right: "The right option",
    chooseRule: "Choose the right option.",
    unread: "Not read as questions",
    unreadOf: (count: number) => `${counted(count, "part")} not read`,
    unreadPurpose:
      "These are not saved. A question has a text, and 2 to 20 options that begin with A, B, and so on, none empty or with a tick beside it, or a table of 1 to 20 statements; an essay has a model answer or an explanation instead. An answer stands beneath its question, or at the end with the number of one question above it. In a row of a table it is what heads the column of the right option, such as B.",
    withoutHeadings:
      "No one row of headings says which column of your table or spreadsheet holds the question, each option, and the answer, so no question of it was read. Write these headings in one row above the columns, none of them twice, as here, and paste them with the questions.",
    headings: "Headings",
    headingsToCopy: "No\tQuestion\tA\tB\tC\tAnswer\tExplanation",
    copyHeadings: "Copy the headings",
    tooMany: (count: number) =>
      `Only the first ${String(count)} are read at once. Paste the rest once these are saved.`,
    rightAnswers: (answers: string) =>
      `Compare the right answers with your own key: ${answers}.`,
    none: "none",
    notClear: "not clear",
    statements: (count: number) => counted(count, "statement"),
    kept: "Nothing is saved yet.",
    keptOf: (saved: number, all: number) =>
      `${String(saved)} of ${String(all)} ${saved === 1 ? "is" : "are"} saved.`,
    save: (count: number) => `Save ${counted(count, "question")}`,
    saveOthers: (count: number) => `Save the other ${String(count)}`,
    isSaved: "Saved",
    done: (count: number) =>
      `${counted(count, "question")} ${count === 1 ? "is" : "are"} saved`,
    toPassage: "Go to the passage",
  },
};
