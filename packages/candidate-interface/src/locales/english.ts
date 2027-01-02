import { ENGLISH as FIRST } from "./first/english.ts";
import { SCORE_STRINGS } from "./score.ts";

/** The English strings, with those of the first load. */
export const ENGLISH = {
  ...FIRST,
  toEntry: "Enter a code again",
  refused: {
    title: "You were not let in",
    explanation: "If you do not know why, ask whoever gave you the code.",
  },
  waitingElsewhere: {
    title: "You are no longer waiting here",
    explanation:
      "Your code was replaced, or entered again in another tab or on another device. If that was not you, tell whoever gave you the code.",
  },
  admissionOver: {
    title: "This examination is no longer open",
    explanation:
      "If you took it, your answers are saved. If you did not, speak to whoever gave you the code.",
  },
  elsewhere: {
    title: "Your examination goes on elsewhere",
    explanation:
      "Your code was replaced, or entered again in another tab or on another device, so this page no longer shows your examination. If that was not you, tell whoever gave you the code now.",
  },
  /** Of the score board, where the examination has one. */
  scoreBoard: {
    /** On the start page, before the address of the board. */
    told: (number: string) =>
      `Your entry number is ${number}. Once your result is released, the number and your scores appear on a public score board, without your name. Anyone with its address can read it:`,
    /** On the end and result pages, with the link to the board. */
    yourNumber: (number: string) => `Your entry number: ${number}`,
    toBoard: "Open the score board",
  },
  /** Over the page of an entry in whose tab another code was opened. */
  otherCode: {
    title: (name: string) => `${name} is using this page`,
    explanation:
      "To go in with another code, close this tab first, and then open that code again.",
    goOn: (name: string) => `Go on as ${name}`,
  },
  closed: {
    title: "This examination is closed",
    notReleased:
      "The results are not released yet. Enter the same code again later.",
    notShown:
      "Its results are not shown here. Whoever gave you the code will tell you yours.",
    notTaken:
      "Nobody took it with this code, so there is no result. Ask whoever gave you the code what you can do now.",
  },
  attempt: {
    title: "Your examination",
    /** The player's button that ends the examination. */
    end: "End the examination",
  },
  waiting: {
    /** The title of the browser's tab. */
    title: "Waiting to start",
    heading: (name: string) => `Wait to be let in, ${name}.`,
    explanation:
      "Your invigilator will let you in soon, and then you press Start.",
    /** The explanation to a candidate whose attempt goes on. */
    resumes:
      "Your invigilator will let you go on soon. The examination opens here by itself, where you stopped, with every answer that was saved.",
    /** Said first where something limits the attempt's time. */
    timeGoesOn:
      "Unless your invigilator paused your examination, its time goes on while you wait: tell them that you are here.",
    identity: (name: string, reference: string) =>
      `${name}, ${reference}. Not you? Press nothing, and tell your invigilator.`,
    /** `until` is the last start, of whoever has not started. */
    offline: (until?: string) =>
      `This page gets no answer. You keep your place${until === undefined ? "" : ` until ${until}`}, and the page goes on by itself. If this lasts, check your network.`,
    /** Once the last start has passed. */
    offlineLate:
      "This page gets no answer, and the time to start has passed. Tell your invigilator, or whoever gave you the code.",
  },
  /** On a page of its own and on the pages that stay: whom to ask, and not why. */
  serviceSuspended: {
    title: "The service is suspended",
    explanation:
      "The service of the organisation that holds this examination is suspended for now. Ask whoever gave you the code what to do. Every answer already saved is kept.",
  },
  start: {
    heading: (name: string) => `You may start, ${name}.`,
    /** While the examination is suspended. */
    suspendedHeading: (name: string) => `Please wait, ${name}.`,
    /** Starts the attempt, and names the page in the browser's tab. */
    start: "Start",
    /** Why a press of Start did not start the attempt, by its reason. */
    notStarted:
      "It could not start. Tell your invigilator, then press Start again.",
    nothingPresented:
      "No part of this examination is open for you. Tell your invigilator, then press Start again.",
    suspended:
      "The examination is paused. This page tells you when it goes on. Then press Start.",
    startCodeWrong:
      "This start code is not the one announced. Check it, or ask your invigilator.",
    startCodeNotReleased:
      "The start code is not released yet. Wait until your invigilator announces it.",
    startCode: "Start code",
    announced: "Your invigilator announces it in the room.",
    /** Said instead where entries are admitted automatically. */
    automatic: {
      identity: (name: string, reference: string) =>
        `${name}, ${reference}. Not you? Press nothing, and tell whoever gave you the code.`,
      notStarted:
        "It could not start. Tell whoever gave you the code, then press Start again.",
      nothingPresented:
        "No part of this examination is open for you. Tell whoever gave you the code, then press Start again.",
    },
  },
  deviceCheck: {
    heading: {
      sound: "Check your sound",
      sound_and_microphone: "Check your sound and microphone",
    },
    listen:
      "Put on your headphones, or turn up your speakers, and play the sound. Start is shown once you have checked.",
    play: "Play the sound",
    playAgain: "Play it again",
    soundPlaying: "The sound is playing.",
    soundEnded: "The sound has ended.",
    soundQuestion: "Did you hear the sound?",
    heard: "Yes, I heard it",
    notHeard: "No",
    speak: (seconds: number) =>
      `Now record your voice for up to ${String(seconds)} seconds, after a short tone, and listen to it. The recording stays on this device, and is deleted when you leave this page.`,
    record: "Record",
    stop: "Stop",
    asking: "Allow the microphone when the browser asks.",
    recording: "Recording. Speak now.",
    /** Shown while the recording goes, and not said. */
    secondsLeft: (seconds: number) =>
      `${String(seconds)} ${seconds === 1 ? "second" : "seconds"} left`,
    playingBack: "Your recording is playing.",
    playedBack: "Your recording has ended.",
    playBackAgain: "Play the recording again",
    voiceQuestion: "Did you hear your voice?",
    passed: {
      sound: "Your sound works.",
      sound_and_microphone: "Your sound and microphone work.",
    },
    soundNotHeard:
      "The sound was not heard. Check that your headphones are connected and the volume is up, then check again.",
    voiceNotHeard:
      "Your voice was not heard. Check that your microphone is connected and on, then check again.",
    refused:
      "The microphone is not allowed. Allow it for this page in the browser, by the sign beside its address, then check again.",
    missing:
      "No microphone was found. Connect one, or allow the browser to use it in the settings of your device, then check again.",
    tell: "Tell your invigilator.",
    again: "Check again",
    goOn: "Go on without the check",
    skipped: "You go on without the check.",
    /** Said instead where entries are admitted automatically. */
    automatic: { tell: "Tell whoever gave you the code." },
  },
  end: {
    quitSafeExamBrowser: "Leave Safe Exam Browser",
    ended: "Done.",
    timeElapsed: "Your time is up.",
    terminated: "Your examination was ended for you.",
    over: "The examination is over.",
    moved: "You were moved to another examination.",
    /** The heading `end` where every answer is saved. */
    allSaved: (end: string) => `${end} All your answers are saved.`,
    /** Said when an answer may not have arrived before the end. */
    savedKept:
      "Every answer saved before the end is kept. One that had not arrived by then is not.",
    askWhy: "If you do not know why, ask whoever gave you the code.",
    /** Where the CAT engine of the last questions failed. */
    cutShort: "Your examination ended early because of a failure.",
    askWhatFollows:
      "The next questions could not be chosen. Ask whoever gave you the code what happens next.",
  },
  choice: {
    keep: "Keep the result",
    cancel: "Cancel the result",
    confirmation: "Cancel this result?",
    until: (closes?: string) =>
      `You can choose until the examination closes${closes === undefined ? "" : `, ${closes}`}. If you do not choose, the result is kept.`,
    /** Said beside both choices, and in the confirmation of a cancel. */
    consequence:
      "A cancelled result is not released. You can undo this only if a correction changes your score later.",
    confirm: "Yes, cancel the result",
    back: "Go back",
    kept: "You kept this result.",
    cancelled: "You cancelled this result. It will not be released.",
    /** Above the result once a rescoring has changed it since. */
    reopened:
      "You cancelled this result. The scores of this examination were computed again since, and yours changed. The result stays cancelled unless you keep it, now or with the same code until your score changes again.",
    tooLate:
      "This result was not cancelled: the examination has closed, and the result is kept.",
    /** Above the result as it is now, which is offered again. */
    changed:
      "This result changed after you read it, so your choice was not saved. Choose again.",
    scoredAgain:
      "The scores of this examination were computed again, so your choice was not saved. Read your result again, and choose.",
  },
  result: {
    ...SCORE_STRINGS.en,
    /** The title of the browser's tab. */
    title: "Your result",
    /** Heads one of several results, that of the attempt completed at `time`. */
    heading: (time: string) => `Your result of ${time}`,
    completedAt: (time: string) => `Completed on ${time}`,
    corrected: (time: string) => `This result was corrected on ${time}.`,
    /** In the place of a value that rests on a score still awaited. */
    awaitsMark: "Awaiting a mark",
    awaitingMarks:
      "Some answers are still to be marked, so this result may change. The same code shows it later.",
    /** In the place of a value that rests on another score, as of an interview. */
    stillToCome: "Still to come",
    awaitingScore:
      "One of your scores is still to come, so this result may change. The same code shows it later.",
    /** In the place of a value of a result whose scores are computed again. */
    beingComputed: "Being computed",
    /** In the place of a value that never came. */
    noScore: "No score",
    withoutScore:
      "No score could be computed from your answers. Ask whoever gave you the code what happens now.",
    computedAgain:
      "The scores of this examination are being computed again. The same code shows yours later.",
    cutShort:
      "A failure ended part of this examination early. Ask whoever gave you the code what that means for this result.",
    rank: (rank: string, ranked: string) => `Rank ${rank} of ${ranked}`,
    rankSoFar: (rank: string, ranked: string) =>
      `Rank ${rank} of ${ranked} so far`,
    /** Beside a rank, where each may make several attempts. */
    rankedBy: {
      first: "By each person's first attempt.",
      last: "By each person's last attempt.",
    },
    rankOpenUntil: (closes?: string) =>
      `It may change until the examination closes${closes === undefined ? "" : `, ${closes}`}.`,
    /** After the close, while `count` results, `shown`, are not ranked yet. */
    rankAwaits: (count: number, shown: string) =>
      `${
        count === 0
          ? "It may still change."
          : `${shown} ${count === 1 ? "result is" : "results are"} still to come, so it may change.`
      } The same code shows the final rank later.`,
    /** Beside a final rank that was another before. */
    rankChanged: (time: string) =>
      `Your place among those ranked changed on ${time}.`,
    /** The same where there is a cut, which alone may have changed. */
    standingChanged: (time: string) =>
      `Your rank, or whether you are within the cut, changed on ${time}.`,
    rankToCome: "Your rank is still to come. The same code shows it later.",
    /** Before the label of the cut. */
    withinCut: "You are within the cut",
    outsideCut: "You are outside the cut",
    cutRule: (organization: string) =>
      `${organization} applies this rule to the ranks of this examination.`,
    /** Outside the cut, at any rank. */
    cutUnmet:
      "It counts only those who also meet what it asks for besides the rank, such as the least score to pass. You do not.",
    review: "See my answers",
    /** The same, where it shows the solutions too. */
    reviewWithSolutions: "See the answers and explanations",
    attemptsLeft: (left: number) =>
      left === 1
        ? "You can take it once more, with the same code."
        : `You can take it ${String(left)} more times, with the same code.`,
    unavailable:
      "Your answers could not be opened. Try again in a moment. If this lasts, check your network.",
    report: "Download the score report",
    /** The name of the file it is saved as, without its extension. */
    reportFile: (number: string) => `Score report ${number}`,
    reportReplaces: (number: string, time: string) =>
      `This score report replaces report ${number}, which was withdrawn on ${time} and no longer holds.`,
    reportPending: "A score report is issued once this result is final.",
    noReport:
      "No score report is issued for this result: your examination was ended for you.",
    noReportWithoutScore: "No score report is issued without a score.",
    reportUnprintable:
      "The score report holds letters that cannot be printed. Ask whoever gave you the code to have them written in Latin letters.",
    reportWithdrawn:
      "This score report was withdrawn. Enter the same code again to see your result as it is now.",
    reportFailed:
      "The score report could not be downloaded. Try again in a moment. If this lasts, check your network.",
    /** In Safe Exam Browser. */
    reportElsewhere:
      "Download the score report in your own browser, with the same code.",
  },
  review: {
    title: "Your answers",
    toResult: "Back to the result",
  },
};
