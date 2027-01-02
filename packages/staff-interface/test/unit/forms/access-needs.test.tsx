/** The access needs in a form: read, stated, and said in one line. */
import type {
  AccessNeeds,
  AdditionalTimeOfEntry,
  CandidateRecord,
} from "@provatia/platform-client";
import { expect, onTestFinished, test, vi } from "vitest";
import { userEvent } from "vitest/browser";

import {
  enteredNeeds,
  saidNeeds,
  statedNeeds,
} from "../../../src/forms/access-needs/needs.ts";
import { ENGLISH } from "../../../src/locales/access-needs/english.ts";
import { INDONESIAN } from "../../../src/locales/access-needs/indonesian.ts";
import { ENGLISH as WORDS } from "../../../src/locales/english.ts";
import { CandidateRecordScreen } from "../../../src/screens/candidates/candidate-record.tsx";
import { shownAt } from "../../../src/time/shown.ts";
import { Toasts } from "../../../src/toast.tsx";
import {
  answerRequests,
  buttonOf,
  giveFiles,
  press,
  refused,
  shownButton,
  showScreen,
} from "../../support.tsx";

/** No access need. */
const NONE: AccessNeeds = {
  breaks: false,
  interface_languages: [],
  active: [],
  offered: [],
};

/** Every kind of access need. */
const ALL: AccessNeeds = {
  more_time: { kind: "multiplier", multiplier: 1.3 },
  breaks: true,
  interface_languages: ["nl", "id"],
  active: [
    { support: "text-appearance", font_size: 24 },
    { support: "sign-language", language: "inl" },
  ],
  offered: [
    { support: "magnification", zoom: 1.5 },
    { support: "keyword-translation", language: "ar" },
  ],
};

/** A PNP document, as a record holds it. */
const DOCUMENT = "<access-for-all-pnp/>";

/** The record of Budi with `needs`, in the PNP document `document`. */
function record(
  needs: AccessNeeds,
  document: string | null,
  other: CandidateRecord["other_needs"] = { stated: [], prohibited: [] },
): object {
  return {
    id: "cnd_budi",
    candidate: "budi",
    reference: "2027-0042",
    name: "Budi",
    has_photo: false,
    pnp_document: document,
    access_needs: needs,
    other_needs: other,
    created_at: "2027-01-11T08:00:00Z",
  };
}

/**
 * Answers a request that holds a body, or that reads the record, as `answer`
 * does, and says that examinations give its candidate `times` of their own.
 */
function answerRecord(
  answer: (body: string | undefined) => unknown,
  times: readonly AdditionalTimeOfEntry[] = [],
): void {
  answerRequests((path, body) =>
    path.endsWith("/additional-times") ? { data: times } : answer(body),
  );
}

/** Shows the record as a staff member who may change it sees it. */
function showRecord(): HTMLElement {
  return showScreen(
    <Toasts>
      <main>
        <CandidateRecordScreen
          id="cnd_budi"
          scopes={["candidates:write"]}
          arePhotosHeld={false}
        />
      </main>
    </Toasts>,
  ).host;
}

/** Opens the fields that wait under `label`. */
async function open(host: HTMLElement, label: string): Promise<void> {
  const summary = await vi.waitFor(() => {
    const found = [...host.querySelectorAll("summary")].find(
      ({ textContent }) => textContent === label,
    );
    if (found === undefined) {
      throw new Error(`${label} is not shown`);
    }
    return found;
  });
  summary.click();
}

/** platform/staff-interface/candidates#Document from elsewhere in the form */
test("needs entered nowhere are stated as they were read, whatever they are", () => {
  for (const needs of [
    NONE,
    ALL,
    { ...NONE, more_time: { kind: "multiplier", multiplier: 1.5 } },
    { ...NONE, more_time: { kind: "multiplier", multiplier: 1.333 } },
    { ...NONE, more_time: { kind: "minutes", minutes: 15 } },
    { ...NONE, more_time: { kind: "unlimited" } },
    { ...NONE, interface_languages: ["x-school"] },
  ] satisfies AccessNeeds[]) {
    expect(statedNeeds(enteredNeeds(needs))).toEqual(needs);
  }
});

test("each choice of more time asks for as much as it says", () => {
  expect(
    (["quarter", "half", "double"] as const).map((time) => [
      ENGLISH.times[time],
      statedNeeds({ ...enteredNeeds(NONE), time }),
    ]),
  ).toMatchObject([
    ["A quarter as much again", { more_time: { multiplier: 1.25 } }],
    ["Half as much again", { more_time: { multiplier: 1.5 } }],
    ["Twice the time", { more_time: { multiplier: 2 } }],
  ]);
});

test("a share of time is entered with a point or a comma, and one that is no number is left to the API to refuse", () => {
  const entered = { ...enteredNeeds(NONE), time: "share" as const };
  expect(statedNeeds({ ...entered, percent: "12,5" })).toMatchObject({
    more_time: { multiplier: 1.125 },
  });
  expect(statedNeeds({ ...entered, percent: "much" })).toMatchObject({
    more_time: { multiplier: "much" },
  });
});

/** platform/staff-interface/candidates#More time given with the keyboard */
test("the needs are said in one line of plain words, in each language", () => {
  const usual: AccessNeeds = {
    ...NONE,
    more_time: { kind: "multiplier", multiplier: 1.5 },
    active: [{ support: "text-appearance", font_size: 18 }],
  };
  expect(saidNeeds(usual, ENGLISH, "en")).toBe(
    "Half as much time again, larger text",
  );
  expect(saidNeeds(usual, INDONESIAN, "id")).toBe(
    "Waktu tambah setengah, teks lebih besar",
  );
  expect(saidNeeds(ALL, ENGLISH, "en")).toBe(
    "30% more time, breaks, larger text, sign language (Indonesian Sign Language), buttons and messages in Dutch, Indonesian, may turn on: everything larger, translations of words (Arabic)",
  );
  // A language of private use, which has no name.
  expect(
    saidNeeds({ ...NONE, interface_languages: ["x-school"] }, ENGLISH, "en"),
  ).toBe("Buttons and messages in x-school");
  expect(saidNeeds(NONE, ENGLISH, "en")).toBeUndefined();
});

/** platform/staff-interface/candidates#Reading aloud beside a screen reader */
test("reading aloud and a screen reader are never chosen together, and the form says so before it is sent", async () => {
  const sent: unknown[] = [];
  answerRecord((body) => {
    if (body !== undefined) {
      sent.push(JSON.parse(body));
    }
    return record(
      { ...NONE, active: [{ support: "screen-reader" }] },
      DOCUMENT,
    );
  });
  const host = showRecord();
  await open(host, ENGLISH.change);
  const { spoken, "screen-reader": screenReader } = ENGLISH.supports;
  const choice = (label: string) => {
    const found = [...host.querySelectorAll("label")].find(
      ({ textContent }) => textContent === label,
    );
    const input = found?.querySelector("input");
    if (!input) {
      throw new Error(`${label} is not shown`);
    }
    const description = input.getAttribute("aria-describedby") ?? "";
    return {
      input,
      state: [
        input.checked,
        input.disabled,
        document.getElementById(description)?.textContent,
      ],
    };
  };
  expect(choice(screenReader.label).state).toEqual([
    true,
    false,
    screenReader.description,
  ]);
  expect(choice(spoken.label).state).toEqual([
    false,
    true,
    ENGLISH.oneOfTwo(screenReader.label),
  ]);

  choice(screenReader.label).input.click();
  await expect
    .poll(() => choice(spoken.label).state)
    .toEqual([false, false, spoken.description]);
  choice(spoken.label).input.click();
  await expect
    .poll(() => choice(screenReader.label).state)
    .toEqual([false, true, ENGLISH.oneOfTwo(spoken.label)]);
  press(buttonOf(host, ENGLISH.save));
  await expect
    .poll(() => sent)
    .toEqual([{ access_needs: { active: [{ support: "spoken" }] } }]);
});

/** platform/staff-interface/candidates#Need set by mistake */
test("needs set by mistake are taken back where that is said, those of a record that had none too", async () => {
  let held = record(NONE, null);
  const sent: unknown[] = [];
  answerRecord((body) => {
    if (body !== undefined) {
      sent.push(JSON.parse(body));
      held =
        sent.length === 1
          ? record({ ...NONE, breaks: true }, DOCUMENT)
          : record(NONE, null);
    }
    return held;
  });
  const host = showRecord();
  await open(host, ENGLISH.change);
  const breaks = [...host.querySelectorAll("label")].find(
    ({ textContent }) => textContent === ENGLISH.breaks,
  );
  breaks?.click();
  press(buttonOf(host, ENGLISH.save));
  await expect.poll(() => host.textContent).toContain(ENGLISH.saved);
  expect(sent).toEqual([{ access_needs: { breaks: true } }]);
  expect(host.querySelector(".staff-said-needs")?.textContent).toBe("Breaks");
  press(buttonOf(host, WORDS.undo));
  await expect.poll(() => sent.length).toBe(2);
  expect(sent[1]).toEqual({ pnp_document: null });
  await expect.poll(() => host.textContent).toContain(ENGLISH.none);
});

/** platform/staff-interface/candidates#Document from elsewhere in the form */
test("the page names what the document states that no field shows, and that it is kept", async () => {
  answerRecord(() =>
    record({ ...NONE, more_time: { kind: "minutes", minutes: 15 } }, DOCUMENT, {
      stated: ["text-appearance/font-color"],
      prohibited: ["captions"],
    }),
  );
  const host = showRecord();
  await expect
    .poll(() => host.textContent)
    .toContain(
      `${ENGLISH.alsoStated} text-appearance/font-color. ${ENGLISH.alsoProhibited} ${ENGLISH.supports.captions.label}. ${ENGLISH.kept}`,
    );
  await open(host, ENGLISH.change);
  const minutes = host.querySelector<HTMLInputElement>("input[type=text]");
  expect(minutes?.value).toBe("15");
});

test("a size that is no number is refused at its field, and stays as typed", async () => {
  answerRecord((body) =>
    body !== undefined
      ? new Response(
          JSON.stringify({
            code: "invalid_request",
            detail: "refused",
            errors: [
              {
                field: "/access_needs/active/0/font_size",
                detail: "must be a number above 0",
              },
            ],
          }),
          {
            status: 422,
            headers: { "content-type": "application/problem+json" },
          },
        )
      : record(
          { ...NONE, active: [{ support: "text-appearance", font_size: 18 }] },
          DOCUMENT,
        ),
  );
  const host = showRecord();
  await open(host, ENGLISH.change);
  const size = host.querySelector<HTMLInputElement>("input[type=text]");
  if (size === null) {
    throw new Error("no size is shown");
  }
  await userEvent.fill(size, "large");
  press(buttonOf(host, ENGLISH.save));
  await expect
    .poll(() => host.querySelector(".provatia-field-error")?.textContent)
    .toBe(ENGLISH.aboveZeroRule);
  expect(size.value).toBe("large");
  expect(document.activeElement).toBe(size);
});

/** platform/staff-interface/candidates#More time after a time of their own */
test("an examination that gives a time of their own is named before the needs change and after", async () => {
  let held = record(NONE, null);
  answerRecord(
    (body) => {
      if (body !== undefined) {
        const half = { kind: "multiplier", multiplier: 1.5 } as const;
        held = record({ ...NONE, more_time: half }, DOCUMENT);
      }
      return held;
    },
    [
      {
        examination: "exm_algebra",
        examination_title: "Algebra",
        entry: "ent_budi",
        additional_seconds: { P1: 600, P2: 450 },
      },
    ],
  );
  const host = showRecord();
  const said = () =>
    host
      .querySelector('a[href="/examinations/exm_algebra/candidates/ent_budi"]')
      ?.closest("li")?.textContent;
  await expect.poll(said).toBe("Algebra10 minutes and 7.5 minutes");
  expect(host.textContent).toContain(ENGLISH.ownTimes);

  await open(host, ENGLISH.change);
  press(await shownButton(host, ENGLISH.save));
  await expect
    .poll(() => host.textContent)
    .toContain(`Half as much time again${ENGLISH.purpose}`);
  expect(said()).toBe("Algebra10 minutes and 7.5 minutes");
});

/** platform/staff-interface/candidates#More time than a published examination leaves */
test("an examination whose end cuts the needs short is named once they are saved, with when everyone stops", async () => {
  const end = "2027-01-11T11:00:00Z";
  let isGiven = false;
  answerRequests((path, body) => {
    if (path.endsWith("/additional-times")) {
      const probe = {
        examination: "exm_probe",
        examination_title: "Probe 1",
        entry: "ent_budi",
        additional_seconds: {},
        cut_short_at: end,
      };
      return { data: isGiven ? [probe] : [] };
    }
    isGiven ||= body !== undefined;
    return record({ ...NONE, breaks: isGiven }, isGiven ? DOCUMENT : null);
  });
  const host = showRecord();
  await open(host, ENGLISH.change);
  expect(host.textContent).not.toContain(ENGLISH.earlyEnds);
  press(await shownButton(host, ENGLISH.save));

  const said = () =>
    host.querySelector('a[href="/examinations/exm_probe"]')?.closest("li")
      ?.textContent;
  const stops = ENGLISH.everyoneStops(shownAt(end, "en"));
  await expect.poll(said).toBe(`Probe 1${stops}`);
  expect(host.textContent).toContain(ENGLISH.earlyEnds);
  expect(host.textContent).not.toContain(ENGLISH.ownTimes);
});

/** platform/staff-interface/candidates#Removal of needs that is not taken back */
test("access needs whose removal cannot be taken back say why", async () => {
  let isRemoved = false;
  answerRecord((body) => {
    if (body === undefined) {
      return record({ ...NONE, breaks: true }, DOCUMENT);
    }
    if (isRemoved) {
      return refused(503, "temporarily_unavailable");
    }
    isRemoved = true;
    return record(NONE, null);
  });
  const host = showRecord();
  press(await shownButton(host, ENGLISH.remove));
  press(await shownButton(host, WORDS.undo));
  await expect
    .poll(() => host.querySelector("[role=alert]")?.textContent)
    .toContain(WORDS.problems.temporarily_unavailable);
});

test("a PNP document corrected since it was chosen is refused as that", async () => {
  answerRecord(() => record(NONE, DOCUMENT));
  const reading = vi
    .spyOn(Blob.prototype, "text")
    .mockRejectedValue(new DOMException("changed", "NotReadableError"));
  onTestFinished(() => reading.mockRestore());
  const host = showRecord();
  await open(host, ENGLISH.change);
  await open(host, ENGLISH.document);
  giveFiles(host, new File(["<pnp/>"], "pnp.xml"));
  await expect.poll(() => host.textContent).toContain("pnp.xml");
  press(await shownButton(host, ENGLISH.replaceDocument));
  await expect
    .poll(() => host.querySelector("[role=alert]")?.textContent)
    .toBe(WORDS.fileChanged);
});
