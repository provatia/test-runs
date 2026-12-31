/** The English strings of the text editor, which load with it. */
export const ENGLISH = {
  toolbar: (text: string) => `Markup of ${text}`,
  styles: {
    strong: "Bold",
    em: "Italic",
    underline: "Underline",
    sup: "Superscript",
    sub: "Subscript",
  },
  insert: "Insert",
  formula: "Formula",
  picture: "Picture",
  sound: "Sound",
  video: "Video",
  /** What stands under a part that has no button. */
  kept: "Kept as it is",
  storing: "Storing the file.",
  fileRule:
    "Take a picture that is a JPEG or a PNG of at most 10 MB, a sound that is an MP3, M4A, or WAV of at most 50 MB, or a video that is an MP4 of at most 95 MB.",
  describe: (number: number, count: number) =>
    count === 1
      ? "Description of the picture"
      : `Description of picture ${String(number)}`,
  describePurpose: "What it shows, for those who cannot see it.",
  describeRule: "Say what it shows, for those who cannot see it.",
  decorates: (number: number, count: number) =>
    count === 1
      ? "It only decorates"
      : `Picture ${String(number)} only decorates`,
  bulletedList: "Bulleted list",
  numberedList: "Numbered list",
  table: "Table",
  addRow: "Add a row",
  addColumn: "Add a column",
  deleteRow: "Remove the row",
  deleteColumn: "Remove the column",
  toggleHeaders: "Headings in the first row",
  deleteTable: "Remove the table",
  languageOfWords: "Language of the selected words",
  languageOfParagraph: "Language of this paragraph",
  languageOfText: "Same as the whole text",
  unreadFormula:
    "A part of a formula is missing or is not known here. Press the formula to complete it, or take it out.",
  unmarked: "Select words of one paragraph first.",
  leftOut: {
    picture: "The picture was left out. Insert it here from a file of its own.",
    table: "The table was left out, and its words are kept.",
    media:
      "The sound or the video was left out. Insert it here from a file of its own.",
    kept: "What was kept as it is there was put in as its words.",
    strike: "The strike-through was left out.",
    color:
      "The colour or the highlight was left out. Mark the words otherwise, such as with an underline.",
  },
};
