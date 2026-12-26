import { expect, test } from "vitest";

import { ENGLISH as ACCOUNT } from "../../../src/locales/account/english.ts";
import { ReadsOfScreen } from "../../../src/api/reads.tsx";
import { ENGLISH } from "../../../src/locales/english.ts";
import { OwnSessions } from "../../../src/screens/own-sessions.tsx";
import {
  answerRequests,
  refuseRequests,
  shownButton,
  showScreen,
} from "../../support.tsx";

/** platform/staff-interface/loading#Slow or lost connection */
test("the staff sessions that were not read are asked for again by a button", async () => {
  refuseRequests(() => true);
  const { host } = showScreen(
    <>
      <OwnSessions />
      <ReadsOfScreen />
    </>,
  );
  const again = await shownButton(host, ENGLISH.retry);
  answerRequests(() => ({
    data: [
      {
        id: "ses_1",
        user_agent: "",
        started_at: "2027-01-11T08:00:00Z",
        last_request_at: "2027-01-11T08:05:00Z",
        current: true,
      },
    ],
  }));

  again.click();

  await expect
    .poll(() => host.textContent)
    .toContain(ACCOUNT.ownSessions.current);
  expect(host.querySelector("[role=alert]")).toBeNull();
});
