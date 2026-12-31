/** The retention of closed examinations, on its screen and on theirs. */
import type { Organization } from "@provatia/platform-client";
import { expect, test } from "vitest";
import { userEvent } from "vitest/browser";

import { ENGLISH } from "../../../src/locales/english.ts";
import { ENGLISH as EXAMINATIONS } from "../../../src/locales/examinations/english.ts";
import { ENGLISH as SETTINGS } from "../../../src/locales/settings/english.ts";
import { ExaminationScreen } from "../../../src/screens/examinations/examination.tsx";
import { ClosedExaminationSettings } from "../../../src/screens/settings/closed-examinations.tsx";
import {
  answerRequests,
  buttonOf,
  drawn,
  press,
  showScreen,
} from "../../support.tsx";
import { DRAFT } from "./examinations/support.ts";

/** An organisation that keeps its closed examinations. */
const KEPT: Organization = {
  photo_retention_days: null,
  examination_retention_days: null,
  next_examination_deletion: null,
};

/** One with an examination closed long before the retention it was given. */
const DELETED: Organization = {
  ...KEPT,
  examination_retention_days: 365,
  next_examination_deletion: {
    deletes_at: "2027-03-08T05:00:00Z",
    examination: "exm_1",
    title: "Planets 2024",
    count: 3,
  },
};

/**
 * platform/staff-interface/settings#Retention about to be given
 * platform/staff-interface/settings#Retention shortened
 */
test("a retention given names the first examination it deletes, and one press keeps them all", async () => {
  const words = SETTINGS.closedExaminations;
  const sent: unknown[] = [];
  answerRequests((_, body) => {
    if (body === undefined) {
      return KEPT;
    }
    sent.push(JSON.parse(body));
    return sent.length === 1 ? DELETED : KEPT;
  });
  const { host } = showScreen(<ClosedExaminationSettings />);
  await expect.poll(() => host.textContent).toContain(words.kept);
  expect(host.textContent).toContain(words.whatGoes);
  expect(words.whatGoes).toContain("checks one of those score reports");

  await userEvent.fill(host.querySelector("input") ?? host, "365");
  buttonOf(host, words.turnOn).click();

  await expect
    .poll(() => host.textContent)
    .toContain(
      "Planets 2024 will be deleted on 8 March 2027, and 2 more within a day.",
    );
  expect(host.textContent).toContain(words.deleted(365));
  buttonOf(host, words.turnOff).click();
  await expect.poll(() => host.textContent).toContain(words.kept);
  expect(sent).toEqual([
    { examination_retention_days: 365 },
    { examination_retention_days: null },
  ]);
});

test("a retention out of range is refused with the days it may have", async () => {
  const words = SETTINGS.closedExaminations;
  answerRequests((_, body) =>
    body === undefined
      ? KEPT
      : Response.json(
          {
            status: 422,
            code: "invalid_request",
            detail: "the body is refused",
            errors: [
              {
                field: "/examination_retention_days",
                detail: "must be an integer from 30 to 3650",
              },
            ],
          },
          {
            status: 422,
            headers: { "Content-Type": "application/problem+json" },
          },
        ),
  );
  const { host } = showScreen(<ClosedExaminationSettings />);
  await expect.poll(() => host.textContent).toContain(words.kept);
  expect(host.textContent).not.toContain(words.retentionRule);

  await userEvent.fill(host.querySelector("input") ?? host, "7");
  buttonOf(host, words.turnOn).click();

  await expect.poll(() => host.textContent).toContain(words.retentionRule);
});

/** platform/staff-interface/actions#Deleting an examination with score reports */
test("the question before a deletion names the score reports that go with the examination, where there are any", async () => {
  const words = EXAMINATIONS.examinations;
  const me = {
    assignments: [],
    roles: ["administrator"],
    scopes: ["records:delete"],
  };
  const asked = async (issued: object) => {
    answerRequests(() => ({
      ...DRAFT,
      state: "closed",
      entries: 30,
      ...issued,
    }));
    const { host, show } = showScreen(
      <ExaminationScreen id="exm_1" me={me as never} />,
    );
    await expect.poll(() => host.textContent).toContain(words.stages.done);
    press(buttonOf(host, ENGLISH.more));
    await drawn();
    press(buttonOf(host, words.delete));
    await drawn();
    const question = document.querySelector("dialog:modal")?.textContent;
    show(null);
    return question;
  };

  expect(await asked({ score_reports_issued: 28 })).toContain(
    `${words.deleteClosedConsequences} ${words.deleteReports(28)}`,
  );
  expect(await asked({})).toContain(words.deleteClosedConsequences);
  expect(await asked({})).not.toContain("score report");
});

/** platform/staff-interface/settings#Page of a closed examination */
test("a closed examination says the day it is deleted, and one that is kept says none", async () => {
  const words = EXAMINATIONS.examinations;
  const results = { assignments: [], roles: ["results"], scopes: [] };
  const closed = { ...DRAFT, state: "closed", entries: 30 };
  answerRequests((path) =>
    path === "/v1/examinations/exm_1"
      ? { ...closed, deletes_at: "2027-05-30T05:00:00Z" }
      : { ...closed, id: "exm_2" },
  );

  const deleted = showScreen(
    <ExaminationScreen id="exm_1" me={results as never} />,
  );
  await expect
    .poll(() => deleted.host.textContent)
    .toContain("It will be deleted on 30 May 2027.");
  const kept = showScreen(
    <ExaminationScreen id="exm_2" me={results as never} />,
  );
  await expect.poll(() => kept.host.textContent).toContain(words.stages.done);
  expect(kept.host.textContent).not.toContain("deleted");
});
