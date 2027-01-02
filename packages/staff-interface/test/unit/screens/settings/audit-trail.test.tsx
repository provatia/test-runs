/** The audit trail, as its address limits it. */
import { expect, test } from "vitest";

import { AuditTrail } from "../../../../src/screens/settings/audit-trail.tsx";
import { answerRequests, showScreen } from "../../../support.tsx";

test.each(["2027-02-32", "2027-02-30", "2027-13-01"])(
  "a trail whose address names %s, which is no day, is not limited by it",
  async (day) => {
    const asked: string[] = [];
    answerRequests((path) => {
      asked.push(path);
      return { data: [] };
    });
    history.replaceState(null, "", `/settings/audit-trail?from=${day}`);
    const { host } = showScreen(<AuditTrail />);

    await expect
      .poll(() => asked.filter((path) => path.startsWith("/v1/audit-records")))
      .toEqual(["/v1/audit-records"]);
    expect(
      [...host.querySelectorAll("input")].map(({ value }) => value),
    ).toEqual(["", "", "", "", "", ""]);
  },
);

test("a record names the fields it changed beneath who changed them", async () => {
  answerRequests((path) =>
    path.startsWith("/v1/audit-records")
      ? {
          data: [
            {
              id: "adr_1",
              recorded_at: "2027-01-11T03:00:00Z",
              actor: "operator",
              action: "examination.update",
              resource: "exm_1",
              changes: [
                { field: "/title" },
                { field: "/attempt_limit", before: 1, after: 2 },
              ],
            },
          ],
        }
      : { data: [] },
  );
  const { host } = showScreen(<AuditTrail />);

  await expect
    .poll(() =>
      [...host.querySelectorAll(".provatia-row-note p")].map(
        ({ textContent }) => textContent,
      ),
    )
    .toEqual(["Title", "How often each may take it: 2, instead of 1"]);
});

/** platform/staff-interface/settings#Hours of forty rooms changed at once */
test("a change of more fields than a few folds the rest", async () => {
  answerRequests((path) =>
    path.startsWith("/v1/audit-records")
      ? {
          data: [
            {
              id: "adr_1",
              recorded_at: "2027-01-11T03:00:00Z",
              actor: "operator",
              action: "examination.update",
              resource: "exm_1",
              changes: Array.from({ length: 40 }, (_, room) => ({
                field: `/rooms/${String(room)}/closes_at`,
                after: "2027-01-11T03:30:00Z",
              })),
            },
          ],
        }
      : { data: [] },
  );
  const { host } = showScreen(<AuditTrail />);

  const folded = () => host.querySelector(".provatia-row-note details");
  await expect.poll(folded).not.toBeNull();
  expect(host.querySelectorAll(".provatia-row-note > p")).toHaveLength(5);
  expect(folded()?.querySelector("summary")?.textContent).toBe("And 35 more");
  expect(folded()?.querySelectorAll("p")).toHaveLength(35);
});

/** platform/staff-interface/settings#Who touched the result of a candidate */
test("the records of a candidate alone say where what was done to their results stands", async () => {
  answerRequests((path) =>
    path.startsWith("/v1/candidate-records/")
      ? { id: "cnd_1", name: "Siswa 02" }
      : { data: [] },
  );
  const wayToResults = async (resource: string) => {
    history.replaceState(
      null,
      "",
      `/settings/audit-trail?resource=${resource}`,
    );
    const { host } = showScreen(<AuditTrail />);
    await expect.poll(() => host.querySelector("h1")).not.toBeNull();
    return host.querySelector(`a[href="/candidates/${resource}"]`)?.textContent;
  };

  expect(await wayToResults("cnd_1")).toBe("See their results");
  expect(await wayToResults("itm_1")).toBeUndefined();
});
