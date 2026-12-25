/** A language of the candidate interface. */
export type Language = "en" | "id";

/** A page that says something: its heading, and what it says. */
export interface Message {
  readonly title: string;
  readonly explanation: string;
}

/**
 * The interface strings of the pages that the first load shows: the entry
 * page, and the pages that say something.
 */
export interface FirstStrings {
  /** The product's name, which ends every page's title. */
  readonly product: string;
  /** Names the choice of the language of the pages. */
  readonly language: string;
  /** Each language with a locale, as it names itself. */
  readonly languages: Readonly<Record<Language, string>>;
  /** Shown while a page is loading, once that has lasted for a second. */
  readonly reading: string;
  /** The entry page. */
  readonly entry: {
    readonly title: string;
    /** Names the field of the access code. */
    readonly accessCode: string;
    /** Says what happens once the code is whole, before it does. */
    readonly description: string;
    /** Shown while the code is checked. */
    readonly entering: string;
    /** Enters with the code, for who does not want to wait for it. */
    readonly enter: string;
    /** Enters again with the same code, or asks again what was not answered. */
    readonly retry: string;
    /** Shown for a code that lacks `missing` of its symbols. */
    readonly incomplete: (missing: number) => string;
    /** Shown for a code no entry has. */
    readonly unknownCode: string;
    /** Shown for a code whose examination opens at `time`. */
    readonly notOpen: (time: string) => string;
    /**
     * Shown for a code whose entry was moved to another examination, which
     * opens at `time` and whose title follows.
     */
    readonly moved: (time: string) => string;
    /** Shown for a code whose entry was withdrawn from the examination. */
    readonly withdrawn: string;
    /** Shown for a code whose entry has made every attempt it may make. */
    readonly noAttemptLeft: string;
    /** Shown when the assessment platform does not answer. */
    readonly unavailable: string;
    /** Shown once the page may read the entry no more, 12 hours on. */
    readonly expired: string;
    /**
     * Shown for a code entered outside Safe Exam Browser, in which the
     * examination is taken.
     */
    readonly safeExamBrowser: string;
    /** Opens Safe Exam Browser with the examination's configuration. */
    readonly openSafeExamBrowser: string;
    /** What to do where Safe Exam Browser is not installed. */
    readonly withoutSafeExamBrowser: string;
  };
  /** Leads back to the entry page. */
  readonly toEntry: string;
  /** The entry was refused. */
  readonly refused: Message;
  /** The access code was entered again elsewhere. */
  readonly waitingElsewhere: Message;
  /** The examination admits no candidate any more. */
  readonly admissionOver: Message;
  /** The attempt was taken up in another browser. */
  readonly elsewhere: Message;
  /** The examination is closed, and no result can be read. */
  readonly closed: {
    readonly title: string;
    /** The result is not released. */
    readonly notReleased: string;
    /** The examination shows its candidates no result. */
    readonly notShown: string;
  };
  /** The assessment platform does not answer. */
  readonly unanswered: Message;
}

/**
 * The interface strings of the pages of a candidate whose access code is
 * accepted, which load with them.
 */
export interface EnteredStrings {
  /** The attempt in the player. */
  readonly attempt: {
    readonly title: string;
    /** The player's button that ends the examination. */
    readonly end: string;
  };
  /** The waiting page. */
  readonly waiting: {
    /** The title of the browser's tab. */
    readonly title: string;
    /** The heading, which names who waits. */
    readonly heading: (name: string) => string;
    readonly explanation: string;
    /** The explanation to a candidate whose attempt goes on. */
    readonly resumes: string;
    /**
     * Names who waits or starts, and says what to do when it is someone
     * else.
     */
    readonly identity: (name: string, reference: string) => string;
    /** Shown while the assessment platform does not answer. */
    readonly offline: string;
    /** Where the result is read once staff release it. */
    readonly resultReleased: string;
    /** Where the result is read as the attempt ends. */
    readonly resultAtEnd: string;
    /** Where the result is not read here. */
    readonly resultTold: string;
    /** Heads the result of an earlier attempt, completed at `time`. */
    readonly earlier: (time: string) => string;
  };
  /**
   * The operator has suspended the organisation, on a page of its own and on
   * the pages that stay: whom to ask, and not why.
   */
  readonly serviceSuspended: Message;
  /** The start page. */
  readonly start: {
    /** The heading, which names who may start. */
    readonly heading: (name: string) => string;
    /** Says when the time begins. */
    readonly explanation: string;
    /** Starts the attempt, and names the page in the browser's tab. */
    readonly start: string;
    /** Why a press of Start did not start the attempt, by its reason. */
    readonly notStarted: string;
    readonly suspended: string;
    readonly startCodeWrong: string;
    readonly startCodeNotReleased: string;
    /** The field of the start code, and who gives it. */
    readonly startCode: string;
    readonly announced: string;
    /**
     * Where entries are admitted automatically: what the candidate whose
     * details these are not does, and whom they tell that the examination
     * did not start.
     */
    readonly automatic: {
      readonly identity: (name: string, reference: string) => string;
      readonly notStarted: string;
    };
  };
  /**
   * The device check of the start page, by the check where its words
   * differ: of the sound alone, or of the sound and the microphone.
   */
  readonly deviceCheck: {
    readonly heading: Readonly<
      Record<"sound" | "sound_and_microphone", string>
    >;
    /** What to do to check the sound, and that Start follows the check. */
    readonly listen: string;
    /** Plays the sample sound, and plays it again. */
    readonly play: string;
    readonly playAgain: string;
    /** Said as the sample sound plays, and as it ends. */
    readonly soundPlaying: string;
    readonly soundEnded: string;
    readonly soundQuestion: string;
    /** The answers to whether the candidate heard what was played. */
    readonly heard: string;
    readonly notHeard: string;
    /** What to do to check the microphone, for up to `seconds`. */
    readonly speak: (seconds: number) => string;
    /** Starts and stops the recording. */
    readonly record: string;
    readonly stop: string;
    /** Said while the browser asks for the microphone. */
    readonly asking: string;
    /** Said as the recording begins. */
    readonly recording: string;
    /** Shown while it goes, and not said. */
    readonly secondsLeft: (seconds: number) => string;
    /** Said as the recording plays back, and as it ends. */
    readonly playingBack: string;
    readonly playedBack: string;
    /** Plays the recording again. */
    readonly playBackAgain: string;
    readonly voiceQuestion: string;
    /** Said once the check is passed, which shows Start. */
    readonly passed: Readonly<Record<"sound" | "sound_and_microphone", string>>;
    /** Why the check failed, and what to do. */
    readonly soundNotHeard: string;
    readonly voiceNotHeard: string;
    readonly refused: string;
    readonly missing: string;
    /** Whom to tell of a failed check. */
    readonly tell: string;
    /** Takes the check again. */
    readonly again: string;
    /** Goes on without the check, which shows Start. */
    readonly goOn: string;
    /** Said once the candidate goes on without the check. */
    readonly skipped: string;
    /** Where entries are admitted automatically: whom to tell. */
    readonly automatic: { readonly tell: string };
  };
  /** How the attempt ended, each a heading. */
  readonly end: {
    /** Leaves Safe Exam Browser, once nothing remains to be done. */
    readonly quitSafeExamBrowser: string;
    /** The candidate ended it. */
    readonly ended: string;
    /** Its time ran out. */
    readonly timeElapsed: string;
    /** It was ended for the candidate. */
    readonly terminated: string;
    /** The examination ended. */
    readonly over: string;
    /** The heading `end` where every answer is saved. */
    readonly allSaved: (end: string) => string;
    /** Said when an answer may not have arrived before the end. */
    readonly savedKept: string;
    /** Whom to ask why an attempt was ended. */
    readonly askWhy: string;
    /** What comes next where the candidate will read a result. */
    readonly readLater: string;
    /** What comes next where the candidate will read none here. */
    readonly toldLater: string;
  };
  /** The choice to keep or cancel a result, and what was chosen. */
  readonly choice: {
    /** Keeps the result. */
    readonly keep: string;
    /** Asks to cancel the result, which is confirmed next. */
    readonly cancel: string;
    /** The heading of the confirmation of a cancel. */
    readonly confirmation: string;
    /** What a cancel does, said beside both choices and in its confirmation. */
    readonly consequence: string;
    /** Cancels the result. */
    readonly confirm: string;
    /** Goes back from the confirmation to both choices. */
    readonly back: string;
    /** Says that the candidate kept the result. */
    readonly kept: string;
    /** Says that the candidate cancelled the result. */
    readonly cancelled: string;
  };
  /** The result page. */
  readonly result: {
    /** The title of the browser's tab. */
    readonly title: string;
    /** When an attempt was completed. */
    readonly completedAt: (time: string) => string;
    /** Names the score of a test that declares no outcome for candidates. */
    readonly score: string;
    /** Follows a score that has a maximum. */
    readonly of: (maximum: string) => string;
    /** A true and a false value of an outcome. */
    readonly yes: string;
    readonly no: string;
    /** In the place of a value that rests on a score still awaited. */
    readonly awaitsMark: string;
    /** Says that a result awaiting a mark may still change. */
    readonly awaitingMarks: string;
    /** The candidate's rank among those ranked. */
    readonly rank: (rank: string, ranked: string) => string;
    /** When the rank is shown, before the close. */
    readonly rankFrom: (time: string) => string;
    /** Whether the candidate is within the cut, before its label. */
    readonly withinCut: string;
    readonly outsideCut: string;
    /** Says that the cut applies the testing programme's rule. */
    readonly cutRule: string;
    /** Opens the review of an attempt. */
    readonly review: string;
    /** Shown when the review could not be opened. */
    readonly unavailable: string;
    /** Opens the score report of a result. */
    readonly report: string;
    /** Why a result has no score report: it is not final yet. */
    readonly reportPending: string;
    /** Why a result has no score report: its attempt was terminated. */
    readonly noReport: string;
    /** Shown when the score report could not be opened. */
    readonly reportUnavailable: string;
  };
  /** The review of an attempt. */
  readonly review: {
    readonly title: string;
    readonly toResult: string;
  };
}

/** The interface strings of every page. */
export type Strings = FirstStrings & EnteredStrings;

/** The interface strings `Held` in one language, by default those of every page. */
export interface Locale<Held = Strings> {
  /** The language of the strings, as a BCP 47 language tag. */
  readonly language: Language;
  readonly strings: Held;
}
