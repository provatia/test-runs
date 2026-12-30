/** The photos of a class: chosen at once, compared, and stored one by one. */
import type { Me } from "@provatia/platform-client";
import "@provatia/tokens/tokens.css";
import { isValidElement } from "react";
import { expect, test } from "vitest";
import { page as browserPage } from "vitest/browser";

import "../../../../src/components/components.css";
import { ENGLISH as CANDIDATES } from "../../../../src/locales/candidates/english.ts";
import { ENGLISH } from "../../../../src/locales/english.ts";
import { candidatesScreens } from "../../../../src/screens/candidates/index.tsx";
import { CandidatePhotos } from "../../../../src/screens/candidates/photos.tsx";
import "../../../../src/staff.css";
import {
  answerRequests,
  brokenWords,
  buttonOf,
  drawn,
  enlargeText,
  giveFiles,
  picture,
  press,
  refused,
  shownButton,
  showScreen,
} from "../../../support.tsx";

const { photos: words, notAPhoto } = CANDIDATES;

/** `count` candidates, numbered from `2027-0001`, of whom the first holds a photo. */
function classOf(count: number) {
  return Array.from({ length: count }, (_, index) => ({
    id: `cdr_${String(index + 1)}`,
    name: `Candidate ${String(index + 1)}`,
    reference: `2027-${String(index + 1).padStart(4, "0")}`,
    has_photo: index === 0,
  }));
}

/**
 * The page of photos of `candidates`, whose storing `store` answers by the
 * candidate, and the list of those who lack one `lacking`.
 */
function photosOf(
  candidates: ReturnType<typeof classOf>,
  store: (id: string) => unknown = () => ({}),
  lacking: () => ReturnType<typeof classOf> = () => [],
) {
  const stored: string[] = [];
  const asked = answerRequests((path) => {
    const { pathname, searchParams } = new URL(path, "https://school.example");
    const id = /records\/(.+)\/photo$/.exec(pathname)?.[1];
    if (id !== undefined) {
      stored.push(id);
      return store(id);
    }
    const reference = searchParams.get("reference");
    return {
      data:
        reference === null
          ? lacking()
          : candidates.filter((each) => each.reference === reference),
    };
  });
  const { host, show } = showScreen(<CandidatePhotos />);
  return {
    host,
    show,
    asked,
    /** The candidates whose photo was sent, in the order sent. */
    stored,
    heading: () => host.querySelector("h1")?.textContent,
    /** The words of each row of the list named `label`. */
    rows: (label: string) =>
      [...host.querySelectorAll(`ul[aria-label="${label}"] > li`)].map((row) =>
        [...row.querySelectorAll("*")]
          .filter((each) => each.matches(":not(:has(*), :empty)"))
          .map(({ textContent }) => textContent),
      ),
  };
}

/** The photo of each of `candidates`, named by their number. */
function photosFor(candidates: ReturnType<typeof classOf>): readonly File[] {
  return candidates.map(({ reference }) => picture(`${reference}.jpg`));
}

/** platform/staff-interface/candidates#Photos of a class */
test("the photos of a class are shown above whose they are, and what is left out with why, before any is stored", async () => {
  const candidates = classOf(48);
  const page = photosOf(candidates);
  giveFiles(
    page.host,
    ...photosFor(
      candidates.filter((_, index) => [40, 41, 42, 43, 44, 47].includes(index)),
    ),
    new File(["Absent"], "2027-0046.jpg"),
    picture("2027-0074.jpg"),
    picture("2027-0042.png"),
    picture("IMG_2214.jpg"),
  );
  await expect.poll(page.heading).toBe(words.toStore(6));
  expect(page.rows(words.compare)).toEqual(
    [41, 42, 43, 44, 45, 48].map((number) => [
      `Candidate ${String(number)}`,
      `2027-00${String(number)}`,
    ]),
  );
  await expect
    .poll(() =>
      page.host.querySelectorAll(".provatia-portrait[data-standing=shown]"),
    )
    .toHaveLength(6);
  expect(page.rows(words.leftOut(4))).toEqual([
    ["2027-0046.jpg", notAPhoto],
    ["2027-0074.jpg", words.nobody],
    ["2027-0042.png", words.second("2027-0042.jpg", "Candidate 42")],
    ["IMG_2214.jpg", words.nobody],
  ]);
  expect(page.host.textContent).toContain(words.notYet);
  expect(page.stored).toEqual([]);
});

/** platform/staff-interface/accessibility#Text enlarged on a phone */
test.for(["100%", "200%"])(
  "with the text at %s on a phone, no word beside the button that stores the photos breaks, nor one of a name",
  async (size) => {
    await browserPage.viewport(320, 640);
    enlargeText(size);
    const candidates = classOf(2).map((each) => ({
      ...each,
      name: "Dewi Suryaningrat",
    }));
    const { host, heading } = photosOf(candidates);
    giveFiles(host, ...photosFor(candidates));
    await expect.poll(heading).toBe(words.toStore(2));
    expect(brokenWords(host.querySelector(".staff-sum"))).toEqual([]);
    expect(brokenWords(host.querySelector(".staff-faces"))).toEqual([]);
  },
);

test("a photo that replaces one says so, and a number written small is that in capitals unless somebody has it as written", async () => {
  const [ani, budi, citra] = classOf(3);
  const candidates = [
    { ...ani, reference: "XII-A7" },
    { ...budi, reference: "XII-B9" },
    { ...citra, reference: "xii-b9" },
  ] as ReturnType<typeof classOf>;
  const page = photosOf(candidates);
  giveFiles(page.host, picture("xii-a7.jpg"), picture("xii-b9.jpg"));
  await expect.poll(page.heading).toBe(words.toStore(2));
  expect(page.rows(words.compare)).toEqual([
    ["Candidate 1", "XII-A7", words.replaces],
    ["Candidate 3", "xii-b9"],
  ]);
  expect(page.host.querySelector(".staff-lead")?.textContent).toBe(
    words.toReplace(1),
  );
});

/** platform/staff-interface/candidates#Two left */
test("once the photos are stored, the page says how many, and who still lacks one", async () => {
  const candidates = classOf(5);
  let lacking = candidates;
  const page = photosOf(
    candidates,
    (id) => {
      lacking = lacking.filter((each) => each.id !== id);
      return {};
    },
    () => lacking,
  );
  await expect.poll(() => page.rows(words.lacking)).toHaveLength(5);
  giveFiles(page.host, ...photosFor(candidates.slice(0, 3)));
  press(await shownButton(page.host, words.store(3)));
  await expect.poll(page.heading).toBe(words.title);
  expect(page.host.textContent).toContain(words.stored(3));
  await expect
    .poll(() => page.rows(words.lacking))
    .toEqual([
      ["Candidate 4", "2027-0004"],
      ["Candidate 5", "2027-0005"],
    ]);
  expect(document.activeElement).toBe(page.host.querySelector("h1"));
});

/** platform/staff-interface/candidates#Network lost half-way */
test("where the network is lost half-way, the page says how many are stored, and sends the others alone when asked again", async () => {
  const candidates = classOf(300);
  let answered = 0;
  const page = photosOf(candidates, () => {
    answered += 1;
    return answered > 120 && answered <= 130
      ? Promise.reject(new TypeError("Failed to fetch"))
      : {};
  });
  giveFiles(page.host, ...photosFor(candidates));
  press(await shownButton(page.host, words.store(300)));
  await expect.poll(page.heading).toBe(words.toStore(180));
  expect(page.host.querySelector("[role=alert]")?.textContent).toBe(
    ENGLISH.unavailable,
  );
  expect(page.host.textContent).toContain(words.stored(120));
  expect(page.rows(words.compare)).toHaveLength(180);

  answered = 130;
  const before = page.stored.length;
  press(buttonOf(page.host, words.store(180)));
  await expect.poll(page.heading).toBe(words.title);
  expect(page.host.textContent).toContain(words.stored(300));
  expect(new Set(page.stored.slice(before))).toEqual(
    new Set(candidates.slice(120).map(({ id }) => id)),
  );
  expect(page.stored).toHaveLength(before + 180);
});

test("a photo whose candidate was erased meanwhile is left out, and holds the others back no more", async () => {
  const candidates = classOf(3);
  const page = photosOf(candidates, (id) =>
    id === "cdr_2" ? refused(404, "not_found") : {},
  );
  giveFiles(page.host, ...photosFor(candidates));
  press(await shownButton(page.host, words.store(3)));
  await expect.poll(page.heading).toBe(words.title);
  expect(page.host.textContent).toContain(words.stored(2));
  expect(page.rows(words.leftOut(1))).toEqual([
    ["2027-0002.jpg", words.nobody],
  ]);
});

test("photos are stored once however often the button is pressed, and no more of them once the page is told to stop or is left", async () => {
  const candidates = classOf(10);
  const waiting: (() => void)[] = [];
  const page = photosOf(
    candidates,
    () =>
      new Promise((resolve) => {
        waiting.push(() => resolve({}));
      }),
  );
  const storeAll = async () => {
    giveFiles(page.host, ...photosFor(candidates));
    // A loaded machine takes seconds to read them.
    await expect
      .poll(page.heading, { timeout: 10_000 })
      .toBe(words.toStore(candidates.length));
    const button = await shownButton(page.host, words.store(candidates.length));
    press(button);
    await drawn();
    press(button);
    await expect.poll(() => waiting).not.toHaveLength(0);
    waiting.splice(0).forEach((answer) => answer());
    await expect.poll(() => waiting).not.toHaveLength(0);
  };
  await storeAll();
  const { length: sent } = page.stored;
  expect(new Set(page.stored)).toHaveLength(sent);
  press(buttonOf(page.host, ENGLISH.cancel));
  waiting.splice(0).forEach((answer) => answer());
  await expect.poll(page.heading).toBe(words.title);
  expect(page.host.textContent).toContain(words.stored(sent / 2));
  await drawn();
  expect(page.stored).toHaveLength(sent);

  await storeAll();
  const { length: sentAgain } = page.stored;
  page.show(null);
  waiting.splice(0).forEach((answer) => answer());
  await drawn();
  expect(page.stored).toHaveLength(sentAgain);
});

test("more photos than are taken at once are refused as they are chosen, and none is read", async () => {
  const candidates = classOf(501);
  const page = photosOf(candidates);
  const { length: before } = page.asked();
  giveFiles(page.host, ...photosFor(candidates));
  await expect
    .poll(() => page.host.querySelector(".provatia-field")?.textContent)
    .toContain(words.tooMany(500, 501));
  expect(page.asked()).toHaveLength(before);

  giveFiles(page.host, ...photosFor(candidates.slice(0, 1)));
  await expect.poll(page.heading).toBe(words.toStore(1));
});

/** platform/staff-interface/candidates#Organisation without photos */
test("photos are offered to whoever changes candidates, and to nobody where the organisation holds none", () => {
  answerRequests(() => ({ data: [] }));
  const offered = (me: Pick<Me, "scopes" | "photos_held">) => {
    const { host } = showScreen(
      candidatesScreens["/candidates"]({}, me as Me, () => undefined),
    );
    const page = candidatesScreens["/candidates/photos"](
      {},
      me as Me,
      () => undefined,
    );
    return [
      host.querySelector("a[href='/candidates/photos']") !== null,
      isValidElement(page),
    ];
  };
  const scopes: Me["scopes"] = ["candidates:read", "candidates:write"];
  expect(offered({ scopes, photos_held: true })).toEqual([true, true]);
  expect(offered({ scopes, photos_held: false })).toEqual([false, false]);
  expect(offered({ scopes: ["candidates:read"], photos_held: true })).toEqual([
    false,
    false,
  ]);
});
