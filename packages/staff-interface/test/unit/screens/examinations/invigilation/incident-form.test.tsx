import { expect, test } from "vitest";
import { page, userEvent } from "vitest/browser";

import { ENGLISH } from "../../../../../src/locales/english.ts";
import { ENGLISH as EXAMINATIONS } from "../../../../../src/locales/examinations/english.ts";
import { IncidentForm } from "../../../../../src/screens/examinations/invigilation/incident-form.tsx";
import { answerRequests, refused, showScreen } from "../../../../support.tsx";

/** platform/staff-interface/actions#Time half entered */
test("a time half entered is there when an incident is returned to, and is refused beside it", async () => {
  const words = EXAMINATIONS.incidents;
  const sent: unknown[] = [];
  answerRequests((_, body) => {
    sent.push(body);
    return refused(422, "invalid_request", ["/occurred_at"]);
  });
  const form = <IncidentForm path="/v1/x" onRecorded={() => undefined} />;
  const { show } = showScreen(form);
  await userEvent.fill(page.getByLabelText(words.text), "The light failed.");
  await userEvent.click(page.getByText(words.more));
  const day = page.getByLabelText(ENGLISH.time.parts.day);
  await userEvent.fill(day, "31");
  show(null);
  show(form);
  await expect.element(day).toBeVisible();
  await expect.element(day).toHaveValue("31");
  await userEvent.click(page.getByRole("button", { name: words.record }));
  await expect
    .element(
      page
        .getByRole("group", { name: words.occurredAt })
        .getByText(words.rules["/occurred_at"]),
    )
    .toBeVisible();
  expect(sent).toEqual([expect.stringContaining('"occurred_at":"31')]);
});
