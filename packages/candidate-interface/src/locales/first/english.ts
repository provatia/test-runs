/** The English strings of the pages that the first load shows. */
export const ENGLISH = {
  /** Shown once loading has lasted for a second. */
  reading: "Loading. If this lasts, check your network.",
  entry: {
    title: "Enter the examination",
    accessCode: "Code on your slip",
    description: "As soon as the code is complete, you go in.",
    entering: "Checking the code",
    /** Enters with the code, for who does not want to wait for it. */
    enter: "Enter",
    /** Enters again with the same code, or asks again what was not answered. */
    retry: "Try again",
    incomplete: (missing: number) =>
      `The code has 12 letters and digits. ${missing === 1 ? "1 is" : `${String(missing)} are`} missing.`,
    unknownCode:
      "This code is not known. Check it, or ask whoever gave you the code.",
    notOpen: (time: string, room?: string) =>
      `Your turn is from ${time}${room ? `, in the room ${room}` : ""}. Enter the code again then.`,
    /** The title of the other examination follows. */
    moved: (time: string) =>
      `This code is no longer used, as you were moved to another examination. Ask whoever gave you the code for the new one. Your turn is from ${time}:`,
    /** `wait` as "in 1 hour 35 minutes", or "now". */
    begins: (wait: string) => `Your turn begins ${wait}.`,
    withdrawn:
      "You are no longer registered for this examination. If you do not know why, ask whoever gave you the code.",
    noAttemptLeft:
      "You have already taken this examination, and your answers are saved. If its results are released to you, the same code shows yours.",
    terminated:
      "Your examination was ended for you, and your answers are saved. You have no other attempt. If you do not know why, ask whoever gave you the code.",
    unavailable:
      "The code could not be checked. Try again in a moment. If this lasts, check your network. Your code is still here.",
    /** Also what a candidate reads who was erased, of which nobody is told. */
    unknownToken:
      "A code entered here lasts 12 hours at most. Enter yours again to go on. If it is no longer known, ask whoever gave you the code.",
    safeExamBrowser:
      "This examination is taken in Safe Exam Browser. Open it with the link below, and enter your code there.",
    openSafeExamBrowser: "Open Safe Exam Browser",
    withoutSafeExamBrowser:
      "If nothing opens, Safe Exam Browser is not installed on this computer: tell whoever gave you the code.",
    otherConfiguration:
      "This Safe Exam Browser was not opened for this examination. Tell whoever gave you the code.",
    otherVersion:
      "This examination does not accept this version of Safe Exam Browser. Tell whoever gave you the code.",
  },
  unanswered: {
    title: "This page could not be loaded",
    explanation:
      "Try again in a moment. If this lasts, check your network. Every answer already saved is kept.",
  },
};
