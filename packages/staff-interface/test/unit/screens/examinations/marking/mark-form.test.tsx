import type { TakenResponse } from "@provatia/platform-client";
import "@provatia/tokens/tokens.css";
import { type ReactNode, useState } from "react";
import { expect, onTestFinished, test, vi } from "vitest";
import { page, userEvent } from "vitest/browser";

import "../../../../../src/components/components.css";
import { ENGLISH as EXAMINATIONS } from "../../../../../src/locales/examinations/english.ts";
import "../../../../../src/screens/examinations/examinations.css";
import { MarkForm } from "../../../../../src/screens/examinations/marking/mark-form.tsx";
import { TakenResponseScreen } from "../../../../../src/screens/examinations/marking/taken-response.tsx";
import "../../../../../src/staff.css";
import {
  answerRequests,
  arrived,
  brokenWords,
  buttonOf,
  enlargeText,
  showScreen,
} from "../../../../support.tsx";

const WORDS = EXAMINATIONS.marking;

/** A response whose one outcome takes the whole marks 0 to 5 alone. */
const TAKEN: TakenResponse = {
  id: "rsp_1",
  examination_title: "Tryout SKD 3",
  title: "Essay",
  kernel_url: "https://kernel.example",
  markup: "",
  stimuli: [],
  responses: {},
  comment_shown: false,
  stands_at_once: false,
  reservation_ends_at: null,
  outcomes: [
    { identifier: "SCORE", base_type: "integer", minimum: 0, maximum: 5 },
  ],
};

/** The form that records a mark of `taken`. */
function formOf(taken: TakenResponse): ReactNode {
  return (
    <MarkForm
      taken={taken}
      read={{ tag: undefined, renew: () => Promise.resolve() }}
      onRecorded={() => undefined}
      onKept={() => undefined}
    />
  );
}

test("a mark refused while only buttons give it is said by their group, whose first button takes the focus", async () => {
  const fetching = vi.spyOn(window, "fetch").mockResolvedValue(
    Response.json(
      {
        type: "about:blank",
        title: "Unprocessable Content",
        status: 422,
        code: "invalid_request",
        detail: "a value is out of range",
        errors: [{ field: "/values/SCORE", detail: "is out of range" }],
      },
      {
        status: 422,
        headers: { "content-type": "application/problem+json" },
      },
    ),
  );
  onTestFinished(() => fetching.mockRestore());
  const { host } = showScreen(formOf(TAKEN));
  const group = host.querySelector<HTMLElement>(
    `[role="group"][aria-label="${WORDS.yourMark}"]`,
  );
  expect(group?.getAttribute("aria-describedby")).toBeNull();
  expect(host.querySelector(".provatia-field-error")).toBeNull();

  host.querySelector<HTMLElement>("[type='submit']")?.click();

  const highest = buttonOf(host, "5");
  await expect.poll(() => document.activeElement).toBe(highest);
  const described = group?.getAttribute("aria-describedby") ?? "";
  expect(document.getElementById(described)?.textContent).toBe(WORDS.valueRule);
});

test("a mark chosen and not recorded is chosen no more once the points are others, and its comment stays", async () => {
  /** The form of a response whose outcome changes from 10 points to 5. */
  function Retaken(): ReactNode {
    const [maximum, setMaximum] = useState(10);
    const outcomes = TAKEN.outcomes.map((outcome) => ({ ...outcome, maximum }));
    return (
      <>
        <button type="button" onClick={() => setMaximum(5)}>
          Take it again
        </button>
        {formOf({ ...TAKEN, outcomes })}
      </>
    );
  }
  const { host } = showScreen(<Retaken />);
  const chosen = () =>
    [...host.querySelectorAll(".staff-marks-given [aria-pressed='true']")].map(
      ({ textContent }) => textContent,
    );
  await userEvent.click(page.getByText(WORDS.comment).first());
  const comment = page.getByRole("textbox", { name: WORDS.comment });
  await userEvent.fill(comment, "Names rust.");
  await userEvent.click(buttonOf(host, "4"));
  expect(chosen()).toEqual(["4"]);

  await userEvent.click(buttonOf(host, "Take it again"));

  expect(buttonOf(host, "5")).toBeDefined();
  expect(chosen()).toEqual([]);
  await expect.element(comment).toHaveValue("Names rust.");
});

/**
 * platform/staff-interface/results#Comment the candidate may read
 * platform/staff-interface/results#Comment no result shows
 */
test("the comment's field says who reads it, before anything is written", () => {
  const describedBy = (isShown: boolean) => {
    const { host } = showScreen(formOf({ ...TAKEN, comment_shown: isShown }));
    const field = host.querySelector("textarea[name='comment']");
    const described = field?.getAttribute("aria-describedby") ?? "";
    return document.getElementById(described)?.textContent;
  };
  expect(describedBy(true)).toBe(WORDS.commentForCandidate);
  expect(describedBy(false)).toBe(WORDS.commentForStaff);
});

/** platform/staff-interface/accessibility#Text enlarged on a phone */
test.for(["100%", "200%"])(
  "with the text at %s on a phone, a mark of two digits stands on one line",
  async (size) => {
    await page.viewport(320, 640);
    enlargeText(size);
    const { host } = showScreen(
      formOf({
        ...TAKEN,
        outcomes: [
          {
            identifier: "SCORE",
            base_type: "integer",
            minimum: 0,
            maximum: 10,
          },
        ],
      }),
    );
    const marks = host.querySelector(".staff-marks-given");
    expect(marks?.textContent).toBe("109876543210");
    expect(brokenWords(marks)).toEqual([]);
  },
);

test("whole marks stand in rows as even as they can be", () => {
  const rowsOf = (maximum: number) => {
    const { host } = showScreen(
      formOf({
        ...TAKEN,
        outcomes: [
          { identifier: "SCORE", base_type: "integer", minimum: 0, maximum },
        ],
      }),
    );
    return host.querySelector<HTMLElement>(".staff-marks-given")?.dataset[
      "columns"
    ];
  };
  expect([5, 6, 10].map(rowsOf)).toEqual(["6", "4", "6"]);
});

/** platform/staff-interface/results#Two criteria from 0 to 5 */
test("each of several criteria is named above its marks, and in the marks given before", async () => {
  const five = { minimum: 0, maximum: 5 };
  const range = { base_type: "integer", ...five };
  const ranges = { CONTENT: five, STYLE: five };
  answerRequests((path) =>
    path === "/v1/responses/rsp_1"
      ? {
          ...TAKEN,
          outcomes: [
            { identifier: "CONTENT", label: "Content", ...range },
            { identifier: "STYLE", ...range },
          ],
          marks: [
            { values: { CONTENT: 4, STYLE: 1 }, ranges },
            { values: { CONTENT: 1, STYLE: 3 }, ranges },
          ],
        }
      : { items: [] },
  );
  const { host } = showScreen(
    <TakenResponseScreen examination="exm_1" item="ESSAY" response="rsp_1" />,
  );
  await expect
    .poll(() => host.querySelectorAll(".staff-marks-given").length)
    .toBe(2);
  const rows = [...host.querySelectorAll(".staff-marks")];
  expect(rows.map((row) => row.firstElementChild?.textContent)).toEqual([
    "Content",
    "STYLE",
  ]);
  for (const name of ["Content", "STYLE"]) {
    await expect
      .element(page.getByRole("group", { name, exact: true }))
      .toBeVisible();
  }
  const given = [...host.querySelectorAll(".staff-facts dd")];
  expect(given.map(({ textContent }) => textContent)).toEqual([
    "Content: 4 of 5",
    "STYLE: 1 of 5",
    "Content: 1 of 5",
    "STYLE: 3 of 5",
  ]);
});

/** platform/marking#Mark that a rescoring let go */
test("the marker's own mark out of other points stands beside the form with these, and why it no longer counts", async () => {
  answerRequests((path) =>
    path === "/v1/responses/rsp_1"
      ? {
          ...TAKEN,
          earlier_mark: {
            values: { SCORE: 7 },
            ranges: { SCORE: { minimum: 0, maximum: 10 } },
            comment: "Names iron oxide.",
          },
        }
      : { items: [] },
  );
  const { host } = showScreen(
    <TakenResponseScreen examination="exm_1" item="ESSAY" response="rsp_1" />,
  );
  const section = () =>
    [...host.querySelectorAll(".staff-rating .staff-section")].find(
      (section) =>
        section.querySelector("h2")?.textContent === WORDS.earlierMark,
    );
  await expect.poll(section).toBeDefined();
  const texts = [...(section()?.querySelectorAll("p, dt, dd") ?? [])];
  expect(texts.map(({ textContent }) => textContent)).toEqual([
    WORDS.earlierMarkReason,
    WORDS.yourMark,
    "7 of 10",
    WORDS.comment,
    "Names iron oxide.",
  ]);
});

/** platform/staff-interface/accessibility#Six criteria beside a long essay */
test.each([
  [1366, 650],
  [1280, 720],
])(
  "beside a long essay in a window of %i by %i pixels, each control of the form of six criteria is in view as it takes the focus",
  async (width, height) => {
    await page.viewport(width, height);
    const criteria = Array.from({ length: 6 }, (_, number) => ({
      identifier: `CRITERION_${String(number)}`,
      base_type: "integer",
      minimum: 0,
      maximum: 9,
    }));
    answerRequests((path) =>
      path === "/v1/responses/rsp_1"
        ? { ...TAKEN, outcomes: criteria }
        : { items: [] },
    );
    const { host } = showScreen(
      <main className="staff-main">
        <TakenResponseScreen
          examination="exm_1"
          item="ESSAY"
          response="rsp_1"
        />
      </main>,
    );
    await expect.poll(() => host.querySelector(".staff-rating")).not.toBeNull();
    const essay = document.createElement("textarea");
    essay.rows = 200;
    host.querySelector(".staff-response")?.append(essay);
    await arrived();
    const form = host.querySelector(".staff-rating");
    form?.querySelector("button")?.focus();
    let taken = 0;
    while (form?.contains(document.activeElement)) {
      const { top, bottom } =
        document.activeElement?.getBoundingClientRect() ?? new DOMRect(NaN);
      expect(top).toBeGreaterThanOrEqual(0);
      expect(bottom).toBeLessThanOrEqual(height);
      taken += 1;
      await userEvent.tab();
    }
    expect(taken).toBeGreaterThan(60);

    window.scrollTo(0, 2000);
    expect(form?.getBoundingClientRect().bottom).toBeGreaterThan(height - 100);
  },
);
