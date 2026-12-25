/** The words of highlights and notes in English. */
export const ENGLISH_HIGHLIGHTS = {
  /** Names the item's text while the candidate chooses words in it. */
  choosing: "Choose the words to highlight",
  keys: "Select the words in the text, and press Highlight again. Or choose them by the keys: the left and right arrows move by a word, the up and down arrows by a line, and Shift adds to the choice. Enter highlights, Escape stops.",
  highlighted: (text: string) => `Highlighted: ${text}`,
  removed: "Highlight taken off.",
  full: (most: number) =>
    `No more highlights can be made: an attempt holds at most ${most.toLocaleString("en")}.`,
  nothing: "There is no text to highlight.",
  /** Names the control of a highlight, and the next one with a note. */
  named: (text: string) => `Highlight “${text}”`,
  noted: (text: string) => `Highlight “${text}”, with a note`,
  note: "Note",
  noteFull: (most: number) =>
    `A note holds at most ${most.toLocaleString("en")} characters.`,
  onDevice:
    "Notes stay on this device. They do not follow the test to another.",
  remove: "Take the highlight off",
  close: "Close",
};
