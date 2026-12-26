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
