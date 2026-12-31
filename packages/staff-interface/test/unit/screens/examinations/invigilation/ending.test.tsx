/** The ending of one candidate's examination for misconduct. */
import { expect, test } from "vitest";
import { page, userEvent } from "vitest/browser";

import { ENGLISH } from "../../../../../src/locales/english.ts";
import { ENGLISH as EXAMINATIONS } from "../../../../../src/locales/examinations/english.ts";
import { InvigilatedEntry } from "../../../../../src/screens/examinations/invigilation/entry.tsx";
import { Toasts } from "../../../../../src/toast.tsx";
import {
  answerRequests,
  drawn,
  refused,
  settle,
  showScreen,
} from "../../../../support.tsx";
import { DRAFT } from "../support.ts";

const { invigilation: WORDS, moves: MOVES } = EXAMINATIONS;
const REASON = "A second telephone on the desk";

/** platform/staff-interface/invigilation#Termination without a reason */
test("an examination is ended for misconduct once the reason is entered, and nothing is done without it", async () => {
  const asked: unknown[] = [];
  const isEnded = () => asked.length > 1;
  answerRequests((path, body) => {
    if (path.endsWith("/termination")) {
      asked.push(JSON.parse(body ?? ""));
      return isEnded() ? {} : refused(422, "invalid_request", ["/reason"]);
    }
    return path === "/v1/examinations/exm_1"
      ? { ...DRAFT, state: "published" }
      : path.endsWith("/observation")
        ? {
            id: "ent_Ani",
            candidate_record: "cnd_Ani",
            name: "Ani",
            room: null,
            state: isEnded() ? "completed" : "admitted",
            ...(isEnded()
              ? {}
              : {
                  attempt: {
                    id: "att_1",
                    state: "in_progress",
                    break_held: false,
                    cut_short: false,
                    items_presented: 3,
                    items_responded: 2,
                    remaining_times: [],
                  },
                }),
          }
        : path.endsWith("/record")
          ? { happenings: [] }
          : { data: [] };
  });
  showScreen(
    <Toasts>
      <main>
        <InvigilatedEntry
          id="exm_1"
          entry="ent_Ani"
          me={{
            assignments: [],
            roles: ["invigilator"],
            scopes: ["invigilation:read", "invigilation:write"],
          }}
        />
      </main>
    </Toasts>,
  );
  const end = { name: WORDS.end, exact: true };
  await userEvent.click(page.getByRole("button", end));
  const dialog = page.getByRole("alertdialog");
  await expect.element(dialog).toBeVisible();
  // The dialog leaves out a press that comes as it opens.
  await drawn();
  settle();
  // The answer that changes nothing has the focus.
  await expect
    .element(dialog.getByRole("button", { name: ENGLISH.cancel }))
    .toHaveFocus();

  await userEvent.click(dialog.getByRole("button", end));
  const field = dialog.getByLabelText(MOVES.reason);
  await expect.element(field).toHaveFocus();
  await expect.element(dialog.getByText(MOVES.rules["/reason"])).toBeVisible();

  await userEvent.fill(field, REASON);
  await userEvent.click(dialog.getByRole("button", end));
  await expect.element(page.getByText(WORDS.endedOne("Ani"))).toBeVisible();
  expect(asked).toEqual([{ reason: "" }, { reason: REASON }]);
  await expect.element(dialog).not.toBeInTheDocument();
  await expect
    .element(page.getByRole("heading", { level: 1, name: "Ani" }))
    .toHaveFocus();
});
