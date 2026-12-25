import { ENGLISH as FIRST } from "./first/english.ts";

/** The English strings, with those of the first load. */
export const ENGLISH = {
  ...FIRST,
  attempt: {
    title: "Your examination",
    /** The player's button that ends the examination. */
    end: "End the examination",
  },
  waiting: {
    /** The title of the browser's tab. */
    title: "Waiting to start",
    heading: (name: string) => `You are in, ${name}.`,
    explanation:
      "Your invigilator will let you in soon. Then you press Start, and only then does your time begin.",
    /** The explanation to a candidate whose attempt goes on. */
    resumes:
      "Your invigilator will let you go on soon. The examination opens here by itself, where you stopped, with every answer that was saved.",
    identity: (name: string, reference: string) =>
      `${name}, ${reference}. Not you? Press nothing, and tell your invigilator.`,
    offline:
      "This page gets no answer. You keep your place, and the page goes on by itself. If this lasts, check your network.",
    resultReleased:
      "Once your result is released, the same code shows it here.",
    resultAtEnd: "Your result is shown here as soon as you end.",
    resultTold:
      "Your result is not shown here: whoever gave you the code will tell you.",
    /** Heads the result of an earlier attempt, completed at `time`. */
    earlier: (time: string) => `Your result of ${time}`,
  },
  /** On a page of its own and on the pages that stay: whom to ask, and not why. */
  serviceSuspended: {
    title: "The service is suspended",
    explanation:
      "The service of the organisation that holds this examination is suspended for now. Ask whoever gave you the code what to do. Every answer already saved is kept.",
  },
  start: {
    heading: (name: string) => `You may start, ${name}.`,
    explanation: "Your time begins when you press Start.",
    /** Starts the attempt, and names the page in the browser's tab. */
    start: "Start",
    /** Why a press of Start did not start the attempt, by its reason. */
    notStarted:
      "It could not start. Tell your invigilator, then press Start again.",
    suspended: "The examination is paused. Press Start once it goes on.",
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
      `Now record your voice for up to ${String(seconds)} seconds, and listen to it. The recording stays on this device, and is deleted when you leave this page.`,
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
    /** The heading `end` where every answer is saved. */
    allSaved: (end: string) => `${end} All your answers are saved.`,
    /** Said when an answer may not have arrived before the end. */
    savedKept:
      "Every answer saved before the end is kept. One that had not arrived by then is not.",
    askWhy: "If you do not know why, ask whoever gave you the code.",
    readLater:
      "You may close this page. To see your result once it is released, enter the same code here again.",
    toldLater:
      "You may close this page. Your result is not shown here: whoever gave you the code will tell you.",
  },
  choice: {
    keep: "Keep the result",
    cancel: "Cancel the result",
    confirmation: "Cancel this result?",
    /** Said beside both choices, and in the confirmation of a cancel. */
    consequence:
      "A cancelled result is never released, and the choice cannot be undone.",
    confirm: "Cancel the result for good",
    back: "Go back",
    kept: "You kept this result.",
    cancelled: "You cancelled this result. It will never be released.",
  },
  result: {
    /** The title of the browser's tab. */
    title: "Your result",
    completedAt: (time: string) => `Completed on ${time}`,
    /** Names the score of a test that declares no outcome for candidates. */
    score: "Score",
    of: (maximum: string) => `of ${maximum}`,
    yes: "Yes",
    no: "No",
    /** In the place of a value that rests on a score still awaited. */
    awaitsMark: "Awaiting a mark",
    awaitingMarks:
      "Some answers are still to be marked, so this result may change. The same code shows it later.",
    rank: (rank: string, ranked: string) => `Your rank: ${rank} of ${ranked}`,
    rankFrom: (time: string) =>
      `Your rank is shown here from ${time}, when the examination closes.`,
    /** Before the label of the cut. */
    withinCut: "You are within the cut",
    outsideCut: "You are outside the cut",
    cutRule:
      "The cut marks the ranks that this rule of the testing programme passes to its next stage. It is no decision of the programme's owner.",
    review: "See my answers",
    unavailable:
      "Your answers could not be opened. Try again in a moment. If this lasts, check your network.",
    report: "Open the score report",
    reportPending: "A score report is issued once this result is final.",
    noReport:
      "No score report is issued for this result: your examination was ended for you.",
    reportUnavailable:
      "The score report could not be opened. Try again in a moment. If this lasts, check your network.",
  },
  review: {
    title: "Your answers",
    toResult: "Back to the result",
  },
};
