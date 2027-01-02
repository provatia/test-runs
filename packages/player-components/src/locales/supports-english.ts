import type { SupportStrings } from "./locale.js";

/** The names of the supports, and the words of their cards, in English. */
export const ENGLISH_SUPPORTS: SupportStrings = {
  "high-contrast": "High contrast",
  "layout-single-column": "Single column",
  "line-reader": "Line reader",
  "answer-masking": "Choice masking",
  captions: "Captions",
  "long-description": "Long descriptions",
  "additional-directions": "Additional directions",
  "audio-description": "Audio descriptions",
  braille: "Braille",
  "glossary-on-screen": "Glossary",
  "keyboard-directions": "Keyboard directions",
  "keyword-translation": "Translations",
  "linguistic-guidance": "Language guidance",
  "sign-language": "Sign language",
  "simplified-graphics": "Simplified graphics",
  "simplified-language-portions": "Simplified language",
  tactile: "Tactile guidance",
  transcript: "Transcripts",
  spoken: "Read-aloud",
  "screen-reader": "Start recordings myself",
  "spell-checker-on-screen": "Spell checking",
  "note-taking-on-screen": "Notes",
  cards: {
    download: (file) => `Download ${file}`,
    downloadFailed: (file) =>
      `The file “${file}” could not be downloaded. Try again.`,
    glossary: (term) => ["Definition of ", term],
  },
};
