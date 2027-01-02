/**
 * The strings in English about candidates, which load with the screens
 * that show them.
 */
import { counted, shown } from "../english.ts";

export const ENGLISH = {
  register: "Add a candidate",
  name: "Name",
  reference: "Number",
  referenceDescription:
    "What your organisation knows them by, such as a student number. No two candidates have the same.",
  submit: "Add",
  rules: {
    "/name":
      "Enter a name of 1 to 200 characters that does not start with =, +, -, or @.",
    "/reference":
      "Enter a number of 1 to 100 characters that does not start with =, +, -, or @.",
  },
  /** Of a group. */
  groupRules: {
    "/name":
      "Enter a name of 1 to 200 characters that does not start with =, +, -, or @. Leave out semicolons (;), which stand between two groups in a list.",
  },
  registered: (name: string) => `${name} is added.`,
  groups: "Groups",
  startsWith: "Find by the start of a name or number",
  hasNeeds: "has access needs",
  none: "Nobody is here yet. Enter a list of candidates, or add them one by one.",
  noMatch: "Nobody's name or number starts with this.",
  importTitle: "Enter a list of candidates",
  importNote:
    "At most 10,000 candidates. Whoever is here already takes the groups of their line, and leaves any other.",
  /** The name of an empty list. */
  fileName: "candidates",
  toImport: (count: number) => `${counted(count, "candidate")} to enter`,
  import: (count: number) => `Enter ${counted(count, "candidate")}`,
  notYet: (file: string) => `Nothing of ${file} has been entered yet.`,
  changedSince:
    "Someone changed a candidate of this list after you opened it, so nothing is entered. Check what the list would change now, then go on.",
  wouldImport: {
    created: (count: number) => `${shown(count)} new.`,
    renamed: (count: number) =>
      `${counted(count, "gets", "get")} another name.`,
    regrouped: (count: number) =>
      `${counted(count, "takes the groups of their line, and leaves", "take the groups of their line, and leave")} any other.`,
    unchanged: (count: number) => `${shown(count)} the same as here.`,
  },
  imported: {
    created: (count: number) => `${shown(count)} added.`,
    changed: (count: number) => `${shown(count)} changed.`,
    unchanged: (count: number) => `${shown(count)} as they were.`,
  },
  otherNames: (count: number) =>
    `${counted(count, "number is", "numbers are")} somebody else's here`,
  becomes: (before: string, after: string) => `${before} becomes ${after}`,
  replaceNames: (count: number) =>
    `Rename ${count === 1 ? "this candidate" : `these ${shown(count)} candidates`}`,
  replaceNamesConsequence: (reports: number) =>
    `Every result of theirs shows the new name.${
      reports === 0
        ? ""
        : ` ${counted(reports, "score report is", "score reports are")} withdrawn, and issued again.`
    }`,
  replaceNamesRule:
    "Tick this if they are the same people. If not, give them other numbers in the file.",
  examinationsTaken: "Examinations",
  tookNone: "They have taken none.",
  detailsHeading: "Name and number",
  detailsConsequence:
    "A score report that shows the earlier ones is withdrawn, and issued again.",
  photo: "Photo",
  photoHeld: "A photo is held.",
  noPhoto: "No photo is held.",
  photoShown:
    "It is shown to those who admit them, from the day before each examination until it closes.",
  choosePhoto: "Choose a photo",
  photoFile:
    "A JPEG or PNG. A copy of 400 pixels is stored, without where or when it was taken.",
  photoRule: "Choose a JPEG or PNG.",
  photoToStore: "The photo to be stored",
  notAPhoto: "This file shows no photo.",
  storePhoto: "Store the photo",
  replacePhoto: "Replace the photo",
  photoStored: "The photo is stored.",
  removePhoto: "Remove the photo",
  removePhotoTitle: (name: string) => `Remove the photo of ${name}?`,
  removePhotoConsequences:
    "It is erased at once. Those who admit them see none until another is stored.",
  photoRemoved: "The photo is removed.",
  /** Of the photos of many candidates at once. */
  photos: {
    link: "Photos",
    title: "Photos of candidates",
    lead: (most: number) =>
      `Name each photo after its candidate's number, such as 2027-0042.jpg. JPEG or PNG, at most ${shown(most)} at once.`,
    choose: "Choose photos",
    tooMany: (most: number, count: number) =>
      `Choose at most ${shown(most)} at once. These are ${shown(count)}.`,
    reading: (read: number, count: number) =>
      `${shown(read)} of ${counted(count, "photo is", "photos are")} read.`,
    stored: (count: number) =>
      `${counted(count, "photo is", "photos are")} stored.`,
    leftOut: (count: number) =>
      `${counted(count, "file is", "files are")} left out`,
    leftOutRule: "Correct them, and choose those files alone again.",
    nobody: "No candidate has this number.",
    second: (first: string, name: string) =>
      `${first} is already here for ${name}.`,
    lacking: "Without a photo",
    lackingNote: "Candidates in an examination that is not closed yet.",
    nobodyLacks:
      "Everyone in an examination that is not closed yet has a photo.",
    toStore: (count: number) => `${counted(count, "photo")} to store`,
    toReplace: (count: number) =>
      `${counted(count, "replaces", "replace")} the photo held.`,
    notYet: "Nothing is stored yet.",
    store: (count: number) => `Store ${counted(count, "photo")}`,
    storing: (stored: number, count: number) =>
      `${shown(stored)} of ${counted(count, "photo is", "photos are")} stored.`,
    compare: "Compare each face with the name",
    replaces: "Replaces the photo held",
  },
  copy: "Download everything about them",
  copyPurpose:
    "For a candidate who asks for their data. The results of an examination are in it once they are released.",
  erase: "Erase everything about them",
  eraseTitle: (name: string, reference: string) =>
    `Erase ${name}, ${reference}?`,
  eraseConsequences:
    "This erases their name, number, photo, and access needs, their access codes, what was written down about them, and every answer, mark, result, and score report of theirs: whoever checks the number of a report no longer finds it. A test they have open ends without a result. Nothing brings any of it back. The scores and ranks of everyone else stay as they are.",
  isErased: (name: string) => `${name} is erased, with every result.`,
  groupsPurpose: "Candidates who are entered together, such as a class.",
  noGroups: "There is no group yet.",
  newGroup: "New group",
  groupName: "Name",
  createGroup: "Create the group",
  renameGroup: "Name of the group",
  renameGroupDescription:
    "A file that still names the earlier one creates a group of that name.",
  deleteGroup: "Delete the group",
  deleteGroupTitle: (name: string) => `Delete the group ${name}?`,
  deleteGroupConsequences:
    "The candidates in it stay, and so does every examination they are entered in. Nothing brings the group back.",
  groupDeleted: (name: string) => `The group ${name} is deleted.`,
  members: "In this group",
  noMembers: "Nobody is in this group yet.",
  remove: "Remove",
  removeMember: (name: string) => `Remove ${name}`,
  memberRemoved: (name: string) =>
    `${name} is out of the group. They stay in the examinations they are entered in.`,
  addMembers: "Add candidates",
  found: "Candidates found",
  add: "Add",
  addMember: (name: string) => `Add ${name}`,
  addShown: (count: number) => `Add all ${shown(count)} shown`,
  membersAdded: (count: number) =>
    count === 0
      ? "Already in the group."
      : `${counted(count, "candidate")} added. An examination that this group was entered in before takes them once you add the group there again.`,
};
