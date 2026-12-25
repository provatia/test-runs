import "@provatia/tokens/tokens.css";

import type { Entry } from "@provatia/platform-client";
import { expect, onTestFinished, test } from "vitest";

import "../../../../src/components/components.css";
import { ENGLISH } from "../../../../src/locales/english.ts";
import { ENGLISH as EXAMINATIONS } from "../../../../src/locales/examinations/english.ts";
import { ExaminationCandidates } from "../../../../src/screens/examinations/candidates.tsx";
import "../../../../src/staff.css";
import {
  answerRequests,
  press,
  shownButton,
  showScreen,
} from "../../../support.tsx";

/** platform/staff-interface#Row far down a list */
test("why a candidate far down the list was not withdrawn is said in view, with the list where it was", async () => {
  const entries = Array.from({ length: 60 }, (_, index): Entry => {
    const name = `Candidate ${String(index + 1)}`;
    return {
      id: name,
      candidate_record: name,
      name,
      reference: name,
      state: "absent",
      attempt_count: 0,
      attempt_open: false,
      room: null,
      created_at: "2027-01-11T08:00:00Z",
    };
  });
  answerRequests((path, body) =>
    path.endsWith("/withdrawal")
      ? Promise.reject(new TypeError("Failed to fetch"))
      : body === undefined && path.includes("/entries")
        ? { data: entries }
        : path.includes("/groups") || path.includes("/tests")
          ? { data: [] }
          : { id: "exm_1", title: "Mars", state: "published", entries: 60 },
  );
  const { host } = showScreen(
    <ExaminationCandidates id="exm_1" scopes={["examinations:write"]} />,
  );
  onTestFinished(() => {
    window.scrollTo({ top: 0 });
  });
  const button = await shownButton(
    host,
    EXAMINATIONS.examinations.withdrawCandidate("Candidate 60"),
  );
  button.scrollIntoView({ block: "center" });
  const { top } = button.getBoundingClientRect();

  press(button);

  await expect
    .poll(() => host.querySelector("[role=alert]")?.textContent)
    .toBe(ENGLISH.unavailable);
  const said = host.querySelector("[role=alert]")?.getBoundingClientRect();
  expect(said?.top).toBeGreaterThanOrEqual(0);
  expect(said?.bottom).toBeLessThanOrEqual(window.innerHeight);
  expect(button.getBoundingClientRect().top).toBeCloseTo(top, 0);
});
