/**
 * Each screen of the staff interface in each state that looks otherwise,
 * and what leads to it. The type asks for every path of the interface, so
 * a screen that is new is shown here or fails the type check.
 */
import { expect, type Page } from "@playwright/test";
import type {
  ContentDescription,
  ExaminationInFull,
  ImportedContent,
  ImportedPackage,
  ObservationCounts,
  ResultOfOneAttempt,
  TakenList,
} from "@provatia/platform-client";
import { selectWords } from "@provatia/platform-testing/staff-screens";
import { type Answers, refusal } from "@provatia/platform-testing/stand-in";

import type { ScreenPath } from "../../src/navigation/paths.ts";
import { NO_RESULT } from "../release-counts.ts";
import type { AllStrings } from "../strings.ts";
import { ENGLISH_FOR_GUIDES } from "../test-templates.ts";
import {
  ABSENT,
  addedAnew,
  ADMINISTRATOR,
  ASSEMBLY,
  AT,
  CHANGED_WHILE_OPEN,
  CLOSED,
  CORRECTED,
  DRAFT,
  GROUPS,
  IMPORTED,
  INVIGILATOR,
  ITEM,
  ITEM_DESCRIPTION,
  KEYS_TO_CHECK,
  listing,
  MARKER,
  MARKERS,
  MEMBERS,
  NOT_EXCHANGEABLE,
  ONE_HELD,
  OPEN,
  page as pageOf,
  PASSAGE,
  PASSAGE_CORRECTED,
  PICTURE_STORED,
  PRACTICE,
  QUESTION,
  QUESTION_CORRECTED,
  QUESTION_SET,
  RECORDS,
  RELEASE,
  REPLACEMENT,
  RESULT,
  RESULT_READ,
  RESULTS,
  REWORDED,
  SOUND_READ,
  STAFF_IMPORTED,
  TAKEN,
  TEST,
  underWay,
  UNLIKE,
} from "./stand-in.ts";

/** The range that each mark of the essay was given in. */
const TO_FIVE = { SCORE: { minimum: 0, maximum: 5 } };

/** What a member of the staff does on a screen until it is in its state. */
type Step = (page: Page) => Promise<void>;

/** A state of a screen. */
export interface Shown {
  readonly at: string;
  /** What is answered otherwise than for the organisation as it is. */
  readonly answers?: Answers;
  readonly then?: Step;
}

/**
 * The states of a screen, by the names of their screenshots. The first is
 * taken on a phone too, so it is one that shows what a phone lays out
 * otherwise.
 */
type States = Readonly<Record<string, Shown>>;

const press =
  (name: string): Step =>
  (page) =>
    page.getByRole("button", { name, exact: true }).first().click();

/**
 * Presses a button of the dialog with a key: the dialog takes no press of
 * the pointer that comes as it opens, and the clock of a picture stands.
 */
const pressInDialog =
  (name: string): Step =>
  (page) =>
    page
      .getByRole("dialog")
      .getByRole("button", { name, exact: true })
      .press("Enter");

const open =
  (summary: string): Step =>
  (page) =>
    page
      .locator("summary")
      .filter({ hasText: new RegExp(`^${summary}`) })
      .first()
      .click();

const tick =
  (label: string): Step =>
  (page) =>
    page.getByText(label, { exact: true }).first().click();

const fill =
  (label: string, value: string): Step =>
  (page) =>
    page.getByLabel(label, { exact: true }).first().fill(value);

/** Pastes `html`, as a document is copied, into the field `label`. */
const paste =
  (label: string, html: string): Step =>
  (page) =>
    page
      .getByLabel(label, { exact: true })
      .first()
      .evaluate((field, copied) => {
        const clipboardData = new DataTransfer();
        clipboardData.setData("text/html", copied);
        field.focus();
        field.dispatchEvent(
          new ClipboardEvent("paste", {
            clipboardData,
            bubbles: true,
            cancelable: true,
          }),
        );
      }, html);

const select =
  (label: string, option: string): Step =>
  async (page) => {
    await page.getByLabel(label, { exact: true }).first().selectOption(option);
  };

/** Selects `word` in the text of the question, and presses `button`. */
const mark =
  (button: string, text = "#question-text") =>
  (word: string): Step =>
  async (page) => {
    await selectWords(page.locator(`${text} [role=textbox]`), word);
    await press(button)(page);
  };

const see =
  (text: string): Step =>
  (page) =>
    expect(page.getByText(text).first()).toBeVisible();

/** Takes each of `steps`. */
const each =
  (...steps: readonly Step[]): Step =>
  async (page) => {
    for (const step of steps) {
      await step(page);
    }
  };

/** A text whose words are made gaps. */
const GAPPED =
  "Mars is the fourth planet from the Sun. It looks red because its soil holds iron oxide, and two small moons orbit it.";

/** The answers that describe the item with `described`. */
function describedWith(described: Partial<ContentDescription>): Answers {
  return {
    [`GET /v1/content/${ITEM.id}/versions/${String(ITEM.version)}/description`]:
      { ...ITEM_DESCRIPTION, ...described },
  };
}

/** What an import answers of a test and its three questions, each so. */
function importOf(
  ...states: readonly Partial<ImportedContent>[]
): ImportedPackage {
  const content = [
    ["tst_ipa", "test", "Ulangan IPA"],
    ["itm_1", "item", "Fotosintesis"],
    ["itm_2", "item", "Massa atom"],
    ["itm_3", "item", "Rantai makanan"],
  ] as const;
  return {
    content: content.map(([id, kind, title], index) => ({
      id,
      kind,
      title,
      qti_identifier: id,
      version: 1,
      companion_materials: [],
      unchanged: false,
      ...states[index],
    })),
  };
}

/** Chooses the package to import. */
const chooseImport: Step = (page) =>
  page.locator("input[type=file]").setInputFiles({
    name: "mars.zip",
    mimeType: "application/zip",
    buffer: Buffer.from("package"),
  });

/** The refusal of a request that names the member at `pointer`. */
function refusedAt(...pointers: readonly string[]): object {
  return refusal(400, "invalid_request", {
    errors: pointers.map((pointer) => ({ field: pointer, detail: "refused" })),
  });
}

/** The answers where {@link MARKERS} mark, those at `indexes` by choice. */
function chosen(...indexes: readonly number[]): Answers {
  return {
    "GET /v1/staff-members": pageOf([...MEMBERS, ...MARKERS.staff]),
    "GET /v1/platform-credentials": pageOf([MARKERS.program]),
    [`GET /v1${AT.closed}/markers`]: {
      markers: indexes.map((index) => MARKERS.staff[index]?.id),
    },
  };
}

/**
 * The answers where those of {@link RECORDS} at `lacking` have no photo to an
 * examination to come, the first holds one, and each is found by reference.
 */
function photosHeld(...lacking: readonly number[]): Answers {
  const records = RECORDS.map((record, index) => ({
    ...record,
    has_photo: index === 0,
  }));
  return {
    "GET /v1/candidate-records": ({ searchParams }) =>
      pageOf(
        records.filter(({ reference }, index) =>
          searchParams.has("reference")
            ? reference === searchParams.get("reference")
            : lacking.includes(index),
        ),
      ),
    ...Object.fromEntries(
      records.map((record) => [
        `PUT /v1/candidate-records/${record.id}/photo`,
        record,
      ]),
    ),
  };
}

/** The photo of somebody before the colour `colour`, drawn in `page`. */
async function photoBefore(page: Page, colour: string): Promise<Buffer> {
  const url = await page.evaluate((background) => {
    const canvas = document.createElement("canvas");
    canvas.width = 300;
    canvas.height = 400;
    const context = canvas.getContext("2d");
    if (context !== null) {
      context.fillStyle = background;
      context.fillRect(0, 0, 300, 400);
      context.setTransform(10, 0, 0, 10, 0, 100);
      context.fillStyle = "#5f5d63";
      context.arc(15, 9, 6, 0, 2 * Math.PI);
      context.fill();
      context.fill(new Path2D("M3 30c0-8 5-12.5 12-12.5S27 22 27 30z"));
    }
    return canvas.toDataURL("image/jpeg");
  }, colour);
  return Buffer.from(url.slice(url.indexOf(",") + 1), "base64");
}

/** Chooses the photos of four candidates, and four files that are left out. */
const choosePhotos: Step = async (page) => {
  const photos = await Promise.all(
    ["#cfe0ee", "#dbe7d7", "#efdfcf", "#e0d8ea"].map((colour) =>
      photoBefore(page, colour),
    ),
  );
  const files = [
    ...photos.map((photo, index) => [
      `2027-004${String(index + 1)}.jpg`,
      photo,
    ]),
    ["2027-0045.jpg", Buffer.from("no photo")],
    ["2027-0074.jpg", photos[0]],
    ["2027-0042.png", photos[1]],
    ["IMG_2214.jpg", photos[2]],
  ] as [string, Buffer][];
  await page
    .locator("input[type=file]")
    .setInputFiles(
      files.map(([name, buffer]) => ({ name, mimeType: "image/jpeg", buffer })),
    );
};

const EMPTY = pageOf([]);

/** The answers where what the open examination presents was changed since. */
const CHANGED: Answers = {
  [`GET /v1${AT.open}/corrected-content`]: pageOf(CHANGED_WHILE_OPEN),
};

/** Where a template of several test parts is filled. */
const TEMPLATE = `/item-bank/templates/${ENGLISH_FOR_GUIDES.id}`;

/** Where a question is written. */
const NEW_QUESTION = "/item-bank/questions/new";

/** The states of each screen with a path, in the words `strings`. */
export function screens(
  strings: AllStrings,
): Readonly<Record<ScreenPath, States>> {
  const {
    examinations,
    candidates,
    assembly,
    questionSet,
    exchange,
    itemBank,
    newTest,
    question,
    questionKinds,
    staffMembers,
    staffImport,
    listEntry,
  } = strings;
  const chooseList =
    (...rows: readonly string[]): Step =>
    (page) =>
      page.locator("input[type=file]").setInputFiles({
        name: "january.csv",
        mimeType: "text/csv",
        buffer: Buffer.from(rows.join("\n")),
      });
  const { headings } = listEntry;
  const chooseStaff = chooseList(
    [headings.name, headings.email_address, headings.roles].join(";"),
    ...["Sari", "Budi", "Citra"].map(
      (name) =>
        `${name};${name.toLowerCase()}@example.org;${strings.roleNames.invigilator}`,
    ),
  );
  const written = each(
    fill(question.text, "Which planet is known as the red planet?"),
    ...["Venus", "Mars", "Jupiter", "Saturn"].map((planet, index) =>
      fill(question.option(index + 1), planet),
    ),
    (page) => page.getByLabel(question.isRight(2), { exact: true }).check(),
  );
  /** Who did not take the closed examination, on whose screen `then` is done. */
  const ofAbsent = (...then: readonly Step[]): Shown => ({
    at: `${AT.closed}/absent`,
    answers: {
      [`GET /v1${AT.closed}/entries`]: listing(ABSENT),
      [`POST /v1${AT.practice}/entries`]: {
        added: ABSENT.map(addedAnew),
        left_out: [],
      },
    },
    then: each(...then),
  });
  const enterAbsentIn = (title: string) =>
    press(
      examinations.ofExamination(
        strings.absences.enterCount(ABSENT.length),
        title,
      ),
    );
  /** What an invigilator assigned to "Lab 2" of `examination` alone reads. */
  const toTheStaffOfLab2 = (examination: ExaminationInFull): Answers => ({
    "GET /v1/me": {
      ...INVIGILATOR,
      assignments: [{ examination: examination.id, room: "Lab 2" }],
    },
    [`GET /v1/examinations/${examination.id}`]: {
      ...examination,
      covers_every_entry: false,
      rooms: [{ name: "Lab 2", entries: 5, without_attempt: 4 }],
      without_room: { entries: 0, without_attempt: 0 },
      // Who does not read the item bank is told of no question by its title.
      shared_items: examination.shared_items?.map((shared) => ({
        ...shared,
        titles: undefined,
        annulled_titles: undefined,
      })),
      superseded_content: examination.superseded_content?.map((corrected) => ({
        ...corrected,
        title: undefined,
      })),
    },
  });
  /**
   * The move of who is paused in the open examination, where `then` is done
   * and the test of the other leaves out what `leftOut` says.
   */
  const ofMovingSeveral = (
    leftOut: readonly object[],
    takenAlong: readonly object[],
    ...then: readonly Step[]
  ): Shown => ({
    at: `${AT.open}/invigilation/move`,
    answers: {
      [`GET /v1${AT.open}/observation`]: underWay,
      [`GET /v1/tests/${OPEN.test}`]: {
        timed_units: [
          { identifier: "P1", title: "Mechanics" },
          { identifier: "P2", title: "Optics" },
        ],
      },
      [`POST /v1${AT.practice}/entries`]: {
        added: takenAlong,
        left_out: leftOut,
      },
      ...Object.fromEntries(
        ABSENT.map((entry, index) => [
          `POST /v1${AT.open}/entries/${entry.id}/move`,
          { added: addedAnew(entry, index), left_out: leftOut },
        ]),
      ),
    },
    then: each(...then),
  });
  const moveThem = each(
    select(strings.moves.to, PRACTICE.id),
    fill(strings.moves.reason, "Power cut, 09:10"),
    async (page) => {
      await page.getByRole("main").locator("button[type='submit']").click();
    },
  );
  const ofKind = (
    kind: keyof AllStrings["questionKinds"],
    then: Step,
  ): Shown => ({
    at: NEW_QUESTION,
    then: each(
      select(question.kind, kind),
      fill(question.text, "What do you know of Mars?"),
      then,
    ),
  });
  const ofFurtherKind = (
    kind: keyof AllStrings["question"]["kindDescriptions"],
    text: string,
    ...then: readonly Step[]
  ): Shown => ({
    at: NEW_QUESTION,
    then: each(
      select(question.kind, "more"),
      press(`${questionKinds[kind]} ${question.kindDescriptions[kind]}`),
      fill(
        kind === "gaps" || kind === "words"
          ? question.markedText
          : kind === "parts"
            ? question.textBefore
            : question.text,
        text,
      ),
      ...then,
    ),
  });
  /** A question of a kind with a picture, on which a circle and a rectangle are. */
  const ofPicture = (
    kind: "labels" | "places",
    ...then: readonly Step[]
  ): Shown => ({
    ...ofFurtherKind(
      kind,
      "Where is the north pole of Mars?",
      async (page) => {
        await page.locator("#question-picture input[type=file]").setInputFiles({
          name: "mars.png",
          mimeType: "image/png",
          buffer: Buffer.from("picture"),
        });
        await expect(page.locator(".staff-picture > img")).toBeVisible();
      },
      press(question.onPicture.addCircle),
      ...[
        [question.onPicture.left, "40"],
        [question.onPicture.top, "8"],
        [question.onPicture.width, "15"],
      ].map(([label = "", percent = ""]) => fill(label, percent)),
      fill(question.onPicture.nameOf(1), "The upper edge"),
      press(question.onPicture.addRectangle),
      fill(question.onPicture.left, "75"),
      ...then,
    ),
    answers: PICTURE_STORED,
  });
  /** Makes `word` the gap `number`, with `choices` beside it, and closes it. */
  const gap = (
    number: number,
    word: string,
    ...choices: readonly string[]
  ): Step =>
    each(
      mark(question.makeGap)(word),
      ...choices.map(
        (choice, index): Step =>
          (page) =>
            page
              .locator("[id^=question-gap-] > details")
              .nth(number - 1)
              .getByLabel(question.column(index + 2), { exact: true })
              .fill(choice),
      ),
      open(`${String(number)} \u00b7 ${word}`),
    );
  return {
    "/account": { account: { at: "/account" } },
    "/examinations": {
      examinations: { at: "/examinations" },
      "examinations, none": {
        at: "/examinations",
        answers: {
          "GET /v1/examinations": EMPTY,
          "GET /v1/tests": EMPTY,
        },
      },
      "examinations, unread": {
        at: "/examinations",
        answers: {
          "GET /v1/examinations": refusal(503, "temporarily_unavailable"),
        },
      },
      "examinations, to a marker": {
        at: "/examinations",
        answers: { "GET /v1/me": MARKER },
      },
    },
    "/examinations/new": {
      "new examination": { at: "/examinations/new" },
      "new examination, with every setting": {
        at: "/examinations/new",
        then: open(examinations.moreSettings),
      },
      "new examination, not whole": {
        at: "/examinations/new",
        then: press(examinations.submitCreate),
      },
      "new examination, like another": {
        at: `/examinations/new?like=${CLOSED.id}`,
        answers: { [`GET /v1/tests/${TEST.id}`]: { ...TEST, version: 4 } },
      },
    },
    "/examinations/:examination": {
      "examination, open": { at: AT.open },
      "examination, open, its more": {
        at: AT.open,
        then: press(strings.more),
      },
      "examination, open, to an invigilator": {
        at: AT.open,
        answers: toTheStaffOfLab2(OPEN),
      },
      "examination, open, its content changed": {
        at: AT.open,
        answers: CHANGED,
      },
      "examination, entered alone": { at: AT.practice },
      "examination, a draft": { at: AT.draft },
      "examination, a draft to confirm": {
        at: AT.draft,
        then: press(examinations.publish(DRAFT.entries)),
      },
      "examination, a draft without candidates": {
        at: AT.draft,
        answers: {
          [`GET /v1/examinations/${DRAFT.id}`]: { ...DRAFT, entries: 0 },
        },
      },
      "examination, open without candidates": {
        at: AT.practice,
        answers: {
          [`GET /v1${AT.practice}`]: { ...PRACTICE, entries: 0 },
        },
      },
      "examination, a draft to the staff of one room": {
        at: AT.draft,
        answers: toTheStaffOfLab2(DRAFT),
      },
      "examination, closed": { at: AT.closed },
      "examination, unread": {
        at: AT.open,
        answers: {
          [`GET /v1/examinations/${OPEN.id}`]: refusal(404, "not_found"),
        },
      },
    },
    "/examinations/:examination/settings": {
      "settings of a draft": { at: `${AT.draft}/settings` },
      "settings of a draft, a full rank": {
        at: `${AT.draft}/settings`,
        answers: {
          [`GET /v1/examinations/${DRAFT.id}`]: {
            ...DRAFT,
            rank: {
              outcomes: ["SCORE", "MECHANICS"],
              shown_to_candidates: false,
            },
          },
        },
      },
      "settings once published": { at: `${AT.open}/settings` },
    },
    "/examinations/:examination/cohort-scores": {
      "cohort scores": { at: `${AT.draft}/cohort-scores` },
    },
    "/examinations/:examination/candidates": {
      entries: { at: `${AT.draft}/candidates` },
      "entries, none": {
        at: `${AT.draft}/candidates`,
        answers: {
          [`GET /v1/examinations/${DRAFT.id}`]: { ...DRAFT, entries: 0 },
          [`GET /v1/examinations/${DRAFT.id}/entries`]: EMPTY,
        },
      },
      "entries, a list to enter": {
        at: `${AT.draft}/candidates`,
        answers: {
          [`POST /v1/examinations/${DRAFT.id}/entries/import`]: {
            entered: 1,
            registered: 1,
            unchanged: 1,
            withdrawn: 0,
            released: 0,
            changes: [402, 336].map((score, index) => ({
              reference: `2027-004${String(index + 2)}`,
              room: null,
              context_values: {},
              outcomes: { FIRST_STAGE: score },
            })),
          } satisfies TakenList,
        },
        then: each(
          chooseList(
            "No;NIS;Nama Siswa;First stage;L/P",
            "1;2027-0041;Ani Wulandari;398;P",
            "2;2027-0042;Budi Santoso;412;L",
            "3;2027-0043;Citra Kusumawardhani Suryaningrat Hadiwinoto;366;P",
            "4;2027-0060;Dian Hartono;377;L",
          ),
          see(examinations.list.enterAndChange(1, 2)),
        ),
      },
    },
    "/examinations/:examination/candidates/:entry": {
      "candidate of an examination": {
        at: AT.candidate,
        answers: {
          [`GET /v1/examinations/${DRAFT.id}`]: {
            ...DRAFT,
            rooms: OPEN.rooms.map((room) =>
              room.opens_at === undefined
                ? room
                : {
                    ...room,
                    opens_at: "2027-01-12T03:00:00Z",
                    closes_at: "2027-01-12T03:30:00Z",
                  },
            ),
          },
        },
      },
    },
    "/examinations/:examination/absent": {
      absent: ofAbsent(),
      "absent, to one of two rooms": ofAbsent(enterAbsentIn(OPEN.title)),
      "absent, entered in another": ofAbsent(
        enterAbsentIn(PRACTICE.title),
        see(examinations.printSlips(ABSENT.length)),
      ),
    },
    "/examinations/:examination/rooms": {
      rooms: { at: `${AT.open}/rooms` },
      "rooms, none": { at: `${AT.draft}/rooms` },
    },
    "/examinations/:examination/rooms/:room": {
      room: { at: `${AT.open}/rooms/Lab%203` },
    },
    "/examinations/:examination/room-times": {
      "times of several rooms": {
        at: `${AT.draft}/room-times`,
        answers: {
          [`GET /v1/examinations/${DRAFT.id}`]: {
            ...DRAFT,
            entries: 60,
            rooms: ["Lab 1", "Lab 2", "Lab 3"].map((name, place) => ({
              name,
              ...(place === 0
                ? { opens_at: DRAFT.opens_at, closes_at: DRAFT.closes_at }
                : {}),
              entries: 20,
              without_attempt: 20,
            })),
            without_room: { entries: 0, without_attempt: 0 },
          } satisfies ExaminationInFull,
        },
        then: async (page) => {
          await page.getByRole("checkbox", { name: "Lab 3" }).check();
        },
      },
    },
    "/examinations/:examination/room-division": {
      "candidates divided among rooms": {
        at: `${AT.draft}/room-division`,
        answers: {
          [`GET /v1/examinations/${DRAFT.id}`]: {
            ...DRAFT,
            entries: 60,
            rooms: ["Lab 1", "Lab 2", "Lab 3"].map((name) => ({
              name,
              entries: 0,
              without_attempt: 0,
            })),
            without_room: { entries: 60, without_attempt: 60 },
          } satisfies ExaminationInFull,
        },
        // Lab 2 has 15 seats.
        then: fill(strings.rooms.shareOf("Lab 2"), "15"),
      },
    },
    "/examinations/:examination/access-codes": {
      "access codes": { at: `${AT.open}/access-codes` },
    },
    "/examinations/:examination/invigilation": {
      invigilation: { at: `${AT.open}/invigilation` },
      "invigilation, of nobody": {
        at: `${AT.practice}/invigilation`,
        answers: {
          "GET /v1/me": INVIGILATOR,
          [`GET /v1${AT.practice}`]: {
            ...PRACTICE,
            entries: 0,
            covers_every_entry: false,
          },
          [`GET /v1${AT.practice}/observation`]: EMPTY,
          [`GET /v1${AT.practice}/observation/counts`]: {
            waiting: 0,
            waiting_to_go_on: 0,
            writing: 0,
            suspended: 0,
            on_break: 0,
            cut_off: 0,
            awaiting_engine: 0,
            not_started: 0,
            completed: 0,
            may_start_again: 0,
            may_cancel_result: 0,
            absent: 0,
            still_to_come: 0,
            refused: 0,
            withdrawn: 0,
            examination_suspended: false,
            cut_short: 0,
            timed_units: [],
          } satisfies ObservationCounts,
        },
      },
    },
    "/examinations/:examination/invigilation/incident": {
      "incident of a room": {
        at: `${AT.open}/invigilation/incident?room=Lab+2`,
      },
    },
    "/examinations/:examination/invigilation/move": {
      "candidates to move": ofMovingSeveral([], []),
      "candidates to move, without their time": ofMovingSeveral(
        [
          { field: "/additional_seconds/P1", entries: 2 },
          { field: "/context_values/CHOSEN_PARTS", entries: 2 },
          { field: "/outcomes/FIRST_STAGE", entries: 1 },
        ],
        [{ additional_seconds: { P2: 600 } }],
        moveThem,
        see(strings.leftOut.goOn),
      ),
      "candidates moved": ofMovingSeveral(
        [],
        [],
        moveThem,
        see(strings.moves.formerCodes),
      ),
    },
    "/examinations/:examination/invigilation/:entry": {
      entry: { at: AT.entry },
    },
    "/examinations/:examination/invigilation/:entry/move": {
      "entry to move": { at: `${AT.entry}/move` },
      "entry moved": {
        at: `${AT.entry}/move`,
        answers: {
          [`POST /v1${AT.practice}/entries`]: { added: [], left_out: [] },
          [`POST /v1${AT.entry.replace("invigilation", "entries")}/move`]: {
            added: addedAnew(ABSENT[2], 0),
            left_out: [],
          },
        },
        then: each(
          select(strings.moves.to, PRACTICE.id),
          fill(strings.moves.reason, "Taken ill, 09:20"),
          press(strings.moves.move(RECORDS[2]?.name ?? "")),
          see(strings.moves.formerCode),
        ),
      },
    },
    "/examinations/:examination/report": {
      report: { at: `${AT.closed}/report` },
      "report of a room": { at: `${AT.closed}/report?room=Lab+3` },
    },
    "/examinations/:examination/markers": {
      markers: { at: `${AT.closed}/markers`, answers: chosen(0, 2) },
    },
    "/examinations/:examination/marking": {
      marking: { at: `${AT.closed}/marking`, answers: chosen(0, 1) },
    },
    "/examinations/:examination/marking/:item/:taken": {
      "response to mark": { at: AT.taken },
      "response to mark, an earlier mark out of other points": {
        at: AT.taken,
        answers: {
          [`GET /v1/responses/${TAKEN.id}`]: {
            ...TAKEN,
            outcomes: TAKEN.outcomes.map((outcome) => ({
              ...outcome,
              maximum: 2,
            })),
            earlier_mark: {
              values: { SCORE: 3 },
              ranges: TO_FIVE,
              comment: "It names scattering, and not its cause.",
            },
          },
        },
      },
      "response marked, its mark changed": {
        at: `${AT.taken}?held=sky%2F${TAKEN.id}`,
        answers: {
          [`GET /v1/responses/${TAKEN.id}`]: {
            ...TAKEN,
            reservation_ends_at: null,
            marks: [
              {
                values: { SCORE: 2 },
                ranges: TO_FIVE,
                comment: "It names scattering alone.",
              },
              { values: { SCORE: 5 }, ranges: TO_FIVE },
            ],
            own_mark: {
              id: "mrk_06hzp1s9q4d4m8qz7v3d5r8001",
              marked_by: MEMBERS[0]?.id,
              values: { SCORE: 3 },
              ranges: TO_FIVE,
              marked_at: "2027-01-11T02:18:00Z",
            },
            last_mark: {
              ...TAKEN.last_mark,
              item: "drawing",
              number: 14,
              values: { SCORE: 5 },
            },
          },
        },
        then: async (page) => {
          await page.getByRole("button", { name: "4", exact: true }).click();
        },
      },
    },
    "/examinations/:examination/results": {
      results: { at: `${AT.closed}/results` },
      "results, none": {
        at: `${AT.closed}/results`,
        answers: {
          [`GET /v1${AT.closed}/results`]: EMPTY,
          [`GET /v1${AT.closed}/release`]: NO_RESULT,
        },
      },
      "results, keys to check": {
        at: `${AT.closed}/results`,
        answers: { [`GET /v1${AT.closed}/release`]: KEYS_TO_CHECK },
      },
      "results, one held back": {
        at: `${AT.closed}/results`,
        answers: {
          [`GET /v1${AT.closed}/results`]: pageOf(
            RESULTS.map((entry) =>
              ONE_HELD.held_entries.includes(entry.entry)
                ? {
                    ...entry,
                    hold: {
                      held_at: "2027-01-11T02:18:00Z",
                      held_by: MEMBERS[0]?.id ?? "",
                      reason: "Someone else may have sat for them.",
                    },
                  }
                : entry,
            ),
          ),
          [`GET /v1${AT.closed}/release`]: ONE_HELD,
        },
      },
      "results, an old score left": {
        at: `${AT.closed}/results`,
        answers: {
          [`GET /v1${AT.closed}/results`]: pageOf(
            RESULTS.map((entry, index) => ({
              ...entry,
              attempts: entry.attempts.map((attempt) => ({
                ...attempt,
                not_rescored: index === 0,
              })),
            })),
          ),
          [`GET /v1${AT.closed}/release`]: { ...RELEASE, not_rescored: 1 },
        },
      },
      "results, being rescored": {
        at: `${AT.closed}/results`,
        answers: {
          [`GET /v1${AT.closed}/results`]: pageOf(
            RESULTS.map((entry) => ({
              ...entry,
              attempts: entry.attempts.map((attempt) => ({
                ...attempt,
                status: "awaiting_rescoring",
              })),
            })),
          ),
          [`GET /v1${AT.closed}/release`]: {
            ...RELEASE,
            releasable: 0,
            releasable_entries: [],
            not_final: RESULTS.length,
          },
          [`GET /v1${AT.closed}`]: {
            ...CLOSED,
            scored_test_version: 4,
            replacements: [
              {
                item: ITEM.id,
                title: ITEM.title,
                qti_identifier: "pendulum",
                version: 2,
              },
            ],
            rescoring: {
              attempts_rescored: 3,
              attempts_skipped: 0,
              attempts_remaining: 1,
            },
          },
        },
      },
      "results, a release before the last mark": {
        at: `${AT.closed}/results`,
        answers: {
          [`GET /v1${AT.closed}`]: {
            ...CLOSED,
            rank: { outcomes: ["SCORE"], shown_to_candidates: true },
          },
          [`GET /v1${AT.closed}/results`]: pageOf(
            RESULTS.map((entry, index) =>
              index > 1
                ? entry
                : {
                    ...entry,
                    rank: {
                      attempt: entry.attempts[0]?.attempt,
                      rank: index + 1,
                      ranked: 2,
                      final: false,
                      to_rank: 1,
                    },
                  },
            ),
          ),
          [`GET /v1${AT.closed}/release`]: { ...RELEASE, to_rank: 1 },
        },
        then: press(strings.results.release(RELEASE.releasable)),
      },
      "results, more": {
        at: `${AT.closed}/results`,
        then: press(strings.more),
      },
    },
    "/examinations/:examination/results/rescoring": {
      rescoring: { at: `${AT.closed}/results/rescoring` },
      "rescoring, a test that changed more": {
        at: `${AT.closed}/results/rescoring`,
        answers: {
          [`GET /v1${AT.closed}/corrected-content`]: pageOf(
            CORRECTED.slice(1, 2).map((test) => ({
              ...test,
              differences: [
                { kind: "questions", place: "Motion" },
                { kind: "time_limit" },
              ],
            })),
          ),
        },
      },
      "rescoring, reworded and put back": {
        at: `${AT.closed}/results/rescoring`,
        answers: {
          [`GET /v1${AT.closed}/corrected-content`]: pageOf(REWORDED),
        },
      },
      "rescoring, passages and a question set": {
        at: `${AT.open}/results/rescoring`,
        answers: CHANGED,
      },
      "rescoring, a passage to use": {
        at: `${AT.open}/results/rescoring`,
        answers: CHANGED,
        then: press(strings.results.rescoreWith(TEST.title)),
      },
      "rescoring, nothing corrected": {
        at: `${AT.closed}/results/rescoring`,
        answers: { [`GET /v1${AT.closed}/corrected-content`]: EMPTY },
      },
    },
    "/examinations/:examination/results/rescoring/changes": {
      "rescoring, what it changed": {
        at: `${AT.closed}/results/rescoring/changes`,
        answers: {
          [`GET /v1${AT.closed}`]: {
            ...CLOSED,
            rank: { outcomes: ["SCORE"], shown_to_candidates: true },
            last_rescoring: {
              rescored_with: [
                {
                  id: ITEM.id,
                  kind: "item",
                  title: ITEM.title,
                  version: 2,
                  reason: "The key was B, and C is right",
                  asked_at: "2027-01-11T01:10:00Z",
                  asked_by: ADMINISTRATOR.id,
                },
              ],
              ended_at: "2027-01-11T01:10:04Z",
              scores_changed: 1,
              ranks_changed: 3,
              passes_lost: 0,
              passes_gained: 0,
              no_longer_listed: 1,
            },
          },
        },
      },
    },
    "/examinations/:examination/results/:attempt": {
      result: { at: AT.result },
      "result, a question": {
        at: AT.result,
        then: open(strings.marking.question(12)),
      },
      "result, a score from outside the test": {
        at: AT.result,
        answers: {
          [`GET /v1${AT.closed}`]: {
            ...CLOSED,
            rank: { outcomes: ["SCORE"], shown_to_candidates: true },
          },
          [RESULT_READ]: {
            ...RESULT,
            released_at: "2027-01-09T03:00:00Z",
            released_by: ADMINISTRATOR.id,
            report_number: "7K3M9QX2T4HW8RNC",
            rank: {
              attempt: RESULT.attempt,
              rank: 12,
              ranked: 500,
              final: false,
              to_rank: 3,
            },
            candidate_outcomes: [
              ...RESULT.candidate_outcomes,
              {
                identifier: "FIRST_STAGE",
                label: "First stage",
                value: { base: { float: 450 } },
                maximum: 550,
              },
            ],
            revisions: [
              ...RESULT.revisions,
              {
                number: 2,
                kind: "outcome_given",
                revised_at: "2027-01-10T07:20:00Z",
                given_by: ADMINISTRATOR.id,
                reason: "Misread. The announcement says 450.",
                given: [
                  {
                    identifier: "FIRST_STAGE",
                    label: "First stage",
                    before: { base: { float: 350 } },
                    after: { base: { float: 450 } },
                  },
                ],
                changed: [
                  {
                    identifier: "SCORE",
                    before: { base: { float: 62.5 } },
                    after: { base: { float: 70 } },
                  },
                ],
                annulled: [],
                rescorings: [],
              },
            ],
          } satisfies ResultOfOneAttempt,
        },
      },
      "result, a section cut short": {
        at: AT.result,
        answers: {
          [RESULT_READ]: { ...RESULT, sections_cut_short: ["light"] },
        },
      },
      "result, the candidate withdrawn": {
        at: AT.result,
        answers: {
          [RESULT_READ]: {
            ...RESULT,
            released_at: "2027-01-09T03:00:00Z",
            withdrawn: true,
            withdrawals: [
              {
                type: "entry.withdrawn",
                actor: ADMINISTRATOR.id,
                occurred_at: "2027-01-10T04:12:00Z",
                reason: "Another person in the recording of 09:14",
              },
            ],
          },
        },
      },
      "result, an old score left": {
        at: AT.result,
        answers: {
          [RESULT_READ]: {
            ...RESULT,
            // No marker scores a question that is tried more than once.
            items: RESULT.items.map((item) =>
              item.key === "I10"
                ? {
                    ...item,
                    not_rescored: {
                      version: 2,
                      reason: "tried_more_than_once",
                    },
                  }
                : item,
            ),
          },
        },
      },
      "result, a score that did not arrive": {
        at: AT.result,
        answers: {
          [RESULT_READ]: {
            ...RESULT,
            status: "awaiting_outcome",
            engine_outcomes: [
              {
                identifier: "THETA",
                label: "Ability",
                awaited: true,
                number_type: "float",
                minimum: -4,
                maximum: 4,
              },
            ],
          },
        },
      },
    },
    "/examinations/:examination/results/:attempt/withdrawal": {
      "result to withdraw": { at: `${AT.result}/withdrawal` },
    },
    "/examinations/:examination/results/:attempt/termination": {
      "candidate to clear of misconduct": { at: `${AT.result}/termination` },
    },
    "/examinations/:examination/results/:attempt/hold": {
      "result to hold back": { at: `${AT.result}/hold` },
    },
    "/examinations/:examination/results/:attempt/:scored": {
      "score to correct": { at: AT.scored },
    },
    "/item-bank": {
      "item bank": { at: "/item-bank" },
      "item bank, empty": {
        at: "/item-bank",
        answers: { "GET /v1/content": EMPTY, "GET /v1/topics": EMPTY },
      },
      "item bank, questions of a topic": {
        at: "/item-bank",
        then: select(strings.content.topic, "Mechanics"),
      },
    },
    "/item-bank/import": {
      "package to import": { at: "/item-bank/import" },
      "package of names in use": {
        at: "/item-bank/import",
        answers: {
          "POST /v1/packages": refusal(409, "qti_identifier_in_use", {
            identifiers_in_use: {
              count: 12,
              documents: Array.from({ length: 10 }, (_, index) => ({
                file: `q${String(index + 1)}.xml`,
                qti_identifier: `q${String(index + 1)}`,
                title: `Soal ${String(index + 1)}`,
                content: `itm_${String(index + 1)}`,
                content_title: `Soal ${String(index + 1)}`,
                version: 1,
              })),
            },
          }),
        },
        then: each(
          chooseImport,
          press(strings.files.import),
          tick(itemBank.sameNames.others),
        ),
      },
      "package imported, two to check": {
        at: "/item-bank/import",
        answers: {
          "POST /v1/packages": importOf(
            {},
            { key_fault: "scores_nobody" },
            { companion_materials: ["calculator"] },
          ),
        },
        then: each(
          chooseImport,
          press(strings.files.import),
          see(itemBank.toCheck(2)),
        ),
      },
      "older package imported": {
        at: "/item-bank/import",
        answers: {
          "POST /v1/packages": importOf(
            { version: 3 },
            { version: 3, restored_version: 1 },
            { version: 2 },
            { unchanged: true },
          ),
        },
        then: each(
          chooseImport,
          press(strings.files.import),
          see(itemBank.broughtBack(1)),
        ),
      },
    },
    "/item-bank/new-test": {
      "new test": { at: "/item-bank/new-test" },
    },
    "/item-bank/templates": {
      templates: { at: "/item-bank/templates" },
      "templates, none found": {
        at: "/item-bank/templates",
        then: each(
          fill(newTest.templates.find, "Piano"),
          see(newTest.templates.noneFound),
        ),
      },
    },
    "/item-bank/templates/:template": {
      template: { at: TEMPLATE },
      "template, things missing": {
        at: TEMPLATE,
        then: press(newTest.template.create),
      },
    },
    "/item-bank/templates/:template/sections/:section": {
      "template, a section": {
        at: `${TEMPLATE}/sections/LISTENING1`,
        then: press(assembly.addItem("Free fall")),
      },
      "template, places": {
        at: `${TEMPLATE}/sections/WRITING`,
        then: press(assembly.addItem("Why the sky is blue")),
      },
      "template, a set refused": {
        at: `${TEMPLATE}/sections/READING`,
        then: each(
          press(newTest.section.sets),
          press(assembly.addItem(QUESTION_SET.title)),
        ),
      },
    },
    "/item-bank/assembly": {
      "assembly, empty": { at: "/item-bank/assembly" },
      "assembly, two sections": {
        at: `/item-bank/assembly?item=${ITEM.id}`,
        then: each(
          press(assembly.addSection),
          press(assembly.addItem("Why the sky is blue")),
          open(assembly.sectionSettings),
        ),
      },
      "assembly, a question set in it": {
        at: `/item-bank/assembly?question_set=${QUESTION_SET.id}`,
        then: press(questionSet.add),
      },
      "assembly, a preview refused": {
        at: "/item-bank/assembly",
        answers: { "POST /v1/previews": refusal(503, "kernel_unavailable") },
        then: each(
          press(itemBank.previewTitle("Free fall")),
          see(strings.problems.kernel_unavailable),
        ),
      },
    },
    "/item-bank/questions/new": {
      "question, new": { at: NEW_QUESTION },
      "question, written": { at: NEW_QUESTION, then: written },
      "question, things missing": {
        at: NEW_QUESTION,
        then: press(question.save),
      },
      "question, a picture": {
        at: NEW_QUESTION,
        answers: PICTURE_STORED,
        then: each(written, async (page) => {
          await page.locator("#question-text input[type=file]").setInputFiles({
            name: "mars.png",
            mimeType: "image/png",
            buffer: Buffer.from("picture"),
          });
          await expect(page.locator("#question-text img[src]")).toBeVisible();
        }),
      },
      "question, several right answers": ofKind(
        "several_answers",
        open(question.pointsFor),
      ),
      "question, statements": ofKind(
        "statements",
        fill(question.statement(1), "Mars has two moons."),
      ),
      "question, typed answer": ofKind(
        "typed",
        fill(question.accepted(1), "2.5"),
      ),
      "question, essay": ofKind("essay", fill(question.leastWords, "100")),
      "question, spoken answer": ofKind(
        "spoken",
        fill(question.prepareSeconds, "30"),
      ),
      "question, more kinds": {
        at: NEW_QUESTION,
        then: select(question.kind, "more"),
      },
      "question, matching pairs": ofFurtherKind(
        "pairs",
        "Match each planet with what it is known for.",
        ...[
          ["Mars", "Its red dust"],
          ["Saturn", "Its wide rings"],
          ["Jupiter", "Its great storm"],
        ].flatMap(([planet = "", known = ""], index) => [
          fill(question.entry(index + 1), planet),
          fill(question.matchOf(index + 1), known),
        ]),
        press(question.addExtra),
        fill(question.extra(1), "Its one large moon"),
        open(question.choose),
      ),
      "question, gaps with lists": ofFurtherKind(
        "gaps",
        GAPPED,
        gap(1, "fourth", "second", "third"),
        gap(2, "iron oxide", "copper", "sulphur"),
        gap(3, "orbit"),
        open("2 \u00b7 iron oxide"),
      ),
      "question, gaps with a bank": ofFurtherKind(
        "gaps",
        GAPPED,
        gap(1, "fourth"),
        gap(2, "orbit"),
        select(question.filled.label, "from_bank"),
        press(question.addWord),
        fill(question.word(3), "third"),
        open("1 \u00b7 fourth"),
      ),
      "question, gaps to type in": ofFurtherKind(
        "gaps",
        GAPPED,
        gap(1, "iron oxide"),
        select(question.filled.label, "typed"),
        (page) =>
          page.getByLabel(question.filled.dashes, { exact: true }).check(),
        open("1 \u00b7 iron oxide"),
      ),
      "question, marking words": ofFurtherKind(
        "words",
        "Mars go around the Sun in 687 days.",
        ...["Mars", "go", "around"].map(mark(question.markWords)),
      ),
      "question, choosing a place": ofPicture(
        "places",
        fill(question.onPicture.nameOf(2), "The right edge"),
        (page) =>
          page
            .getByLabel(question.onPicture.isRight(2), { exact: true })
            .check(),
      ),
      "question, choosing a place, not whole": ofPicture(
        "places",
        press(question.save),
      ),
      "question, a picture not chosen": ofFurtherKind(
        "places",
        "Where is the north pole of Mars?",
        press(question.save),
      ),
      "question, labelling a picture": ofPicture(
        "labels",
        press(question.addWord),
        fill(question.word(1), "Pole"),
        press(question.addWord),
        fill(question.word(2), "Equator"),
        select(question.onPicture.wordOf(1), "Pole"),
      ),
      "question, parts": ofFurtherKind(
        "parts",
        "One word of this sentence is wrong. Find it, and choose what should stand in its place.",
        async (page) => {
          const part = (number: number) =>
            page
              .getByRole("listitem")
              .filter({ has: page.getByRole("heading", { level: 2 }) })
              .nth(number - 1);
          await part(1)
            .getByLabel(question.kind, { exact: true })
            .selectOption("words");
          await part(1)
            .locator("[id$=-text] [role=textbox]")
            .fill("Two moons orbits the red planet.");
          for (const word of ["Two moons", "orbits", "the red planet"]) {
            await mark(question.markWords, "[id$=p1-text]")(word)(page);
          }
          await part(1).getByRole("checkbox").nth(1).check();
          await part(2)
            .locator("[id$=-text] [role=textbox]")
            .fill("What should stand there?");
          for (const [index, text] of ["orbit", "orbiting"].entries()) {
            await part(2)
              .locator("[id*=-option-] [role=textbox]")
              .nth(index)
              .fill(text);
          }
          await part(2).getByRole("radio").first().check();
        },
      ),
      "question, like another": {
        at: `${NEW_QUESTION}?like=${ITEM.id}`,
      },
      "question, its language": {
        at: NEW_QUESTION,
        then: each(
          open(question.language),
          select(question.language, "ar"),
          fill(question.text, "أي كوكب يُعرف بالكوكب الأحمر؟"),
          fill(question.option(1), "المريخ"),
        ),
      },
    },
    "/item-bank/passages/new": {
      "passage, new": { at: "/item-bank/passages/new" },
    },
    "/item-bank/question-sets/new": {
      "question set, new": { at: "/item-bank/question-sets/new" },
    },
    "/item-bank/questions/paste": {
      "questions to paste, none": { at: "/item-bank/questions/paste" },
      "questions to paste, read": {
        at: "/item-bank/questions/paste?points=4&least=-1&most=4",
        answers: PICTURE_STORED,
        then: each(
          paste(
            question.paste.field,
            // The stand-in answers with a picture, whatever these bytes are.
            `<p>Science, year 7</p>
            <p>1. Which planet is known as the red planet?</p>
            <p>A. Venus</p><p>B. Mars</p><p>C. Jupiter</p>
            <p>Answer: B</p>
            <p>Explanation: The rust in its soil is red.</p>
            <p>2. Which planet is this?</p>
            <p><img src="data:image/png;base64,AAAA"></p>
            <p>A. Saturn</p><p>B. Neptune</p>
            <p>Answer: A</p>
            <p>3. Which planet is <u>nearest</u> the Sun?</p>
            <p>A. Mercury</p><p>B. Earth</p>
            <p>4. How would you find out how far it is?</p>
            <p>A. By its light</p><p>B. By a guess</p><p>C. By a book</p>
            <p>Answer: A5 C3</p>
            <p>5. Judge each statement.</p>
            <table>
              <tr><td>Statement</td><td>True</td><td>False</td></tr>
              <tr><td>Mars has two moons.</td><td></td><td></td></tr>
              <tr><td>Venus has a moon.</td><td></td><td></td></tr>
              <tr><td>Venus is hotter than Mercury.</td><td></td><td></td></tr>
            </table>
            <p>Answer: True, False</p>`,
          ),
          press(question.paste.save(5)),
        ),
      },
      "questions to paste, about a passage": {
        at: `/item-bank/questions/paste?passage=${PASSAGE.id}`,
      },
      "questions pasted, one without its picture": {
        at: "/item-bank/questions/paste",
        answers: { "POST /v1/questions": { id: "itm_1", version: 1 } },
        then: each(
          fill(
            question.paste.field,
            [
              "1. Which planet is known as the red planet?",
              "A. Venus",
              "B. Mars",
              "Answer: B",
              `2. Which planet is this? ${question.paste.marks.picture}`,
              "A. Saturn",
              "B. Neptune",
              "Answer: A",
            ].join("\n"),
          ),
          press(question.paste.save(2)),
        ),
      },
      "questions pasted for a section": {
        at: `/item-bank/questions/paste?template=${ENGLISH_FOR_GUIDES.id}&section=READING&points=1`,
        answers: { "POST /v1/questions": { id: "itm_1", version: 1 } },
        then: each(
          fill(
            question.paste.field,
            [
              "1. Which planet is known as the red planet?",
              "A. Venus",
              "B. Mars",
              "Answer: B",
            ].join("\n"),
          ),
          press(question.paste.save(1)),
        ),
      },
    },
    "/item-bank/questions/new/preview": {
      "question to preview, not whole": {
        at: "/item-bank/questions/new/preview",
      },
      "question to preview, refused": {
        at: NEW_QUESTION,
        answers: {
          "POST /v1/previews": refusal(503, "kernel_unavailable"),
        },
        then: each(
          written,
          press(question.preview),
          see(strings.problems.kernel_unavailable),
        ),
      },
    },
    "/item-bank/:content": {
      test: { at: AT.test },
      item: { at: AT.item },
      passage: { at: AT.passage },
      "passage, corrected": { at: AT.passage, answers: PASSAGE_CORRECTED },
      "question set": { at: AT.questionSet },
      "item, corrected": { at: AT.item, answers: QUESTION_CORRECTED },
      "test, imported": { at: AT.test, answers: IMPORTED },
      "test, imported with a file": { at: AT.test, answers: NOT_EXCHANGEABLE },
      "item, not changed here": {
        at: AT.item,
        answers: {
          [`GET /v1/questions/${ITEM.id}`]: refusal(
            409,
            "question_not_editable",
            {
              errors: [
                {
                  file: "items/slider.xml",
                  detail:
                    "qti-slider-interaction is nothing a question of the assessment platform holds there",
                },
              ],
            },
          ),
        },
      },
      "item, a wrong key and materials nobody gets": {
        at: AT.item,
        answers: {
          [`GET /v1/questions/${ITEM.id}`]: refusal(
            409,
            "question_not_editable",
          ),
          ...describedWith({
            key_fault: "scores_nobody",
            unmatched_keys: [
              {
                variable: "RESPONSE",
                values: ["C"],
                options: ["A", "B"],
                line: 12,
                column: 9,
              },
            ],
            companion_materials: [
              { kind: "calculator" },
              { kind: "digital_material", title: "Tabel periodik" },
            ],
          }),
        },
      },
      "item, of another system": {
        at: AT.item,
        answers: describedWith({
          question_kinds: ["other"],
          vendor_extensions: [
            { kind: "qti-custom-interaction", line: 14, column: 7 },
          ],
        }),
      },
    },
    "/item-bank/:content/revision": {
      "assembly, of a test": { at: `${AT.test}/revision` },
      "questions, exchanged": {
        at: `${AT.test}/revision`,
        answers: IMPORTED,
        then: each(
          press(exchange.exchangeTitle(ITEM.title)),
          pressInDialog(exchange.useTitle(REPLACEMENT.title)),
          see(exchange.count(1)),
        ),
      },
      "questions, one of other points": {
        at: `${AT.test}/revision`,
        answers: IMPORTED,
        then: each(
          press(exchange.exchangeTitle("Free fall")),
          see(UNLIKE.title),
        ),
      },
      "question, changed": { at: `${AT.item}/revision` },
      "question, imported": {
        at: `${AT.item}/revision`,
        answers: {
          [`GET /v1/questions/${ITEM.id}`]: {
            ...QUESTION,
            question: {
              ...QUESTION.question,
              text: '<div class="qti-layout-row"><div class="qti-layout-col6">The pendulum on the left has a string of 1 m.</div><div class="qti-layout-col6">The one on the right has a string of 4 m.</div></div><p>How do their periods differ?</p>',
              instructions: "<p>Use a pencil and paper.</p>",
              look: { labels: "capital_letters", columns: 2 },
            },
          },
        },
        then: each(open(question.look.title), open(question.instructions)),
      },
      "question, a full list": {
        at: `${AT.item}/revision`,
        answers: {
          [`GET /v1/questions/${ITEM.id}`]: {
            ...QUESTION,
            question: {
              kind: "statements",
              language: "en",
              text: "<p>When does each planet rise?</p>",
              columns: ["Dawn", "Morning", "Noon", "Evening", "Night"].map(
                (text) => ({ id: text, text }),
              ),
              statements: [
                { id: "S1", text: "Venus", right: ["Dawn"] },
                { id: "S2", text: "Mars", right: ["Night"] },
              ],
              points: 1,
            },
          },
        },
        then: open(question.columns),
      },
      "question, a sound": {
        at: `${AT.item}/revision`,
        answers: {
          ...SOUND_READ,
          [`GET /v1/questions/${ITEM.id}`]: {
            ...QUESTION,
            question: {
              ...QUESTION.question,
              text: '<audio src="pendulum.wav"></audio><p>What do you hear?</p>',
              sounds: [
                {
                  file: "pendulum.wav",
                  transcript: "A pendulum swings.",
                  plays: 2,
                },
              ],
            },
          },
        },
      },
      "question, help and a video": {
        at: `${AT.item}/revision`,
        answers: {
          [`GET /v1/questions/${ITEM.id}`]: {
            ...QUESTION,
            question: {
              ...QUESTION.question,
              text: '<p>What is the <span data-catalog-idref="h1">period</span> of this <span data-catalog-idref="h2">pendulum</span>?</p><video src="pendulum.mp4"></video>',
              videos: [
                {
                  file: "pendulum.mp4",
                  captions: { file: "pendulum.vtt", language: "en" },
                },
              ],
              help: [
                {
                  id: "h1",
                  explanation: "The time of one swing.",
                  translations: [
                    { language: "id", text: "periode" },
                    { language: "ja", text: "\u5468\u671f" },
                  ],
                  signed: { file: "period.mp4", language: "ase" },
                },
                { id: "h2", explanation: "A weight on a string." },
              ],
            },
          },
        },
        then: open("period"),
      },
      "passage, changed": { at: `${AT.passage}/revision` },
      "question set, changed": { at: `${AT.questionSet}/revision` },
      "assembly, its settings": {
        at: `${AT.test}/revision`,
        answers: {
          [`GET /v1/tests/${ASSEMBLY.id}/assembly`]: {
            ...ASSEMBLY,
            assembly: {
              ...ASSEMBLY.assembly,
              navigation_mode: "linear",
              explanations_shown: "after_each_item",
              least_time_seconds: 600,
              instructions:
                "<p>You hear each recording <strong>once</strong>. Take notes while you listen.</p>",
              parts: ASSEMBLY.assembly.parts.map((part) => ({
                ...part,
                rules: { may_skip: false },
                sections: part.sections.map((section) =>
                  "items" in section
                    ? {
                        ...section,
                        instructions: "<p>Leave out friction.</p>",
                        rules: { tries: 2, may_read_again: false },
                      }
                    : section,
                ),
              })),
            },
          },
        },
        then: async (page) => {
          await each(
            open(assembly.itemSettings),
            open(assembly.testSettings),
          )(page);
          await expect(
            page.getByRole("textbox", { name: assembly.instructions }),
          ).toHaveCount(2);
        },
      },
    },
    "/item-bank/:content/revision/preview": {
      "question, a change to preview not written": {
        at: `${AT.item}/revision/preview`,
      },
    },
    "/item-bank/:content/versions/:version": {
      "earlier version": { at: `${AT.test}/versions/1` },
    },
    "/item-bank/:content/versions/:version/preview": {
      "preview, refused": {
        at: `${AT.test}/versions/3/preview`,
        answers: {
          "POST /v1/previews": refusal(503, "kernel_unavailable"),
        },
      },
    },
    "/candidates": {
      candidates: { at: "/candidates" },
      "candidates, none": {
        at: "/candidates",
        answers: { "GET /v1/candidate-records": EMPTY },
      },
    },
    "/candidates/new": {
      "candidate to add": { at: "/candidates/new" },
      "candidate to add, refused": {
        at: "/candidates/new",
        answers: {
          "POST /v1/candidate-records": refusedAt("/name", "/reference"),
        },
        then: press(candidates.submit),
      },
    },
    "/candidates/import": {
      "candidates to enter": { at: "/candidates/import" },
      "candidates to enter, refused": {
        at: "/candidates/import",
        answers: {
          "POST /v1/candidate-records/import": refusal(422, "invalid_request", {
            errors: [{ row: 3, column_name: "name", detail: "is none" }],
          }),
        },
        then: each(
          chooseList(
            "NIS;Nama Siswa;Kelas",
            "2027-0041;Ani Wulandari;Year 12",
            "2027-0042;Budi Santoso;Year 12",
            "2027-0043;=Citra;Year 12",
            "2027-0041;Dewi Lestari;Year 12",
          ),
          see(listEntry.chooseCorrected),
        ),
      },
      "candidates to enter, two of them renamed": {
        at: "/candidates/import",
        answers: {
          "POST /v1/candidate-records/import": {
            created: 2,
            changed: 2,
            regrouped: 1,
            unchanged: 0,
            renamed: [
              { reference: "2027-0041", name: "Ani Wulandari" },
              { reference: "2027-0042", name: "Budi Santoso" },
            ],
            score_reports: 2,
          },
        },
        then: each(
          chooseList(
            "DAFTAR SISWA KELAS XII;;;;",
            "No;NIS;Nama Siswa;Kelas;L/P",
            "1;2027-0041;Dewi Lestari;Year 12;P",
            "2;2027-0042;Eka Putri;Year 12;P",
            "3;2027-0061;Fajar Nugroho;Year 12;L",
            "4;2027-0062;Gita Pertiwi;Year 12;P",
          ),
          see(candidates.import(4)),
        ),
      },
    },
    "/candidates/photos": {
      "photos of candidates": {
        at: "/candidates/photos",
        answers: photosHeld(1, 2, 3, 4),
      },
      "photos of candidates, everyone has one": {
        at: "/candidates/photos",
        answers: photosHeld(),
      },
      "photos to store": {
        at: "/candidates/photos",
        answers: photosHeld(1, 2, 3, 4),
        then: each(choosePhotos, see(candidates.photos.store(4))),
      },
      "photos to store, half of them stored": {
        at: "/candidates/photos",
        answers: {
          ...photosHeld(1, 2, 3, 4),
          ...Object.fromEntries(
            RECORDS.slice(2).map(({ id }) => [
              `PUT /v1/candidate-records/${id}/photo`,
              refusal(503, "temporarily_unavailable"),
            ]),
          ),
        },
        then: each(
          choosePhotos,
          press(candidates.photos.store(4)),
          see(candidates.photos.store(2)),
        ),
      },
      "photos stored": {
        at: "/candidates/photos",
        answers: photosHeld(4),
        then: each(
          choosePhotos,
          press(candidates.photos.store(4)),
          see(candidates.photos.stored(4)),
        ),
      },
    },
    "/candidates/groups": {
      groups: { at: "/candidates/groups" },
      "groups, none": {
        at: "/candidates/groups",
        answers: { "GET /v1/groups": EMPTY },
      },
    },
    "/candidates/groups/:group": {
      group: { at: AT.group },
      "group, to delete": {
        at: AT.group,
        then: each(press(strings.more), press(candidates.deleteGroup)),
      },
      "group, its name taken": {
        at: AT.group,
        answers: {
          [`PATCH /v1/groups/${GROUPS[0]?.id ?? ""}`]: refusal(
            409,
            "group_name_in_use",
          ),
        },
        then: each(
          fill(candidates.groupName, "Year 12 B"),
          press(strings.save),
          see(strings.problems.group_name_in_use),
        ),
      },
    },
    "/candidates/:record": {
      candidate: { at: AT.record },
      "candidate, every access need": {
        at: AT.record,
        answers: {
          [`GET /v1${AT.record.replace("candidates", "candidate-records")}/additional-times`]:
            {
              data: [
                {
                  examination: DRAFT.id,
                  examination_title: DRAFT.title,
                  entry: AT.candidate.split("/").at(-1),
                  additional_seconds: { P1: 600 },
                },
                {
                  examination: PRACTICE.id,
                  examination_title: PRACTICE.title,
                  entry: "ent_practice",
                  additional_seconds: {},
                  cut_short_at: "2027-01-12T05:00:00Z",
                },
              ],
            },
        },
        then: each(
          open(strings.accessNeeds.change),
          open(strings.accessNeeds.more(0)),
          tick(strings.accessNeeds.supports["text-appearance"].label),
          tick(strings.accessNeeds.supports["screen-reader"].label),
          tick(strings.accessNeeds.supports["sign-language"].label),
        ),
      },
      "candidate, the number taken": {
        at: AT.record,
        answers: {
          [`PATCH /v1/candidate-records/${RECORDS[2]?.id ?? ""}`]: refusal(
            409,
            "reference_in_use",
          ),
        },
        then: each(
          fill(candidates.reference, "2027-0041"),
          press(strings.save),
          see(strings.problems.reference_in_use),
        ),
      },
    },
    "/settings": { "settings of the organisation": { at: "/settings" } },
    "/settings/staff-members": {
      "staff members": { at: "/settings/staff-members" },
    },
    "/settings/staff-members/new": {
      "staff member to add": { at: "/settings/staff-members/new" },
      "staff member to add, to be confirmed": {
        at: "/settings/staff-members/new",
        answers: {
          "POST /v1/staff-members": refusal(403, "confirmation_required"),
        },
        then: each(
          fill(staffMembers.name, "Citra Lestari"),
          press(staffMembers.submit),
          see(strings.identity.purpose),
        ),
      },
    },
    "/settings/staff-members/import": {
      "staff members to enter": { at: "/settings/staff-members/import" },
      "staff members to enter, read": {
        at: "/settings/staff-members/import",
        then: each(chooseStaff, see(staffImport.import(3))),
      },
      "staff members entered": {
        at: "/settings/staff-members/import",
        answers: STAFF_IMPORTED,
        then: each(
          chooseStaff,
          press(staffImport.import(3)),
          see(staffImport.handOut),
        ),
      },
    },
    "/settings/staff-members/:member": {
      "staff member": { at: AT.member },
      "staff member, another room": {
        at: AT.member,
        then: each(
          select(staffMembers.examination, OPEN.id),
          select(staffMembers.room, staffMembers.otherRoom),
          press(staffMembers.assign),
          see(staffMembers.otherRoomRule),
        ),
      },
      "staff member, name to be removed": {
        at: AT.member,
        answers: {
          [`GET /v1/staff-members/${MEMBERS[1]?.id ?? ""}`]: {
            ...MEMBERS[1],
            active: false,
          },
        },
        then: each(
          press(staffMembers.removeName),
          see(staffMembers.removeNameTitle(MEMBERS[1]?.display_name ?? "")),
        ),
      },
      "staff member, former": { at: AT.former },
    },
    "/settings/platform-credentials": {
      credentials: { at: "/settings/platform-credentials" },
      "credentials, none": {
        at: "/settings/platform-credentials",
        answers: { "GET /v1/platform-credentials": EMPTY },
      },
    },
    "/settings/platform-credentials/new": {
      "credential to issue": { at: "/settings/platform-credentials/new" },
    },
    "/settings/platform-credentials/:credential": {
      credential: { at: AT.credential },
    },
    "/settings/audit-trail": {
      "audit trail": { at: "/settings/audit-trail" },
    },
    "/settings/closed-examinations": {
      "closed examinations kept": {
        at: "/settings/closed-examinations",
        answers: {
          "GET /v1/organization": {
            photo_retention_days: 30,
            examination_retention_days: null,
            next_examination_deletion: null,
          },
        },
      },
      "closed examinations deleted": { at: "/settings/closed-examinations" },
    },
    "/settings/photos": { photos: { at: "/settings/photos" } },
  };
}

/** The screens without a path of their own, in the words `strings`. */
export function otherScreens(strings: AllStrings): States {
  const signedOut = { "GET /v1/me": refusal(401, "unauthenticated") };
  return {
    "sign in": { at: "/", answers: signedOut },
    "sign in, not accepted": {
      at: "/",
      answers: {
        ...signedOut,
        "POST /v1/sign-in": refusal(401, "unauthenticated"),
      },
      then: each(
        fill(strings.signIn.emailAddress, "dewi@observatorium.example"),
        fill(strings.signIn.password, "a password of no one"),
        press(strings.signIn.continue),
        fill(strings.signIn.code, "123456"),
        see(strings.signIn.notAccepted),
      ),
    },
    invitation: { at: "/invitation#secret", answers: signedOut },
    "invitation, without its secret": { at: "/invitation", answers: signedOut },
    "no such screen": { at: "/nowhere" },
    "a screen of other roles": {
      at: "/settings/staff-members",
      answers: { "GET /v1/me": INVIGILATOR },
    },
  };
}
