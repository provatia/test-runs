import type { Scope } from "@provatia/platform-client";
import { expect, test } from "vitest";

import { CandidateRecordScreen } from "../../../../src/screens/candidates/candidate-record.tsx";
import { answerRequests, showScreen } from "../../../support.tsx";

/** What the head of the screen of a candidate offers with `scopes`. */
async function offered(scopes: readonly Scope[]): Promise<readonly string[]> {
  answerRequests(() => ({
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
  }));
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
