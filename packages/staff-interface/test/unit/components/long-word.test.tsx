import type { ReactNode } from "react";
import { expect, onTestFinished, test } from "vitest";
import { page } from "vitest/browser";

import "@provatia/tokens/tokens.css";
import { Button } from "../../../src/components/button.tsx";
import { CheckboxGroup } from "../../../src/components/checkbox-group.tsx";
import "../../../src/components/components.css";
import { Notice } from "../../../src/components/notice.tsx";
import { Row } from "../../../src/components/rows.tsx";
import "../../../src/staff.css";
import { brokenWords, showScreen } from "../../support.tsx";

/** At twice the text size wider than a phone in every font. */
const LONG_WORD = "mempertanggungjawabkannya";

/** What shows the word, each as a screen holds it. */
const PARTS: readonly (readonly [name: string, part: ReactNode])[] = [
  ["a heading", <h1 key="">{LONG_WORD}</h1>],
  [
    "the button beside a heading",
    <div key="" className="staff-head">
      <h1>Title</h1>
      <div className="staff-actions">
        <Button>{LONG_WORD}</Button>
      </div>
    </div>,
  ],
  [
    "the name and a choice of a group",
    <CheckboxGroup
      key=""
      label={LONG_WORD}
      options={[{ value: "a", label: LONG_WORD, description: LONG_WORD }]}
      value={[]}
    />,
  ],
  [
    "the name of fields that belong together",
    <fieldset key="" className="staff-group">
      <legend>
        <h2>{LONG_WORD}</h2>
      </legend>
    </fieldset>,
  ],
  [
    "a row and what it holds",
    <Row key="" title={LONG_WORD} value={LONG_WORD}>
      {LONG_WORD}
    </Row>,
  ],
  [
    "a notice",
    <Notice key="">
      <div>
        <p>{LONG_WORD}</p>
      </div>
    </Notice>,
  ],
  [
    "a fact and its name",
    <dl key="" className="staff-facts">
      <dt>{LONG_WORD}</dt>
      <dd>{LONG_WORD}</dd>
    </dl>,
  ],
];

/** Makes the window as wide as a phone, with text at 200%. */
async function enlargeOnPhone(): Promise<void> {
  await page.viewport(320, 640);
  document.documentElement.style.fontSize = "200%";
  onTestFinished(() => {
    document.documentElement.style.fontSize = "";
  });
}

/** platform/staff-interface/accessibility#Text enlarged on a phone */
test("a fact stands under its name where a word of either finds no room beside the other", async () => {
  await enlargeOnPhone();
  const { host } = showScreen(
    <main className="staff-main">
      <dl className="staff-facts">
        <dt>Komentar</dt>
        <dd>menjawab semua yang ditanyakan</dd>
      </dl>
    </main>,
  );
  await expect.element(page.getByText("Komentar")).toBeVisible();
  expect(brokenWords(host)).toEqual([]);
});

/** platform/staff-interface/accessibility#Text enlarged on a phone */
test.for(PARTS)(
  "a word longer than the line breaks in %s, 320 pixels wide with text at 200%%",
  async ([, part]) => {
    await enlargeOnPhone();
    showScreen(part);
    await expect.element(page.getByText(LONG_WORD).first()).toBeVisible();
    expect(document.documentElement.scrollWidth).toBe(320);
  },
);
