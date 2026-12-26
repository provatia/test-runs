import type { Group } from "@provatia/platform-client";
import { expect, test } from "vitest";

import { ENGLISH as CANDIDATES } from "../../../../src/locales/candidates/english.ts";
import { ENGLISH } from "../../../../src/locales/english.ts";
import { Groups } from "../../../../src/screens/candidates/groups.tsx";
import {
  answerRequests,
  buttonOf,
  press,
  showScreen,
} from "../../../support.tsx";

/** platform/staff-interface/actions#Value another has */
test.each([
  [
    "that another group has",
    { status: 409, code: "group_name_in_use", detail: "in use" },
    ENGLISH.problems.group_name_in_use,
  ],
  [
    "that holds a semicolon",
    {
      status: 422,
      code: "invalid_request",
      detail: "the body is refused",
      errors: [{ field: "/name", detail: "must not hold a semicolon" }],
    },
    CANDIDATES.groupRules["/name"],
  ],
])(
  "a name %s is refused at its field, which has the focus, and is said as it comes",
  async (_, problem, sentence) => {
    answerRequests((_, body) => {
      if (body === undefined) {
        return { data: [] satisfies Group[] };
      }
      return Response.json(problem, {
        status: problem.status,
        headers: { "Content-Type": "application/problem+json" },
      });
    });
    const { host } = showScreen(<Groups isWriter />);
    await expect.poll(() => host.querySelector("input")).not.toBeNull();
    const field = host.querySelector("input");
    field?.focus();
    press(buttonOf(host, CANDIDATES.createGroup));

    await expect.poll(() => field?.getAttribute("aria-invalid")).toBe("true");
    expect(document.activeElement).toBe(field);
    expect(host.querySelector(".provatia-field-error")?.textContent).toBe(
      sentence,
    );
    // What is said as it comes, whether or not the focus moves.
    expect(
      [...host.querySelectorAll('[role="alert"]')].map(
        ({ textContent }) => textContent,
      ),
    ).toEqual([ENGLISH.problems.invalid_request, sentence]);
  },
);
