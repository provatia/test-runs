import "@provatia/tokens/tokens.css";

import type { ListedCandidateRecord } from "@provatia/platform-client";
import { expect, onTestFinished, test } from "vitest";

import "../../../../src/components/components.css";
import { ENGLISH as CANDIDATES } from "../../../../src/locales/candidates/english.ts";
import { ENGLISH } from "../../../../src/locales/english.ts";
import { GroupScreen } from "../../../../src/screens/candidates/group.tsx";
import "../../../../src/staff.css";
import {
  answerRequests,
  press,
  shownButton,
  showScreen,
} from "../../../support.tsx";

/** platform/staff-interface/actions#Row far down a list */
test("why a candidate far down the list was not removed is said in view, with the list where it was", async () => {
  const members = Array.from({ length: 60 }, (_, index) => {
    const number = String(index + 1);
    const name = `Candidate ${number}`;
    return {
      id: `cdr_${number}`,
      name,
      reference: number,
    } as ListedCandidateRecord;
  });
  answerRequests((path) =>
    path.includes("/members/")
      ? Promise.reject(new TypeError("Failed to fetch"))
      : path.startsWith("/v1/candidate-records")
        ? { data: members }
        : { id: "grp_1", name: "Year 12" },
  );
  const { host } = showScreen(<GroupScreen id="grp_1" isWriter />);
  onTestFinished(() => window.scrollTo({ top: 0 }));
  const button = await shownButton(
    host,
    CANDIDATES.removeMember("Candidate 60"),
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
