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
  registered: (name: string) => `${name} is added.`,
  groups: "Groups",
  startsWith: "Find by the start of a name or number",
  hasNeeds: "has access needs",
  none: "Nobody is here yet. Import a file of candidates, or add them one by one.",
  noMatch: "Nobody's name or number starts with this.",
  importNotes: [
    "A number that is not here yet adds a candidate. One that is here takes the name and the groups of its line.",
    "Names of groups stand between semicolons, and a group that is new is created.",
  ],
  fileDescription: "A CSV file of at most 10,000 candidates.",
  imported: {
    created: (count: number) => `${shown(count)} added.`,
    changed: (count: number) => `${shown(count)} changed.`,
    unchanged: (count: number) => `${shown(count)} as they were.`,
  },
  toList: "See the candidates",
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
    "A JPEG or PNG of at most 10 MB. A copy of 400 pixels is stored, without where or when it was taken.",
  photoRule: "Choose a JPEG or PNG of at most 10 MB.",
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
  erase: "Erase everything about them",
  eraseTitle: (name: string, reference: string) =>
    `Erase ${name}, ${reference}?`,
  eraseConsequences:
    "Their name, number, and access needs are erased, and every answer, mark, and result of theirs. Nothing brings them back.",
  isErased: (name: string) => `${name} is erased, with every result.`,
  groupsPurpose: "Candidates who are entered together, such as a class.",
  noGroups: "There is no group yet.",
  newGroup: "New group",
  groupName: "Name",
  groupRules: { "/name": "Enter a name of 1 to 200 characters." },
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
  memberRemoved: (name: string) => `${name} is out of the group.`,
  addMembers: "Add candidates",
  found: "Candidates found",
  add: "Add",
  addMember: (name: string) => `Add ${name}`,
  addShown: (count: number) => `Add all ${shown(count)} shown`,
  membersAdded: (count: number) =>
    count === 0
      ? "Already in the group."
      : `${counted(count, "candidate")} added.`,
};
