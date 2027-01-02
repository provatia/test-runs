/** The strings in English about any list that is entered from a file. */
import { counted, shown } from "../english.ts";

export const ENGLISH = {
  title: "Enter a list",
  steps: "How a list is entered",
  empty: "1. Fill in this empty list",
  emptyNote: (columns: string) => `An Excel file with the columns ${columns}.`,
  downloadEmpty: "Download the empty list",
  filled: "2. Enter the one you filled in",
  filledNote: "Excel or CSV.",
  own: "A list of your own will do too, with columns such as “Student ID” and “Full name”.",
  enter: "Enter the list",
  reading: "The list is being read.",
  unreadable:
    "No list can be read from this file. Save it as an Excel workbook, .xlsx, and choose that.",
  noRows: "The file has no line below the names of its columns.",
  toCorrect: (count: number) => `${counted(count, "line")} to correct`,
  ofLines: (count: number, file: string, taken?: string) =>
    `Of ${counted(count, "line")} in ${file}. ${taken ?? "Nothing has been entered yet."}`,
  nothingEntered: (file: string) =>
    `${file} was read. Nothing has been entered yet.`,
  row: "Line",
  column: "Column",
  content: "What stands there",
  accepted: "What may stand there",
  others: (count: number) => `And ${shown(count)} more.`,
  chooseCorrected: "Choose the corrected file",
  missing: "The file needs this column",
  once: "Only one column may have this heading",
  alsoAt: (row: number) => `This number stands in line ${shown(row)} too`,
  shortened:
    "The number with all its digits. Format the column as text, then type or paste the numbers again",
  formulaError:
    "What belongs here. The formula of this cell gives an error instead",
  date: "What belongs here. The spreadsheet took it for a date. Format the column as text, then type it again",
  broken:
    "Groups on one line, with ; between two. A line break or a tab in this cell leaves open where a group ends",
  quote: 'A text with " is saved between two of them, as in an Excel file',
  /** Of a table that shows how a list was read. */
  firstLines: "The first lines of the list, and its last",
  /** How many stand between the first lines and the last. */
  between: (count: number) => `And ${shown(count)} more between them.`,
  /** A column by its name here and what the file calls it. */
  named: (name: string, heading: string) => `${name} (${heading})`,
  hidden: (count: number) =>
    `${counted(count, "line that the file hides is", "lines that the file hides are")} among them.`,
  notRead: (parts: string) => `Not read: ${parts}.`,
  unread: {
    heading: (name: string) => `“${name}”`,
    column: (letters: string) => `column ${letters}`,
    sheet: (name: string) => `sheet “${name}”`,
  },
  headings: {
    reference: "Number",
    name: "Name",
    groups: "Groups",
    room: "Room",
    context_values: "Parts they chose",
    email_address: "Email address",
    roles: "Roles",
    examination: "Examination",
  },
  rules: {
    reference: "1 to 100 characters, the first none of = + - @",
    name: "1 to 200 characters, the first none of = + - @",
    groups:
      "Names of groups, with ; between two, none starting with = + - @, or nothing. A file names at most 1,000 groups",
    room: "1 to 100 characters, the first none of = + - @, or nothing",
  },
};
