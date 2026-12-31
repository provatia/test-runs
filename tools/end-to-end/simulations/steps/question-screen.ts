/**
 * The runs on the start page and the question screen that the journeys of
 * several testing programmes share.
 */
import { expect, type Page } from "@playwright/test";
import { checkAnswers } from "@provatia/player-testing/end-test";

import {
  answer,
  endControl,
  expectPlace,
  open,
  option,
  place,
  questionShown,
} from "../../steps/simulation.ts";
import type { Runs } from "./runs.ts";

/**
 * The run "details before start": the start page shows each of `details` of
 * its candidate, who then starts.
 */
export async function detailsRun(
  runs: Runs,
  page: Page,
  details: readonly string[],
): Promise<void> {
  const start = page.getByRole("button", { name: "Start" });
  await runs.run("details before start", async () => {
    await expect(start).toBeVisible();
    for (const detail of details) {
      await expect(page.getByText(detail).first()).toBeVisible();
    }
  });
  await start.click();
}

/**
 * Has a candidate without a Start hear a sound and, where the test `records`
 * them, themself through the browser's fake microphone, which the
 * configuration grants, after which they may start.
 */
export async function checkDevices(page: Page, records = true): Promise<void> {
  const button = (name: string) =>
    page.getByRole("button", { name, exact: true });
  await expect(page.getByRole("button", { name: "Start" })).toHaveCount(0);
  await button("Play the sound").click();
  await expect(page.getByText("The sound has ended.")).toBeVisible();
  await button("Yes, I heard it").click();
  if (!records) {
    return;
  }
  await button("Record").click();
  // The 5 seconds recorded, then as long played back.
  await expect(page.getByText("Your recording has ended.")).toBeVisible({
    timeout: 15_000,
  });
  await button("Yes, I heard it").click();
}

/**
 * The run "device check": the check of the devices, passed, without that of
 * the microphone where the test `records` nothing.
 */
export async function deviceCheckRun(
  runs: Runs,
  page: Page,
  records = true,
): Promise<void> {
  await runs.run("device check", () => checkDevices(page, records));
}

/** The run "time left": the time is shown, and runs. */
export async function timeLeftRun(runs: Runs, page: Page): Promise<void> {
  await runs.run("time left", async () => {
    const time = page.getByRole("button", { name: /^Time left: / });
    const first = await time.getAttribute("aria-label");
    await expect(time).not.toHaveAttribute("aria-label", first ?? "");
  });
}

/** The run "time hidden and shown", from the time that is shown. */
export async function hiddenTimeRun(runs: Runs, page: Page): Promise<void> {
  await runs.run("time hidden and shown", async () => {
    const time = page.getByRole("button", { name: /^Time left: / });
    await time.click();
    await page.getByRole("button", { name: "Show the time" }).click();
    await expect(time).toBeVisible();
  });
}

/** Expects the question shown to offer an option for each letter of `labels`, and no other. */
export async function expectOptions(page: Page, labels: string): Promise<void> {
  await expect(page.getByRole("radio")).toHaveCount(labels.length);
  for (const label of labels) {
    await expect(option(page, label)).toBeVisible();
  }
}

/**
 * The run "named for a screen reader": the time left, and each of the
 * `count` options of the question shown, are found by their role and name.
 */
export async function screenReaderRun(
  runs: Runs,
  page: Page,
  count: number,
): Promise<void> {
  await runs.run("named for a screen reader", async () => {
    await expect(
      page.getByRole("button", { name: /^Time left: / }),
    ).toBeVisible();
    await expect(
      page.getByRole("radio", { name: /^([A-E])\. Jawaban \1$/ }),
    ).toHaveCount(count);
  });
}

/** Presses, for each statement of the question shown in turn, its column of `columns`. */
export async function answerStatements(
  page: Page,
  columns: readonly string[],
): Promise<void> {
  for (const [index, column] of columns.entries()) {
    const radio = page
      .getByRole("radiogroup", { name: `Pernyataan ${String(index + 1)}` })
      .getByRole("radio", { name: column });
    await radio.click();
    await expect(radio).toBeChecked();
  }
}

/** Lets the recording of the question shown go on from just before its end. */
export async function skipToTheEnd(page: Page): Promise<void> {
  const recording = page.locator("audio");
  await expect
    .poll(() => recording.evaluate((audio: HTMLAudioElement) => audio.duration))
    .toBeGreaterThan(0);
  await recording.evaluate((audio: HTMLAudioElement) => {
    // The player, which takes a recording back to its place, hears nothing of
    // this move.
    const unheard = (event: Event) => {
      event.stopImmediatePropagation();
    };
    audio.addEventListener("seeking", unheard, { capture: true, once: true });
    audio.currentTime = audio.duration - 1;
  });
}

/**
 * The run "recording plays once": the recording of the question shown, which
 * starts by itself, may be paused, and offers no second play once it has ended.
 */
export async function playsOnceRun(runs: Runs, page: Page): Promise<void> {
  await runs.run("recording plays once", async () => {
    await expect(page.getByText(/Plays\s*1\s*\/\s*1/)).toBeVisible();
    await expect(page.getByRole("button", { name: "Pause" })).toBeVisible();
    await skipToTheEnd(page);
    await expect(page.getByRole("button", { name: "Play" })).toHaveAttribute(
      "aria-disabled",
      "true",
    );
  });
}

/** How far the recording that questions share has played, and whether it is paused. */
async function played(page: Page): Promise<{ at: number; paused: boolean }> {
  return page
    .locator("audio")
    .first()
    .evaluate((audio: HTMLAudioElement) => ({
      at: audio.currentTime,
      paused: audio.paused,
    }));
}

/**
 * The run "recording plays on": the recording that questions share starts by
 * itself, and plays on at question `number` of `count`, which takes the focus.
 */
export async function playsOnRun(
  runs: Runs,
  page: Page,
  number: number,
  count: number,
): Promise<void> {
  // player/rendering#Recording that plays on
  await runs.run("recording plays on", async () => {
    await expect.poll(async () => (await played(page)).at).toBeGreaterThan(1);
    const before = await played(page);
    await open(page, number, count);
    const after = await played(page);
    expect(after.paused, "the recording paused").toBe(false);
    expect(after.at, "the recording's time").toBeGreaterThanOrEqual(before.at);
    await expect(page.locator('provatia-player [part="item"]')).toBeFocused();
  });
}

/**
 * The run "recording plays once" of the recording that questions share: once
 * it has ended, nothing plays it again.
 */
export async function sharedPlaysOnceRun(
  runs: Runs,
  page: Page,
): Promise<void> {
  await runs.run("recording plays once", async () => {
    await skipToTheEnd(page);
    const recording = page.locator("audio");
    await expect
      .poll(() => recording.evaluate((audio: HTMLAudioElement) => audio.ended))
      .toBe(true);
    await expect(recording).not.toHaveAttribute("controls");
    await page.keyboard.press("Space");
    expect(await played(page), "the recording after its end").toMatchObject({
      paused: true,
    });
  });
}

/**
 * The run "silence to read in": the recording of the question shown is silent
 * for `seconds` before it sounds.
 */
export async function silenceRun(
  runs: Runs,
  page: Page,
  seconds: number,
): Promise<void> {
  await runs.run("silence to read in", async () => {
    const source = await page
      .locator("provatia-item audio")
      .evaluate((audio: HTMLAudioElement) => audio.currentSrc);
    const file = await (await page.request.get(source)).body();
    // The writer's recordings: a header of 44 bytes, then 8,000 samples a
    // second of one byte each, 128 where nothing sounds.
    const silent = file.subarray(44).findIndex((sample) => sample !== 128);
    expect(silent / 8_000).toBe(seconds);
  });
}

/** The run "volume": the recording of the question shown has a volume to set. */
export async function volumeRun(runs: Runs, page: Page): Promise<void> {
  await runs.run("volume", () =>
    expect(page.getByRole("slider", { name: /^Volume/ })).toBeVisible(),
  );
}

/**
 * The run "flag a question": the question shown, the one of `number`, is
 * flagged, and the list of the questions says so.
 */
export async function flagRun(
  runs: Runs,
  page: Page,
  number: number,
): Promise<void> {
  await runs.run("flag a question", async () => {
    await page.getByRole("button", { name: "Flag" }).click();
    await place(page).click();
    await expect(
      page.getByRole("button", {
        name: new RegExp(`^Question ${String(number)}, .*\\bflagged\\b`),
      }),
    ).toBeVisible();
    await page.keyboard.press("Escape");
  });
}

/** The run "answered count in view", on the question screen. */
export async function answeredCountRun(runs: Runs, page: Page): Promise<void> {
  await runs.run("answered count in view", async () => {
    await expect(
      page.getByText(/\banswered\b/).filter({ visible: true }),
    ).not.toHaveCount(0);
  });
}

/**
 * The runs "list marks answered" and "list shows chosen option", once
 * question 1 alone is answered, with the option `label`.
 */
export async function answeredRuns(
  runs: Runs,
  page: Page,
  label: string,
): Promise<void> {
  await place(page).click();
  await runs.run("list marks answered", async () => {
    await expect(
      page.getByRole("button", { name: "Question 1, answered" }),
    ).toBeVisible();
    await expect(
      page.getByRole("button", { name: "Question 2, not answered" }),
    ).toBeVisible();
  });
  await runs.run("list shows chosen option", async () => {
    await expect(
      page.getByRole("button", {
        name: new RegExp(`^Question 1, answered\\b.*\\b${label}\\b`),
      }),
    ).toBeVisible();
  });
  await page.keyboard.press("Escape");
}

/**
 * The runs "confirmation before end" and "end waits for every answer", on
 * the page before the end with `count` questions not answered, from which
 * the candidate goes back to the questions.
 */
export async function beforeEndRuns(
  runs: Runs,
  page: Page,
  count: number,
): Promise<void> {
  await checkAnswers(page);
  await runs.run("confirmation before end", async () => {
    await expect(
      page.getByText(`${String(count)} questions not answered`),
    ).toBeVisible();
  });
  await runs.run("end waits for every answer", async () => {
    await expect(endControl(page)).toHaveCount(0);
  });
  await page.getByRole("button", { name: "Back to the questions" }).click();
}

/**
 * The label of the option that scores most in the question `key`, such as
 * `TIU-07`: `A` in the first of a section, `B` in the second, and so on round
 * the `labels`, as the reference simulations are written; or of the option
 * `after` places from it.
 */
export function optionOf(key: string, after = 0, labels = "ABCDE"): string {
  return labels[(Number(key.split("-")[1]) - 1 + after) % labels.length] ?? "";
}

/** The key of the question shown, once one is. */
export async function keyShown(page: Page): Promise<string> {
  await expect.poll(() => questionShown(page)).toBeDefined();
  return (await questionShown(page)) ?? "";
}

/**
 * Answers each of the `count` questions on `page` from the first, with the
 * option that `chosen` gives its key, and returns the keys in the order in
 * which the candidate meets the questions, which is one of their own.
 */
export async function answerEach(
  page: Page,
  count: number,
  chosen: (key: string) => string,
): Promise<string[]> {
  const keys: string[] = [];
  await open(page, 1, count);
  for (let number = 1; number <= count; number += 1) {
    await expectPlace(page, number, count);
    const key = await keyShown(page);
    keys.push(key);
    await answer(page, chosen(key));
    if (number < count) {
      await page.locator('[part="next"]').click();
    }
  }
  return keys;
}

/**
 * The run "word count": the box of the question shown, in which the candidate
 * writes "Mars has  two moons", counts its 4 words.
 */
export async function wordCountRun(runs: Runs, page: Page): Promise<void> {
  await runs.run("word count", async () => {
    await page.getByRole("textbox").fill("Mars has  two moons");
    await expect(page.getByText(/\b4 words\b/).first()).toBeVisible();
  });
}

/**
 * The run "writing box keeps text in", on the box of the question shown,
 * which holds "Mars has  two moons": text from the system's clipboard is
 * refused, a copy leaves the clipboard as it was, and the box's own Paste
 * and Undo work on what was copied in it.
 */
export async function writingBoxRun(runs: Runs, page: Page): Promise<void> {
  await runs.run("writing box keeps text in", async () => {
    const box = page.getByRole("textbox");
    await page
      .context()
      .grantPermissions(["clipboard-read", "clipboard-write"]);
    await page.evaluate(() => navigator.clipboard.writeText("Dear Sir"));
    await box.press("ControlOrMeta+V");
    await expect(
      page.getByText("Only text of this answer can be pasted."),
    ).toBeAttached();
    await expect(box).toHaveValue("Mars has  two moons");
    await box.evaluate((field: HTMLTextAreaElement) => {
      field.setSelectionRange(10, 19);
    });
    await box.press("ControlOrMeta+C");
    expect(await page.evaluate(() => navigator.clipboard.readText())).toBe(
      "Dear Sir",
    );
    // On a page that scrolls, End scrolls it on macOS and leaves the selection.
    await box.press("ArrowRight");
    await page.getByRole("button", { name: "Paste" }).click();
    await expect(box).toHaveValue("Mars has  two moonstwo moons");
    await page.getByRole("button", { name: "Undo" }).click();
    await expect(box).toHaveValue("Mars has  two moons");
    for (const name of ["Cut", "Copy", "Redo"]) {
      await expect(page.getByRole("button", { name })).toBeVisible();
    }
  });
}
