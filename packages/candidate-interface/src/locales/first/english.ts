/** The English strings of the pages that the first load shows. */
export const ENGLISH = {
  product: "Provatia",
  language: "Language",
  /** The names of the languages, each in its own language. */
  languages: { en: "English", id: "Bahasa Indonesia" },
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
      `This code is no longer used, as you were moved to another examination. Ask whoever gave you the code for the new one. It opens on ${time}:`,
    withdrawn:
      "You are no longer registered for this examination. If you do not know why, ask whoever gave you the code.",
    noAttemptLeft:
      "You have already taken this examination, and your answers are saved. If its results are released to you, the same code shows yours.",
    terminated:
      "Your examination was ended for you, and your answers are saved. You have no other attempt. If you do not know why, ask whoever gave you the code.",
    unavailable:
      "The code could not be checked. Try again in a moment. If this lasts, check your network. Your code is still here.",
    expired:
      "It is more than 12 hours since your code was entered here. Enter it again to go on.",
    safeExamBrowser:
      "This examination is taken in Safe Exam Browser. Open it with the link below, and enter your code there.",
    openSafeExamBrowser: "Open Safe Exam Browser",
    withoutSafeExamBrowser:
      "If nothing opens, Safe Exam Browser is not installed on this computer: tell whoever gave you the code.",
  },
  toEntry: "Enter a code again",
  refused: {
    title: "You were not let in",
    explanation: "If you do not know why, ask whoever gave you the code.",
  },
  waitingElsewhere: {
    title: "You are waiting on another page",
    explanation:
      "Your code was entered again, in another tab or on another device, and you are waiting there. If that was not you, tell whoever gave you the code.",
  },
  admissionOver: {
    title: "This examination is no longer open",
    explanation:
      "If you took it, your answers are saved. If you did not, speak to whoever gave you the code.",
  },
  elsewhere: {
    title: "Your examination goes on elsewhere",
    explanation:
      "It was opened on another device or in another browser, so this page no longer shows it. If that was not you, tell whoever gave you the code now.",
  },
  closed: {
    title: "This examination is closed",
    notReleased:
      "The results are not released yet. Enter the same code again later.",
    notShown:
      "Its results are not shown here. Whoever gave you the code will tell you yours.",
  },
  unanswered: {
    title: "This page could not be loaded",
    explanation:
      "Try again in a moment. If this lasts, check your network. Every answer already saved is kept.",
  },
};
