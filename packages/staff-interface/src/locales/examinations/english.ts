/**
 * The strings in English that only the examinations show, which load with them.
 */
import { counted, shown } from "../english.ts";

/** A blank of the sentence that makes an examination, by its name. */
export interface Blank {
  readonly blank: "test" | "takers" | "day" | "time" | "length" | "reads";
}

/** Between which numbers a score may be, or nothing. */
function bounds(minimum?: string, maximum?: string): string {
  if (minimum === undefined) {
    return maximum === undefined ? "" : ` of at most ${maximum}`;
  }
  return maximum === undefined
    ? ` of at least ${minimum}`
    : ` from ${minimum} to ${maximum}`;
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
    unscannedFiles:
      "Files from candidates are not checked for viruses. Your computer's own protection has to do it.",
    refresh: "Refresh",
    findPerson: "Find by name or number",
    nobody: "Nobody is here.",
    nobodyFound: "Nobody here has this name or number.",
    makeTest: "New test",
    importTest: "Import a test",
    noCandidate: "An examination needs candidates. Add them next.",
    /** What is to be known of one in the list. */
    isDraft: "Not published.",
    openUntil: (time: string) => `Open until ${time}.`,
    neverOpened: "It never opened.",
    startsNobody:
      "Nobody else can start. It closes once nobody is taking it any more.",
    waiting: (count: number) => `${shown(count)} waiting`,
    toMark: (count: number) => `${counted(count, "response")} to mark`,
    toRelease: (count: number) => `${counted(count, "result")} to release`,
    awaitScore: (count: number) =>
      `${counted(count, "result")} ${count === 1 ? "waits" : "wait"} for a mark or a score`,
    keysInDoubt: (count: number) =>
      count === 1
        ? "The key of 1 question may be wrong"
        : `The keys of ${counted(count, "question")} may be wrong`,
    cohortRefused: (reason: string) =>
      `Its cohort scores could not be computed: ${reason}`,
    /** What one in the list needs next, which `ofExamination` tells apart. */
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
      releasing: "Closed.",
      checking: "Closed.",
      awaiting: "Closed.",
      scoring: "Closed, and its cohort scores could not be computed.",
      done: "Closed.",
    },
    cohortScores: "Cohort scores",
    nobodyEntered: "Nobody takes it yet.",
    nobodyInRoom: "No candidate is in a room of yours yet.",
    codesReady: (count: number) =>
      `${counted(count, "candidate")} can enter once it opens, each with a code.`,
    codesUnused: (count: number) =>
      `${counted(count, "candidate")} can enter, each with a code. Nobody has yet.`,
    nobodyWaits: "Nobody is waiting to be admitted.",
    enterAlone:
      "Candidates enter with their code alone. Nobody has to let them in.",
    /** Once nobody can start it; `isEndless` where no time ends it for them. */
    stillTaking: (count: number, isEndless: boolean) =>
      `${counted(count, "candidate")} ${count === 1 ? "is" : "are"} still taking it${isEndless ? ", without a time limit" : ""}.`,
    peopleWait: (count: number) =>
      count === 1
        ? "1 person is waiting"
        : `${shown(count)} people are waiting`,
    lookAndRelease: "Look and release",
    checkKeys: "Check the keys",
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
    /** Who made a test, where that is known, and when. */
    testMade: (name: string | undefined, time: string) =>
      `made${name === undefined ? "" : ` by ${name}`}, ${time}`,
    noGroup: "There is no group yet. A file of candidates makes them.",
    enterGroups: "Enter a list of candidates",
    findGroup: "Find a group by name",
    noSuchGroup: "No group has this in its name.",
    allGroups: (count: number) => `Choose all ${shown(count)} groups`,
    groupCount: (count: number) => `${shown(count)} groups`,
    anotherDay: "Another day",
    anotherTime: "Another time",
    anotherLength: "Minutes",
    anotherLengthRule: (most: number) =>
      `Enter a whole number from 1 to ${shown(most)}.`,
    lasting: (length: string) => `for ${length}`,
    until: (time: string) => `until ${time}`,
    lastDay: "Until the end of",
    lastDayRule: "Enter a date that exists, and not before the opening.",
    /** Followed by one of the next, on whoever has started by then. */
    startsUntil: (time: string) => `Candidates can start until ${time}.`,
    goesOn: "Whoever has started goes on until their own time is over.",
    everyoneStops: (end: string) => `Everyone stops ${end}, finished or not.`,
    endless:
      "This test has no time limit as a whole: unless everyone stops at one time, the examination stays open until the last candidate has finished.",
    stopEveryone: (end: string) => `Let everyone stop ${end}`,
    hoursPassed:
      "This time has passed, so nobody could start. Choose a later one.",
    moreSettings: "More settings",
    submitCreate: "Create the examination",
    notEntered: (groups: string) =>
      `The examination is created, but still without ${groups}. Add the candidates here.`,
    notEnteredOfOtherRooms: (groups: string) =>
      `The examination is created, but still without ${groups}, since some of the candidates are in rooms you are not assigned to. Ask an administrator to enter them.`,
    offers: "Offers",
    changePurpose:
      "Which scores and answers candidates see, and the rank, can be changed until the first results are released.",
    title: "Title",
    usualTitle: (title: string) =>
      `Candidates see it. Left empty, it is: ${title}`,
    test: "Test",
    testVersion: "Version of the test",
    attemptLimit: "How often each may take it",
    opensAt: "Opens at",
    closesAt: "Nobody starts after",
    closesAtDescription: (isUntimed: boolean) =>
      `Whoever has started goes on until ${isUntimed ? "they finish" : "their own time is over"}, or until everyone stops.`,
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
        : `The test goes on by itself after ${minutes} ${minutes === "1" ? "minute" : "minutes"} of breaks in all, whether or not the candidate is back.`,
    mayBeCutShort: (count: number, end: string) =>
      count === 1
        ? `1 candidate with more time or breaks may not finish before everyone stops ${end}.`
        : `${shown(count)} candidates with more time or breaks may not finish before everyone stops ${end}.`,
    wouldFinishBy: (end: string) => `They would if everyone stopped ${end}.`,
    noEndSurelyDoes:
      "Their time or their breaks have no limit, so no end is sure to be late enough.",
    cutShortUnchecked:
      "Whether more time and breaks fit before the end could not be checked. Open this page again to check it.",
    endLater: (end: string) => `Let everyone stop ${end}`,
    wasAway: (window: string) => `Provatia could not be reached: ${window}.`,
    timeStoodStill: "The time of everyone who was writing stood still.",
    isScoredOutOf100: "The test has a new version, scored out of 100.",
    admissionGroup: "Admission",
    admission: "Who lets candidates in",
    admissions: {
      invigilator: "An invigilator, who checks each",
      automatic: "Their code alone, as they enter it",
    },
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
    questionScreen: "The question screen",
    endWaits: "End only once every question is answered",
    endWaitsDescription:
      "Until then, it ends at a time limit or when everyone stops, where there is one. A page of instructions needs no answer.",
    endWaitsFixed:
      "Candidates can end the test only once every question is answered. Until then, it ends at a time limit or when everyone stops, where there is one.",
    endFreeFixed: "Candidates may end with questions not answered.",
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
    sharedItems: "Its questions that other examinations can show too",
    sharedWith: (title: string, count: number) =>
      `${title}: ${counted(count, "question")}`,
    sameTestAs: (title: string) => `The same test as ${title}`,
    sharedConsequences:
      "Candidates of these examinations can see the same questions.",
    annulledConsequences:
      "A question annulled there is faulty. Correct or exchange it before you publish.",
    annulledThere: (count: number) =>
      `${counted(count, "question")} annulled there`,
    correctedSince:
      "Corrected since, while this test still has the version before",
    correctedCount: {
      item: (count: number) => counted(count, "question"),
      stimulus: (count: number) => counted(count, "passage"),
      section: (count: number) => counted(count, "question set"),
    },
    useCorrected: "Use the correction",
    putBackSince: "Put back to an earlier version since",
    isVersionAgain: (latest: number, earlier: number) =>
      `version ${String(latest)} is version ${String(earlier)} again`,
    isInTest: (version: number) =>
      `and version ${String(version)} of the test has it`,
    passagesComeAlong:
      "A new version of the test always takes the passage as it is now.",
    usePutBack: (count: number): string =>
      count === 1
        ? "Use the earlier version again"
        : "Use the earlier versions again",
    givesOtherPoints:
      "Not taken, since the corrected version gives other points",
    givePointsBefore:
      "Give it the points it had before, then press the button again.",
    pointsNotCompared:
      "Taken without comparing the points, since one of the two versions does not say all of how it scores",
    comparePoints: "Check that they score alike.",
    authorCorrects:
      "Someone with the role Author can put the correction into the test.",
    publishUncorrected: "Publish without the correction",
    earlierVersion: (version: number, latest: number) =>
      `This examination has version ${String(version)} of the test. The latest is version ${String(latest)}.`,
    useTestVersion: (version: number) =>
      `Use version ${String(version)} of the test`,
    hasVersion: (version: number) =>
      `The examination has version ${String(version)} of the test.`,
    hasLatest: (version: number) =>
      `The examination has version ${String(version)} of the test, with the latest version of each question for which none was chosen.`,
    sharedLatest: (named: number) =>
      `Only ${String(named)} are named: those with a question annulled, then those that open last.`,
    sharedUnchecked:
      "Whether anything it holds was corrected since, or can appear in other examinations, could not be checked. Open this page again before publishing.",
    scheduled: "Each part opens and closes at its own time",
    scheduledDescription:
      "A candidate who starts late begins in the part open then, and a part that has closed counts as unanswered. A pause and time given move the close later. The times change until the first candidate starts.",
    partOpensAt: "Opens at",
    partClosesAt: "Closes at",
    /** Beside a time of the examination that leaves out one of `room`. */
    roomOutside: (room: string) =>
      `The room ${room} has times outside these. Change them first, on its page.`,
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
    fixedSince: {
      published: "What stays as it was published",
      closed: "What stays as it was at the close",
    },
    fixedByRelease: "Results are released, so this stays as it is.",
    solutionsShown: "Candidates see the solutions and explanations",
    solutionsWhen: {
      at_close: "From the close",
      at_completion: "With their result",
    },
    solutionsTold: "Whoever has finished can tell others the answers.",
    /** In the words of `reads`. */
    noSolutions:
      "This test does not allow its solutions to be shown, so candidates see their score and answers without them.",
    toShowSolutions:
      "To show them, set “show-solution” to true in the program the test came from, then import it and choose it again.",
    releasedByReleasers: "Only who may release results changes this.",
    releasedForPractice:
      "Only who may release results changes this. You may too once candidates are let in by their code alone, if they see no solutions or you are also an author.",
    solutionsByReleasers:
      "Only an author, or who may release results, adds the solutions, since candidates see their result as soon as they end.",
    mayCancel: "Candidates may cancel their result",
    mayCancelDescription:
      "They see it as they end, and keep or cancel it until the close. A cancelled result is neither released nor ranked. They may keep it after all if a rescoring changes it.",
    cancelling: {
      offered: "Candidates may cancel their result as they end.",
      notOffered: "Candidates keep every result.",
    },
    cohortStated: (count: number) =>
      count === 0
        ? "No score is computed over all its candidates."
        : `${counted(count, "cohort score")} ${count === 1 ? "is" : "are"} computed over all its candidates once it closes.`,
    standardisedCompare:
      "Standardised scores compare the candidates of this examination alone. Sessions to be compared belong in one examination, each in a room with hours of its own.",
    comparedElsewhere:
      "Standardised scores there compare them with the candidates of that examination alone. A room of this examination with later hours keeps their scores comparable with those here.",
    changeCohortScores: "Change the cohort scores",
    cohortLost: (count: number) =>
      `With this test, the examination loses the ${counted(count, "cohort score")} set for the test before. It takes those of this test's template, if there are any.`,
    contextLost:
      "What another system stated for the test before is left out too.",
    safeExamBrowser: "Safe Exam Browser",
    inSafeExamBrowser: "Taken in Safe Exam Browser",
    safeExamBrowserWarning:
      "Candidates enter and answer in Safe Exam Browser alone. A request from another browser pauses the attempt until an invigilator lets it go on.",
    safeExamBrowserOn: "Taken in Safe Exam Browser.",
    safeExamBrowserOff: "Taken in any browser.",
    browserExamKeys: "Browser Exam Keys",
    browserExamKeysDescription:
      "One a line, for each version of Safe Exam Browser your candidates use. Save the configuration, open it in that version on a reference computer, and enter the key the browser computes for it. A key holds for this examination alone, and is computed again after a change of its test or its device check.",
    browserExamKeysLater:
      "It needs Browser Exam Keys before it is published. Once this is saved, the settings offer the configuration that the browser computes them from.",
    /** Of an examination that is published. */
    browserExamKeyTakenOut:
      "Once saved, whoever writes in the version of Safe Exam Browser whose key you took out is paused. They go on only in a version whose key is listed, once an invigilator resumes them.",
    browserExamKeyOutdated: (place: number) =>
      `Key ${shown(place)} was computed from an earlier configuration. Enter the one that the browser computes for the configuration saved last.`,
    configKey: "Config Key",
    saveConfiguration: "Save the configuration",
    configurationRule:
      "The configuration can be saved from 30 minutes before the opening until the examination closes, once it is published.",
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
      "With their released result: the comment of each mark that their score comes from. Of two marks, that is the higher one, or both where they are equal or their mean counts. The marker is told so beside the comment. One written while this is off never comes with a result.",
    scoreReports: "Score reports",
    /** Where the title of released results changes; `goesOn` with reports. */
    reportsRetitled: (goesOn: boolean) =>
      `Once saved, each score report issued so far is withdrawn, since it shows the earlier title${goesOn ? ". One with a new number takes its place" : ""}.`,
    reportsIssued: "Issue each final result as a score report",
    reportsDescription:
      "The candidate downloads it, and anyone with its number checks it on a public page that shows their name and scores.",
    reportsStay:
      "Those issued so far stay valid until something they show changes, such as a score or the name. Such a one is then withdrawn, and none takes its place.",
    reportsOn: "Each final result is issued as a score report.",
    reportsOff: "No score report is issued.",
    boardOn: "The score board is shown.",
    boardOff: "The score board is not shown.",
    chooseOutcome: "Choose one",
    rank: "Rank",
    notRanked: "No entry is ranked.",
    needsTest: "Choose the test first.",
    noRank:
      "No entry is ranked. Add a score to rank the entries by it, highest first.",
    rankInOrder:
      "Entries are ranked by these, highest first, each next one telling apart those equal in the ones before.",
    rankOutcome: "Score to rank by",
    addToRank: "Add to the rank",
    /** Of a score that is chosen, until it is added. */
    rankAwaits: (score: string) => `“${score}” is not in the rank yet.`,
    rankHasAll: "Every score of the test is in the rank.",
    removeRankOutcome: (outcome: string) => `Remove ${outcome} from the rank`,
    rankOutcomeRemoved: (outcome: string) => `${outcome} no longer ranks.`,
    rankShown: "Candidates see their rank",
    rankNotShown: "Candidates do not see their rank",
    /** Which attempt ranks each, where they may make several. */
    rankedByAttempt: {
      first: "By each one's first attempt.",
      last: "By each one's last attempt.",
    },
    rankSeenAtOnce:
      "The rank so far as soon as they end, and the final one once the examination is closed and every result is there.",
    rankRules: {
      outcome: "The test has no such score of one number.",
      places: "Enter a whole number from 1 to 1,000,000.",
      multiple: "Enter a number from 1 to 100, with at most 2 decimals.",
      label: "Enter 1 to 200 characters.",
      eligible: "The test has no such score that is true or false.",
    },
    cut: "Entries within a cut pass to the next stage",
    noCut: "No cut",
    cutPlaces: "Places in the next stage",
    cutMultiple: "Multiple of the places that passes",
    cutMultipleDescription:
      "Entries ranked within the places times this pass, and every entry tied at the cut with them, such as 3 or 1.5.",
    cutLabel: "Rule the cut applies",
    cutLabelDescription:
      "Candidates read it beside their rank, with the words that your organisation applies it to the ranks of this examination.",
    cutEligible: "Only results for which this score is true",
    anyResult: "Any result",
    cutOfAnyResult:
      "With this choice, a candidate who did not pass can be within the cut too.",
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
      mean: "The mean of both",
    },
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
      "/candidates_read": "Choose one of these.",
      "/rank/outcomes": "Rank by 5 scores at most.",
      "/rank/shown_to_candidates":
        "Candidates who see nothing of their result do not see their rank.",
      "/results_released":
        "Some scores of this test are computed from the results of all candidates after the close, so staff release its results.",
      "/solutions_shown":
        "Solutions seen with the result need a result seen as soon as candidates end.",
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
      refused: "refused",
      completed: "finished",
      withdrawn: "withdrawn",
    },
    didNotCome: "absent",
    leave: "Take out of this examination",
    goesWithout: "Goes without it",
    scoreless: "Has no such score",
    noScoreOf: (score: string) => `No ${score}`,
    scorelessDescription:
      "The result is computed without it, and does not wait for it.",
    noScoreYet: "None yet",
    scoreReason: "Why it changes",
    scoreReasonDescription:
      "Their results are released. It is kept with the change.",
    scoreReasonRule: "Say why, in 1 to 2,000 characters.",
    chosenParts: "Parts they chose",
    noPartChosen: "none",
    untilStart: "Can be changed until they start.",
    noTimeOfOwn: "None",
    needsUnread: "What this test needs of each candidate cannot be read now.",
    additionalTime: "Time of their own",
    additionalTimeDescription:
      "Added to each time limit below, in place of what their access needs add there. In minutes, as 30, or in minutes and seconds, as 7:30.",
    noTimeLimit: "This test has no time limit to add to.",
    additionalTimeOf: (title: string) => `Added to ${title}`,
    timeOfNeeds: (time: string) =>
      `Their access needs give ${time}. A time of their own counts in its place.`,
    endsBefore: (end: string) =>
      `Everyone stops ${end}, maybe before the time or breaks of this candidate are over. Whoever may change the settings can let everyone stop later.`,
    additionalTimeRule:
      "Enter minutes, as 30, or minutes and seconds, as 7:30, or leave it empty.",
    contextSaved: (name: string) => `Saved for ${name}.`,
    withdrawn: (name: string) =>
      `${name} is withdrawn. Their code does not work now.`,
    reinstate: "Reinstate",
    reinstated: (name: string) =>
      `${name} is back, and their code works again.`,
    finishedIsKept: "What they finished is kept.",
    removed: (name: string) => `${name} is out of this examination.`,
    changedBeforeRemoval:
      "They were changed after you opened this page, so they are still in this examination. Check what changed, then take them out.",
    addCandidates: "Add candidates",
    addGroup: "Add a group",
    groupOfOtherRooms:
      "Nobody of this group is entered, since some of its candidates are in rooms you are not assigned to. Ask an administrator to enter the group.",
    entered: (count: number) =>
      count === 0
        ? "They were entered already."
        : `${counted(count, "candidate")} entered.`,
    enteredWithoutAll: (name: string) =>
      `${name} is entered, but not with everything they had. Check their parts, their scores, and the time of their own.`,
    eachNeeds: (all: string) => `Each candidate needs ${all}.`,
    scoreWithin: (label: string, minimum?: string, maximum?: string) => {
      const within = bounds(minimum, maximum);
      return within === "" ? label : `${label},${within}`;
    },
    thousandsRule: (isWhole: boolean) =>
      `Write ${isWhole ? "" : "at most 2 decimals, and "}a thousand as 1000`,
    eachChooses: "Each candidate chooses the parts they take.",
    without: (count: number, label: string) =>
      `${shown(count)} ${count === 1 ? "has" : "have"} no ${label} yet.`,
    withoutPart: (count: number) =>
      `${shown(count)} ${count === 1 ? "has" : "have"} chosen no part yet, and this test has no other.`,
    showThemOnly: "Show only them",
    showEveryone: "Show everyone",
    taking: (entries: number, parts: number) =>
      parts === 0
        ? `${shown(entries)} chose none`
        : `${shown(entries)} ${entries === 1 ? "takes" : "take"} ${counted(parts, "part")}`,
    list: {
      download: "Download the list",
      fileName: "examination-candidates",
      many: "Many people at once",
      note: "Whoever is not registered yet is registered too.",
      registered: "People already registered",
      /** Where a list for an examination has a column of classes. */
      groupsUnread:
        "Groups, such as classes, come from the list under Candidates. Enter this file there too.",
      nameRule:
        "The name registered for this number, or nothing. A new number needs a name",
      scoreRule: (isWhole: boolean, minimum?: string, maximum?: string) =>
        `A ${isWhole ? "whole number" : "number"}${bounds(minimum, maximum)}, - for a candidate who has none, or nothing`,
      partsRule: (titles: string) =>
        `${titles}, with ; between two, or nothing. It may change until the candidate starts`,
      wouldEnter: (count: number) =>
        `${counted(count, "person", "people")} to enter`,
      wouldChange: (count: number) =>
        `${counted(count, "candidate")} to change`,
      wouldChangeScores: (count: number, label: string) =>
        `${shown(count)} ${label} to change`,
      wouldChangeNothing: "Nothing to change",
      changes: "What changes",
      registers: (count: number) =>
        `${shown(count)} of them ${count === 1 ? "is" : "are"} registered too.`,
      same: (count: number) =>
        `${counted(count, "line")} ${count === 1 ? "says" : "say"} what is there already.`,
      stayWithdrawn: (count: number) =>
        `${counted(count, "person", "people")} ${count === 1 ? "was" : "were"} withdrawn and ${count === 1 ? "stays" : "stay"} so.`,
      newRooms: (count: number, rooms: string) =>
        `${counted(count, "new room")}: ${rooms}.`,
      alikeRooms: (rooms: string) =>
        `These differ in capitals or spaces alone, and each is a room of its own: ${rooms}.`,
      usualRoom: (room: string) =>
        `Whoever has no room in the list goes to ${room}.`,
      nothing: "Nothing",
      enter: (count: number) => `Enter ${counted(count, "person", "people")}`,
      change: (count: number) => `Change ${counted(count, "candidate")}`,
      changeScores: (count: number) => `Change ${counted(count, "score")}`,
      enterAndChange: (entered: number, changed: number) =>
        `Enter ${shown(entered)} and change ${shown(changed)}`,
      entered: (entered: number, changed: number) =>
        `${shown(entered)} entered, ${shown(changed)} changed.`,
      /** After how many the list entered and changed before that. */
      changedSince:
        "Someone changed a candidate of this list after you opened it. Check what the list would change now, then go on.",
    },
    publicationPurpose: "Publishing gives each a code.",
    browserExamKeyNeeded:
      "An examination taken in Safe Exam Browser needs a Browser Exam Key before it is published. Enter one in its settings.",
    browserExamKeysOutdated:
      "The Browser Exam Keys were computed from another configuration than this examination has now. Save the configuration again in its settings, open it in Safe Exam Browser, and enter the keys it computes.",
    publicationBeforeCandidates:
      "It can also be published first. Candidates can be added until it closes, and each then gets a code.",
    fixedByPublication: "Once published, this can no longer be changed:",
    usualOtherwise:
      "What is not named here is as usual, or can still be changed later.",
    changeSettings: "Change the settings",
    makeLike: "Make another like this",
    likeness: (title: string) =>
      `With the settings of ${title}. Its candidates, rooms, codes, and times are not copied.`,
    likeLatest: (version: number) =>
      `Version ${String(version)} of the test, changed since that examination.`,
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
    entryNumber: "Entry number",
    accessCode: "Access code",
    entryLink: "Link",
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
    codeInUse:
      "Somebody has entered with it and is taking the test. They go on, unless you stop them.",
    stopOther: (name: string) => `Stop them: it is not ${name}`,
    stopOtherDescription: (name: string) =>
      `They can write and hand in nothing more. What they answered stays, and the time runs on. ${name} goes on from there with the new code.`,
    codeReplaced: (name: string) => `${name} has a new code.`,
    entryNumbered: (number: number) => `Entry number ${String(number)}`,
    /** The codes that entering or moving a candidate gives. */
    newCode: "The new code",
    newCodes: "New codes",
    printSlips: (count: number) => `Print ${counted(count, "slip")}`,
    slipsIncomplete: "Not everything on the slips has loaded",
    slipsWithoutPhoto: (count: number) =>
      `${counted(count, "slip")} would be printed without the photo.`,
    slipsWithoutQrCode: (count: number) =>
      `${counted(count, "slip")} would be printed without the QR code. The code and the address are on ${count === 1 ? "it" : "them"}.`,
    printAnyway: "Print anyway",
    codesOncePublished: "The code comes once the examination is published.",
    codesWithOthers: "The code stands with the others of the examination.",
    codeWithOthers: (names: string) =>
      `The code of ${names} stands with the others of the examination.`,
    alreadyThere: (count: number) =>
      `${counted(count, "candidate")} had an entry there already.`,
    openExamination: (title: string) => `Open ${title}`,
    testNamed: (title: string) => `Test: ${title}`,
    close: "Close the examination",
    closeTitle: (title: string) => `Close ${title}?`,
    /** For how many it ends, `undefined` while that is not known. */
    closeEnds: (count: number | undefined) =>
      count === undefined
        ? "It ends at once for everyone who is still taking it, with their saved answers."
        : count === 0
          ? "Nobody is taking it at the moment."
          : `${counted(count, "candidate")} ${count === 1 ? "is" : "are"} still taking it. It ends for them at once, with their saved answers.`,
    /** Those still to come, those let in, and those with an attempt left. */
    closeKeepsOut: (count: number) =>
      `${counted(count, "candidate")} may still start it, and cannot once it is closed.`,
    closeKeepsResults: (count: number) =>
      `${counted(count, "candidate")} may still keep or cancel their result. Once the examination is closed, ${count === 1 ? "the result is" : "their results are"} kept.`,
    /** Of a last start set earlier than candidates were told. */
    endKeepsOut: (count: number) =>
      `${counted(count, "candidate")} may take it again, and cannot once this time has passed.`,
    tellEarlierEnd:
      "Tell them the new time: a page that is open goes on showing the former one.",
    closeConsequences:
      "It closes by itself once nobody can start it and nobody is taking it any more. Closed now, it does not open again.",
    isClosed: (title: string) => `${title} is closed.`,
    delete: "Delete the examination",
    deleteTitle: (title: string) => `Delete ${title}?`,
    isDeleted: (title: string) => `${title} is deleted.`,
    isDeletedOn: (day: string) => `It will be deleted on ${day}.`,
    deleteDraftConsequences: (entries: number) =>
      `The draft is gone for good. ${
        entries === 0
          ? "Nobody is entered in it."
          : `${counted(entries, "candidate")} ${entries === 1 ? "is" : "are"} entered in it, and ${entries === 1 ? "stays" : "stay"} registered.`
      }`,
    deleteClosedConsequences:
      "It is gone for good, with every answer, mark, and result. Download the results first if you need them.",
    deleteReports: (count: number) =>
      count === 1
        ? "Its score report goes too: whoever checks its number no longer finds it."
        : `Its ${shown(count)} score reports go too: whoever checks the number of one no longer finds it.`,
    room: "Room",
    roomDescription:
      "Where they sit, such as Lab 2. Those assigned to a room see its candidates.",
    roomRule: "Enter a room of 1 to 100 characters, or leave it empty.",
    noRoom: "No room",
    otherRoom: "Another room",
    otherRoomRule: "Enter a room of 1 to 100 characters, or choose one above.",
    slipRoom: (room: string) => `Room ${room}`,
    /** Limits the access codes to those of one group. */
    group: "Group",
    everyGroup: "Every group",
    inNoGroup: "In no group",
    /** The groups of a candidate, by their names. */
    slipGroups: (groups: string) => `Group ${groups}`,
    slipTimes: (from: string, to: string) => `Come at ${from}, start by ${to}`,
    photoPrintedFrom: (moment: string) =>
      `The photo is printed from ${moment}.`,
    otherRoomsPrinted:
      "The slips of the other rooms are printed by their staff.",
  },
  rooms: {
    title: "Rooms",
    sameTest: "Every room takes the same test.",
    add: "Add a room",
    added: (room: string) => `${room} is added.`,
    remove: "Remove",
    removeRoom: (room: string) => `Remove ${room}`,
    removed: (room: string) => `${room} is removed.`,
    none: "There is no room yet. Add them all, then divide the candidates among them.",
    count: (rooms: number, candidates: number) =>
      `${counted(rooms, "room")}, ${counted(candidates, "candidate")}`,
    /** Heads the hours of each room. */
    mayStart: "May start",
    candidates: (count: number) => counted(count, "candidate"),
    watchedBy: (names: string) => `watched over by ${names}`,
    unwatched: "no invigilator of its own yet",
    withoutRoom: (count: number) =>
      `${counted(count, "candidate")} ${count === 1 ? "has" : "have"} no room yet`,
    /** Leads to the division of so many, and carries it out. */
    divide: (count: number) => `Divide ${counted(count, "candidate")}`,
    name: "Name of the room",
    nameRule:
      "Type a name of 1 to 100 characters that begins with no sign and that no other room has.",
    opens: "Opens",
    closes: "Nobody starts after",
    hoursRule: (window: string) =>
      `Choose a time within the examination's own, ${window}, the second after the first.`,
    finishes: (length: string, end: string) =>
      `The test takes ${length}, so the last one finishes ${end}.`,
    takes: (length: string) => `The test takes ${length}.`,
    /** By access needs, which are not said. */
    takesLonger: (end: string) => `Somebody may take longer, until ${end}.`,
    takesAnyTime: "Somebody may take as long as they need.",
    asExamination: "Leave both empty for the examination's own times.",
    untimed: "no times of its own",
    several: "Set the times of several rooms",
    severalPurpose:
      "Enter the times once, and choose every room that has them, such as those of one session. The other rooms keep theirs.",
    find: "Find a room by name",
    noneFound: "No room has that in its name.",
    chooseAll: (count: number) => `Choose all ${counted(count, "room")}`,
    setTimes: (count: number) => `Set the times of ${counted(count, "room")}`,
    staff: "Invigilators",
    watchEverywhere: (names: string) =>
      `${names}: assigned to the whole examination.`,
    /**
     * `said` is the former name of the room, its former hours, or both, or
     * `formerTimes` of an examination.
     */
    printedBefore: (said: string) =>
      `The slips printed before still say ${said}.`,
    formerTimes: "the former times",
    printedNoRoom: "The slips printed before name no room.",
    printAgain: (count: number) =>
      `Print ${count === 1 ? "the slip" : `${shown(count)} slips`} again`,
    isGone: "The examination has no room of this name.",
    unused: "Is this room not used?",
    divideElsewhere: (count: number) =>
      `Divide its ${counted(count, "candidate")} among the others`,
    division: "Divide the candidates",
    divisionOf: (room: string) => `Divide the candidates of ${room}`,
    inOrder: (count: number) =>
      `${counted(count, "candidate")}, in the order of their list: the first of them go to the first room.`,
    tooFewLeft:
      "Nobody was given a room, since fewer are left to divide than that. The numbers are for those who are.",
    /** Those of `room`, or without one, whom the division leaves out. */
    begun: (count: number, room: string | undefined) =>
      `${shown(count)} ${count === 1 ? "has" : "have"} begun, and ${count === 1 ? "stays" : "stay"} ${room === undefined ? "without a room" : `in ${room}`}.`,
    there: (count: number) =>
      count === 0 ? "nobody there yet" : `${shown(count)} there already`,
    shareOf: (room: string) => `Candidates for ${room}`,
    shareRule: (count: number) =>
      `Enter whole numbers that come to ${shown(count)} at most.`,
    everyonePlaced: "Everyone gets a room.",
    stay: (count: number, room: string | undefined) =>
      `${counted(count, "candidate")} ${count === 1 ? "stays" : "stay"} ${room === undefined ? "without a room" : `in ${room}`}.`,
    tooMany: (count: number) => `${shown(count)} too many.`,
    divided: (count: number, left: number, room: string | undefined) =>
      `${counted(count, "candidate")} divided.${left === 0 ? "" : ` ${shown(left)} ${left === 1 ? "is" : "are"} still ${room === undefined ? "without a room" : `in ${room}`}.`}`,
    nobodyLeft: "Nobody is left to divide.",
    noRoomLeft: "There is no other room in which they can still start.",
    /** On the invigilation screen, of the room chosen. */
    startWindow: (window: string) => `Candidates here may start: ${window}`,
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
    awaitingOthers: (count: number) =>
      count === 1
        ? "1 awaits another marker."
        : `${shown(count)} await another marker.`,
    marked: (count: number) => `${shown(count)} marked.`,
    allMarked: (count: number) =>
      count === 1
        ? "The only one is marked."
        : `All ${shown(count)} are marked.`,
    compared: {
      title: (question: string) => `Marks by marker: ${question}`,
      meanOfAll: (mean: string) => `Mean of all marks: ${mean}`,
      ofOthers:
        "Each marker had different answers, so a difference between them may be chance.",
      /** What a marker gave, without a mean where that is of too few marks. */
      given: (
        {
          marks,
          decided,
          returned,
        }: {
          readonly marks: number;
          readonly decided: number;
          readonly returned: number;
        },
        mean: string | undefined,
      ) =>
        [
          ...(marks === 0
            ? []
            : [
                `${counted(marks, "mark")}, ${mean === undefined ? "too few for a mean" : `mean ${mean}`}.`,
              ]),
          ...(decided === 0
            ? []
            : [
                `Decided between two others' marks ${decided === 1 ? "once" : `${shown(decided)} times`}.`,
              ]),
          ...(returned === 0
            ? []
            : [`${shown(returned)} left to another marker.`]),
        ].join(" "),
    },
    /** The examinations in which a marker has marks to change alone. */
    marksGiven: {
      title: "Marked",
      explanation: "You can change your marks until results are released.",
    },
    ownMarks: {
      title: "Your marks",
      explanation:
        "The last first. You can change each until results are released.",
    },
    lastMark: (mark: string, question?: string) =>
      `Your last mark was ${mark}${question === undefined ? "" : `, for ${question}`}.`,
    markBefore: (mark: string, question?: string) =>
      `Before that you gave ${mark}${question === undefined ? "" : `, for ${question}`}.`,
    change: "Change",
    ownMark: (mark: string, time: string) =>
      `You gave ${mark} (${time}). You can change it until results are released.`,
    standsAtOnce: "You cannot change this mark once it is recorded.",
    notReserved:
      "This response is no longer with you: its mark can no longer be changed, you returned it, or another marker has taken it.",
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
    earlierMark: "Your earlier mark",
    earlierMarkReason:
      "It no longer counts, since the points of the question have changed. Give a new mark.",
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
    markStands:
      "This mark can no longer be changed. An administrator can correct the score.",
    valueRule: "Give a mark within the range.",
    typedValueRule:
      "Enter a score within the range, with at most 2 decimals, and write a thousand as 1000.",
    comment: "Comment",
    commentForStaff:
      "Why you give this mark. The candidate reads it only if they ask for their data.",
    commentForCandidate:
      "Why you give this mark. The candidate may read it with their result if the score comes from this mark.",
    commentRule: "Enter 2,000 characters at most.",
    record: "Record the mark",
    recordMark: (mark: string) => `Record ${mark}`,
    changeMark: (before: string, mark: string) => `Change ${before} to ${mark}`,
    keepMark: (mark: string) => `Keep ${mark}`,
    saveComment: "Save the comment",
    recorded: (mark: string) => `${mark} is recorded.`,
    keysOn: "Type the mark, then Enter.",
    turnKeysOff: "Turn the keys off",
    turnKeysOn: "Turn the keys on",
  },
  markers: {
    title: "Markers",
    /** Who marks the examination, beside the link that leads to the choice. */
    everyMarker: "Every marker marks this examination.",
    markedBy: (names: string) => `Markers: ${names}.`,
    choose: "Choose who marks it",
    explanation:
      "Besides administrators, only those ticked are given the answers of this examination. While nobody is ticked, every marker is.",
    who: "Who marks this examination",
    marksStay: "The marks of someone you untick still count.",
    program: (name: string) => `${name} (a program)`,
    cannot: "Can no longer mark.",
    nobodyCan:
      "Nobody ticked can mark any more. The answers wait for an administrator.",
    none: "Nobody has the role Marker yet.",
    toStaff: "Open the staff",
  },
  absences: {
    title: "Enter candidates in another examination",
    count: (count: number) => `${shown(count)} did not take it`,
    others: (count: number) => counted(count, "other"),
    enter: "Enter them in another examination",
    nobody: "Everyone took it.",
    notClosed: "Who did not take it is known once the examination is closed.",
    who: "Who",
    chosenOf: (count: number, all: number) =>
      `${shown(count)} of ${shown(all)} who did not take it`,
    /** Of one who waited until the close, or whom an invigilator refused. */
    notAdmitted: "Entered the code, and was not admitted.",
    whichExamination: "Which examination?",
    /** Of some of them, in another examination of the same test. */
    alreadyIn: (names: string) => `Entered here already: ${names}.`,
    noOther: "No other examination is open or still to come.",
    create: "Create a make-up examination",
    whichRoom: (title: string) => `Which room of ${title}?`,
    rooms: "Rooms",
    anotherExamination: "Choose another examination",
    enterCount: (count: number) => `Enter ${counted(count, "candidate")}`,
    entered: (count: number, name: string, title: string) =>
      count === 0
        ? `Nobody was added to ${title}`
        : count === 1
          ? `${name} is in ${title}`
          : `${counted(count, "candidate")} are in ${title}`,
    stays: (title: string) => `Nothing changes in ${title}.`,
  },
  leftOut: {
    title: (title: string) =>
      `Left behind, as the test of ${title} has no use for it:`,
    time: (unit: string) => `Additional time in ${unit}`,
    timeOfWhole: "Additional time in the whole test",
    of: (value: string, count: number) =>
      `${value}: ${counted(count, "candidate")}`,
    brought: (title: string) =>
      `Taken along to ${title}, where it counts in place of what their access needs add:`,
    timeOf: (unit: string, time: string) => `${unit}, ${time}`,
    goOn: "Press the button again to go on.",
  },
  moves: {
    title: "Move",
    candidate: "Candidate",
    heading: (name: string) => `Move ${name} to another examination`,
    purpose:
      "For a candidate who could not finish, as one taken ill. Their answers so far are kept, they leave this examination, and the other gives them a new code.",
    /** Where the candidate stands, and what the move does to their attempt. */
    standing: {
      notBegun: "They have not begun the test.",
      open: "They have the test open. It ends here with the answers saved so far, and they cannot go on with it, here or there.",
      ended:
        "They have ended the test. Its result leaves this examination with them.",
    },
    takeBack:
      "To take the move back, withdraw them in the other examination and reinstate them here.",
    to: "Examination",
    choose: "Choose the make-up examination",
    noneToMoveTo: "Create the make-up examination first.",
    toBeAssigned: (title: string) =>
      `You are not assigned to ${title}. Ask an administrator to assign you to it, or to one of its rooms, before you go on.`,
    reason: "Reason",
    reasonDescription: "Kept with both entries, such as: Taken ill, 09:20.",
    headingOfSeveral: (room: string | undefined) =>
      room === undefined
        ? "Move candidates to another examination"
        : `Move candidates of ${room} to another examination`,
    purposeOfSeveral:
      "The attempt of each ends here with the answers saved so far, and cannot be taken up again, even by someone reinstated here. In the other examination they begin anew, each with a new code.",
    who: "Who is moved",
    chosenOf: (count: number, all: number) =>
      `${shown(count)} of ${counted(all, "candidate")}`,
    chooseAll: (count: number) => `Choose all ${shown(count)}`,
    nobodyToMove: "Nobody has a test open.",
    toAdmitFirst: (count: number) =>
      `${counted(count, "candidate")} with a test open ${count === 1 ? "waits" : "wait"} for admission. Admit them first to move them.`,
    move: (name: string) => `Move ${name}`,
    moveCount: (count: number, to: string | undefined) =>
      `Move ${counted(count, "candidate")}${to === undefined ? "" : ` to ${to}`}`,
    movedOf: (done: number, count: number) =>
      `${shown(done)} of ${shown(count)} moved`,
    movedCount: (count: number, title: string) =>
      count === 0
        ? "Nobody was moved"
        : `${counted(count, "candidate")} moved to ${title}`,
    notMoved: (count: number) => `${counted(count, "candidate")} not moved:`,
    hasEnded: "Ended the test before, and keeps the result.",
    moved: (name: string, title: string) => `${name} is moved to ${title}`,
    formerCode: "The former code no longer works.",
    formerCodes: "The former codes no longer work.",
    room: "Room",
    chooseRoom: "Choose the room",
    toAnother: "Move to another examination",
    severalToAnother: "Move them to another examination",
    insteadOfEnding:
      "A candidate who cannot go on for another cause, as one taken ill:",
    moveInstead: "move them to a make-up examination instead",
    rules: {
      attempt_changed:
        "The candidate has begun or ended the test since this page was read. See where they stand now, and press again if they are still to go.",
      "/examination":
        "Choose an examination that is not closed and that they are not in yet.",
      "/room": "Choose the room they sit in.",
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
        "Their code no longer shows their result. It says that they are no longer registered, and to ask whoever gave it why.",
        "Their score report, if there is one, says to whoever checks it that it is withdrawn.",
        {
          where: "rank",
          says: "They lose their rank, and those behind them move up.",
        },
        {
          where: "cohortScores",
          says: "Cohort scores stay as they are until you have them computed again.",
        },
        "You can take it back.",
      ],
      done: (name: string) => `${name} is withdrawn.`,
    },
    reinstatement: {
      title: "Reinstate the candidate",
      heading: (name: string) => `Reinstate ${name}`,
      follows: [
        "Their code no longer says that they are not registered.",
        {
          where: "reading",
          says: "If their result is released, their code shows it again.",
        },
        {
          where: "report",
          says: "If it is released, a score report is issued under a new number. The old one stays withdrawn.",
        },
        {
          where: "rank",
          says: "They are ranked again, and those behind them move down.",
        },
        {
          where: "cohortScores",
          says: "Cohort scores stay as they are until you have them computed again. If theirs is missing, all are computed now.",
        },
      ],
      done: (name: string) => `${name} is back, with the result they had.`,
    },
    "termination-lifting": {
      title: "Clear the candidate of misconduct",
      heading: (name: string) => `Clear ${name} of misconduct`,
      follows: [
        "Their examination counts as one that ended at the close, with the answers they had by then. They get no time back.",
        {
          where: "rank",
          says: "They are ranked, and those behind them move down.",
        },
        {
          where: "report",
          says: "Their score report is issued once their result is released.",
        },
        {
          where: "cohortScores",
          says: "Until a result is released, cohort scores are computed again with them. After that, every score stays as it is.",
        },
        "The report, and how this result came about, still say that their examination was ended for misconduct. Your reason stands after it.",
        "You cannot undo it. You can still withdraw them.",
      ],
      done: (name: string) => `${name} is cleared.`,
    },
    hold: {
      title: "Hold back the result",
      heading: (name: string) => `Hold back the result of ${name}`,
      follows: [
        "No release takes it until someone ticks it under “Release only some”.",
        "Their code does not say that it is held back, and shows no result until then.",
        {
          where: "rank",
          says: "They keep their rank, and everyone else keeps theirs.",
        },
      ],
      done: (name: string) => `The result of ${name} is held back.`,
    },
    reason: "Reason",
    reasonDescriptions: {
      withHeld:
        "Staff read it beside the result. The candidate reads it only if they ask for their data.",
      withResult:
        "Staff read it with this result and in the report of the examination. The candidate reads it only if they ask for their data.",
    },
    rules: { "/reason": "Enter a reason of 1 to 500 characters." },
  },
  report: {
    title: "Report",
    examination: "Examination",
    heading: (title: string) => `Report of ${title}`,
    print: "Print",
    finishedAt: (time: string) => `The last one finished at ${time}.`,
    missing: (count: number, all: number) =>
      count === 0
        ? `${shown(all)} of ${shown(all)} took it`
        : `${shown(count)} of ${shown(all)} did not take it`,
    attendance: (count: number) =>
      `Attendance list, ${counted(count, "candidate")}`,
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
      refused: "Refused",
      completed: "Finished",
      withdrawn: "Withdrawn",
    },
    /** Of one who waited until admission ended, whom nobody refused. */
    unstarted: "Had not started",
    movedTo: (title: string) => `Moved to ${title}`,
    happenings: "What happened",
    actor: "By",
    nothingHappened: "Nothing was recorded.",
    cutShort: (section: string, names: string) =>
      `The CAT engine failed during ${section}, which ended early for ${names}.`,
    happened: (kind: string, whom: readonly string[], what: string) => {
      const [first = ""] = whom;
      const [who, were] =
        whom.length > 1
          ? [`${shown(whom.length)} people`, "were"]
          : [first, "was"];
      return (
        {
          "start_code.released": "The start code was released.",
          "examination.closed":
            who === ""
              ? "The examination was closed."
              : `The examination was closed while ${who} ${were} still writing.`,
          "entry.refused": `${who} was refused.`,
          "entry.unstarted": `${who} had not started when admission ended.`,
          "attempt.suspended": `${who} ${were} paused.`,
          "attempt.resumed": `${who} ${were} no longer paused.`,
          "attempt.time_granted": `${who} ${were} given ${what}.`,
          "attempt.terminated": `The examination of ${who} was ended, for misconduct: ${what}`,
          "attempt.termination_lifted": `${who} was cleared of misconduct: ${what}`,
          "attempt.cut_off": `${who} had no connection until ${what}.`,
          "incident.recorded": `${who}: ${what}`,
          "entry.moved": `${who} was moved to ${what}`,
          "entry.withdrawn": `${who} was withdrawn${what === "" ? "." : `: ${what}`}`,
          "entry.reinstated": `${who} was reinstated${what === "" ? "." : `: ${what}`}`,
          "break.taken": `${who} took a break.`,
        }[kind] ?? kind
      );
    },
    cutOffUntil: (time: string, isHeardAgain: boolean) =>
      isHeardAgain ? time : `at least ${time}`,
    breakEnd: {
      byCandidate: (time: string) => `They came back at ${time}.`,
      byItself: (time: string) => `It ended by itself at ${time}.`,
      byStaff: (time: string) => `It was ended at ${time} by`,
    },
    signatures: "Signatures",
    unsigned: "Nobody has signed yet.",
    notClosed: "The report is written once the examination is closed.",
    notFinished:
      "A candidate in this room may still start, or has not finished. The report is there once everyone has.",
    ofRoomAlone:
      "For this room alone. The staff of the other rooms sign theirs.",
    signed: (name: string, time: string, room?: string) =>
      `${name}, ${time}${room === undefined ? "" : `, for the room ${room}`}.`,
    holds: "Unchanged since.",
    changedSince: "The report has changed since.",
    notSigned:
      "The report changed after you opened it, so it is not signed yet. Read it again, and then sign it.",
    sign: "Sign the report",
    isSigned: "You have signed the report.",
  },
  quitPassword: {
    title: "Quit password",
    description:
      "Safe Exam Browser asks for its quit password to close before the last page, and when it opens locked after it was broken off. It is the same for every candidate, so type it on their computer yourself. The audit trail names who reads it.",
    show: "Show the quit password",
    hide: "Hide the quit password",
    /** Said of what holds it, once the key that sealed it is lost. */
    lost: "Its quit password can no longer be read: the key that sealed it is lost. The browser is left by the link on the last page alone.",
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
      releaseRule:
        "The start code can be released from 30 minutes before the opening until the examination closes, once it is published.",
      changesAt: (time: string) => `Announce it. It changes at ${time}.`,
      /** How many it keeps from starting: what is highlighted, and the rest. */
      awaitedBy: (count: number): readonly [string, string] =>
        count === 1
          ? ["1 person", "waits for the start code"]
          : [`${shown(count)} people`, "wait for the start code"],
      notReleased: "The coordinator has not released the start code",
    },
    /** How many need the invigilator: what is highlighted, and the rest. */
    needYou: (count: number): readonly [string, string] =>
      count === 1
        ? ["1 person", "needs you"]
        : [`${shown(count)} people`, "need you"],
    lookAtEach: "Look at each of these",
    waitingToStart: "Waiting to start",
    /** Those whose code is accepted now, and who have not entered it. */
    stillToCome: (count: number) =>
      count === 1
        ? "1 person is not here yet"
        : `${shown(count)} people are not here yet`,
    /** Those admitted, who have not pressed Start. */
    notStarted: (count: number) =>
      count === 1
        ? "1 person has not started yet"
        : `${shown(count)} people have not started yet`,
    allIsWell: "All is well",
    notUpToDate: "Not up to date",
    nobodyTakesIt: "Nobody takes it yet",
    nobodyYours: "No candidate here is yours",
    askForRoom:
      "You see the candidates of the rooms you are assigned to. Ask an administrator to assign you to one.",
    allFinished: "Everyone has finished",
    /** Of a room, or of those the staff member is assigned to. */
    allHereFinished: "Everyone here has finished",
    mayClose: "The examination can be closed.",
    mayStartAgain: (count: number, end: string) =>
      `${counted(count, "candidate")} may take it again, until ${end} at the latest.`,
    mayStillChoose: (count: number, end: string) =>
      `${counted(count, "candidate")} may still keep or cancel their result, until ${end} at the latest.`,
    roomIsOver:
      "Nobody in this room starts any more. Its report can be signed.",
    allPaused: (count: number) =>
      count === 1 ? "1 person is paused" : `All ${shown(count)} are paused`,
    /** While the whole examination is paused, though some may have gone on. */
    wholePaused: "The examination is paused",
    nobodyStarts:
      "The whole examination was paused. Nobody can start until it is resumed for everyone.",
    resumeWhole: "Resume for everyone",
    whoResumesWhole:
      "An administrator, or whoever is assigned to every room, can do that.",
    startUntil: (end: string) =>
      `Candidates can start until ${end} at the latest.`,
    /** Beside the hour until which they can. */
    startMoves: "The pause moves that time by as long as it lasts.",
    /** `end` is until when candidates start, where that is still to come. */
    wholeResumed: (end: string | undefined) =>
      end === undefined
        ? "The examination goes on."
        : `The examination goes on, and candidates can start until ${end} at the latest.`,
    writingCount: (count: number, all: number) =>
      `${shown(count)} of ${shown(all)} ${count === 1 ? "is" : "are"} writing.`,
    longest: (time: string) => `The last has ${time} left.`,
    commonEnd: (end: string) =>
      `Everyone stops ${end}, paused or given more time or not.`,
    endCuts: (whom: string | number) =>
      `That cuts the time of ${typeof whom === "number" ? counted(whom, "candidate") : whom} short.`,
    changeEnd: "Change when everyone stops",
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
    breakHeld:
      "They were on a break. Resume ends it, and their time runs at once. To give the break back, resume everyone.",
    isPaused: "paused",
    /** Since `at` and by whom, by the extent that the API gives. */
    pausedAt: {
      entry: (at: string, by: string) => `paused alone at ${at} (${by})`,
      room: (at: string, by: string) =>
        `paused with their room at ${at} (${by})`,
      examination: (at: string, by: string) =>
        `paused with everyone at ${at} (${by})`,
    },
    isCutOff: (since: string) => `no connection since ${since}`,
    cutOffHelp:
      "Go to whoever has no connection. If their page is still open, leave it open: it holds what they wrote since, and saves it once the network is back. Where it is gone, as when their computer is off, they continue on any computer with their access code. Their time goes on.",
    /** What is lost where the attempt ends of one without a connection. */
    unsaved: {
      ofOne: (since: string) =>
        `They have had no connection since ${since}. What they wrote since then will be lost.`,
      of: (count: number, since: string) =>
        count === 1
          ? `1 of them has had no connection since ${since}. What they wrote since then will be lost.`
          : `${shown(count)} of them have no connection, the first since ${since}. What they wrote since then will be lost.`,
    },
    awaitsEngine: (time: string) => `waiting for the CAT engine for ${time}`,
    engineFails:
      "The CAT engine, which chooses the next question, does not answer. Tell whoever runs this installation. The time of these candidates stands still, and they go on by themselves once it answers. If it fails for 10 minutes, their section ends early.",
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
    /** Those who come back to an attempt that staff paused, all of them. */
    admitPaused: (count: number) => `Admit the ${shown(count)} who are paused`,
    admittedCount: (count: number) => `${shown(count)} admitted.`,
    isBehind:
      "This page cannot be brought up to date now. It keeps trying by itself. Let candidates go on, with their pages open: what they write is kept. If their time stands still meanwhile, Invigilation says so afterwards.",
    everyone: "Everyone",
    filters: {
      writing: (count: number) => `Writing ${shown(count)}`,
      paused: (count: number) => `Paused ${shown(count)}`,
      onBreak: (count: number) => `On a break ${shown(count)}`,
      cutOff: (count: number) => `No connection ${shown(count)}`,
      notStarted: (count: number) => `Not started ${shown(count)}`,
      absent: (count: number) => `Not here yet ${shown(count)}`,
      refused: (count: number) => `Refused ${shown(count)}`,
      completed: (count: number) => `Finished ${shown(count)}`,
    },
    standings: {
      absent: "Not here yet",
      refused: "Refused",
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
    pauseEveryone: (count: number) =>
      count === 1 ? "Pause 1 person" : `Pause all ${shown(count)}`,
    resumeEveryone: (count: number) =>
      count === 1
        ? "Resume 1 person who is paused"
        : `Resume all ${shown(count)} who are paused`,
    pausedCount: (count: number) =>
      `${shown(count)} paused. Their time stands still.`,
    resumedCount: (count: number, onBreak: number) =>
      `${shown(count - onBreak)} ${count - onBreak === 1 ? "goes" : "go"} on.${
        onBreak === 0
          ? ""
          : ` ${shown(onBreak)} ${onBreak === 1 ? "is" : "are"} on a break again.`
      }`,
    /** Those whom a resumption of everyone leaves paused. */
    stillPaused: (count: number) =>
      count === 1
        ? "1 stays paused: they were paused alone, with their room, or again since."
        : `${shown(count)} stay paused: they were paused alone, with their room, or again since.`,
    /** Those admitted, after the pause of a room. */
    mayStillStart: (count: number) =>
      count === 1
        ? "1 person who is admitted can still start."
        : `${shown(count)} people who are admitted can still start.`,
    timeForEveryone: "More time for everyone",
    timeReaches:
      "It goes to those who have begun. Whoever starts later has the usual time.",
    timeStays: "Time given cannot be taken back.",
    gaveEveryone: (time: string, count: number) =>
      count === 0
        ? "Nobody was given more time now. It was given already, or nobody is writing any more."
        : `${time} more for ${shown(count)}.`,
    notDone: "It was not done for these:",
    pause: "Pause",
    /** Of one paused with others. */
    keepPaused: "Keep paused",
    keptPaused: (name: string) => `${name} stays paused once the others go on.`,
    end: "End their examination",
    endTitle: (name: string) => `End the examination of ${name}?`,
    endConsequences:
      "Ending is the measure for misconduct: their answers so far are kept, they get no score report and no rank, and their code gives no other attempt. Whoever releases results can clear them later.",
    endReason:
      "Write what they did. Staff read it in the report and with the result, and the candidate only if they ask for their data.",
    moreTime: "More time",
    moreTimeFor: (name: string) => `More time for ${name}`,
    giveMinutes: (minutes: string) => `Give ${minutes}`,
    otherMinutes: "Other minutes",
    give: "Give",
    timeRules: { "/seconds": "Enter whole minutes, from 1 to 1,440." },
    unit: "Added to",
    admittedOne: (name: string) => `${name} is admitted.`,
    refusedOne: (name: string) =>
      `${name} is refused, and can enter the code again.`,
    pausedOne: (name: string) => `${name} is paused. Their time stands still.`,
    resumedOne: (name: string) => `${name} goes on.`,
    gaveOne: (time: string, name: string) => `${time} more for ${name}.`,
    endedOne: (name: string) => `The examination of ${name} is ended.`,
    photo: "Candidate's photo",
    noPhoto: "No photo held",
    photoNotLoaded: "Photo not loaded",
    loadPhotoAgain: (name: string, reference: string) =>
      `Try again to load the photo of ${name}, ${reference}`,
    room: "Room",
    everyRoom: "Every room",
  },
  incidents: {
    title: "What was written down",
    recordHeading: "Write down what happened",
    purpose: "It is kept, and cannot be changed. Write another to correct it.",
    purposeOfSeveral:
      "It is kept, and cannot be changed. What concerns one candidate alone, write down at that candidate.",
    whom: "To whom it happened",
    wholeExamination: "The whole examination",
    text: "What happened",
    more: "If it was not just now",
    occurredAt: "When",
    occurredAtDescription: "Leave it empty if it is now.",
    rules: {
      "/room": "Choose the room in which it happened.",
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
      "entry.additional_time_set": "Additional time changed",
      "entry.score_given": "Given a score from outside the test",
      "entry.moved": "Moved to another examination",
      "entry.withdrawn": "Withdrawn",
      "entry.reinstated": "Reinstated",
      "attempt.termination_lifted": "Cleared of misconduct",
      "incident.recorded": "Written down",
      "examination.closed": "The examination was closed",
      item_viewed: "Saw a question",
      response_saved: "Answer saved",
      item_submitted: "Submitted a question",
      navigated: "Went to a question",
      suspended: "Paused",
      resumed: "Went on",
      reconnected: "Connected again",
      time_granted: "Given more time",
      time_limit_elapsed: "Time was over",
      adaptive_stage_received: "Received the next questions",
      cat_engine_failure: "The CAT engine failed",
      terminated: "Ended for misconduct",
      delivery_ended: "The examination ended",
      attempt_completed: "Finished",
    },
    /** Pauses that no colleague made, by their reason. */
    pauses: {
      break: {
        suspended: "Took a break",
        givenBack: "On the break again",
        resumed: "The break ended",
      },
      outage: {
        suspended: "Provatia could not be reached",
        resumed: "Provatia was back",
      },
    },
    /** After the time that a unit adds from then on. */
    insteadOf: (time: string) => `instead of ${time}`,
    /** After a score that came with the candidate from `examination`. */
    takenAlongFrom: (examination: string) => `taken along from ${examination}`,
    none: "none",
    severityOf: (severity: string) => `How grave it is: ${severity}`,
  },
  results: {
    title: "Results",
    noResults: "Nobody has written anything yet.",
    downloadReport: "Download the score report",
    readyCount: (count: number) => `${counted(count, "result")} to release.`,
    /** Of an examination whose candidates may cancel theirs until its close. */
    finalCount: (count: number) =>
      `${counted(count, "result")} ${count === 1 ? "is" : "are"} final. Candidates who have not chosen may still cancel theirs, until the examination closes.`,
    notFinalCount: (count: number) =>
      `${shown(count)} not final: still writing, or waiting for a mark or a score.`,
    releasedCount: (count: number) => `${shown(count)} released.`,
    heldCount: (count: number) => `${shown(count)} held back.`,
    /** Before the name of who holds it back. */
    heldSince: (time: string) => `Held back since ${time} by`,
    releasedOnceClosed: "They can be released once the examination is closed.",
    statuses: {
      in_progress: "Still writing",
      awaiting_rescoring: "Waits for the rescoring",
      awaiting_marking: "Waits for a mark",
      awaiting_cohort_scores: "Waits for the cohort scores",
      awaiting_outcome: "Waits for a score of the test",
      final: "Final",
      cancelled: "Cancelled by the candidate",
    },
    attemptNumber: (number: number) => `attempt ${String(number)}`,
    rankOf: (rank: number, ranked: number) =>
      `rank ${shown(rank)} of ${shown(ranked)}`,
    /** The same before the ranks are final. */
    rankSoFar: (rank: number, ranked: number) =>
      `rank ${shown(rank)} of ${shown(ranked)} so far`,
    /** Of a final rank that was another before, or within the cut or not. */
    rankChanged: (time: string, hasCut: boolean) =>
      `${hasCut ? "rank or cut" : "place"} changed ${time}`,
    /** The same beside the rank of one result. */
    placeChanged: (time: string, hasCut: boolean) =>
      `${hasCut ? "Their rank, or whether they are within the cut," : "Their place among those ranked"} changed ${time}.`,
    rankAwaits: (count: number) =>
      count === 0
        ? "This is the rank so far."
        : `This is the rank so far: ${counted(count, "result")} ${count === 1 ? "is" : "are"} still to be ranked.`,
    cutOf: (within: boolean, count: number) =>
      `${within ? "within" : "outside"} the cut, which holds ${counted(count, "entry", "entries")}`,
    /** Of a result that the cut leaves out at any rank. */
    notForCut: "does not count for the cut",
    /** The same beside the rule of the cut, which asks for the score `name`. */
    cutAsks: (name: string) =>
      `It counts only results for which “${name}” is true, which this one is not.`,
    /** The rule of the cut, in the words that the candidate reads it in. */
    cutRule: (within: boolean, rule: string) =>
      `${within ? "Within" : "Outside"} the cut: ${rule}`,
    score: (score: string, name = "Score") => `${name}: ${score}`,
    scoreOf: (score: string, maximum: string) => `${score} of ${maximum}`,
    scoreOnScale: (score: string, minimum: string, maximum: string) =>
      `${score} on a scale from ${minimum} to ${maximum}`,
    /** The score as above, with the least one that passes. */
    scoreToPass: (score: string, least: string) =>
      `${score} (${least} to pass)`,
    isReleased: "released",
    isCutShort: "cut short by a failure",
    hasIncident: "something was written down",
    isTerminated: "ended for misconduct",
    wasTerminated: "Ended for misconduct.",
    isNotRescored: "keeps an old score",
    cutShort: (sections: string) =>
      `The CAT engine failed during ${sections}, which ended early.`,
    reportIssued: (number: string, issued: string) =>
      `Score report ${number}, issued ${issued}`,
    reportWithdrawn: (number: string, issued: string, withdrawn: string) =>
      `Score report ${number}, issued ${issued}, withdrawn ${withdrawn}`,
    release: (count: number) => `Release ${counted(count, "result")}`,
    releaseTitle: (count: number, title: string) =>
      `Release ${counted(count, "result")} of ${title}?`,
    releaseConsequences: (others: number, withIncidents: number) =>
      [
        "Candidates see their results at once, and a release cannot be taken back.",
        ...(others === 0 ? [] : [`${shown(others)} will not be released.`]),
        ...(withIncidents === 0
          ? []
          : [
              `Something was written down about ${counted(withIncidents, "candidate")}. Read it first.`,
            ]),
      ].join(" "),
    /** Of those unticked. */
    holdConsequences: (count: number) =>
      `${shown(count)} ${count === 1 ? "is" : "are"} held back: no release takes ${count === 1 ? "it" : "them"} until someone ticks ${count === 1 ? "it" : "them"} under “Release only some”.`,
    /** Of those ticked. */
    releasesHeld: (count: number) =>
      `${shown(count)} of them ${count === 1 ? "is" : "are"} held back now. Read why first.`,
    /** Before the others, while `count` results are not ranked yet. */
    releaseBeforeRanks: (count: number) =>
      `The ranks are not final yet: ${counted(count, "result")} ${count === 1 ? "is" : "are"} still to be ranked. Until then candidates see the rank so far, and not who is within a cut.`,
    /** Of those whom the question whether to release them counted before. */
    leftOutSince: (count: number, names: string) =>
      `${shown(count)} of them ${count === 1 ? "is" : "are"} left out${names === "" ? "" : `: ${names}`}.`,
    /** Of those unticked. */
    notHeldSince: (count: number, names: string) =>
      `${shown(count)} cannot be held back any more${names === "" ? "" : `: ${names}`}.`,
    /** What became of a result since, beside the name. */
    became: {
      held: "held back since",
      withdrawn: "withdrawn",
      released: "released already",
      notFinal: "not final any more",
    },
    /** Once `isAnyReleased`, others of the same press were released. */
    notFinal: (isAnyReleased: boolean) =>
      `${isAnyReleased ? "Not all are released" : "Nothing is released"}: one of those chosen is not final any more. Look at the list again.`,
    heldMeanwhile: (isAnyReleased: boolean) =>
      `${isAnyReleased ? "Not all are released" : "Nothing is released"}: somebody has held one back since, or released one that you hold back. Look at the list again.`,
    releasedNow: (count: number) => `${counted(count, "result")} released.`,
    heldNow: (count: number) => `${counted(count, "result")} held back.`,
    releaseSome: "Release only some",
    stopChoosing: "Stop choosing",
    chooseWhom: "Untick whose results you hold back.",
    chooseHeld: "Tick a result that is held back to release it.",
    chooseNobody: "Untick everyone",
    chooseEveryone: "Tick everyone",
    choose: (name: string) => `Choose ${name}`,
    export: "Download the results",
    /** The headings of the file, beside those of a list of candidates. */
    exportHeadings: {
      attempt: "Attempt",
      status: "State",
      started_at: "Started",
      completed_at: "Finished",
      released_at: "Released",
      withdrawn: "Withdrawn",
      report_number: "Score report",
      withdrawn_report_numbers: "Withdrawn score reports",
      sections_cut_short: "Cut short by a failure",
      terminated: "Ended for misconduct",
      rank: "Rank",
      /** In its place before the ranks are final. */
      rankSoFar: "Rank so far",
      within_cut: "Within the cut",
    },
    yes: "Yes",
    no: "No",
    exportPurpose:
      "Three sheets: the results, what the answers say of each question, and every answer.",
    withoutAnswers:
      "The answers are not in the workbook you saved: it holds the results alone. You can download every answer as a table (CSV).",
    downloadAnswers: "Download the answers",
    questions: {
      sheet: "Questions",
      answersSheet: "Answers",
      headings: {
        question: "Question",
        title: "Title",
        doubt: "Look at it",
        /** Where the assessment platform has not counted the answers. */
        doubtUnchecked: "Look at it (keys not checked yet)",
        opened: "Opened by",
        right: "Answered right by",
        shareRight: "Right (%)",
        restOfRight: "Points of those who were right, in the rest (%)",
        restOfOthers: "Points of the others, in the rest (%)",
        rightAnswer: "Right answer",
        answers: "What they answered",
        averageScore: "Average points",
        answer: "Answer",
        isRight: "Right",
        score: "Points",
        maximum: "Greatest points",
      },
      doubts: {
        key: "Perhaps the key is wrong",
        hard: "Perhaps too hard",
        easy: "Perhaps too easy",
      },
      annulled: "Annulled",
      unanswered: "no answer",
      neverOpened: "Never opened",
    },
    reportsOf: "Score reports of",
    downloadReports: "Download the score reports",
    reportsPurpose:
      "One file to print on one side, in the order of the entry numbers. Whoever has no report is listed first, with the reason.",
    reportsFile: "score reports",
    reportsOff: "This examination issues no score reports.",
    tooManyReports:
      "One file holds at most 10,000 score reports. If the examination has rooms, download them one room at a time.",
    exportFile: "results",
    asOf: (time: string) => `As of ${time}`,
    completed: (time: string) => `Finished: ${time}.`,
    releasedAt: (time: string) => `Released: ${time}.`,
    notReleased: "Not released.",
    neverReleased:
      "It is not released. The candidate read it as it stood when they cancelled it.",
    cancellable:
      "The candidate may still cancel it, until the examination closes.",
    otherAttempts: "Other attempts:",
    /** Said of the attempt whose result gives the entry its rank. */
    isRankedBy: "the rank goes by it",
    candidateReads: "What the candidate reads",
    readsWithdrawal: "That they are no longer registered for this examination.",
    readsMove:
      "That their code is no longer used, as they were moved to another examination.",
    scores: "Scores",
    otherScores: "Scores the candidate does not read",
    awaited: "Waits for a score",
    settling: "Marked, its score is being stored",
    rank: "Rank",
    outcomes: "Variables",
    history: "How this result came about",
    markedAs: (mark: string, question: string) =>
      question === "" ? `Marked ${mark}` : `${question} marked ${mark}`,
    /** Of a correction, with the score it replaced where that is known. */
    correctedTo: (score: string, question: string, before?: string) =>
      [
        question || "Score",
        "corrected",
        ...(before === undefined ? [] : ["from", before]),
        ...["to", score],
      ].join(" "),
    wasReleased: "Released",
    whileWriting: "What happened while they wrote",
    revisions: {
      completion: "Finished",
      cohort_scores: "Cohort scores computed",
      rescored: "The examination was rescored",
      last_report: "The CAT engine counted the last answers",
    },
    /** Of several rescorings and annulments that reached a result at once. */
    atOnce: "Several changes that reached this result at once",
    /** What scores a result since: `name`, a question or the test. */
    versionInPlace: (name: string, version: number, replaced?: number) =>
      replaced === undefined || replaced === version
        ? `${name}: version ${String(version)}`
        : `${name}: version ${String(version)} in place of version ${String(replaced)}`,
    questionTitled: (question: string, title: string) =>
      `${question} “${title}”`,
    passMarkOf: (name: string) => `Pass mark of ${name}`,
    scoreGiven: (name: string, before?: string, after?: string) =>
      after === undefined
        ? `${name} left out`
        : before === undefined
          ? `${name} came in: ${after}`
          : `${name} changed from ${before} to ${after}`,
    enteredBy: "Entered by:",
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
    answered: (
      isRight: boolean,
      given?: string,
      right?: string,
      areSeveral = false,
    ) =>
      given === undefined || right === undefined
        ? isRight
          ? "Right."
          : given === ""
            ? "Not answered."
            : "Not right."
        : isRight
          ? `Answered ${given}, right.`
          : `${given === "" ? "Not answered" : `Answered ${given}`}. ${right} ${areSeveral ? "are" : "is"} right.`,
    neverOpened: "Never opened.",
    annulled: "Annulled: everyone got its points.",
    annulledQuestion: (question: string) =>
      `${question}: everyone got its points`,
    points: (points: number) => counted(points, "point"),
    rightAnswer: "The right answer",
    inItemBank: (version: number) =>
      `This question in Questions, version ${String(version)}`,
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
    doesNotCount: "Does not count",
    markedIn: {
      outOf: (maximum: string) =>
        `out of ${maximum} ${maximum === "1" ? "point" : "points"}`,
      between: (minimum: string, maximum: string) =>
        `from ${minimum} to ${maximum} points`,
      atLeast: (minimum: string) => `from ${minimum} points up`,
      any: "without a highest or a lowest score",
    },
    givenInOtherRange: (given: string, gives: string) =>
      `It was given ${given}, and the question is now marked ${gives}.`,
    changedByMarker: "Its marker changed it",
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
      "The new score takes the place of the one the marks gave, which stay. A candidate who can already read the result sees it at once.",
    correctionReasonDescription:
      "Such as an appeal that was upheld. The candidate reads it only if they ask for their data.",
    correctionRules: {
      "/outcome": "Choose a score that markers give.",
      "/value":
        "Enter another score than the one now, within its range, with at most 2 decimals, and write a thousand as 1000.",
      "/reason": "Enter a reason of 1 to 2,000 characters.",
    },
    /**
     * Of the score of a form that `who` changed after it was opened, to
     * `score`, or so that the result goes without it.
     */
    changedFirst: (who: string, score?: string, reason?: string) =>
      `${who} ${score === undefined ? "took this score out" : `changed this score to ${score}`} after you opened it${reason === undefined ? "" : `: “${reason}”`}. Yours was not saved. Check it, and press again to put it in place of theirs.`,
    engine: {
      heading: "Score that did not arrive",
      awaited: (names: string) =>
        `The result waits for ${names}. It is not final until each has a value, or is left out.`,
      rule: (isWhole: boolean, minimum?: string, maximum?: string) =>
        `Enter ${isWhole ? "a whole number" : "a number"}${bounds(minimum, maximum)}.`,
      give: "Give this score",
      giveOf: (name: string) => `Give this score, ${name}`,
      leaveOut: "Go without it",
      leaveOutOf: (name: string) => `Go without it, ${name}`,
      leaveOutTitle: (name: string) => `Go without ${name}?`,
      leaveOutConsequences:
        "Every score computed from it goes too, and so does whether the candidate passed. Without the score that the examination ranks by, the candidate has no rank and no place in the cut. Without any score, no score report is issued.",
      isGiven: (name: string) => `${name} has its score.`,
      isLeftOut: (name: string) => `The result goes without ${name}.`,
      atCandidate: "Enter on the candidate's page",
      change: "Change",
      changeOf: (name: string) => `Change ${name}`,
      changeConsequence:
        "The new score takes the place of the one now. A candidate who can already read the result sees it at once.",
      outdated:
        "This score is the one from before the rescoring. A CAT engine computed it, and counted an answer as it was scored then.",
      outdatedRemedy: (name: string) =>
        `Have whoever runs the engine compute it again from this result, and press ${name}. Enter it even if it stays the same.`,
    },
    rescore: "Rescore",
    cohort: {
      explanation:
        "A cohort score is computed over every candidate's attempt once the examination is closed and every response is marked, and written to a test outcome. Results wait for it before they can be released.",
      ofEach:
        "An ability is computed from each attempt once it is completed and marked, and written to a test outcome. The result waits for it before it is released.",
      scores: "Scores",
      none: "This examination states no cohort score.",
      target: "Written to",
      computed: "Computed",
      standardises: (source: string) => `Standardises ${source}`,
      ability: (discrimination: string, difficulty: string) =>
        `Ability in the two-parameter logistic model, from ${discrimination} and ${difficulty} of each question`,
      itemsOf: "From",
      wholeTest: "The whole test",
      mean: "Mean",
      deviation: "Standard deviation",
      file: "A test made from a template brings its cohort scores. For an imported test, choose the JSON file that came with it. Its scores take the place of all stated here.",
      fileRule: "Choose a JSON file that lists cohort scores.",
      ofFile: "These are the scores of the file. They are not saved yet.",
      unchanged: "They are the same as those stated now.",
      changes: (targets: string) => `Other than now: ${targets}.`,
      adds: (targets: string) => `New: ${targets}.`,
      leavesOut: (targets: string) => `No longer stated: ${targets}.`,
      use: "Use these scores",
      refusedFile:
        "This test cannot take the scores of the file. Whoever wrote the file has to mend this:",
      lastComputation: "Last computation",
      computing: "Being computed.",
      onceClosed:
        "They are computed once the examination is closed and every response is marked.",
      awaited: "Every result waits for the cohort scores.",
      give: "Give the score that its result waits for. If it waits for none, correct the test, and rescore the examination.",
      itsResult: "The result of that attempt",
      written: (time: string) => `Written to every result ${time}.`,
      /** Of `count` candidates, 1 or more. */
      bounded: (count: number) =>
        count === 1
          ? "The score of 1 candidate lay beyond the lowest or the highest that the test allows, and is written as that."
          : `The scores of ${shown(count)} candidates lay beyond the lowest or the highest that the test allows, and are written as that.`,
      compares: (least: number, most: number) =>
        least === most
          ? `Standardised scores compare ${counted(most, "candidate")}.`
          : `Standardised scores compare from ${shown(least)} to ${counted(most, "candidate")}, those who had the part that each is of.`,
      /** Of `source`, whose `mean` and `deviation` stand in `formula`. */
      standardised: (
        formula: string,
        source: string,
        candidates: number,
        mean: string,
        deviation: string,
      ) =>
        `Computed as ${formula}. Over ${counted(candidates, "candidate")}, ${source} has the mean ${mean} and the standard deviation ${deviation}.`,
      newScale: "Cohort scores computed on a new scale",
      countsSince:
        "It counts every result as it stood then, with each mark, score from outside, withdrawal, and rescoring since the scale before.",
      /** Of the candidates that a scale was computed over, unlike or alike. */
      spread: (candidates: number, mean?: string, deviation?: string) =>
        mean === undefined || deviation === undefined
          ? `no difference among ${counted(candidates, "candidate")}`
          : `the mean ${mean} and the standard deviation ${deviation} over ${counted(candidates, "candidate")}`,
      withoutSpread: (source: string, candidates: number, mean: string) =>
        `Over ${counted(candidates, "candidate")}, ${source} does not differ, so the score is the mean of the scale, ${mean}.`,
      beyond: (bound: string) =>
        `That lies beyond what the test allows, so the score is ${bound}.`,
      ofEarlierScale:
        "The cohort scores were computed again without this candidate, so this score is of an earlier scale.",
      comparesFew: (few: number) =>
        `Among fewer than ${shown(few)} they say little: one right answer more can move them far.`,
      refusedAt: (time: string, reason: string) =>
        `${time} nothing was written: ${reason}`,
      /** Once results are released, of each that has no score yet. */
      refusedSince: (reason: string) =>
        `At least one result still waits for its cohort scores: ${reason} The others stand.`,
      refusals: {
        no_completed_attempts: "nobody completed an attempt.",
        source_missing:
          "one attempt has no value of the outcome standardised, or waits for a score it rests on.",
      },
      withoutWithdrawn:
        "Withdrawn candidates are left out from the next computation on.",
      computeAgain: "Compute them again",
      computeAgainTitle: "Compute the cohort scores again?",
      /** Once results are released, `released` of them where it is known. */
      computeAgainConsequences: (released?: number) =>
        `${released === undefined ? "Results are" : released === 1 ? "1 result is" : `${shown(released)} results are`} released. Their scores and ranks may change, and with them who passes. A score report whose scores change is withdrawn, with another in its place.`,
      reasonDescription:
        "Such as \u201cTwo candidates were withdrawn\u201d. Staff read it with each result.",
      asked: "They are being computed again.",
      awaitingMarks: (count: number) =>
        count === 1
          ? "1 attempt still waits for a mark. Mark it first."
          : `${shown(count)} attempts still wait for a mark. Mark them first.`,
    },
    rescoringProgress: (rescored: number, attempts: number, skipped: number) =>
      `Rescoring: ${shown(rescored)} of ${shown(attempts)} done.${skipped === 0 ? "" : ` ${shown(skipped)} stay as they were.`}`,
    isRescored: "The examination is being rescored.",
    untilRescored:
      "Until that is done, no result has a score, and none can be released.",
    computingCohortScores: "The cohort scores are being computed.",
    keysToCheck: {
      title: "Keys to check",
      check:
        "Before you release the results, check the key of each of these questions: the answer that is scored as right.",
      /** Once no result is left to release. */
      checkReleased:
        "The results are released. Check the key of each of these questions all the same: the answer that is scored as right.",
      /** Where candidates read their results as they end. */
      checkAtOnce:
        "Check the key of each of these questions, the answer that is scored as right: candidates read their results as soon as they end.",
      ifWrong: "If it is wrong, correct the question, then rescore.",
      /** To whoever may not rescore. */
      askIfWrong:
        "If it is wrong, ask an administrator to correct the question and rescore.",
      everyQuestion:
        "The sheet “Questions” of the results you download shows every question.",
      /** To whoever is told no question, as before the close. */
      askToCheck:
        "Ask someone who may read the questions to check these keys: candidates read their results as soon as they end.",
      isRight: "The key is right",
      confirmTitle: (question: string) => `Is the key of “${question}” right?`,
      confirmConsequences:
        "This cannot be taken back. The question leaves this list, and its key is in doubt no more until the question is corrected.",
      confirmed: (title: string) => `The key of “${title}” stays as it is.`,
      notInDoubt:
        "This question was corrected, or its key is not in doubt any more. Load the results again.",
      corrected: "This question was corrected.",
      ofAnother:
        "In most questions, a wrong answer was chosen more often than the right one. Perhaps these are the keys of another paper.",
      /** After how many keys are in doubt whose questions are not named. */
      untold: "Whoever may read the questions sees here which.",
      /** Before the questions that were not checked, `reasons` of each kind. */
      unchecked: (questions: string) => `Keys not checked: ${questions}.`,
      reasons: {
        few_candidates: (count: number) =>
          `${counted(count, "question")} with fewer than 30 scored answers`,
        scored_elsewhere: (count: number) =>
          `${counted(count, "question")} scored by a person or another program`,
        no_greatest_score: (count: number) =>
          `${counted(count, "question")} without a greatest number of points`,
        every_option_scores: (count: number) =>
          `${counted(count, "question")} of which every option gives points`,
        several_questions: (count: number) =>
          `${counted(count, "question")} scored together, as the gaps of one text are`,
      },
      counting: "The answers are being counted, to check the keys.",
      /** Before a release while they are. */
      unknown:
        "The answers are still being counted, so the keys are not checked yet.",
      share: (percent: string) => `${percent} right`,
      choseKey: (count: number, option: string) =>
        `${count === 0 ? "Nobody" : shown(count)} chose the key, ${option}.`,
      chose: (count: number, option: string) =>
        `${shown(count)} chose ${option}.`,
    },
    count: (count: number) => counted(count, "result"),
    lastRescoring: "Last rescoring:",
    changed: {
      title: "What the last rescoring changed",
      counts: (scores: number, ranks?: number) =>
        scores + (ranks ?? 0) === 0
          ? `No score${ranks === undefined ? "" : " and no rank"} changed`
          : `${counted(scores, "score")}${ranks === undefined ? "" : ` and ${counted(ranks, "rank")}`} changed`,
      /** How many no longer pass, and how many now do, which lead the list. */
      passes: (lost: number, gained: number) =>
        `First in the list: ${[
          ...(lost === 0
            ? []
            : [
                `${counted(lost, "result")} that passed before and ${lost === 1 ? "does" : "do"} not now`,
              ]),
          ...(gained === 0
            ? []
            : [
                `${counted(gained, "result")} that did not pass before and ${gained === 1 ? "does" : "do"} now`,
              ]),
        ].join(", then ")}.`,
      by: {
        item: (
          title: string,
          version: number,
          reason: string,
          time: string,
          name?: string,
        ) =>
          `The question “${title}” was rescored with version ${String(version)}${name === undefined ? "" : ` by ${name}`}, ${time}: “${reason}”.`,
        test: (
          title: string,
          version: number,
          reason: string,
          time: string,
          name?: string,
        ) =>
          `The test “${title}” was rescored with the scoring of version ${String(version)}${name === undefined ? "" : ` by ${name}`}, ${time}: “${reason}”.`,
      },
      annulled: (title: string, reason: string, time: string, name?: string) =>
        `Everyone who got the question “${title}” was given its points${name === undefined ? "" : ` by ${name}`}, ${time}: “${reason}”.`,
      together:
        "They ran at the same time, so this is what they changed together.",
      /** While the examination is rescored again. */
      ofBefore: "What follows is what the rescoring before this one changed.",
      seen: "Whoever has their result sees the new score, or, where the row says “Changed again since”, the one that stands now.",
      unseen: "No candidate has seen a score yet.",
      /** Where candidates may cancel a result, which they read to choose. */
      readToChoose:
        "No result is released yet, but candidates may have read their earlier score as they ended, to keep or cancel their result.",
      /** Where candidates may cancel a result, also after a release. */
      cancelled:
        "Tell whoever cancelled theirs, if its score changed, that the same code now shows the new one and lets them keep it.",
      nothing:
        "What a rescoring changed stands here once it has ended and the cohort scores, if there are any, are computed.",
      left: "Everyone whose result changed has left the examination.",
      /** Of results whose candidates were withdrawn or erased since. */
      noLongerListed: (count: number) =>
        `${counted(count, "of these results is", "of these results are")} no longer listed: the candidate has been withdrawn or erased since.`,
      since: "Changed again since",
      became: (before?: string, after?: string, name?: string) =>
        `${name === undefined ? "" : `${name}: `}${
          before === after
            ? `${name === undefined ? "Still" : "still"} ${String(after)}`
            : after === undefined
              ? `${String(before)}, none now`
              : before === undefined
                ? `${after}, none before`
                : `${before} to ${after}`
        }`,
      rank: (became: string) => `rank ${became}`,
      save: "Download what changed",
      file: "rescoring",
      before: (name: string) => `${name} before`,
      after: (name: string) => `${name} after`,
    },
    notRescoredCount: (count: number) =>
      `The rescoring left an old score in ${counted(count, "result")}.`,
    showNotRescored: "Show only these",
    showEveryResult: "Show every result",
    notRescored: {
      tried_more_than_once: (version: number) =>
        `This score is the one from before the rescoring with version ${String(version)}. The candidate tried the question more than once, and only the last answer is kept.`,
      shown_otherwise: (version: number) =>
        `This score is the one from before the rescoring with version ${String(version)}. That version would have shown the candidate other numbers or text than those they answered.`,
      answer_unreadable: (version: number) =>
        `The answer could not be read when the examination ended, so the rescoring with version ${String(version)} gave it no score.`,
    },
    notRescoredRemedies: {
      tried_more_than_once:
        "If the score is wrong, change the question so that it gives no hints between tries, and rescore. Every candidate is then scored by their last answer.",
      shown_otherwise:
        "If the score is wrong, give the question back the numbers and text the candidate saw, correct only how it is scored, and rescore.",
      answer_unreadable:
        "No version can score this answer. The page of the question can give everyone its points.",
    },
    rescoreAgain: (question: string) => `Correct ${question}`,
    replacements: "Rescored with",
    rescoreWith: (title: string) => `Rescore with “${title}”`,
    asking: {
      title: (title: string) => `Rescore with “${title}”?`,
      reasonDescription:
        "Such as \u201cThe key was B, and C is right\u201d. Staff read it with each result.",
      rules: { "/reason": "Enter a reason of 1 to 500 characters." },
      ofPassages: (titles: string) =>
        `Show ${titles} to whoever begins from now on?`,
      passageReasonDescription:
        "Such as \u201cThe passage named the wrong year\u201d. Staff read it with each result.",
      withoutPassages: (titles: string) =>
        `Whoever begins still reads the earlier version of ${titles} beside this question, until you use the corrected passage too.`,
    },
    rescoreConsequences:
      "The answers of everyone who has started are scored by what you choose, and released results change too. Candidates who have not started get the corrected version. Everyone else keeps the question as they saw it, and reads its corrected explanation once they finish: until then, one shown after each question stays the old one. Marks stay, but an answer whose mark it does not allow is marked again.",
    leavesEngineScore:
      "A score that a CAT engine computed, such as an ability, stays as it was. The results then show whose, and what to do.",
    changedSince: "Changed since this examination",
    correctedQuestion: "Question",
    correctedPassage: "Passage",
    correctedSet: "Question set",
    correctedTest: "Test",
    passageReaches:
      "Whoever begins from now on reads the corrected version. Whoever has begun keeps the one they began with, and no score changes.",
    correctedPassages: (titles: string) =>
      `With the corrected passage ${titles}: whoever begins from now on reads it, and whoever has begun keeps the one they began with.`,
    otherFiles:
      "With another picture, sound, or style in the instructions or the feedback of the test, for whoever begins from now on.",
    partsChanged: (parts: string) => `Changed: ${parts}.`,
    contentParts: {
      key: "the right answer",
      scoring: "its scoring",
      text: "its text or options",
      files: "a picture, sound, or other file",
      explanation: "the explanation",
      guide: "the guide for markers",
    },
    nothingChanged:
      "Nothing that candidates read and nothing that scores has changed.",
    isAgain: (version: number) => `This is version ${String(version)} again.`,
    isReplacedAgain: (version: number) =>
      `This is version ${String(version)} again, which a rescoring here has replaced.`,
    wasReplaced: "This version was used here, until a rescoring replaced it.",
    replacedFor: (reason: string, time: string, name?: string) =>
      `It was replaced${name === undefined ? "" : ` by ${name}`}, ${time}: “${reason}”.`,
    takesPoints:
      "Everyone has its points here. Rescoring with this takes them back.",
    putsBack: (titles: string) =>
      `It also puts back an earlier version of ${titles}. Look at the row of that question first.`,
    answeredBefore:
      "Whoever has started answered this question as it read before. If none of its answers was right then, give everyone its points instead, on the page of the question.",
    answeredBeforeOf: (titles: string) =>
      `Whoever has started answered ${titles} as before the change. If none of the answers was right then, give everyone the points instead, on the page of that question.`,
    usePassage: "Use the corrected passage",
    usePassageOf: (title: string) => `Use the corrected passage “${title}”`,
    goesOnWithEarlier:
      "This examination goes on with the earlier version. Another one can have the change.",
    passMarkMissing: "its pass mark, which is gone",
    everyonePasses:
      "Each result here says whether the candidate passed. For everyone to pass, give the test a pass mark that everyone reaches, such as 0, and rescore with that.",
    rescoredScoring: "The scoring of the test",
    correctedScoring: (changed: string) => `Scoring of the test: ${changed}`,
    scoringParts: {
      conversion_table: "conversion table",
      pass_mark: "pass mark",
      weight: "weight",
    },
    cannotBeUsed: (differences: string) =>
      `It cannot be used, because more than its scoring changed: ${differences}.`,
    differences: {
      questions: (place: string | undefined) =>
        place === undefined ? "its questions" : `the questions in ${place}`,
      arrangement: (place: string | undefined) =>
        place === undefined ? "its arrangement" : `the arrangement of ${place}`,
      time_limit: (place: string | undefined) =>
        place === undefined ? "its time limit" : `the time limit of ${place}`,
      text: (place: string | undefined) =>
        place === undefined ? "its text" : `the text of ${place}`,
      outcome_missing: (place = "") => `the score ${place}, which is gone`,
      outcome_kind: (place = "") =>
        `the score ${place}, which is of another kind`,
      responses: (place: string | undefined) =>
        place === undefined
          ? "the form of its answers"
          : `the form of the answers of ${place}`,
      marks: (place: string | undefined) =>
        place === undefined
          ? "the points of its marker"
          : `the points of the marker of ${place}`,
      passage: () => "its passage",
      points: (place: string | undefined) =>
        place === undefined ? "its points" : `the points of ${place}`,
      choice_missing: (place: string | undefined) =>
        place === undefined
          ? "points for an option that candidates did not have"
          : `points for an option of ${place} that candidates did not have`,
      content: (place: string | undefined) =>
        place === undefined
          ? "its content, which this test cannot present"
          : `the content of ${place}, which this test cannot present`,
    },
    changedMeanwhile:
      "Nothing was rescored: this has changed since you read it.",
    /** While what somebody else asked for goes on, which then names them. */
    rescoredBySomebody:
      "Somebody else is rescoring right now. Who, and why, stands here once that has ended.",
    shownAsNow: "The list is shown as it is now.",
    pointsChanged:
      "Its points changed, so it goes with the test: rescore with the test, once that has this version.",
    passageChanged:
      "It is about another passage now, so it goes with the test: rescore with the test, once that has this version.",
    correctedWithIt: (count: number) =>
      count === 1
        ? "With 1 corrected question that it holds."
        : `With ${String(count)} corrected questions that it holds.`,
    markedAgain: (count: number, given: string, gives: string) =>
      count === 1
        ? `1 answer was marked ${given}, and this version is marked ${gives}. It would have to be marked again.`
        : `${shown(count)} answers were marked ${given}, and this version is marked ${gives}. They would have to be marked again.`,
    annulledIn: (examination: string, reason: string) =>
      `Annulled in ${examination}: “${reason}” The page of the question can give everyone its points here too.`,
    openQuestion: "Open the question",
    openQuestionOf: (title: string) => `Open the question ${title}`,
    annulledElsewhere: "Annulled in another examination, but not here",
    correctedNotUsed: "Corrected since this examination, but not used here",
    putBackNotUsed:
      "Put back to an earlier version since this examination, but not used here",
    putBackToReplaced:
      "Put back since to a version that a rescoring here replaced",
    passagesNotUsed: "Whoever begins still reads the earlier version of",
    filesNotUsed:
      "Whoever begins still gets the earlier picture, sound, or style in the instructions or the feedback of the test.",
    setsNotUsed:
      "This examination goes on with the questions as they were in these sets, changed since",
    questionsCorrected: (count: number) =>
      `${counted(count, "question")} corrected since this examination, but not used here.`,
    questionsPutBack: (count: number) =>
      `${counted(count, "question")} put back to an earlier version since this examination, but not used here.`,
    scoringPutBack:
      "The scoring of the test was put back to an earlier version since this examination, but is not used here.",
    scoringCorrected:
      "The scoring of the test was corrected since this examination, but is not used here.",
    correctedUnchecked:
      "Whether a question was corrected or annulled since could not be checked. Open this page again before you release.",
    lookAtCorrected: "Look at it before releasing",
    askAboutCorrected: "Ask an administrator to look at it before you release.",
    useCorrection: "Look at it and rescore",
    noCorrection:
      "Nothing that this examination could still use has been corrected since.",
    openQuestions: "Open the questions of the test",
  },
};
