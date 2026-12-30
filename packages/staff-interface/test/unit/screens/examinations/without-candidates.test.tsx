import type { ExaminationInFull } from "@provatia/platform-client";
import { expect, test } from "vitest";

import { ENGLISH as EXAMINATIONS } from "../../../../src/locales/examinations/english.ts";
import { ExaminationScreen } from "../../../../src/screens/examinations/examination.tsx";
import {
  answerRequests,
  buttonOf,
  press,
  shownButton,
  showScreen,
} from "../../../support.tsx";
import { DRAFT } from "./support.ts";

const WORDS = EXAMINATIONS.examinations;

/** The page of `examination`, as an invigilator opens it. */
function pageOf(examination: ExaminationInFull) {
  const asked = answerRequests(() => examination);
  const { host } = showScreen(
    <ExaminationScreen
      id={examination.id}
      me={{
        assignments: [],
        roles: ["invigilator"],
        scopes: [
          "examinations:write",
          "entries:write",
          "invigilation:read",
          "results:read",
          "results:release",
        ],
      }}
    />,
  );
  /** The filled buttons and links, each with where it leads. */
  const filled = () =>
    [...host.querySelectorAll<HTMLElement>('[data-variant="primary"]')].map(
      (each) => [each.textContent, each.getAttribute("href")],
    );
  return { host, asked, filled };
}

/** What leads to adding candidates to the draft. */
const ADDING = [
  WORDS.addCandidates,
  expect.stringContaining(`/examinations/${DRAFT.id}/candidates`),
];

/** platform/staff-interface/examinations#Draft without a candidate */
test("a draft that nobody takes leads to adding candidates, and is published without them", async () => {
  const { host, asked, filled } = pageOf(DRAFT);
  const publish = await shownButton(host, WORDS.publish(0));
  expect(filled()).toEqual([ADDING]);
  expect(host.textContent).toContain(WORDS.nobodyEntered);
  expect(host.textContent).toContain(WORDS.publicationBeforeCandidates);
  expect(host.textContent).not.toContain(WORDS.publicationPurpose);

  press(publish);

  await expect
    .poll(asked)
    .toContain(`/v1/examinations/${DRAFT.id}/publication`);
});

/** platform/staff-interface/examinations#Publication before every score is there */
test("a draft says before its publication who has no score yet and how many parts candidates take, and is published", async () => {
  const { host, asked } = pageOf({
    ...DRAFT,
    entries: 500,
    candidate_needs: {
      scores: [
        {
          identifier: "SKD",
          label: "Nilai SKD",
          number_type: "float",
          missing: 12,
        },
      ],
      parts: [
        { identifier: "PSI", title: "Psikotes", variable: "CHOSEN" },
        { identifier: "PRA", title: "Praktik", variable: "CHOSEN" },
      ],
      parts_taken: [
        { parts: 2, entries: 485 },
        { parts: 1, entries: 3 },
        { parts: 0, entries: 12 },
      ],
    },
  });
  await expect
    .poll(() => host.textContent)
    .toContain("12 have no Nilai SKD yet.");
  expect(host.textContent).toContain(
    "485 take 2 parts, 3 take 1 part, and 12 chose none.",
  );
  press(buttonOf(host, WORDS.publish(500)));
  await expect
    .poll(asked)
    .toContain(`/v1/examinations/${DRAFT.id}/publication`);
});

/** platform/staff-interface/examinations#Two candidates without a part */
test("a draft says before its publication how many have no part of a test that has no other", async () => {
  const { host } = pageOf({
    ...DRAFT,
    entries: 3,
    candidate_needs: {
      scores: [],
      parts: [{ identifier: "PSI", title: "Psikotes", variable: "CHOSEN" }],
      every_part_chosen: true,
      parts_taken: [
        { parts: 1, entries: 1 },
        { parts: 0, entries: 2 },
      ],
    },
  });
  await expect
    .poll(() => host.querySelector("mark")?.textContent)
    .toBe(WORDS.withoutPart(2));
  expect(host.textContent).toContain(
    `${WORDS.chosenParts}: ${WORDS.taking(1, 1)}.`,
  );
});

/**
 * platform/staff-interface/examinations#Practice test published while it is open
 * platform/staff-interface/examinations#Examination published for now
 */
test.for([
  ["automatic", "results", WORDS.results, WORDS.enterAlone],
  ["invigilator", "invigilation", WORDS.openInvigilation, WORDS.nobodyWaits],
] as const)(
  "an open examination whose candidates are admitted by %s leads to its codes until one of them has entered, and then to its %s",
  async ([admittedBy, path, button, said]) => {
    const open = {
      ...DRAFT,
      state: "published",
      opens_at: "2026-01-11T08:00:00Z",
      closes_at: "2099-01-11T10:00:00Z",
      admitted_by: admittedBy,
      entries: 30,
    } as const;
    const of = (place: string) =>
      expect.stringContaining(`/examinations/${DRAFT.id}/${place}`) as unknown;
    const { host, filled } = pageOf(open);
    await expect.poll(filled).toEqual([[WORDS.shareCodes, of("access-codes")]]);
    expect(host.textContent).toContain(WORDS.codesUnused(30));

    const entered = pageOf({ ...open, codes_used: true });
    await expect.poll(entered.filled).toEqual([[button, of(path)]]);
    expect(entered.host.textContent).toContain(said);
  },
);

/** platform/staff-interface/examinations#Open examination without a candidate */
test.for([
  ["before it opens", "2099-01-11T08:00:00Z"],
  ["once it is open", "2026-01-11T08:00:00Z"],
] as const)(
  "a published examination that nobody takes says so %s, and of no code",
  async ([, opens]) => {
    const { host, filled } = pageOf({
      ...DRAFT,
      state: "published",
      opens_at: opens,
      closes_at: "2099-01-11T10:00:00Z",
    });
    await expect.poll(filled).toEqual([ADDING]);
    expect(host.textContent).toContain(WORDS.nobodyEntered);
    expect(host.textContent).not.toContain(WORDS.codesReady(0));
    expect(host.textContent).not.toContain(WORDS.enterAlone);
  },
);
