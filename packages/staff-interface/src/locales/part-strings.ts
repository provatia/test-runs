/**
 * The strings that load with the part of the interface that alone shows them,
 * or with each of those that share them.
 */
import { importedOnce } from "./imported-once.ts";
import type { Language } from "./locale.ts";
import { useLanguage } from "./localization.tsx";

/** The strings of a part, by the language they are in. */
interface PartStrings<Strings> {
  /** The strings in the screen's language. */
  readonly useStrings: () => Strings;
  /** Loads the strings in `language`, once. */
  readonly load: (language: Language) => Promise<Strings>;
}

/** The strings of `Part`, in one language. */
type StringsOf<Part> =
  Part extends PartStrings<infer Strings> ? Strings : never;

/** The strings that `en` and `id` import, those of English giving the shape. */
function partStrings<Strings>(
  en: () => Promise<{ readonly ENGLISH: Strings }>,
  id: () => Promise<{ readonly INDONESIAN: NoInfer<Strings> }>,
): PartStrings<Strings> {
  const strings = {
    en: importedOnce(async () => (await en()).ENGLISH),
    id: importedOnce(async () => (await id()).INDONESIAN),
  };
  return {
    useStrings: () => strings[useLanguage()].use(),
    load: (language) => strings[language].begin(),
  };
}

export const accessNeedsStrings = partStrings(
  () => import("./access-needs/english.ts"),
  () => import("./access-needs/indonesian.ts"),
);
export type AccessNeedsStrings = StringsOf<typeof accessNeedsStrings>;

export const accountStrings = partStrings(
  () => import("./account/english.ts"),
  () => import("./account/indonesian.ts"),
);
export type AccountStrings = StringsOf<typeof accountStrings>;

export const candidatesStrings = partStrings(
  () => import("./candidates/english.ts"),
  () => import("./candidates/indonesian.ts"),
);
export type CandidatesStrings = StringsOf<typeof candidatesStrings>;

export const examinationsStrings = partStrings(
  () => import("./examinations/english.ts"),
  () => import("./examinations/indonesian.ts"),
);
export type ExaminationsStrings = StringsOf<typeof examinationsStrings>;

export const formulaEditorStrings = partStrings(
  () => import("./formula-editor/english.ts"),
  () => import("./formula-editor/indonesian.ts"),
);
export type FormulaEditorStrings = StringsOf<typeof formulaEditorStrings>;

export const itemBankStrings = partStrings(
  () => import("./item-bank/english.ts"),
  () => import("./item-bank/indonesian.ts"),
);
export type ItemBankStrings = StringsOf<typeof itemBankStrings>;

export const listEntryStrings = partStrings(
  () => import("./list-entry/english.ts"),
  () => import("./list-entry/indonesian.ts"),
);
export type ListEntryStrings = StringsOf<typeof listEntryStrings>;

export const newTestStrings = partStrings(
  () => import("./new-test/english.ts"),
  () => import("./new-test/indonesian.ts"),
);

export const questionStrings = partStrings(
  () => import("./question/english.ts"),
  () => import("./question/indonesian.ts"),
);
export type QuestionStrings = StringsOf<typeof questionStrings>;

export const settingsStrings = partStrings(
  () => import("./settings/english.ts"),
  () => import("./settings/indonesian.ts"),
);
export type SettingsStrings = StringsOf<typeof settingsStrings>;

export const textEditorStrings = partStrings(
  () => import("./text-editor/english.ts"),
  () => import("./text-editor/indonesian.ts"),
);
export type TextEditorStrings = StringsOf<typeof textEditorStrings>;
