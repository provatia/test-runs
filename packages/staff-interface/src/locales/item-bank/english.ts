/**
 * The strings in English that only the item bank shows, which load with it.
 */
import { counted, ENGLISH as SHARED, shown } from "../english.ts";

const { typed, essay, spoken, gaps, words } = SHARED.content.questionKinds;

export const ENGLISH = {
  /**
   * What a question is written as: the names by which a list finds it, the
   * finer of them with the list's name in them.
   */
  questionKinds: {
    one_answer: "Multiple choice, one answer",
    several_answers: "Multiple choice, several answers",
    statements: "Statements",
    typed,
    essay,
    spoken,
    pairs: "Matching pairs",
    gaps,
    words,
    places: "Choosing a place on a picture",
    labels: "Placing labels on a picture",
    parts: "A question in parts",
  },
  /** The page of a content object, such as a question or a test. */
  contentPage: {
    created: (day: string) => `created ${day}`,
    change: "Change it",
    changePassage: "Change the passage",
    addQuestion: "Add a question",
    makeLike: "Make another like this",
    explanation: "Explanation",
    testsListening:
      "The sound tests listening: a candidate who cannot hear it gets nothing in its place.",
    savedMeanwhile: (yours: number, theirs: number) =>
      `Yours is version ${String(yours)}. Version ${String(theirs)} was saved meanwhile, and is kept:`,
  },
  used: {
    heading: "Where it is used",
    nowhere: "In no test yet.",
    itsQuestions: "Its questions",
    noQuestion: "No question is about it yet.",
    forTheNext: "For the next examination",
    reached:
      "A test keeps the version it was made with. Change the test and save it to give it the latest.",
    reachedByPassage:
      "A question shows the latest version in tests made or changed from now on.",
    holds: (versions: string) => `Version ${versions}`,
    keeps: (versions: string) => `Still uses version ${versions}`,
    examinations: (count: number) => counted(count, "examination"),
    changeTest: "Change the test",
    changeSet: "Change the set",
    of: (action: string, title: string) => `${action}: ${title}`,
    setFirst: (sets: string) => `Takes it from ${sets}: change the set first`,
    examinationsOf: "Examinations with this question",
    noneOnPage: "None on this page.",
    examinationsOfPassage: "Examinations with this passage",
    keptEarlier: "Examinations that keep an earlier version",
    keptAsPublished:
      "They go on as they were published, with the time limit, the order, and the instructions of that version. Rescoring one takes over corrected scoring, questions, and passages, and nothing else. Another examination made like it has the latest version. Once the first is closed, its page enters all who have not taken it in the other, with new codes.",
    makeLike: "Make another like this",
    useCorrected: "Use the corrected question",
    usePassage: "Use the corrected passage",
    reachesWhoBegins: (version: number) =>
      `Whoever begins from now on reads version ${String(version)}. Whoever has begun keeps the version they began with, and no score changes.`,
    reachesExaminations: (version: number) =>
      `The answers of everyone who has started are scored by version ${String(version)}. Candidates who have not started get the corrected version.`,
    byAdministrator: "An administrator does this.",
    withoutRightAnswer: "If no answer is right, everyone can get its points.",
    rescore: "Rescore",
    useVersion: (version: number) => `Use version ${String(version)}`,
    opens: (moment: string) => `Opens ${moment}`,
    unclosed: "Not closed yet",
    released: "Results released",
    unreleased: "Results not released",
    started: (count: number) =>
      count === 0
        ? "Nobody has started"
        : count === 1
          ? "1 has started"
          : `${shown(count)} have started`,
    annulled: "Annulled: everyone got its points",
    annul: "Give everyone its points",
    annulOf: (title: string) => `Give everyone its points in “${title}”`,
    annulment: {
      title: (title: string, points?: number) =>
        `Give everyone ${points === undefined ? "its points" : counted(points, "point")} in “${title}”?`,
      reaches:
        "Everyone who got this question gets its points, whatever they answered.",
      released:
        "The results are released, so they see their new score at once.",
      stillWriting: (count: number) =>
        `${count === 1 ? "1 is" : `${shown(count)} are`} still writing, and will have them once done.`,
      keepsQuestion: "Nothing of the question changes, only its points.",
      comparesCandidates:
        "What compares candidates with one another, such as a rank or a standardised score, is computed again: whoever had this question right can fall, and whoever had it wrong can rise.",
      leavesEngineScore:
        "A score that a CAT engine computed, such as an ability, stays as it was. The results then show whose, and what to do.",
      reason: "Reason",
      reasonDescription:
        "Such as \u201cB and C are both right\u201d. Staff read it with each result.",
      give: (count: number, points?: number) =>
        `Give ${points === undefined ? "its points" : counted(points, "point")} to ${counted(count, "person", "people")}`,
      done: (title: string) =>
        `Everyone who got this question in “${title}” gets its points.`,
      doneBefore: (title: string) =>
        `Everyone who got this question in “${title}” was given its points already.`,
      rules: { "/reason": "Enter a reason of 1 to 500 characters." },
      scoredNow: (versions: string) =>
        `Version ${versions} of the question scores this examination now.`,
      refusals: {
        marked: {
          title: "A marker gives the points of this question",
          remedy: "Correct each mark in the results.",
        },
        no_highest_score: {
          title: "It is not clear how many points this question is worth",
          remedy:
            "Its scoring must give the points and no other number, and say how many it gives at most. Change it so, and rescore the examination with that version. Then everyone can get its points.",
        },
      },
      toResults: "Open the results",
      close: "Close",
    },
  },
  notChanged: {
    reasons: {
      slider:
        "It cannot be changed here, because candidates answer it by moving a slider.",
      drawing:
        "It cannot be changed here, because candidates answer it by drawing.",
      upload:
        "It cannot be changed here, because candidates answer it with a file.",
      program:
        "It cannot be changed here, because candidates answer it in a program of its own.",
      weight:
        "It cannot be changed here, because its difficulty was measured as it is.",
      other:
        "It cannot be changed here, because it has parts that would be lost.",
    },
    works: "It works in tests as it is.",
    remedy:
      "To correct it, change it in the program it came from and import it again.",
  },
  itemBank: {
    newQuestion: "New question",
    newTest: "New test",
    writeQuestion: "Write a question",
    pasteQuestions: "Paste questions",
    pastePurpose: "Copy many at once from a document or a spreadsheet.",
    beginning:
      "Nothing is here yet. Write your first question, see it as candidates will, and put it in a test.",
    existing: "You already have questions?",
    import: "Import a package",
    newPassage: "Write a passage",
    passagePurpose: "A text that several questions are about.",
    importPurpose: "From another assessment system, as a QTI 3 package.",
    testFromTemplate: "New test from a template",
    templatePurpose:
      "Its parts, times, and scoring are ready. You fill in the questions.",
    kinds: {
      item: "Question",
      test: "Test",
      section: "Question set",
      stimulus: "Passage",
    },
    tests: "Tests",
    items: "Questions",
    sections: "Question sets",
    stimuli: "Passages",
    qtiIdentifier: "QTI identifier",
    versions: "Versions",
    topicDescription: "To find it again. Leave it empty for none.",
    topicRules: { "/topic": "Enter a topic of 100 characters at most." },
    noMatch: "Nothing has this in its title.",
    chosen: (count: number) =>
      count === 0
        ? "Choose the questions to export."
        : `${counted(count, "question")} chosen`,
    exportSome: "Export some questions",
    exportChosen: "Export those chosen",
    rules: { "/items": "Choose 1,000 questions at most." },
    fileDescription: "A QTI 3 package: a ZIP file of at most 128 MiB.",
    importing:
      "Importing. A large package takes some minutes: keep this page open.",
    importRules: { "/file": "Choose the package to import." },
    unreadPackage:
      "This is no QTI 3 package that can be read, or it is too large. Choose the ZIP file as the program that made it saved it.",
    sameNames: {
      pairs: "The same names",
      identifier: "Name",
      inPackage: "In the package",
      here: "Here",
      more: (count: number) => `And ${shown(count)} more.`,
      inUse: (count: number) =>
        `${count === 1 ? "This name is" : "These names are"} in use here already.`,
      titledAlike:
        "The titles are the same, so they do not tell whether the questions are. Open what is here, and compare it with the package.",
      opensBeside: "A title under “Here” opens in a new tab.",
      question: "Are these the same questions?",
      notYet: (count: number, name: string) =>
        `Nothing is imported yet: ${counted(count, "name")} ${name === "" ? "in this package" : `under “${name}”`} ${count === 1 ? "is" : "are"} in use here, for something that differs.`,
      same: "The same questions, in another version",
      sameDescription:
        "Each gets this version here. Examinations keep the one they have.",
      others: "Other questions, which only have the same names",
      othersDescription:
        "They are stored beside what is here, with a name of the package before theirs.",
      name: "Name of the package",
      nameDescription:
        "If an earlier version of this package was imported with a name, enter that name: the QTI identifier of each of its questions begins with it, under “QTI document” on the page of the question. Spaces become “-”, and a name that begins with a digit gets “_” before it.",
      nameMissing: "Enter a name that has a letter or a digit.",
      nameRule: "Enter a name other than the one in use.",
      noName:
        "This package cannot take a name, and nothing was stored: its test calls a section by the section's own name, at the places below. They say that the test does not contain it, since the name of the package changes that of the section. Whoever made the package has to use the name that the test gives this section. If these are the same questions after all, choose that instead.",
    },
    imported: (count: number) => `${shown(count)} imported.`,
    nothingNew: "Nothing new: everything in this package was here already.",
    storedHeading: "What was in it",
    broughtBack: (count: number) =>
      `${shown(count)} put back to an earlier version`,
    broughtBackWarning:
      "The package is older than what was here, and undid what was changed since. Where the change was right, see the version it replaced, and make the change again.",
    isAgain: (earlier: number) => `The same as version ${String(earlier)}`,
    replacedVersion: (version: number) => `See version ${String(version)}`,
    replacedVersionOf: (version: number, title: string) =>
      `See version ${String(version)} of ${title}`,
    unchanged: "Unchanged, as it was here",
    toCheck: (count: number) => `${shown(count)} to check`,
    rest: "The rest",
    faults: {
      scores_nobody: "Nobody can score on it",
      unmatched_key: "Its key has an answer that nobody can give",
      companion_materials: "Candidates do not get its materials",
    },
    wrongKeys: {
      unknown: "Its key names an option it does not have",
      unmade:
        "Its key has a pair that cannot be made, and may be the wrong way round",
      excess: "Its key has more answers than a candidate may give",
    },
    unknownOptions: (values: string, options: string, place: string) =>
      `${values}, while the options are ${options} (${place}).`,
    unmadePairs: (values: string, place: string) => `${values} (${place}).`,
    mostAnswers: (most: number, place: string) =>
      `${shown(most)} at most (${place}).`,
    keyRemedy: "To correct it, change it and say which answer is right.",
    excessRemedy:
      "To correct it, change it: let more be chosen, or mark fewer as right.",
    notGiven:
      "Provatia does not show these to candidates. Hand them out in the room, or put them into the question:",
    materials: {
      calculator: "A calculator",
      rule: "A ruler",
      protractor: "A protractor",
      digital_material: "A document",
      physical_material: "An object",
    },
    materialNamed: (material: string, title: string) => `${material}, ${title}`,
    laterVersion: "This is an earlier version. The latest is",
    putInNewTest: (count: number): string =>
      count === 1 ? "Put it in a new test" : "Put them in a new test",
    useInExamination: "Use it in an examination",
    export: "Export",
    testTimeLimit: "Time limit of the test",
    leastTime: (time: string) => `at least ${time}`,
    noTimeLimit: "None",
    partHeading: (number: number, part: string) =>
      `Part ${String(number)}: ${part}`,
    navigation: "How a candidate moves",
    timeLimit: "Time limit",
    section: "Section",
    presented: (presented: number, held: number) =>
      `${shown(presented)} of ${shown(held)}, chosen at random`,
    atMost: (held: number) => `up to ${shown(held)}`,
    cannotRun:
      "Part of this was written for another system, and Provatia cannot run it. It is kept, and exported as it is, but it has no preview, and an examination with it cannot be published.",
    extensions: {
      "qti-custom-interaction": "A question",
      "qti-custom-operator": "A step of the scoring",
      "qti-ordering": "The order of a section's questions",
      "qti-selection": "The choice of a section's questions",
    },
    extensionAt: (extension: string, place: string, title?: string) =>
      `${extension} ${place}${title === undefined ? "" : ` in “${title}”`}`,
    unreachedEntries: (outcome: string, entries: string) =>
      `The table of ${outcome} never uses what it gives for ${entries}, since an earlier entry takes every such score. A table of lower bounds begins with the highest.`,
    hiddenEntries: (variable: string, answers: string) =>
      `The mapping of ${variable} never gives its points for ${answers}, since an earlier entry takes every such answer. An entry that tells capitals apart stands before one that does not.`,
    outcomes: "Scores",
    outcome: "Score",
    minimum: "Lowest",
    maximum: "Highest",
    notDeclared: "Not stated",
    scoredBy: "Scored by",
    scorers: {
      response_processing: "The test itself",
      human: "A marker",
      external_machine: "Another program",
    },
    documentHeading: "QTI document",
    delete: "Delete",
    deleteTitle: (title: string) => `Delete “${title}”?`,
    deleteConsequences: (versions: number) =>
      versions === 1
        ? "It is gone for good. Export it first if you may need it again."
        : `All ${String(versions)} versions are gone for good. Export them first if you may need them again.`,
    isDeleted: (title: string) => `“${title}” is deleted.`,
    changedBeforeDeletion:
      "It was changed after you opened it, so it is not deleted. This page shows it as it is now: look at it, and delete it again.",
    deletedAfterPreview:
      "It is being deleted. A preview or a deleted examination that used it is being removed first.",
    keptByPreview:
      "It is not deleted yet, because a preview or a deleted examination that used it is still being removed. Delete it again in a minute.",
    usedByExaminations: "Examinations that use it",
    usedByNoneNow: "None any more.",
    usedByTests: "Tests that use it",
    usedByQuestions: "Questions and question sets that use it",
    usedByDeliveries: "Deliveries of other programs that use it",
    preview: "Preview",
    previewTitle: (title: string) => `Preview of “${title}”`,
    previewPurpose:
      "This is what a candidate sees. Nothing you answer is kept.",
    previewStarting: "Starting.",
    previewCompleted: "You have reached the end.",
    /** After it, in the preview of a test, whose own end feedback is shown. */
    previewTestEnd:
      "What the test itself says at its end, such as who has passed, candidates read above their answers, and only where the examination lets them read these.",
    previewDeleted: "This preview has ended, because this is being deleted.",
    previewAgain: "Start again",
    previewOptions: "Set the context",
    previewStart: "Start",
  },
  questionSet: {
    make: "Make a question set",
    purpose:
      "Questions that several tests share. Correct them here once; each test keeps the version it has until you change the test.",
    title: "Title of the set",
    unnamed: "this set",
    instructions: "Candidates read them with every question of the set.",
    save: "Save the question set",
    saved: "The question set is saved.",
    itsQuestions: "Its questions",
    all: "Each candidate gets all of them, in this order.",
    allShuffled: "Each candidate gets all of them, shuffled.",
    some: (given: number, held: number) =>
      `Each candidate gets ${shown(given)} of the ${shown(held)}, in this order.`,
    someShuffled: (given: number, held: number) =>
      `Each candidate gets ${shown(given)} of the ${shown(held)}, shuffled.`,
    add: "Add a question set",
    found: "Question sets found",
    none: "There is no question set yet.",
    isCutOff:
      "Saving this version was cut off, so no test can hold it. Change the set again to save one that is whole.",
    isImported: (title: string) =>
      `“${title}” came with a package, in a test of its own, and cannot be added to another.`,
    rules: {
      items: "Add 1 to 200 questions.",
      select:
        "Enter a whole number from 1 to the number of questions in the set, or leave it empty.",
      placed:
        "This question set is not here any more, or the test has it already. Remove it, or take another version.",
      withoutMaximum:
        "A question of this set does not say how many points it gives at most, or the set is not here any more, or the test has it already. Remove it, take another version, or choose Points in the settings of the test.",
    },
  },
  answers: {
    mustGive: (least: number, most: number) =>
      least > 0
        ? `each option must give points of its own here, from ${shown(least)} to ${shown(most)}`
        : least < 0
          ? `a right answer must give ${counted(most, "point")} here, and a wrong one take ${shown(-least)} away`
          : "a wrong answer must give nothing here, and take nothing away",
    areUnknown: "it is not known what a wrong answer gives",
  },
  exchange: {
    offer: "Exchange questions",
    refusals: {
      test_changed:
        "This test was changed after you opened it, so yours was not saved. Its questions are shown now as they are: check them, and save again.",
    },
    purpose: (version: number) =>
      `The test keeps its parts, times, and scoring. What you exchange goes into version ${String(version)}. Examinations already made keep theirs.`,
    points: (points: number) => counted(points, "point"),
    ofQuestionSet: "These belong to a question set, which stays as it is here.",
    exchange: "Exchange",
    exchangeTitle: (title: string) => `Exchange “${title}”`,
    inPlaceOf: (title: string) => `In place of “${title}”`,
    laterVersion: (later: number, held: number) =>
      `Version ${String(later)} in place of version ${String(held)}`,
    notCompared:
      "One of the two questions does not say all of how it scores, so they were not compared. Check that they score alike.",
    putBack: "Put back",
    putBackTitle: (title: string) => `Put back “${title}”`,
    isPutBack: (title: string) => `“${title}” is back in its place.`,
    pickerTitle: (title: string) => `In place of “${title}”`,
    hasLater: (latest: number, held: number) =>
      `This question was changed since: the test has version ${String(held)}, and the latest is version ${String(latest)}.`,
    isAgain: (latest: number, earlier: number) =>
      `Version ${String(latest)} is version ${String(earlier)} again.`,
    useVersion: (version: number) => `Use version ${String(version)}`,
    use: "Use",
    useTitle: (title: string) => `Use “${title}”`,
    isTaken: "already in the test",
    noPoints: "states no points",
    mustGive: (points: number) => `must give ${counted(points, "point")} here`,
    otherPoints: (title: string, points: number | undefined, before: number) =>
      `“${title}” ${points === undefined ? "does not say how many points it gives" : `gives ${counted(points, "point")}`}, and the question it replaces gives ${counted(before, "point")}. They must be the same.`,
    scoresOtherwise: (title: string, must: string) =>
      `“${title}” scores another way than the question it replaces: ${must}.`,
    takesPlace: (title: string, before: string) =>
      `“${title}” takes the place of “${before}”.`,
    count: (count: number) =>
      count === 0
        ? "No question is exchanged yet."
        : `${counted(count, "question")} exchanged.`,
    none: "No question is exchanged yet. Exchange one, then save.",
    takesPassages: (count: number) =>
      `The version you save also has the corrected ${count === 1 ? "passage" : "passages"}`,
    notTaken: (title: string) =>
      `“${title}” cannot be used any more. Exchange it for another.`,
    saved: (version: number) => `Version ${String(version)} is saved.`,
  },
  assembly: {
    assemble: "Test from scratch",
    purpose:
      "Choose questions and put them in order. You can change the test later: examinations keep the version they were given.",
    revise: "Change it",
    reviseTitle: (title: string) => `Change “${title}”`,
    revisePurpose: (version: number) =>
      `You start from version ${String(version)}, which stays as it is. Examinations already made keep theirs.`,
    title: "Title of the test",
    navigation: "How a candidate moves through the test",
    navigations: {
      nonlinear: {
        label: "Freely",
        description: "To any question, in any order.",
      },
      linear: {
        label: "In order",
        description: "From each question to the next, and never back.",
      },
    },
    explanations: "When candidates read explanations",
    explanationsWhen: {
      after_test: {
        label: "After the test",
        description: "With their answers, if the examination shows it.",
      },
      after_each_item: {
        label: "After each question",
        description:
          "During the test, as they submit each answer, whatever the examination shows. A question that gives its next step after an answer needs this.",
      },
    },
    timeLimit: "Time limit",
    timeLimitDescription:
      "In minutes, as 100, or in minutes and seconds, as 42:30. Leave it empty for no limit.",
    leastTime: "Least time",
    leastTimeDescription:
      "Nobody can end the test before it. In minutes, as 30, or in minutes and seconds, as 42:30. Leave it empty for none.",
    instructions: "Instructions",
    testInstructions: "Candidates read them with every question of the test.",
    sectionInstructions:
      "Candidates read them with every question of the section.",
    answering: {
      triesAtEach: "Tries at each question",
      tries: (count: number) =>
        count === 0 ? "As many as they want" : shown(count),
      needsAnswers: "Every question needs a complete answer",
      mayComment: "Candidates may write a comment",
      others:
        "Another system gave this test further rules for answering. They stay as they are.",
    },
    /** What a closed row says that its settings hold, joined by commas. */
    said: {
      navigations: {
        nonlinear: "questions in any order",
        linear: "questions in order",
      },
      scoreScales: {
        out_of_100: "score out of 100",
        points: "score in points",
      },
      scoresOf: {
        total: "candidates see the total",
        section: "candidates see the score of each section",
        topic: "candidates see the score of each topic",
        passed: "candidates see only whether they passed",
      },
      passScore: (score: string) => `pass mark ${score}`,
      explained: "explanation after each question",
      leastTime: (time: string) => `not finished before ${time}`,
      instructed: "with instructions",
      givenAll: "every question",
      givenSome: (given: string, held: number) =>
        `${given} of ${counted(held, "question")}`,
      inThisOrder: "in this order",
      shuffled: "shuffled",
      tries: (count: number) =>
        count === 0 ? "any number of tries" : counted(count, "try", "tries"),
      complete: "complete answers needed",
      commented: "comments allowed",
      closesBefore: "no way back to the section before",
      otherRules: "other rules for answering",
      isUsual: "as usual",
    },
    scoreScale: "Score of the test",
    scoreScales: {
      out_of_100: {
        label: "Out of 100",
        description:
          "The share of the points that a candidate gets, such as 74.29 for 26 of 35.",
      },
      points: {
        label: "Points",
        description: "The points of all questions, added up.",
      },
    },
    passScoreOutOf100: "Score to pass, out of 100",
    passScore: "Points to pass",
    passScoreDescription:
      "Candidates then read whether they passed. Leave it empty for a test without a pass mark.",
    sectionPassScore: "Points to pass this section",
    sectionPassScoreDescription:
      "Who has fewer does not pass the test. Candidates who read the total read this score too, and what it asks for. Leave it empty for none of its own.",
    passLabel: "How candidates read that they passed",
    passLabelDescription:
      "It stands before Yes or No in their result. Left empty, they read “Passed” in their own language.",
    /** What a new test calls each until its author changes it. */
    proposed: { total: "Total", withoutTopic: "Other" },
    scoresShown: "Scores candidates see",
    scoresOf: {
      total: "The total",
      section: "The total and each section",
      topic: "The total and each topic",
      passed: "Only whether they passed",
    },
    noTopics: "No question here has a topic yet.",
    ofTopic: (topic: string, count: number) =>
      `${topic}: ${counted(count, "question")}`,
    ofNoTopic: (count: number) =>
      `without a topic: ${counted(count, "question")}`,
    withoutTopicLabel: "Name of the questions without a topic",
    withoutTopicDescription:
      "Candidates read it beside the topics, so that the scores add up.",
    sectionTimeLimit: "Time limit of the section",
    sectionTimeLimitDescription:
      "In minutes, as 100, or in minutes and seconds, as 42:30. Leave it empty for none of its own.",
    closesBefore: "Candidates cannot go back to the section before",
    closesBeforeDescription:
      "This section opens once the one before has ended, and that one then stays closed.",
    questions: "Questions",
    sections: "Sections of the test",
    sectionNumber: (number: number) => `Section ${String(number)}`,
    /** What a section is called while the test has no other. */
    thisTest: "the test",
    addSection: "Add a section",
    sectionTitle: "Title of the section",
    sectionTitleDescription: "Candidates see it.",
    sectionSettings: "Settings of the section",
    itemSettings: "Settings of the questions",
    testSettings: "Settings of the test",
    itemsOf: (section: string) => `Questions of ${section}`,
    /** What a question is called that the item bank has no more. */
    deletedItem: "Deleted question",
    noItems: "No question yet.",
    itemsHeld: (count: number, points: number | undefined) =>
      points === undefined
        ? counted(count, "question")
        : `${counted(count, "question")}, ${counted(points, "point")}`,
    addItems: "Add questions",
    addItemsTo: (section: string) => `Add questions to ${section}`,
    stopAdding: "Done adding",
    stopAddingTo: (section: string) => `Done adding to ${section}`,
    pickerTitle: (section: string) => `Questions for ${section}`,
    add: "Add",
    addItem: (title: string) => `Add “${title}”`,
    addShown: (count: number) => `Add all ${shown(count)} shown`,
    added: (title: string) => `“${title}” is added.`,
    addedTogether: (count: number) => `${counted(count, "question")} added.`,
    isTaken: "already added",
    closePreview: "Close the preview",
    versionOf: (title: string) => `Version of “${title}”`,
    latestVersion: "Latest version",
    version: (version: number) => `Version ${String(version)}`,
    toSection: "To another section",
    toNumber: "To a number",
    moveItem: (where: string, title: string) => `${where}: ${title}`,
    moveToSection: "Section",
    moveToNumber: "Number",
    moveHere: "Move here",
    movedToSection: (name: string, place: number, section: string) =>
      `“${name}” is now number ${String(place)} of ${section}.`,
    remove: "Remove",
    removeItem: (title: string) => `Remove “${title}”`,
    removed: (title: string) => `“${title}” is removed.`,
    shuffle: "Shuffle the questions anew for each candidate",
    select: "Present only some of them: how many",
    selectDescription:
      "Chosen at random for each candidate. Leave it empty to present all. Give easy and hard questions a section or a question set of their own, and draw from each: drawn together, chance decides who gets the easy ones.",
    removeSection: "Remove the section",
    removeSectionNamed: (section: string) => `Remove the section: ${section}`,
    summary: (sections: number, items: number) =>
      `${sections > 1 ? `${counted(sections, "section")}, ` : ""}${counted(items, "question")}.`,
    submitNew: "Create the test",
    submitRevision: (version: number) => `Save version ${String(version)}`,
    sending: "Saving.",
    saved: "The test is saved.",
    rules: {
      settings: {
        "/title": "Enter a title of 1 to 200 characters.",
        "/time_limit_seconds":
          "Enter minutes, as 100, or minutes and seconds, as 42:30, up to 24 hours, or leave it empty.",
        "/least_time_seconds":
          "Enter minutes, as 10, or minutes and seconds, as 0:25, no more than the time limit, or leave it empty.",
        "/instructions":
          "Use words, lists, tables, and complete formulas alone, or shorten the instructions.",
        "/pass_score":
          "Enter the points as a number with at most 2 decimals, and no more than the test has, or leave it empty.",
        "/score_scale":
          "Some candidates could get only questions that give no points. Choose Points, or add questions that give some.",
        "/pass_label": "Enter at most 100 characters.",
        "/scores_shown":
          "Candidates read at most 20 scores. Choose the total alone, or have fewer sections or topics.",
        "/scores_shown/without_topic_label":
          "Enter a name of 1 to 100 characters.",
        "/parts":
          "A test has at most 1,000 questions in at most 100 sections, and candidates cannot go back to the one before in at most 49 of them.",
      },
      title: "Enter a title of 1 to 200 characters.",
      timeLimit:
        "Enter minutes, as 100, or minutes and seconds, as 42:30, up to 24 hours, or leave it empty.",
      passScoreOutOf100:
        "Enter a number of at most 100, with at most 2 decimals, or leave it empty.",
      sectionPassScore:
        "Enter the points as a number with at most 2 decimals, and no more than the section has, or leave it empty.",
      instructions:
        "Use words, lists, tables, and complete formulas alone, or shorten the instructions.",
      items: "Add one question at least.",
      select:
        "Enter a whole number from 1 to the number of questions in the section, or leave it empty.",
      item: "This question is not here any more. Remove it, or take another version.",
      itemWithoutMaximum:
        "This question does not say how many points it gives at most, or is not here any more. Remove it, take another version, or choose Points in the settings of the test.",
    },
  },
};
