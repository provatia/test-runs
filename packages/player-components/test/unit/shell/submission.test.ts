import { expect, test } from "vitest";

import { itemMarkup } from "../../../samples/items.ts";
import {
  type ProvatiaSubmission,
  SubmitItemEvent,
} from "../../../src/index.ts";
import {
  ENGLISH_LATER,
  INDONESIAN,
  INDONESIAN_LATER,
} from "../../../src/locales/index.ts";
import "../../../src/shell/later-components.ts";
import { placeInPage } from "../../placed-item.ts";

const WORDS = ENGLISH_LATER.submission;

/** The markup of an item that shows `feedback` below its question. */
function showing(...feedback: readonly string[]): string {
  return itemMarkup(
    `<p>Which planet is nearest the Sun?</p>${feedback
      .map(
        (shown, index) =>
          `<qti-feedback-block outcome-identifier="SHOWN" show-hide="show" identifier="F${String(index)}"><qti-content-body>${shown}</qti-content-body></qti-feedback-block>`,
      )
      .join("")}`,
  );
}

/** The submission of an item of `markup` that holds a question. */
async function placeSubmission(
  given: Partial<ProvatiaSubmission> = {},
): Promise<ProvatiaSubmission> {
  const submission = document.createElement("provatia-submission");
  Object.assign(submission, {
    markup: showing(),
    asks: true,
    shows: true,
    ...given,
  });
  placeInPage(submission);
  await submission.updateComplete;
  return submission;
}

/** What the status of `submission` says, to a screen reader too. */
function said(submission: ProvatiaSubmission): string | undefined {
  return submission.shadowRoot
    ?.querySelector('[role="status"]')
    ?.textContent.replace(/\s+/g, " ")
    .trim();
}

/** The control of `submission`, and what describes it. */
function control(submission: ProvatiaSubmission) {
  const button = submission.shadowRoot?.querySelector("button");
  const described = button?.getAttribute("aria-describedby");
  return {
    button,
    isOffered:
      button != null && button.getAttribute("aria-disabled") !== "true",
    described:
      described == null
        ? undefined
        : submission.shadowRoot?.getElementById(described)?.textContent,
  };
}

test("the control says how many checks are left, that the last makes the answer final, and that it is", async () => {
  const submission = await placeSubmission({ left: undefined });
  const shown = [];
  for (const given of [
    {},
    { left: 3 },
    { left: 1 },
    { left: 0, isClosed: true },
  ]) {
    Object.assign(submission, given);
    await submission.updateComplete;
    const { isOffered, described } = control(submission);
    shown.push([isOffered, described]);
  }
  expect(shown).toEqual([
    [true, undefined],
    [true, "Tries left: 3"],
    [true, WORDS.last],
    [false, WORDS.final],
  ]);
});

test("a check that can show nothing has no control and no count, and a final answer is still said to be final", async () => {
  const submission = await placeSubmission({ shows: false, left: 1 });
  const says = () => submission.shadowRoot?.querySelector("#left")?.textContent;
  expect([control(submission).button, says()]).toEqual([null, undefined]);
  submission.isClosed = true;
  await submission.updateComplete;
  expect([control(submission).button, says()]).toEqual([null, WORDS.final]);
});

test("the control asks for one submission through no interaction, and for none while one is under way or the answer is final", async () => {
  const submission = await placeSubmission({ locale: INDONESIAN });
  const asked: unknown[] = [];
  submission.addEventListener(SubmitItemEvent.type, ({ interaction }) => {
    asked.push(interaction);
  });
  const { button } = control(submission);
  expect(button?.textContent.trim()).toBe(INDONESIAN_LATER.submission.check);
  button?.click();
  expect(asked).toEqual([undefined]);
  for (const given of [{ busy: true }, { busy: false, isClosed: true }]) {
    Object.assign(submission, given);
    await submission.updateComplete;
    button?.click();
  }
  expect(asked).toHaveLength(1);
  // The focus stays where the candidate pressed.
  expect(submission.shadowRoot?.activeElement).toBe(button);
});

/** player/shell#Explanation told */
test("the status says that the answer is checked with the feedback that came into the question alone, formulas and all, until the answer changes", async () => {
  const submission = await placeSubmission({
    left: 2,
    markup: showing("<p>Read it twice.</p>"),
  });
  expect(said(submission)).toBe("");
  const formula =
    '<math xmlns="http://www.w3.org/1998/Math/MathML"><msup><mi>x</mi><mn>2</mn></msup></math>';
  Object.assign(submission, {
    markup: showing(
      "<p>Read it twice.</p>",
      `<p>Not yet: it is ${formula}.</p>`,
    ),
    submissions: 1,
    isChecked: true,
    left: 1,
  });
  await expect
    .poll(() => said(submission))
    .toBe(`${WORDS.checked} Not yet: it is x². ${WORDS.last}`);
  submission.isChecked = false;
  await submission.updateComplete;
  expect(said(submission)).toBe("");
});

/** player/shell#Answer changed while it is checked */
test("the status says that the answer before the change is checked, with its feedback, where the candidate changed it meanwhile", async () => {
  const submission = await placeSubmission({ left: 3 });
  Object.assign(submission, {
    markup: showing("<p>Not right.</p>"),
    submissions: 1,
    isCheckedBefore: true,
    left: 2,
  });
  await expect
    .poll(() => said(submission))
    .toBe(`${WORDS.checkedBefore} Not right. ${WORDS.left(2)}`);
  submission.locale = INDONESIAN;
  await expect
    .poll(() => said(submission))
    .toContain(INDONESIAN_LATER.submission.checkedBefore);
});

/** player/shell#Hint told */
test("an item that asks nothing has no control, and a status that tells the feedback of a submission", async () => {
  const submission = await placeSubmission({ asks: false });
  expect(control(submission).button).toBeNull();
  Object.assign(submission, {
    markup: showing("<p>Open the second door.</p>"),
    submissions: 1,
  });
  await expect.poll(() => said(submission)).toBe("Open the second door.");
});
