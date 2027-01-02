/** The strings of the access needs in English. */
import { SIGN_LANGUAGES } from "../sign-languages/english.ts";

/** What stands beside a support that needs content of its own. */
const IN_QUESTIONS = "Shows only where a question holds it.";

export const ENGLISH = {
  heading: "Access needs",
  none: "None is stated, such as more time or larger text.",
  purpose:
    "Every examination they start from now on follows this. Where one gives them a time of their own for a time limit, that counts in place of more time from here.",
  ownTimes:
    "These give them a time of their own, which counts in place of more time from here:",
  earlyEnds:
    "In these, everyone may have to stop before the time or breaks of this candidate are over. Whoever may change the settings of the examination can let everyone stop later:",
  everyoneStops: (end: string) => `Everyone stops ${end}`,
  change: "Change the access needs",
  save: "Save the access needs",
  saved: "Their access needs are saved.",
  remove: "Remove the access needs",
  removed: "Their access needs are removed.",
  time: "More time",
  timeDescription:
    "For every time limit of an examination, unless they have a time of their own for it.",
  times: {
    none: "None",
    quarter: "A quarter as much again",
    half: "Half as much again",
    double: "Twice the time",
    share: "Another percentage",
    minutes: "A number of minutes",
    unlimited: "No time limit",
  },
  share: "More time, in per cent",
  shareDescription: "50 is half as much again.",
  shareRule: "Enter a number from 0.",
  minutes: "Minutes added to each time limit",
  minutesRule: "Enter a whole number from 0.",
  breaks: "May take breaks",
  breaksDescription:
    "They pause the test and return by themselves. The examination says how long.",
  interfaceLanguage: "Language of the buttons and messages",
  interfaceLanguageDescription: "The questions stay in their own language.",
  ownChoice: "As usual",
  more: (given: number) =>
    given === 0 ? "More supports" : `More supports, ${String(given)} given`,
  start: (support: string) => `${support}: how it starts`,
  starts: {
    active: "On from the start",
    offered: "They may turn it on",
  },
  supports: {
    "text-appearance": { label: "Larger text" },
    "high-contrast": { label: "High contrast" },
    spoken: {
      label: "Reading aloud",
      description: "A voice of their browser reads the question.",
    },
    "screen-reader": {
      label: "Uses a screen reader",
      description:
        "Recordings wait until they press Play, so that they do not start while the screen reader speaks.",
    },
    magnification: {
      label: "Everything larger",
      description: "Pictures included.",
    },
    "invert-display-polarity": { label: "Light text on a dark ground" },
    "line-reader": {
      label: "Line reader",
      description: "A band marks the line they read.",
    },
    "layout-single-column": {
      label: "One column",
      description: "A passage stands above its question, never beside it.",
    },
    "answer-masking": {
      label: "Covered options",
      description: "They uncover the options one by one.",
    },
    "spell-checker-on-screen": { label: "Spell checking" },
    "note-taking-on-screen": { label: "Notes on highlighted text" },
    "glossary-on-screen": {
      label: "Explanations of words",
      description: IN_QUESTIONS,
    },
    "keyword-translation": {
      label: "Translations of words",
      description: IN_QUESTIONS,
    },
    captions: { label: "Captions of videos", description: IN_QUESTIONS },
    transcript: {
      label: "Transcripts of sounds and videos",
      description: IN_QUESTIONS,
    },
    "sign-language": { label: "Sign language", description: IN_QUESTIONS },
  },
  oneOfTwo: (other: string) =>
    `Only one of the two can be chosen. Clear “${other}” first.`,
  fontSize: "Size of the text, in points",
  fontSizeDescription: "12 is the size without this support.",
  zoom: "How many times as large",
  aboveZeroRule: "Enter a number above 0.",
  language: "Language",
  chooseLanguage: "Choose a language",
  languageRule: "Choose the language.",
  signLanguages: SIGN_LANGUAGES,
  /** The needs in a line, each a phrase that begins with a small letter. */
  phrases: {
    quarter: "a quarter as much time again",
    half: "half as much time again",
    double: "twice the time",
    share: (percent: string) => `${percent}% more time`,
    minutes: (minutes: number) =>
      minutes === 1 ? "1 more minute" : `${String(minutes)} more minutes`,
    unlimited: "no time limit",
    breaks: "breaks",
    interfaceLanguage: (languages: string) =>
      `buttons and messages in ${languages}`,
    inLanguage: (support: string, language: string) =>
      `${support} (${language})`,
    mayTurnOn: (supports: string) => `may turn on: ${supports}`,
  },
  alsoStated: "The PNP document also states:",
  alsoProhibited: "The PNP document also turns off:",
  kept: "This is kept when the needs change.",
  document: "PNP document",
  documentPurpose:
    "A file from another system that states the needs. It replaces those above.",
  documentFile: "An XML file of at most 64 KiB.",
  documentRule: "Choose a PNP document in the QTI 3 profile.",
  addDocument: "Add the document",
  replaceDocument: "Replace the document",
};
