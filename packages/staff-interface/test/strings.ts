/**
 * All that the interface shows in each of its languages, for a test that goes
 * from one part of it to another.
 */
import {
  ENGLISH as PLAYER,
  INDONESIAN as PLAYER_IN_INDONESIAN,
} from "@provatia/player-components/locales";

import { ENGLISH as ACCESS_NEEDS } from "../src/locales/access-needs/english.ts";
import { INDONESIAN as NEEDS_IN_INDONESIAN } from "../src/locales/access-needs/indonesian.ts";
import { ENGLISH as ACCOUNT } from "../src/locales/account/english.ts";
import { INDONESIAN as ACCOUNT_IN_INDONESIAN } from "../src/locales/account/indonesian.ts";
import { ENGLISH as CANDIDATES } from "../src/locales/candidates/english.ts";
import { INDONESIAN as CANDIDATES_IN_INDONESIAN } from "../src/locales/candidates/indonesian.ts";
import { ENGLISH } from "../src/locales/english.ts";
import { ENGLISH as EXAMINATIONS } from "../src/locales/examinations/english.ts";
import { INDONESIAN as EXAMINATIONS_IN_INDONESIAN } from "../src/locales/examinations/indonesian.ts";
import { INDONESIAN } from "../src/locales/indonesian.ts";
import { ENGLISH as FORMULA_EDITOR } from "../src/locales/formula-editor/english.ts";
import { INDONESIAN as FORMULA_EDITOR_IN_INDONESIAN } from "../src/locales/formula-editor/indonesian.ts";
import { ENGLISH as ITEM_BANK } from "../src/locales/item-bank/english.ts";
import { INDONESIAN as ITEM_BANK_IN_INDONESIAN } from "../src/locales/item-bank/indonesian.ts";
import { ENGLISH as LIST_ENTRY } from "../src/locales/list-entry/english.ts";
import { INDONESIAN as LIST_ENTRY_IN_INDONESIAN } from "../src/locales/list-entry/indonesian.ts";
import { ENGLISH as NEW_TEST } from "../src/locales/new-test/english.ts";
import { INDONESIAN as NEW_TEST_IN_INDONESIAN } from "../src/locales/new-test/indonesian.ts";
import { ENGLISH as QUESTION } from "../src/locales/question/english.ts";
import { INDONESIAN as QUESTION_IN_INDONESIAN } from "../src/locales/question/indonesian.ts";
import { ENGLISH as SETTINGS } from "../src/locales/settings/english.ts";
import { INDONESIAN as SETTINGS_IN_INDONESIAN } from "../src/locales/settings/indonesian.ts";
import { ENGLISH as TEXT_EDITOR } from "../src/locales/text-editor/english.ts";
import { INDONESIAN as TEXT_EDITOR_IN_INDONESIAN } from "../src/locales/text-editor/indonesian.ts";

export const ALL_ENGLISH = {
  ...ENGLISH,
  ...ACCOUNT,
  ...EXAMINATIONS,
  ...ITEM_BANK,
  ...SETTINGS,
  candidates: CANDIDATES,
  listEntry: LIST_ENTRY,
  accessNeeds: ACCESS_NEEDS,
  newTest: NEW_TEST,
  question: QUESTION,
  textEditor: TEXT_EDITOR,
  formulaEditor: FORMULA_EDITOR,
  /** What the player shows in a preview. */
  player: PLAYER,
};

/** All strings, in one language. */
export type AllStrings = typeof ALL_ENGLISH;

export const ALL_INDONESIAN: AllStrings = {
  ...INDONESIAN,
  ...ACCOUNT_IN_INDONESIAN,
  ...EXAMINATIONS_IN_INDONESIAN,
  ...ITEM_BANK_IN_INDONESIAN,
  ...SETTINGS_IN_INDONESIAN,
  candidates: CANDIDATES_IN_INDONESIAN,
  listEntry: LIST_ENTRY_IN_INDONESIAN,
  accessNeeds: NEEDS_IN_INDONESIAN,
  newTest: NEW_TEST_IN_INDONESIAN,
  question: QUESTION_IN_INDONESIAN,
  textEditor: TEXT_EDITOR_IN_INDONESIAN,
  formulaEditor: FORMULA_EDITOR_IN_INDONESIAN,
  player: PLAYER_IN_INDONESIAN,
};
