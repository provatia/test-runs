import type { TakenResponse } from "@provatia/platform-client";
import { expect, onTestFinished, test, vi } from "vitest";

import { ENGLISH as EXAMINATIONS } from "../../../../../src/locales/examinations/english.ts";
import { MarkForm } from "../../../../../src/screens/examinations/marking/mark-form.tsx";
import { buttonOf, showScreen } from "../../../../support.tsx";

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
  reservation_ends_at: null,
  outcomes: [
    { identifier: "SCORE", base_type: "integer", minimum: 0, maximum: 5 },
  ],
};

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
  const { host } = showScreen(
    <MarkForm taken={TAKEN} onRecorded={() => undefined} />,
  );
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

/**
 * platform/staff-interface/results#Comment the candidate may read
 * platform/staff-interface/results#Comment no result shows
 */
test("the comment's field says who reads it, before anything is written", () => {
  const describedBy = (isShown: boolean) => {
    const { host } = showScreen(
      <MarkForm
        taken={{ ...TAKEN, comment_shown: isShown }}
        onRecorded={() => undefined}
      />,
    );
    const field = host.querySelector("textarea[name='comment']");
    const described = field?.getAttribute("aria-describedby") ?? "";
    return document.getElementById(described)?.textContent;
  };
  expect(describedBy(true)).toBe(WORDS.commentForCandidate);
  expect(describedBy(false)).toBe(WORDS.commentForStaff);
});

test("whole marks stand in rows as even as they can be", () => {
  const rowsOf = (maximum: number) => {
    const { host } = showScreen(
      <MarkForm
        taken={{
          ...TAKEN,
          outcomes: [
            { identifier: "SCORE", base_type: "integer", minimum: 0, maximum },
          ],
        }}
        onRecorded={() => undefined}
      />,
    );
    return host.querySelector<HTMLElement>(".staff-marks-given")?.dataset[
      "columns"
    ];
  };
  expect([5, 6, 10].map(rowsOf)).toEqual(["6", "4", "6"]);
});
