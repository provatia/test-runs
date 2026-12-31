/** The keys that the fields of an author call up on a device used by touch. */
import { expect, test } from "vitest";
import { userEvent } from "vitest/browser";

import { ENGLISH as ITEM_BANK } from "../../../src/locales/item-bank/english.ts";
import { ENGLISH as QUESTION } from "../../../src/locales/question/english.ts";
import {
  type Draft,
  newDraft,
  sectionOf,
} from "../../../src/screens/item-bank/assembly/draft.ts";
import { AssemblyEditor } from "../../../src/screens/item-bank/assembly/editor.tsx";
import { answerRequests, showScreen } from "../../support.tsx";
import { open } from "../screens/item-bank/question/support.tsx";

/** platform/staff-interface/accessibility#Number below 0 typed on a telephone */
test("a right number calls up every key, and the points of its question those of decimals", async () => {
  const { labelled } = await open();
  await userEvent.selectOptions(labelled(QUESTION.kind), "typed");
  expect(labelled(QUESTION.accepted(1)).inputMode).toBe("text");
  expect(labelled(QUESTION.points).inputMode).toBe("decimal");
});

/** platform/staff-interface/accessibility#Number below 0 typed on a telephone */
test("the points to pass a test or a section call up every key, and a score to pass out of 100 those of decimals", async () => {
  const { assembly: words } = ITEM_BANK;
  answerRequests(() => ({ data: [] }));
  const items = [{ key: "first", item: "itm_1", version: undefined }];
  const section = { ...sectionOf([]), items, passScore: "-2" };
  const keysOf = (scale: Draft["scale"]) => {
    const { host } = showScreen(
      <AssemblyEditor
        draftKey={crypto.randomUUID()}
        initial={{ ...newDraft(words.proposed, [section]), scale }}
        known={new Map()}
        submitLabel={words.submitNew}
      />,
    );
    return () =>
      ["pass_score", "section-pass-score-0"].map(
        (name) =>
          host.querySelector<HTMLInputElement>(`[name="${name}"]`)?.inputMode,
      );
  };
  await expect.poll(keysOf("points")).toEqual(["text", "text"]);
  await expect.poll(keysOf("out_of_100")).toEqual(["decimal", "text"]);
});
