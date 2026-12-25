/**
 * The strings in English that only the examinations show, which load with them.
 */
import { counted, shown } from "../english.ts";

/** A blank of the sentence that makes an examination, by its name. */
export interface Blank {
  readonly blank: "test" | "takers" | "day" | "time" | "length" | "reads";
}

export const ENGLISH = {
  examinations: {
    now: "Now",
    next: "Next",
    done: "Done",
    nothingNow: "Nothing needs you now.",
    create: "New examination",
    none: "There is no examination yet.",
    noTest: "An examination needs a test. Make one first.",
    noTestYet: "There is no test yet. Ask an author to make one.",
    makeTest: "New test",
    importTest: "Import a test",
    noCandidate: "An examination needs candidates. Add them next.",
    /** What is to be known of one in the list. */
    isDraft: "Not published.",
    until: (time: string) => `Open until ${time}.`,
    startsNobody: "Nobody else can start.",
    waiting: (count: number) => `${shown(count)} waiting`,
    toMark: (count: number) => `${counted(count, "response")} to mark`,
    toRelease: (count: number) => `${counted(count, "result")} to release`,
    cohortRefused: (reason: string) =>
      `Its cohort scores could not be computed: ${reason}`,
    /** What is done with one, and with which. */
    finish: "Finish it",
    shareCodes: "Share the codes",
    openInvigilation: "Watch over it",
    mark: "Mark",
    release: "Release",
    results: "Results",
    ofExamination: (action: string, title: string) => `${action}: ${title}`,
    /** Where one stands, which is not open now. */
    stages: {
      draft: "Not published, so nobody can enter.",
      published: "Published.",
      marking: "Closed.",
      releasing: "Closed, and marked.",
      scoring: "Closed, and its cohort scores could not be computed.",
      done: "Closed.",
    },
    cohortScores: "Cohort scores",
    nobodyEntered: "Nobody takes it yet.",
    codesReady: (count: number) =>
      `${counted(count, "candidate")} can enter once it opens, each with a code.`,
    nobodyWaits: "Nobody is waiting.",
    roomStaff: "Who watches over each room",
    roomWithoutStaff: "Nobody is assigned.",
    assignStaff: "Assign someone",
    enterAlone:
      "Candidates enter with their code alone. Nobody has to let them in.",
    peopleWait: (count: number) =>
      count === 1
        ? "1 person is waiting"
        : `${shown(count)} people are waiting`,
    lookAndRelease: "Look and release",
    everything: "Everything of this examination",
    entries: "Candidates entered",
    accessCodes: "Access codes",
    settings: "Settings",
    /** The sentence that makes one, its blanks by their names. */
    sentence: [
      "Give",
      { blank: "test" },
      "to",
      { blank: "takers" },
      ",",
      { blank: "day" },
      "at",
      { blank: "time" },
      ",",
      { blank: "length" },
      ". Once released, they see",
      { blank: "reads" },
      ".",
    ] as readonly (string | Blank)[],
    whichTest: "which test",
    whom: "whom",
    whomRule: "Choose who takes it.",
    later: "Choose later",
    laterChosen: "whom I choose later",
    findTest: "Find a test by title",
    noSuchTest: "No test has this in its title.",
    noGroup: "There is no group yet. A file of candidates makes them.",
    anotherDay: "Another day",
    anotherTime: "Another time",
    anotherLength: "Minutes",
    lasting: (length: string) => `for ${length}`,
    openUntil: (time: string) => `until ${time}`,
    lastDay: "Until the end of",
    consequence: (time: string) =>
      `Candidates can start until ${time}. Whoever has started goes on until their own time is over.`,
    moreSettings: "More settings",
    submitCreate: "Create the examination",
    notEntered: (group: string) =>
      `The examination is created, but ${group} is not entered yet. Add it here.`,
    offers: "Offers",
    changePurpose: {
      published: "The test and the marking stay as they were published.",
      closed:
        "What candidates see can be changed until the first results are released.",
    },
    title: "Title",
    usualTitle: (title: string) =>
      `Candidates see it. Left empty, it is: ${title}`,
    test: "Test",
    testVersion: "Version of the test",
    attemptLimit: "How often each may take it",
    opensAt: "Opens at",
    closesAt: "Nobody starts after",
    closesAtDescription:
      "Whoever has started goes on until their own time is over.",
    endsAt: "Everyone stops at",
    endsAtDescription:
      "Whatever time they have left. Leave it empty for no such end.",
    breakMinutes: "Most minutes of breaks, for each candidate",
    breaksOfWhom: "For candidates whose access needs grant them breaks.",
    breaksUnlimited:
      "Breaks have no limit but the end of the attempt, and a candidate may leave the room's sight during one.",
    breaksLimited: (minutes: string) =>
      minutes === "0"
        ? "Nobody may take a break."
        : `The test goes on by itself after ${minutes} minutes of breaks in all, whether or not the candidate is back.`,
    breaksUnfit: (count: number, end: string) =>
      count === 1
        ? `1 candidate who may take breaks may not finish before everyone stops at ${end}.`
        : `${shown(count)} candidates who may take breaks may not finish before everyone stops at ${end}.`,
    breaksFitBy: (end: string) => `They would by ${end}.`,
    breaksWithoutEnd:
      "Their breaks have no limit, so no end is sure to be late enough.",
    breaksUnchecked:
      "Whether every break fits before the end could not be checked. Open this page again before publishing.",
    endLater: (end: string) => `Let everyone stop at ${end}`,
    endsLater: (end: string) => `Everyone stops at ${end}.`,
    admissionGroup: "Admission",
    admission: "Who lets candidates in",
    admissions: {
      invigilator: "An invigilator, who checks each",
      automatic: "Their code alone, as they enter it",
    },
    admissionFixed: (admission: string) =>
      `Who lets candidates in: ${admission}.`,
    startCodeMinutes: "Minutes after which the start code changes",
    startCodeMinutesDescription:
      "From 5 to 120. Candidates then start only with the code that a coordinator releases and the invigilator announces. Leave it empty for no start code.",
    noStartCodeFixed: "Candidates start without a start code.",
    startCodeFixed: (minutes: number) =>
      `Candidates start with the start code the invigilator announces, which changes every ${String(minutes)} minutes.`,
    deviceCheck: "Device check before Start",
    deviceChecks: {
      none: "None",
      sound: "Sound: they hear a sample sound",
      sound_and_microphone:
        "Sound and microphone: they also record their voice and hear it played back",
    },
    deviceCheckFixed: (check: string) => `Device check before Start: ${check}.`,
    questionScreen: "The question screen",
    endWaits: "End only once every question is answered",
    endWaitsDescription:
      "Until then, the test ends when the time is up. A page of instructions needs no answer.",
    endWaitsFixed:
      "The test ends only once every question is answered, or when the time is up.",
    endFreeFixed: "Candidates may end with questions not answered.",
    finalWhenChosen: "Make the first option confirmed the final answer",
    finalWhenChosenDescription:
      "In a question of one option, the candidate confirms the option they choose, and cannot change it after.",
    finalWhenChosenFixed:
      "The first option a candidate confirms is their final answer.",
    offeredSupports: "Every candidate may turn on",
    offeredSupportsDescription:
      "Besides what each candidate's own needs give them. A change reaches the attempts started after it.",
    supportsFixed: (supports: string) =>
      `Every candidate may turn on: ${supports}.`,
    noSupportsFixed: "No support is offered to every candidate.",
    warningMinutes: "Minutes left when candidates are warned",
    warningMinutesDescription:
      "The time shows itself then, also to whoever hid it.",
    warningMinutesFixed: (minutes: number) =>
      `Candidates are warned when ${String(minutes)} ${minutes === 1 ? "minute is" : "minutes are"} left.`,
    forms: "Questions each candidate is given",
    exposureLimit: "Most candidates who see one question, in per cent",
    exposureLimitDescription:
      "From 1 to 99. Where the test draws its questions, each candidate is given first those that fewer candidates have seen. Leave it empty for no limit.",
    exposureUnlimitedFixed: "Questions are drawn without a limit.",
    exposureLimitFixed: (percent: number) =>
      `A question is drawn for at most ${String(percent)}% of the candidates while others remain.`,
    linkingItems: "Questions shared on purpose",
    linkingItemsDescription:
      "The identifiers of the questions it shares with other examinations on purpose, such as to link their scores, separated by spaces. They are not counted among the questions it shares.",
    noLinkingItemsFixed: "No question is shared on purpose.",
    linkingItemsFixed: (items: string) => `Shared on purpose: ${items}.`,
    sharedItems: "Its questions that other examinations can show too",
    sharedWith: (title: string, count: number) =>
      `${title}: ${counted(count, "question")}`,
    sharedConsequences:
      "Candidates of these examinations can see the same questions.",
    sharedUnchecked:
      "Whether other examinations can show its questions could not be checked. Open this page again before publishing.",
    scheduled: "Each part opens and closes at its own time",
    scheduledDescription:
      "A candidate who starts late begins in the part open then, and a part that has closed counts as unanswered. A pause and time given move the close later. The times change until the first candidate starts.",
    partOpensAt: "Opens at",
    partClosesAt: "Closes at",
    scheduleRules: {
      testPart:
        "The test has no such part. Turn the times off and on again to take its parts.",
      opensAt: "Enter a time no earlier than the close of the part before.",
      closesAt: "Enter a time later than the opening.",
    },
    released: "Candidates see their result",
    releasedWhen: {
      by_staff: "Once you release it, after the close",
      at_completion: "As soon as they end",
    },
    publishedFixed: "This stays as it was published.",
    closedFixed: "This stays as it was at the close.",
    fixedByRelease: "Results are released, so this stays as it is.",
    solutionsShown: "Candidates see the solutions and explanations",
    solutionsWhen: {
      at_close: "From the close",
      at_completion: "As soon as their result is released",
    },
    solutionsDescription:
      "Showing them as soon as the result is released needs results that candidates see as soon as they end, one attempt each, and no rank, so that nobody takes the test again, or is ranked, after seeing them.",
    releasedByReleasers: "Only who may release results changes this.",
    releasedForPractice:
      "Only who may release results changes this. You may too once candidates are let in by their code alone, if they see no solutions or you are also an author.",
    solutionsByReleasers:
      "Only an author, or who may release results, adds the solutions, since candidates see their result as soon as they end.",
    mayCancel: "Candidates may cancel their result",
    mayCancelDescription:
      "They see it as they end, and keep or cancel it until the close. A cancelled result is never released, nor ranked.",
    cancelling: {
      offered: "Candidates may cancel their result as they end.",
      notOffered: "Candidates keep every result.",
    },
    cohortStated: (count: number) =>
      count === 0
        ? "No score is computed over all its candidates."
        : `${counted(count, "cohort score")} ${count === 1 ? "is" : "are"} computed over all its candidates once it closes.`,
    changeCohortScores: "Change the cohort scores",
    cohortLost: (count: number) =>
      `With this test, the examination loses the ${counted(count, "cohort score")} set for the test before. It takes those of this test's template, if there are any.`,
    safeExamBrowser: "Safe Exam Browser",
    inSafeExamBrowser: "Taken in Safe Exam Browser",
    safeExamBrowserWarning:
      "Candidates enter and answer in Safe Exam Browser alone. A request from another browser pauses the attempt until an invigilator lets it go on.",
    safeExamBrowserOn: "Taken in Safe Exam Browser.",
    safeExamBrowserOff: "Taken in any browser.",
    browserExamKeys: "Browser Exam Keys",
    browserExamKeysDescription:
      "One a line, for each version of Safe Exam Browser your candidates use. Save the configuration, open it in that version on a reference computer, and enter the key the browser computes for it: a key holds for this examination alone.",
    configKey: "Config Key",
    saveConfiguration: "Save the configuration",
    configurationServed:
      "Save it to compute the keys before the publication. Who only reads the examination saves it from 30 minutes before the opening, to open Safe Exam Browser with it on each computer of the room. A candidate who enters their code in another browser is given it too.",
    scoreBoard: "Score board",
    boardNeeds:
      "A score board needs results that candidates see as soon as they end.",
    boardAddress: "Address of the score board",
    boardShown: "Show the score board",
    boardWarning:
      "Anyone with the address reads the released results by entry number, without names. A row that appears soon after a known person finishes can tell whose it is.",
    commentsShown: "Candidates read the marker's comment",
    commentsDescription:
      "With their released result: the last comment of the marks that made each score. The marker is told so beside the comment. One written while this is off never comes with a result.",
    scoreReports: "Score reports",
    reportsIssued: "Issue each final result as a score report",
    reportsDescription:
      "The candidate downloads it, and anyone with its number checks it on a public page that shows their name and scores.",
    reportsOn: "Each final result is issued as a score report.",
    reportsOff: "No score report is issued.",
    boardOn: "The score board is shown.",
    boardOff: "The score board is not shown.",
    boardBeforePublication:
      "A score board is turned on before the publication, so that every candidate is told of it before they start.",
    chooseOutcome: "Choose one",
    rank: "Rank",
    notRanked: "No entry is ranked.",
    noRank:
      "No entry is ranked. Add a score to rank the entries by it, highest first.",
    rankInOrder:
      "Entries are ranked by these, highest first, each next one telling apart those equal in the ones before.",
    rankOutcome: "Score to rank by",
    addToRank: "Add to the rank",
    rankHasAll: "Every score of the test is in the rank.",
    removeRankOutcome: (outcome: string) => `Stop ranking by ${outcome}`,
    rankOutcomeRemoved: (outcome: string) => `${outcome} no longer ranks.`,
    rankShown: "Candidates see their rank, from the close",
    rankRules: {
      outcome: "The test has no such score of one number.",
      places: "Enter a whole number from 1 to 1,000,000.",
      multiple: "Enter a number from 1 to 100, with at most 2 decimals.",
      label: "Enter 1 to 200 characters.",
      eligible: "The test has no such score that is true or false.",
    },
    cut: "Entries within a cut pass to the next stage",
    cutPlaces: "Places in the next stage",
    cutMultiple: "Multiple of the places that passes",
    cutMultipleDescription:
      "Entries ranked within the places times this pass, and every entry tied at the cut with them, such as 3 or 1.5.",
    cutLabel: "Rule the cut applies",
    cutLabelDescription:
      "Candidates read it beside their rank, with the words that the cut applies the rule and is no decision of the programme's owner.",
    cutEligible: "Only results for which this score is true",
    anyResult: "Any result",
    candidatesRead: "Once released, candidates see",
    reads: {
      nothing: "nothing",
      score: "their score",
      score_and_responses: "their score and answers",
      score_responses_and_solutions: "their score, answers, and the solutions",
    },
    marking: "Marking",
    markers: "Who marks each response",
    markersDescription: "Only where a person marks, such as an essay.",
    oneMarker: "One marker",
    twoMarkers: "Two markers",
    tolerance: "How far the two marks may be apart",
    toleranceDescription:
      "Marks no further apart than this give the score. A third marker decides the others.",
    resolution: "The score the two marks give",
    chooseResolution: "Choose one",
    resolutions: {
      higher: "The higher mark",
      lower: "The lower mark",
      mean: "The mean of both",
    },
    context: "What questions read of the place",
    contextDescription: "Try the values in a preview first.",
    rules: {
      "/title": "Enter a title of 1 to 200 characters.",
      "/test": "Choose the test.",
      "/test_version": "Choose a version of the test.",
      "/opens_at": "Enter a date and a time that exist.",
      "/closes_at": "Enter a time later than the opening.",
      "/ends_at":
        "Enter a time to come, after the last start, or leave all of it empty.",
      "/attempt_limit": "Enter a whole number from 1 to 10.",
      "/safe_exam_browser":
        "Safe Exam Browser needs an invigilator who lets candidates in.",
      "/browser_exam_keys":
        "Enter 1 to 20 keys of 64 letters a to f and digits, one a line.",
      "/time_warning_minutes": "Enter a whole number from 1 to 60.",
      "/break_minutes":
        "Enter a whole number from 0 to 1,440, or leave it empty.",
      "/start_code_minutes":
        "Enter a whole number from 5 to 120, or leave it empty.",
      "/linking_items":
        "Enter 1,000 identifiers at most, each one of a question, such as q1.",
      "/candidates_read": "Choose one of these.",
      "/rank/outcomes": "Rank by 5 scores at most.",
      "/rank/shown_to_candidates":
        "Candidates who see nothing of their result do not see their rank.",
      "/results_released":
        "Some scores of this test are computed from the results of all candidates after the close, so staff release its results.",
      "/solutions_shown":
        "Solutions seen as soon as a result is released need results seen as soon as they end, each taking it once, and no rank.",
      "/candidates_may_cancel":
        "Candidates who see nothing of their result cannot cancel it.",
      "/marking/markers": "Choose one marker or two.",
      "/marking/tolerance": "Enter a number of 0 or more.",
      "/marking/resolution": "Choose the score the two marks give.",
      "/part_schedule":
        "Give times to every part of the test, in its order. Turn the times off and on again to take its parts.",
    },
    findOrAdd: "Find someone here, or someone to add",
    notEnteredYet: "Not entered yet",
    enteredCount: (count: number) => `${shown(count)} entered`,
    entryStates: {
      absent: "not here yet",
      waiting: "waiting",
      admitted: "admitted",
      completed: "finished",
      withdrawn: "withdrawn",
    },
    additionalTime: "Time of their own",
    additionalTimeFor: (name: string) => `Time of their own for ${name}`,
    additionalTimeDescription:
      "Added to the time limit of each part or section given, in place of what their access needs add there. In minutes, as 30, or in minutes and seconds, as 7:30.",
    additionalTimeFixed: "Their attempt has started with this time.",
    noAdditionalTime: "Their attempt has started without any.",
    additionalTimeOf: (title: string) => `Added to ${title}`,
    additionalTimeRule:
      "Enter minutes, as 30, or minutes and seconds, as 7:30, for each part or section, or leave it empty.",
    entryContext: "What questions read",
    entryContextOf: (name: string) => `What questions read of ${name}`,
    contextSaved: (name: string) => `Saved for ${name}.`,
    withdraw: "Withdraw",
    withdrawCandidate: (name: string) => `Withdraw ${name}`,
    withdrawn: (name: string) =>
      `${name} is withdrawn. Their code does not work now.`,
    reinstate: "Reinstate",
    reinstateCandidate: (name: string) => `Reinstate ${name}`,
    reinstated: (name: string) =>
      `${name} is back, and their code works again.`,
    finishedIsKept: "What they finished is kept.",
    remove: "Remove",
    removeCandidate: (name: string) => `Remove ${name}`,
    removed: (name: string) => `${name} is out of this examination.`,
    addCandidates: "Add candidates",
    addGroup: "Add a group",
    groupOfOtherRooms:
      "Nobody of this group is entered, since some of its candidates are in rooms you are not assigned to. Ask an administrator to enter the group.",
    entered: (count: number) =>
      count === 0
        ? "They were entered already."
        : `${counted(count, "candidate")} entered.`,
    doneAdding: "Done",
    publicationPurpose: "Publishing gives each a code.",
    publicationBeforeCandidates:
      "It can also be published first. Candidates can be added until it closes, and each then gets a code.",
    fixedByPublication: "Once published, this can no longer be changed:",
    usualOtherwise:
      "What is not named here is as usual, or can still be changed later.",
    changeSettings: "Change the settings",
    makeLike: "Make another like this",
    likeness: (title: string) =>
      `With the settings of ${title}. Its candidates, codes, and times are not copied.`,
    publish: (count: number) =>
      count === 0
        ? "Publish without candidates"
        : `Publish for ${counted(count, "candidate")}`,
    publishTitle: (title: string) => `Publish ${title}?`,
    isPublished: "Published. Each candidate has a code.",
    isPublishedForNobody: "Published. Nobody takes it yet.",
    accessCodesPurpose: (address: string) =>
      `Each candidate enters their own code at ${address}`,
    saveAccessCodes: "Download",
    accessCodesFile: "access-codes",
    print: "Print slips",
    copyLinkOf: (name: string) => `Copy the link of ${name}`,
    linkCopied: (name: string) => `The link of ${name} is copied.`,
    linkNotCopied:
      "The browser did not let the link be copied. The downloaded file holds it.",
    replaceCode: "Replace",
    replaceCodeOf: (name: string) => `Replace the code of ${name}`,
    replaceCodeTitle: (name: string) => `Replace the code of ${name}?`,
    replaceCodeConsequences:
      "The one they have stops working. Give them the new one.",
    codeReplaced: (name: string) => `${name} has a new code.`,
    entryNumbered: (number: number) => `Entry number ${String(number)}`,
    close: "Close the examination",
    closeTitle: (title: string) => `Close ${title}?`,
    closeConsequences:
      "It closes by itself when its time is over. Closing it now ends it for everyone who still writes, and it does not open again.",
    isClosed: (title: string) => `${title} is closed.`,
    delete: "Delete the examination",
    deleteTitle: (title: string) => `Delete ${title}?`,
    isDeleted: (title: string) => `${title} is deleted.`,
    isDeletedOn: (day: string) => `It will be deleted on ${day}.`,
    deleteDraftConsequences:
      "The draft is gone for good. The candidates stay registered.",
    deleteClosedConsequences:
      "It is gone for good, with every answer, mark, and result. Download the results first if you need them.",
    room: "Room",
    inRoom: (room: string) => `room ${room}`,
    roomOf: (name: string) => `Room of ${name}`,
    roomDescription:
      "Where they sit, such as Lab 2. Those assigned to a room see its candidates.",
    roomRule: "Enter a room of 1 to 100 characters, or leave it empty.",
    noRoom: "No room",
    roomSaved: (name: string) => `The room of ${name} is saved.`,
    roomOfAdded: "Room of those you add",
    slipRoom: (room: string) => `Room ${room}`,
    photoPrintedFrom: (moment: string) =>
      `The photo is printed from ${moment}.`,
    otherRoomsPrinted:
      "The slips of the other rooms are printed by their staff.",
  },
  marking: {
    title: "Marking",
    nothingToMark: "Nothing is left to mark.",
    noItems:
      "No answer is here to mark. Answers come once candidates have finished.",
    items: "Questions",
    question: (number: number) => `Question ${String(number)}`,
    questions: (first: number, last: number) =>
      `Questions ${String(first)} to ${String(last)}`,
    ofItem: (action: string, question: string) => `${action}: ${question}`,
    takes: { mark: "Mark", adjudication: "Decide" },
    left: (count: number) => `${shown(count)} left.`,
    toDecide: (count: number) => `${shown(count)} to decide between two marks.`,
    marked: (count: number) => `${shown(count)} marked.`,
    allMarked: (count: number) => `All ${shown(count)} are marked.`,
    notReserved:
      "This response is no longer with you: it is marked or returned, or another marker has taken it.",
    reservedUntil: (time: string) => `Yours until ${time}.`,
    return: "Leave it to another marker",
    returnPurpose: "If you can tell whose it is, as by the handwriting.",
    returned: "Returned without a mark.",
    saveFile: (number: string, type: string) => `Save file ${number} (${type})`,
    recording: (number: string) => `Recording ${number}`,
    marks: "Two marks too far apart",
    adjudicationPurpose: "Yours decides the score.",
    markNumber: (number: string) => `Mark ${number}`,
    yourMark: "Your mark",
    anotherMark: "Another mark",
    ranges: {
      float: {
        any: "A number.",
        atLeast: (minimum: string) => `${minimum} or more.`,
        atMost: (maximum: string) => `${maximum} or less.`,
        between: (minimum: string, maximum: string) =>
          `From ${minimum} to ${maximum}.`,
      },
      integer: {
        any: "A whole number.",
        atLeast: (minimum: string) => `A whole number, ${minimum} or more.`,
        atMost: (maximum: string) => `A whole number, ${maximum} or less.`,
        between: (minimum: string, maximum: string) =>
          `A whole number from ${minimum} to ${maximum}.`,
      },
    },
    valueRule: "Give a mark within the range.",
    typedValueRule:
      "Enter a score within the range, with at most 2 decimals, and write a thousand as 1000.",
    comment: "Comment",
    commentForStaff:
      "Why you give this mark. The candidate reads it only if they ask for their data.",
    commentForCandidate:
      "Why you give this mark. The candidate may read it with their result.",
    commentRule: "Enter 2,000 characters at most.",
    record: "Record the mark",
    recordMark: (mark: string) => `Record ${mark}`,
    recorded: (mark: string) => `${mark} is recorded.`,
    keysOn: "Type the mark, then Enter.",
    turnKeysOff: "Turn the keys off",
    turnKeysOn: "Turn the keys on",
  },
  moves: {
    title: "Move",
    candidate: "Candidate",
    heading: (name: string) => `Move ${name} to another examination`,
    purpose:
      "For a candidate who could not finish, as one taken ill. Their answers so far are kept, they leave this examination, and the other gives them a new code. This cannot be taken back.",
    to: "Examination",
    choose: "Choose the make-up examination",
    noneToMoveTo: "Create the make-up examination first.",
    reason: "Reason",
    reasonDescription: "Kept with both entries, such as: Taken ill, 09:20.",
    move: (name: string) => `Move ${name}`,
    moved: (name: string) => `${name} is moved.`,
    toAnother: "Move to another examination",
    insteadOfEnding:
      "A candidate who cannot go on for another cause, as one taken ill:",
    moveInstead: "move them to a make-up examination instead",
    rules: {
      "/examination":
        "Choose an examination that is not closed and has no entry of this candidate.",
      "/reason": "Enter a reason of 1 to 500 characters.",
    },
  },
  withdrawals: {
    since: (time: string) => `Withdrawn since ${time}, by`,
    byMove: "Withdrawn by a move to another examination.",
    withdrawal: {
      title: "Withdraw the candidate",
      heading: (name: string) => `Withdraw ${name}`,
      follows: [
        "Their code no longer shows their result. It says that they were withdrawn, and to ask whoever gave it why.",
        "Their score report, if there is one, says to whoever checks it that it is withdrawn.",
        "They lose their rank, and those behind them move up.",
        "Cohort scores stay as they are until you have them computed again.",
        "You can take it back.",
      ],
      done: (name: string) => `${name} is withdrawn.`,
    },
    reinstatement: {
      title: "Reinstate the candidate",
      heading: (name: string) => `Reinstate ${name}`,
      follows: [
        "If their result is released, their code shows it again.",
        "A score report is issued under a new number. The old one stays withdrawn.",
        "They are ranked again, and those behind them move down.",
        "Cohort scores stay as they are until you have them computed again. If theirs is missing, all are computed now.",
      ],
      done: (name: string) => `${name} is back, with the result they had.`,
    },
    reason: "Reason",
    reasonDescription:
      "Staff read it with this result and in the report of the examination. The candidate reads it only if they ask for their data.",
    rules: { "/reason": "Enter a reason of 1 to 500 characters." },
  },
  report: {
    title: "Report",
    examination: "Examination",
    heading: (title: string) => `Report of ${title}`,
    print: "Print",
    attendance: "Attendance",
    numberColumn: "No.",
    number: (number: number) => `No. ${String(number)}`,
    name: "Name",
    room: "Room",
    state: "State",
    started: "Started",
    completed: "Finished",
    states: {
      absent: "Absent",
      waiting: "Waiting",
      admitted: "Admitted",
      completed: "Finished",
      withdrawn: "Withdrawn",
    },
    movedTo: (title: string) => `Moved to ${title}`,
    happenings: "What happened",
    nothingHappened: "Nothing was recorded.",
    happened: (kind: string, who: string, what: string) =>
      ({
        "start_code.released": "The start code was released.",
        "attempt.suspended": `${who} was paused.`,
        "attempt.resumed": `${who} went on.`,
        "attempt.time_granted": `${who} was given ${what}.`,
        "attempt.terminated": `The examination of ${who} was ended, for misconduct.`,
        "incident.recorded": `${who}: ${what}`,
        "entry.moved": `${who} was moved to ${what}`,
        "entry.withdrawn": `${who} was withdrawn${what === "" ? "." : `: ${what}`}`,
        "entry.reinstated": `${who} was reinstated${what === "" ? "." : `: ${what}`}`,
        "break.taken": `${who} took a break.`,
      })[kind] ?? kind,
    breakEnd: {
      byCandidate: (time: string) => `They came back at ${time}.`,
      byItself: (time: string) => `It ended by itself at ${time}.`,
      byStaff: (time: string) => `It was ended at ${time} by`,
    },
    signatures: "Signatures",
    unsigned: "Nobody has signed yet.",
    notClosed:
      "The report is written once the examination is closed. Close it on its page.",
    signed: (name: string, time: string) => `${name}, ${time}.`,
    holds: "Holds what was signed.",
    changedSince: "The report has changed since.",
    sign: "Sign the report",
    isSigned: "You have signed the report.",
  },
  quitPassword: {
    title: "Quit password",
    description:
      "Safe Exam Browser asks for its quit password to close before the last page, and when it opens locked after it was broken off. It is the same for every candidate, so type it on their computer yourself. The audit trail names who reads it.",
    show: "Show the quit password",
    hide: "Hide the quit password",
  },
  invigilation: {
    title: "Invigilation",
    startCode: {
      title: "Start code",
      byCoordinator:
        "The coordinator releases the start code. It shows here then, for you to announce.",
      toRelease:
        "Release it from 30 minutes before the opening. It shows here then, for the invigilators to announce.",
      release: "Release the start code",
      changesAt: (time: string) => `Announce it. It changes at ${time}.`,
    },
    /** How many need the invigilator: what is highlighted, and the rest. */
    needYou: (count: number): readonly [string, string] =>
      count === 1
        ? ["1 person", "needs you"]
        : [`${shown(count)} people`, "need you"],
    lookAtEach: "Look at each of these",
    waitingToStart: "Waiting to start",
    allIsWell: "All is well",
    allFinished: "Everyone has finished",
    mayClose: "The examination can be closed.",
    allPaused: (count: number) => `All ${shown(count)} are paused`,
    writingCount: (count: number, all: number) =>
      `${shown(count)} of ${shown(all)} are writing.`,
    longest: (time: string) => `The last has ${time} left.`,
    notOpen: {
      draft: "It is not published, so nobody can come.",
      closed: "It is over.",
    },
    came: (name: string, reference: string) =>
      `${name}, ${reference}, needs you.`,
    waits: (time: string) => `waiting ${time}`,
    justCame: "just came",
    onBreak: "On a break",
    onBreakFor: (time: string) => `on a break for ${time}`,
    breaksLeft: (time: string) => `${time} of breaks left.`,
    endBreak: "End the break",
    isPaused: "paused",
    isPausedOutsideSafeExamBrowser:
      "paused: a request came from outside Safe Exam Browser",
    isMoving: "Now on another computer. Their answers move along.",
    admit: "Admit",
    refuse: "Refuse",
    resume: "Resume",
    forCandidate: (action: string, name: string, reference: string) =>
      `${action} ${name}, ${reference}`,
    served: { admitted: "Admitted", refused: "Refused", resumed: "Resumed" },
    admitEveryone: (count: number) => `Admit all ${shown(count)}`,
    admittedCount: (count: number) => `${shown(count)} admitted.`,
    isBehind:
      "This page gets no answer, so what stands here may have changed. It keeps trying by itself.",
    everyone: "Everyone",
    filters: {
      writing: (count: number) => `Writing ${shown(count)}`,
      onBreak: (count: number) => `On a break ${shown(count)}`,
      notStarted: (count: number) => `Not started ${shown(count)}`,
      absent: (count: number) => `Not here yet ${shown(count)}`,
      completed: (count: number) => `Finished ${shown(count)}`,
    },
    standings: {
      absent: "Not here yet",
      waiting: "Waiting",
      notStarted: "Admitted, not started",
      admitted: "Writing",
      completed: "Finished",
      withdrawn: "Withdrawn",
    },
    writes: "Writing",
    answered: (answered: number, seen: number) =>
      seen === 0
        ? "no question seen yet"
        : `${shown(answered)} answered of ${shown(seen)} seen`,
    noLimit: "No time limit.",
    hasLeft: (time: string) => `${time} left.`,
    wholeRoom: "Whole room",
    pauseEveryone: (count: number) => `Pause all ${shown(count)}`,
    resumeEveryone: (count: number) =>
      `Resume all ${shown(count)} who are paused`,
    pausedCount: (count: number) =>
      `${shown(count)} paused. Their time stands still.`,
    resumedCount: (count: number) => `${shown(count)} go on.`,
    timeForEveryone: "More time for everyone",
    gaveEveryone: (minutes: string, count: number) =>
      `${minutes} minutes more for ${shown(count)}.`,
    notDone: "It was not done for these:",
    pause: "Pause",
    end: "End their examination",
    endTitle: (name: string) => `End the examination of ${name}?`,
    endConsequences:
      "Ending is the measure for misconduct: their answers so far are kept, and they get no score report and no rank.",
    moreTime: "More time",
    moreTimeFor: (name: string) => `More time for ${name}`,
    giveMinutes: (minutes: string) => `Give ${minutes}`,
    otherMinutes: "Other minutes",
    give: "Give",
    timeRules: { "/seconds": "Enter whole minutes, from 1 to 1,440." },
    unit: "Added to",
    wholeTest: "The whole test",
    admittedOne: (name: string) => `${name} is admitted.`,
    refusedOne: (name: string) =>
      `${name} is refused, and can enter the code again.`,
    pausedOne: (name: string) => `${name} is paused. Their time stands still.`,
    resumedOne: (name: string) => `${name} goes on.`,
    gaveOne: (time: string, name: string) => `${time} more for ${name}.`,
    endedOne: (name: string) => `The examination of ${name} is ended.`,
    photo: "Candidate's photo",
    noPhoto: "No photo held",
    room: "Room",
    everyRoom: "Every room",
  },
  incidents: {
    title: "What was written down",
    recordHeading: "Write down what happened",
    purpose: "It is kept, and cannot be changed. Write another to correct it.",
    text: "What happened",
    more: "If it was not just now",
    occurredAt: "When",
    occurredAtDescription: "Leave it empty if it is now.",
    rules: {
      "/text": "Write what happened, in 1 to 2,000 characters.",
      "/occurred_at":
        "Enter a date and a time that are past, or leave all of it empty.",
    },
    record: "Write it down",
    recorded: "Written down.",
    entryRecord: "Everything that happened",
    nothing: "Nothing happened yet.",
    types: {
      "entry.waiting": "Entered the code",
      "entry.admitted": "Admitted",
      "entry.refused": "Refused",
      "entry.moved": "Moved to another examination",
      "entry.withdrawn": "Withdrawn",
      "entry.reinstated": "Reinstated",
      "incident.recorded": "Written down",
      item_viewed: "Saw a question",
      response_saved: "Answer saved",
      item_submitted: "Submitted a question",
      navigated: "Went to a question",
      suspended: "Paused",
      resumed: "Went on",
      time_granted: "Given more time",
      time_limit_elapsed: "Time was over",
      adaptive_stage_received: "Received the next questions",
      cat_engine_failure: "The CAT engine failed",
      terminated: "Ended by an invigilator",
      delivery_ended: "The examination ended",
      attempt_completed: "Finished",
    },
    breaks: { suspended: "Took a break", resumed: "The break ended" },
    severityOf: (severity: string) => `How grave it is: ${severity}`,
    minutesGiven: (minutes: string) => `${minutes} minutes`,
  },
  results: {
    title: "Results",
    noResults: "Nobody has written anything yet.",
    readyCount: (count: number) => `${counted(count, "result")} to release.`,
    notFinalCount: (count: number) =>
      `${shown(count)} not final: still writing, or waiting for a mark or a score.`,
    releasedCount: (count: number) => `${shown(count)} released.`,
    releasedOnceClosed: "They can be released once the examination is closed.",
    statuses: {
      in_progress: "Still writing",
      awaiting_marking: "Waits for a mark",
      awaiting_cohort_scores: "Waits for the cohort scores",
      awaiting_outcome: "Waits for a score of the test",
      final: "Final",
      cancelled: "Cancelled by the candidate",
    },
    attemptNumber: (number: number) => `attempt ${String(number)}`,
    rankOf: (rank: number, ranked: number) =>
      `rank ${shown(rank)} of ${shown(ranked)}`,
    cutOf: (within: boolean, count: number) =>
      `${within ? "within" : "outside"} the cut, which holds ${counted(count, "entry", "entries")}`,
    score: (score: string) => `Score: ${score}`,
    scoreOf: (score: string, maximum: string) => `${score} of ${maximum}`,
    isReleased: "released",
    isCutShort: "cut short by a failure",
    isTerminated: "ended for misconduct",
    isNotRescored: "keeps an old score",
    cutShort: (sections: string) =>
      `The CAT engine failed during ${sections}, which ended early. The score counts only the questions given until then.`,
    reportIssued: (number: string, issued: string) =>
      `Score report ${number}, issued ${issued}`,
    reportWithdrawn: (number: string, issued: string, withdrawn: string) =>
      `Score report ${number}, issued ${issued}, withdrawn ${withdrawn}`,
    release: (count: number) => `Release ${counted(count, "result")}`,
    releaseTitle: (count: number, title: string) =>
      `Release ${counted(count, "result")} of ${title}?`,
    releaseConsequences: (others: number) =>
      others === 0
        ? "The candidates see them at once. They cannot be taken back."
        : `The candidates see them at once. They cannot be taken back. ${shown(others)} will not be released.`,
    releasedNow: (count: number) => `${counted(count, "result")} released.`,
    releaseSome: "Release only some",
    releaseAll: "Release all of them",
    chooseWhom: "Choose whose results to release.",
    choose: (name: string) => `Choose ${name}`,
    export: "Download as CSV",
    exportDocuments: (count: number) =>
      `Download ${counted(count, "result")} as QTI`,
    documentsPurpose:
      "For another system. They hold each candidate's answers, and no name.",
    documentsPurposeWithoutAnswers:
      "For another system. They hold each candidate's scores, and no name.",
    exportFile: "results",
    completed: (time: string) => `Finished: ${time}.`,
    releasedAt: (time: string) => `Released: ${time}.`,
    notReleased: "Not released.",
    candidateReads: "What the candidate reads",
    scores: "Scores",
    otherScores: "Scores the candidate does not read",
    awaited: "Waits for a score",
    rank: "Rank",
    yes: "Yes",
    no: "No",
    outcomes: "Variables",
    history: "How this result came about",
    markedAs: (mark: string, question: string) =>
      question === "" ? `Marked ${mark}` : `${question} marked ${mark}`,
    correctedTo: (score: string, question: string) =>
      question === ""
        ? `Score corrected to ${score}`
        : `${question} corrected to ${score}`,
    wasReleased: "Released",
    whileWriting: "What happened while they wrote",
    revisions: {
      completion: "Finished",
      cohort_scores: "Cohort scores computed",
      rescored: "The examination was rescored",
    },
    scoreGiven: (name: string, before?: string, after?: string) =>
      after === undefined
        ? `${name} left out`
        : before === undefined
          ? `${name} entered: ${after}`
          : `${name} changed from ${before} to ${after}`,
    scoreBecame: (name: string, before?: string, after?: string) =>
      after === undefined
        ? `${name}: no value any more`
        : before === undefined
          ? `${name}: ${after}`
          : `${name}: from ${before} to ${after}`,
    total: "Total",
    withTest: (title: string, version: number) =>
      `With the test ${title}, version ${String(version)}`,
    items: "Questions",
    noItems: "They opened no question.",
    rightCount: (right: number, count: number) =>
      `${shown(right)} of ${shown(count)} right.`,
    neverOpenedCount: (count: number, points: number) =>
      `${count === 1 ? "1 was" : `${shown(count)} were`} never opened${points === 0 ? "" : `, worth ${counted(points, "point")}`}.`,
    answersAfterClose:
      "The questions and their answers can be read once the examination is closed.",
    answered: (isRight: boolean, given?: string, right?: string) =>
      given === undefined || right === undefined
        ? isRight
          ? "Right."
          : "Not right."
        : isRight
          ? `Answered ${given}, right.`
          : `${given === "" ? "Not answered" : `Answered ${given}`}. ${right} is right.`,
    neverOpened: "Never opened.",
    points: (points: number) => counted(points, "point"),
    rightAnswer: "The right answer",
    inItemBank: (version: number) =>
      `This question in the item bank, version ${String(version)}`,
    trace: "How it was scored",
    key: "Identifier in the test",
    duration: "Time spent",
    responses: "Answer",
    comment: "What the candidate noted",
    noValue: "None",
    saveFile: (name: string) => `Save ${name}`,
    marks: "Marks",
    marksOf: (question: string) => `Marks of ${question}`,
    noMarks: "Nobody has marked this yet.",
    marker: "Marker",
    mark: "Mark",
    markComment: "Comment",
    markedAt: "When",
    corrections: "Corrections",
    correctionsOf: (question: string) => `Corrections of ${question}`,
    correctedBy: "Who",
    correctedOutcome: "Which score",
    correctedValue: "New score",
    correctedAt: "When",
    reason: "Why",
    correct: "Correct the score",
    corrected: "The score is corrected.",
    correctionOf: (question: string) => `Correct the score of ${question}`,
    correctionExplanation:
      "The new score takes the place of the one the marks gave, which stay. If the result is released, the candidate sees it at once.",
    correctionReasonDescription:
      "Such as an appeal that was upheld. The candidate reads it only if they ask for their data.",
    correctionRules: {
      "/outcome": "Choose a score that markers give.",
      "/value":
        "Enter another score than the one now, within its range, with at most 2 decimals, and write a thousand as 1000.",
      "/reason": "Enter a reason of 1 to 2,000 characters.",
    },
    engine: {
      heading: "Score that did not arrive",
      awaited: (names: string) =>
        `The result waits for ${names}. It is not final until each has a value, or is left out.`,
      rule: (isWhole: boolean, minimum?: string, maximum?: string) =>
        `Enter ${isWhole ? "a whole number" : "a number"}${
          minimum === undefined
            ? maximum === undefined
              ? ""
              : ` of at most ${maximum}`
            : maximum === undefined
              ? ` of at least ${minimum}`
              : ` from ${minimum} to ${maximum}`
        }.`,
      give: "Give this score",
      giveOf: (name: string) => `Give this score, ${name}`,
      leaveOut: "Go without it",
      leaveOutOf: (name: string) => `Go without it, ${name}`,
      isGiven: (name: string) => `${name} has its score.`,
      isLeftOut: (name: string) => `The result goes without ${name}.`,
      change: "Change",
      changeOf: (name: string) => `Change ${name}`,
      changeConsequence:
        "The new score takes the place of the one now. If the result is released, the candidate sees it at once.",
    },
    rescore: "Rescore with a corrected question",
    cohort: {
      explanation:
        "A cohort score is computed over every candidate's attempt once the examination is closed and every response is marked, and written to a test outcome. Results wait for it before they can be released.",
      scores: "Scores",
      none: "This examination states no cohort score.",
      standardised: "Standardised",
      irt_2pl: "Ability, two-parameter logistic model",
      methodLabel: "How it is computed",
      target: "Written to the test outcome",
      source: "Standardises the test outcome",
      discrimination:
        "Discrimination of each question, from the question's outcome",
      difficulty: "Difficulty of each question, from the question's outcome",
      itemsOf: "Only the test part or section",
      itemsOfDescription: "Leave it empty for the whole test.",
      mean: "Mean of the scale",
      deviation: "Standard deviation of the scale",
      scoreNumber: (number: number) => `Score ${String(number)}`,
      add: "Add a cohort score",
      remove: (number: number) => `Remove score ${String(number)}`,
      save: "Save the cohort scores",
      lastComputation: "Last computation",
      computing: "Being computed.",
      notYet:
        "Not computed yet. They are computed once the examination is closed and every response is marked.",
      written: (time: string) => `Written to every result at ${time}.`,
      refusedAt: (time: string, reason: string) =>
        `At ${time} nothing was written: ${reason}`,
      refusals: {
        no_completed_attempts: "nobody completed an attempt.",
        item_parameters_missing:
          "a question lacks the value of its discrimination or its difficulty.",
        source_missing: "an attempt has no value of the outcome standardised.",
        score_out_of_range: "one lies beyond the maximum its outcome declares.",
      },
      withoutWithdrawn:
        "Withdrawn candidates are left out from the next computation on.",
      computeAgain: "Compute them again",
      asked: "They are being computed again.",
      awaitingMarks: (count: number) =>
        count === 1
          ? "1 attempt still waits for a mark. Mark it first."
          : `${shown(count)} attempts still wait for a mark. Mark them first.`,
      rules: {
        target:
          "Enter a test outcome the test declares scored outside it by a machine, as a float.",
        source: "Enter a numeric test outcome of the test.",
        discrimination:
          "Enter the outcome of each question that holds its discrimination.",
        difficulty:
          "Enter the outcome of each question that holds its difficulty.",
        itemsOf: "Enter a test part or section of the test, or leave it empty.",
        mean: "Enter a number with at most 2 decimals, and write a thousand as 1000.",
        deviation:
          "Enter a number greater than 0 with at most 2 decimals, and write a thousand as 1000.",
        scores:
          "Every test outcome the test declares scored outside it needs a cohort score.",
      },
    },
    rescoringProgress: (rescored: number, attempts: number, skipped: number) =>
      `Rescoring: ${shown(rescored)} of ${shown(attempts)} done.${skipped === 0 ? "" : ` ${shown(skipped)} stay as they were.`}`,
    notRescoredCount: (count: number) =>
      `The rescoring left an old score in ${counted(count, "result")}.`,
    showNotRescored: "Show only these",
    showEveryResult: "Show every result",
    notRescored: {
      tried_more_than_once: (version: number) =>
        `This score is the one from before the rescoring with version ${String(version)}. The candidate tried the question more than once, and only the last answer is kept.`,
      shown_otherwise: (version: number) =>
        `This score is the one from before the rescoring with version ${String(version)}. That version would have shown the candidate other numbers or text than those they answered.`,
      score_out_of_range: (version: number) =>
        `This score is the one from before the rescoring with version ${String(version)}. That version does not allow the points the marker gave.`,
    },
    notRescoredRemedies: {
      tried_more_than_once:
        "If the score is wrong, rescore with a version that gives no hints between tries. It scores every candidate by their last answer.",
      shown_otherwise:
        "If the score is wrong, rescore with a version that shows the same numbers and text, and corrects only how the answer is scored.",
      score_out_of_range:
        "If the mark is right, rescore with a version that allows as many points. If it is wrong, correct it, and then rescore with a further version.",
    },
    rescoreAgain: (question: string) =>
      `Rescore ${question} with another version`,
    replacements: "Rescored with",
    rescoreExplanation:
      "When a right answer was wrong: correct the question, and choose it here. Every answer to it is scored again, and released results change with it. Marks stay.",
    chooseItem: "Which question is corrected?",
    rescoredItem: (title: string) => `Question: ${title}`,
    rescoredVersion: "Version to score with",
    rescoringRules: {
      "/item": "The test of this examination does not have this question.",
      "/version":
        "Choose a version that asks for the same answers and marks as the one the test has.",
    },
    startRescoring: "Rescore",
    otherItem: "Choose another question",
  },
};
