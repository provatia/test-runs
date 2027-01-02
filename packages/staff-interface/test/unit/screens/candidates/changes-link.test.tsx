/** What the head of the screen of a candidate offers. */
import type { Scope } from "@provatia/platform-client";
import { expect, test, vi } from "vitest";

import { ENGLISH as CANDIDATES } from "../../../../src/locales/candidates/english.ts";
import { CandidateRecordScreen } from "../../../../src/screens/candidates/candidate-record.tsx";
import {
  answerRequests,
  buttonOf,
  press,
  showScreen,
} from "../../../support.tsx";

/** A candidate without access needs. */
const RECORD = {
  id: "cnd_01m92pkxq2ebc9va3d6mefk9v4",
  name: "Budi Santoso",
  reference: "S-001",
  candidate: "cand_1",
  created_at: "2027-01-11T08:00:00Z",
  pnp_document: null,
  access_needs: {
    breaks: false,
    interface_languages: [],
    active: [],
    offered: [],
  },
  other_needs: { stated: [], prohibited: [] },
};

/** The screen of a candidate with `scopes`, whose head stands open. */
async function openHead(scopes: readonly Scope[]) {
  const asked = answerRequests((path) =>
    path.endsWith("/additional-times") ? { data: [] } : RECORD,
  );
  const { host } = showScreen(
    <CandidateRecordScreen
      id="cnd_01m92pkxq2ebc9va3d6mefk9v4"
      scopes={scopes}
      arePhotosHeld={false}
    />,
  );
  await expect
    .poll(() => host.querySelector("h1")?.textContent)
    .toBe("Budi Santoso");
  host.querySelector<HTMLElement>(".staff-actions button")?.click();
  return { host, asked };
}

/** What the head offers with `scopes`. */
async function offered(scopes: readonly Scope[]): Promise<readonly string[]> {
  const { host } = await openHead(scopes);
  await expect
    .poll(() => host.querySelectorAll(".staff-actions [popover] > *").length)
    .toBe(host.querySelector(".staff-actions") === null ? 0 : 1);
  return [...host.querySelectorAll(".staff-actions [popover] > *")].map(
    (each) => each.textContent,
  );
}

test("who changed a candidate is offered to those who may read the audit trail, and to no other", async () => {
  expect(await offered(["candidates:read", "audit:read"])).toEqual([
    "Who changed this",
  ]);
  expect(await offered(["candidates:read", "candidates:write"])).toEqual([]);
});

/** platform/staff-interface/candidates#Candidate who asks for their data */
test("an administrator saves everything about a candidate as a file named by their number", async () => {
  const saved: string[] = [];
  vi.spyOn(HTMLAnchorElement.prototype, "click").mockImplementation(function (
    this: HTMLAnchorElement,
  ) {
    saved.push(this.download);
  });
  const { host, asked } = await openHead([
    "candidates:read",
    "audit:read",
    "examinations:read",
    "invigilation:read",
    "results:read",
    "content:read",
    "marks:read",
    "admission:write",
  ]);
  press(buttonOf(host, CANDIDATES.copy));

  await expect.poll(() => saved).toEqual(["S-001.zip"]);
  expect(asked()).toContain(
    "/v1/candidate-records/cnd_01m92pkxq2ebc9va3d6mefk9v4/export",
  );
  expect(host.textContent).toContain(CANDIDATES.copyPurpose);
});

/** platform/staff-interface/actions#Erasing a candidate */
test("the question before an erasure names all that goes, and that an open test ends", async () => {
  const { host } = await openHead(["candidates:read", "records:delete"]);
  press(buttonOf(host, CANDIDATES.erase));
  const asked = () => document.querySelector("dialog")?.textContent ?? "";
  await expect
    .poll(asked)
    .toContain(CANDIDATES.eraseTitle("Budi Santoso", "S-001"));
  for (const gone of [
    "photo",
    "access codes",
    "written down",
    "score report",
    "A test they have open ends",
  ]) {
    expect(asked()).toContain(gone);
  }
});
