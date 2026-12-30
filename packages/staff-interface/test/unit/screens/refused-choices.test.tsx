import { expect, test } from "vitest";

import { ReadsOfScreen } from "../../../src/api/reads.tsx";
import { ENGLISH } from "../../../src/locales/english.ts";
import { StaffMemberScreen } from "../../../src/screens/settings/staff-members/staff-member.tsx";
import { answerRequests, shownButton, showScreen } from "../../support.tsx";

const BUSY = { status: 503, code: "temporarily_unavailable", detail: "busy" };

/** platform/staff-interface/loading "A wait and a failure are said" */
test("the examinations of an assignment are asked for again once they were refused", async () => {
  let isBusy = true;
  answerRequests((path) =>
    !path.includes("/examinations")
      ? {
          id: "stf_ani",
          display_name: "Ani",
          email_address: "ani@example.org",
          enrolled: true,
          active: true,
          roles: ["invigilator"],
          assignments: [],
          sign_in_link: null,
        }
      : isBusy
        ? Response.json(BUSY, {
            status: 503,
            headers: { "Content-Type": "application/problem+json" },
          })
        : {
            data: path.includes("draft")
              ? [
                  {
                    id: "exm_1",
                    title: "Mars",
                    opens_at: "2027-01-11T02:00:00Z",
                  },
                ]
              : [],
          },
  );
  const { host } = showScreen(
    <>
      <StaffMemberScreen
        id="stf_ani"
        me={{ id: "stf_budi" } as never}
        onMeChanged={() => undefined}
      />
      <ReadsOfScreen />
    </>,
  );
  await expect.poll(() => host.textContent).toContain(ENGLISH.retry);
  expect(host.querySelectorAll("[role=alert]")).toHaveLength(1);
  isBusy = false;
  (await shownButton(host, ENGLISH.retry)).click();
  await expect.poll(() => host.textContent).toContain("Mars");
});
