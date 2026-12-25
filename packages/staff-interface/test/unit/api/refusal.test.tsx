import { expect, test } from "vitest";

import { type Refusal, RefusalNotice } from "../../../src/api/refusal.tsx";
import { ENGLISH } from "../../../src/locales/english.ts";
import { showScreen } from "../../support.tsx";

/** platform/organisations#Staff of a suspended organisation */
test("a staff member of a suspended organisation reads that its service is suspended, and whom to ask", () => {
  const refusal: Refusal = {
    ok: false,
    status: 403,
    problem: {
      type: "about:blank",
      title: "Forbidden",
      status: 403,
      code: "organization_suspended",
      detail: "the operator of the installation has suspended the organisation",
    },
  };
  const { host } = showScreen(<RefusalNotice refusal={refusal} />);
  expect(host.textContent).toBe(
    "Your organisation’s service is suspended, so this cannot be done now. Ask who runs this installation.",
  );
});

/** platform/staff-interface/loading#Too many requests of one address */
test.each([
  ["no answer", 0, ENGLISH.unavailable],
  ["too many requests of one network", 429, ENGLISH.tooManyRequests],
  ["a service that is gone", 502, ENGLISH.problems.temporarily_unavailable],
  ["a body too large for the proxy", 413, ENGLISH.refused],
])("%s, which holds no problem, is said for what it is", (_, status, said) => {
  const { host } = showScreen(
    <RefusalNotice refusal={{ ok: false, status, problem: undefined }} />,
  );
  expect(host.textContent).toBe(said);
});
