import { expect, onTestFinished, test } from "vitest";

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

/** player/shell#Answer checked */
test("while the answer that stands is checked, the control says that it waits for another, and how often that can be checked", async () => {
  const submission = await placeSubmission({
    submissions: 1,
    checked: "standing",
  });
  const shown = [];
  for (const given of [
    { left: undefined },
    { left: 2 },
    { left: 1 },
    // The candidate changes the answer.
    { checked: undefined },
    { left: 0, checked: "standing", isClosed: true },
  ]) {
    Object.assign(submission, given);
    await submission.updateComplete;
    const { isOffered, described } = control(submission);
    shown.push([isOffered, described]);
  }
  expect(shown).toEqual([
    [false, "Change your answer to check it again."],
    [false, "Change your answer to check it again. Tries left: 2"],
    [false, WORDS.lastAgain],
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
test("the status says that the answer is checked with the feedback in the question, formulas and all, until the answer changes", async () => {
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
    checked: "standing",
    left: 1,
  });
  await expect
    .poll(() => said(submission))
    .toBe(
      `${WORDS.checked} Read it twice. Not yet: it is x². ${WORDS.lastAgain}`,
    );
  submission.checked = undefined;
  await submission.updateComplete;
  expect(said(submission)).toBe("");
});

/** player/shell#Hint that closes a question */
test("the status says that the answer is final once a hint closes the question, and not of a question closed before it shows", async () => {
  const submission = await placeSubmission({ shows: false });
  expect(said(submission)).toBe("");
  const heard: unknown[] = [];
  const observer = new MutationObserver(() => {
    heard.push(said(submission));
  });
  observer.observe(submission.renderRoot, {
    characterData: true,
    childList: true,
    subtree: true,
  });
  onTestFinished(() => observer.disconnect());
  Object.assign(submission, {
    markup: showing("<p>It is red.</p>"),
    submissions: 1,
    isClosed: true,
  });
  await expect.poll(() => said(submission)).toBe(`It is red. ${WORDS.final}`);
  // Each change of the status is read whole.
  expect(heard.filter((words) => words !== "")).toEqual([
    `It is red. ${WORDS.final}`,
  ]);

  const closed = await placeSubmission({ isClosed: true });
  expect(said(closed)).toBe("");
});

/** player/shell#Second wrong answer */
test("a check that brings the feedback of the check before it tells it again", async () => {
  const submission = await placeSubmission({
    left: 3,
    markup: showing("<p>Not right.</p>"),
  });
  for (const [submissions, left] of [
    [1, 3],
    [2, 2],
  ] as const) {
    Object.assign(submission, { submissions, left, checked: "standing" });
    await expect
      .poll(() => said(submission))
      .toBe(`${WORDS.checked} Not right. ${WORDS.again(left)}`);
    submission.checked = undefined;
    await submission.updateComplete;
    expect(said(submission)).toBe("");
  }
});

/** player/shell#Same answer checked again */
test("the control asks for no check of the answer just checked, but at an adaptive item", async () => {
  const submission = await placeSubmission({
    submissions: 1,
    checked: "standing",
  });
  const asked: unknown[] = [];
  submission.addEventListener(SubmitItemEvent.type, (event) => {
    asked.push(event);
  });
  expect(control(submission).isOffered).toBe(false);
  control(submission).button?.click();
  expect(asked).toEqual([]);
  submission.checked = undefined;
  await submission.updateComplete;
  expect(control(submission).isOffered).toBe(true);
  Object.assign(submission, {
    markup: showing().replace('adaptive="false"', 'adaptive="true"'),
    submissions: 2,
    checked: "standing",
  });
  await submission.updateComplete;
  expect(control(submission).isOffered).toBe(true);
  control(submission).button?.click();
  expect(asked).toHaveLength(1);
});

/** player/shell#Answer changed while it is checked */
test("the status says that the answer before the change is checked, with its feedback, where the candidate changed it meanwhile", async () => {
  const submission = await placeSubmission({ left: 3 });
  Object.assign(submission, {
    markup: showing("<p>Not right.</p>"),
    submissions: 1,
    checked: "former",
    left: 2,
  });
  await expect
    .poll(() => said(submission))
    .toBe(`${WORDS.checkedBefore} Not right. ${WORDS.left(2)}`);
  submission.locale = INDONESIAN;
  await expect
    .poll(() => said(submission))
    .toContain(INDONESIAN_LATER.submission.checkedBefore);
  submission.checked = undefined;
  await submission.updateComplete;
  expect(said(submission)).toBe("");
});

/**
 * player/shell#Check that a pause came before
 * player/shell#Hint that a pause came before
 */
test("a check and a hint that a pause came before are each told as not done, until the next is asked for, and an answer checked before stays so", async () => {
  const submission = await placeSubmission({ checked: "standing" });
  /** What is said once a pause came before what `press` asks for. */
  const overtaken = async (press: () => void) => {
    press();
    submission.isOvertaken = false;
    submission.busy = true;
    await submission.updateComplete;
    const during = said(submission);
    submission.isOvertaken = true;
    submission.busy = false;
    await submission.updateComplete;
    return [during, said(submission), control(submission).isOffered];
  };
  const { notDone, notChecked } = WORDS;
  const checked = `${WORDS.checked} ${WORDS.again(undefined)}`;
  // A button of the content asks, and not the control.
  const hint = () => undefined;
  expect(await overtaken(hint)).toEqual([checked, notDone, false]);
  submission.checked = undefined;
  await submission.updateComplete;
  const check = () => control(submission).button?.click();
  expect(await overtaken(check)).toEqual(["", notChecked, true]);
  expect(await overtaken(hint)).toEqual(["", notDone, true]);
  submission.isOvertaken = false;
  await submission.updateComplete;
  expect(said(submission)).toBe("");
});

/** player/shell#Hint told */
test("an item that asks nothing has no control, and a status that tells what a hint brings, also one asked for again", async () => {
  const first = "<p>There are three doors.</p>";
  const submission = await placeSubmission({
    asks: false,
    markup: showing(first),
  });
  expect(control(submission).button).toBeNull();
  const second = "<p>Open the second door.</p>";
  Object.assign(submission, {
    markup: showing(first, second),
    submissions: 1,
  });
  await expect.poll(() => said(submission)).toBe("Open the second door.");
  submission.submissions = 2;
  await expect
    .poll(() => said(submission))
    .toBe("There are three doors. Open the second door.");
});
