/** The way back to the marks that a marker gave. */
import type { GivenMark } from "@provatia/platform-client";
import { expect, test } from "vitest";

import { ENGLISH as EXAMINATIONS } from "../../../../../src/locales/examinations/english.ts";
import { ExaminationsToMarkScreen } from "../../../../../src/screens/examinations/marking/examinations.tsx";
import { Progress } from "../../../../../src/screens/examinations/marking/progress.tsx";
import { shownEnd } from "../../../../../src/time/shown.ts";
import { answerRequests, refused, showScreen } from "../../../../support.tsx";

const WORDS = EXAMINATIONS.marking;

const FIRST: GivenMark = {
  response: "rsp_1",
  item: "ESSAY",
  number: 3,
  title: "Red planet",
  values: { SCORE: 3.5 },
  marked_at: "2027-01-10T09:36:00Z",
};

/** The section of `host` called `title`: its rows, and where they lead. */
function sectionOf(host: HTMLElement, title: string) {
  const section = [...host.querySelectorAll("section")].find(
    (each) => each.querySelector("h2")?.textContent === title,
  );
  return (
    section && {
      rows: [...section.querySelectorAll("li")].map((row) => row.textContent),
      links: [...section.querySelectorAll("li a")].map((link) =>
        link.getAttribute("href"),
      ),
    }
  );
}

/** platform/staff-interface/results#Wrong key on the last answer */
test("the marks that a marker may change stand on the marking of their examination, each with its question, its value, and its time, and lead to their responses", async () => {
  const last: GivenMark = {
    response: "rsp_2",
    item: "A B",
    title: "Orbits",
    values: { SCORE: 3 },
    marked_at: "2027-01-11T02:18:00Z",
  };
  answerRequests((path) =>
    path === "/v1/examinations/exm_1/own-marks"
      ? { data: [last, FIRST] }
      : { title: "Astronomy", items: [] },
  );
  const { host } = showScreen(
    <Progress id="exm_1" readsExaminations={false} />,
  );

  await expect
    .poll(() => sectionOf(host, WORDS.ownMarks.title))
    .toEqual({
      rows: [
        `Orbits${shownEnd(last.marked_at, "en")}3`,
        `${WORDS.question(3)}${shownEnd(FIRST.marked_at, "en")}3.5`,
      ],
      links: [
        "/examinations/exm_1/marking/A%20B/rsp_2",
        "/examinations/exm_1/marking/ESSAY/rsp_1",
      ],
    });
});

test("a marker without a mark to change reads nothing of marks, and one whose marks were not read is told so", async () => {
  let marks: unknown = { data: [] };
  const paths = answerRequests((path) =>
    path.endsWith("/own-marks") ? marks : { title: "Astronomy", items: [] },
  );
  const { host, show } = showScreen(
    <Progress id="exm_1" readsExaminations={false} />,
  );
  await expect.poll(() => host.textContent).toContain(WORDS.noItems);
  await expect.poll(paths).toContain("/v1/examinations/exm_1/own-marks");
  expect(sectionOf(host, WORDS.ownMarks.title)).toBeUndefined();

  marks = refused(500, "internal_error");
  show(<Progress key="again" id="exm_1" readsExaminations={false} />);
  await expect
    .poll(() => host.querySelector("section [role=alert]"))
    .not.toBeNull();
});

/** platform/staff-interface/results#Wrong mark remembered the next day */
test("an examination with nothing left but marks to change stands apart from those with a response, and leads to them", async () => {
  answerRequests((path) =>
    path === "/v1/examinations-marked"
      ? { data: [{ id: "exm_1", title: "Astronomy" }] }
      : { data: [] },
  );
  const { host } = showScreen(<ExaminationsToMarkScreen />);

  await expect
    .poll(() => sectionOf(host, WORDS.marksGiven.title))
    .toEqual({
      rows: ["Astronomy"],
      links: ["/examinations/exm_1/marking"],
    });
  expect(host.textContent).toContain(WORDS.nothingToMark);
});
