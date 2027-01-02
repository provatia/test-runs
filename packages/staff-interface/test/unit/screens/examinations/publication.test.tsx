import type { ExaminationInFull } from "@provatia/platform-client";
import { expect, test, vi } from "vitest";

import { useLoaded } from "../../../../src/api/loading.ts";
import { ENGLISH as ENGLISH_EXAMINATIONS } from "../../../../src/locales/examinations/english.ts";
import { INDONESIAN as EXAMINATIONS } from "../../../../src/locales/examinations/indonesian.ts";
import { ENGLISH } from "../../../../src/locales/english.ts";
import { INDONESIAN } from "../../../../src/locales/indonesian.ts";
import { LocaleContext } from "../../../../src/locales/localization.tsx";
import { examinationsStrings } from "../../../../src/locales/part-strings.ts";
import { Publication } from "../../../../src/screens/examinations/publication.tsx";
import {
  answerRequests,
  buttonOf,
  drawn,
  press,
  refused,
  settle,
  shownButton,
  showScreen,
} from "../../../support.tsx";
import { AFTERNOON, DRAFT, READ_ONCE, testOrNothing } from "./support.ts";

const WORDS = EXAMINATIONS.examinations;

/**
 * platform/staff-interface/actions#Examination in Safe Exam Browser without a key
 * platform/staff-interface/actions#Browser Exam Keys of an earlier configuration
 */
test.for([
  [[], WORDS.browserExamKeyNeeded],
  [["d4".repeat(32)], WORDS.browserExamKeysOutdated],
] as const)(
  "an examination in Safe Exam Browser that lists the keys %j says in Indonesian what it needs",
  async ([keys, said]) => {
    await examinationsStrings.load("id");
    const examination: ExaminationInFull = {
      ...DRAFT,
      entries: 30,
      candidates_read: "score",
      safe_exam_browser: true,
      browser_exam_keys: [...keys],
    };
    answerRequests((path) =>
      path.startsWith("/v1/tests/")
        ? testOrNothing(path)
        : refused(422, "invalid_request", ["/browser_exam_keys"]),
    );
    const { host } = showScreen(
      <LocaleContext value={{ language: "id", strings: INDONESIAN }}>
        <Publication
          examination={examination}
          read={READ_ONCE}
          onPublished={() => undefined}
        />
      </LocaleContext>,
    );
    press(await shownButton(host, WORDS.publish(30)));
    await expect.poll(() => document.activeElement?.textContent).toBe(said);
    expect(host.querySelector("[lang='en']")).toBeNull();
  },
);

/** platform/staff-interface/loading#Publication that takes long */
test("a publication that is confirmed and takes long is said to be under way until it is answered", async () => {
  const { promise, resolve } = Promise.withResolvers<object>();
  answerRequests((path) =>
    path.startsWith("/v1/tests/") ? testOrNothing(path) : promise,
  );
  const words = ENGLISH_EXAMINATIONS.examinations;
  const onPublished = vi.fn();
  const { host } = showScreen(
    <Publication
      examination={{ ...AFTERNOON, candidates_read: "score" }}
      read={READ_ONCE}
      onPublished={onPublished}
    />,
  );
  press(await shownButton(host, words.publish(30)));
  await drawn();
  settle();
  press(buttonOf(document.querySelector("dialog") ?? host, words.publish(30)));
  const said = () => host.querySelector("form [role='status']")?.textContent;
  expect(said()).toBe("");
  await expect.poll(said, { timeout: 3000 }).toBe(ENGLISH.underWay);
  resolve({});
  await expect.poll(() => onPublished.mock.calls.length).toBe(1);
  expect(said()).toBe("");
});

/** platform/staff-interface/actions#Draft changed while its publication is asked about */
test("a draft that a colleague changes while its publication is asked about is not published as another, and asked about again", async () => {
  const words = ENGLISH_EXAMINATIONS.examinations;
  const path = `/v1/examinations/${AFTERNOON.id}`;
  const kept = { ...AFTERNOON, candidates_read: "score" as const, changes: 1 };
  const onPublished = vi.fn();
  answerRequests((asked, _, headers) => {
    const tag = `"${String(kept.changes)}"`;
    if (asked === path) {
      return Response.json(kept, { headers: { ETag: tag } });
    }
    if (asked.startsWith("/v1/tests/")) {
      return testOrNothing(asked);
    }
    return headers.get("if-match") === tag
      ? kept
      : refused(412, "precondition_failed");
  });
  function Draft() {
    const { value, tag, renew } = useLoaded<ExaminationInFull>(path, {
      followedAfter: 20,
    });
    return value === undefined ? null : (
      <Publication
        examination={value}
        read={{ value, tag, renew }}
        onPublished={onPublished}
      />
    );
  }
  const { host } = showScreen(<Draft />);
  /** What the dialog asks once the button that names `entries` is pressed. */
  const asked = async (entries: number) => {
    press(await shownButton(host, words.publish(entries)));
    await drawn();
    settle();
    return document.querySelector("dialog") ?? host;
  };

  const dialog = await asked(30);
  Object.assign(kept, { title: "Another", entries: 31, changes: 2 });
  await shownButton(host, words.publish(31));
  expect(dialog.textContent).toContain(words.publishTitle(AFTERNOON.title));
  press(buttonOf(dialog, words.publish(30)));

  await expect
    .poll(() => host.textContent)
    .toContain(ENGLISH.problems.examination_changed);
  expect(onPublished).not.toHaveBeenCalled();

  const again = await asked(31);
  expect(again.textContent).toContain(words.publishTitle("Another"));
  press(buttonOf(again, words.publish(31)));
  await expect.poll(() => onPublished.mock.calls.length).toBe(1);
});
