import "@provatia/tokens/tokens.css";

import type {
  Me,
  ObservedEntry,
  Organization,
} from "@provatia/platform-client";
import type { ReactNode } from "react";
import { expect, onTestFinished, test, vi } from "vitest";
import { userEvent } from "vitest/browser";

import "../../../src/components/components.css";
import { Portrait } from "../../../src/components/portrait.tsx";
import { ENGLISH } from "../../../src/locales/english.ts";
import { ENGLISH as EXAMINATIONS } from "../../../src/locales/examinations/english.ts";
import { ENGLISH as SETTINGS } from "../../../src/locales/settings/english.ts";
import { Needs } from "../../../src/screens/examinations/invigilation/needs.tsx";
import { PhotoSettings } from "../../../src/screens/settings/photos.tsx";
import {
  answerRequests,
  buttonOf,
  enlargeText,
  PIXEL,
  refused,
  shownButton,
  showScreen,
} from "../../support.tsx";

/** Ani, who waits. */
const ANI: ObservedEntry = {
  id: "ent_ani",
  candidate_record: "cnd_ani",
  name: "Ani Wulandari",
  reference: "2027-0041",
  state: "waiting",
  room: null,
  waiting_began_at: "2027-01-11T08:01:00Z",
  has_photo: false,
};

/** The portraits `host` shows, as their state and what they say. */
function portraits(host: HTMLElement): readonly string[] {
  return [...host.querySelectorAll<HTMLElement>(".provatia-portrait")].map(
    (portrait) =>
      `${portrait.dataset["standing"] ?? ""}: ${
        portrait.querySelector("img")?.alt ?? portrait.textContent
      }`,
  );
}

test("a portrait shows its photo once it loads, and says so where there is none", async () => {
  const { host } = showScreen(
    <>
      <Portrait src={PIXEL} alt="Candidate's photo" missingText="No photo" />
      <Portrait
        src="/v1/examinations/exm_1/entries/ent_none/photo"
        alt="Candidate's photo"
        missingText="No photo"
      />
    </>,
  );
  await expect
    .poll(() => portraits(host))
    .toEqual(["shown: Candidate's photo", "missing: No photo"]);
});

/** The address of the photo of Ani's entry. */
const PHOTO = "/v1/examinations/exm_1/entries/ent_ani/photo";

/** The list in which `entry` waits, beside the photos where they are shown. */
function needs(entry: ObservedEntry, isShowingPhotos = true): ReactNode {
  return (
    <Needs
      id="exm_1"
      entries={[entry]}
      left={[]}
      isAdmitting
      isIntervening
      isShowingPhotos={isShowingPhotos}
      onServed={() => undefined}
      onAdmitAll={() => undefined}
      onAdmitPaused={() => undefined}
    />
  );
}

/** platform/staff-interface/invigilation#Entry without a photo */
test("who waits is shown beside their photo where photos are shown, and one whose record holds none is asked for none", () => {
  const asked = answerRequests(() => ({}));
  const { host, show } = showScreen(needs(ANI, false));
  expect(portraits(host)).toEqual([]);

  show(needs(ANI));
  expect(portraits(host)).toEqual([
    `missing: ${EXAMINATIONS.invigilation.noPhoto}`,
  ]);
  expect(asked()).toEqual([]);
});

/** platform/staff-interface/invigilation#Photo that does not load */
test("a photo that is held and does not load is not said to be missing, and is loaded again with the focus kept", async () => {
  const words = EXAMINATIONS.invigilation;
  const photo = await (await fetch(PIXEL)).blob();
  const answers = [
    () => refused(500, "internal_error"),
    () => Promise.reject(new TypeError("Failed to fetch")),
    () => new Response(photo),
  ];
  const asked = answerRequests(() => answers.shift()?.());
  const { host } = showScreen(needs({ ...ANI, has_photo: true }));
  const again = words.loadPhotoAgain("Ani Wulandari", "2027-0041");
  const failed = `missing: ${words.photoNotLoaded}${ENGLISH.retry}`;
  await expect.poll(() => portraits(host)).toEqual([failed]);

  const button = buttonOf(host, again);
  button.focus();
  button.click();
  await expect.poll(asked).toHaveLength(2);
  expect(portraits(host)).toEqual([failed]);
  expect(document.activeElement).toBe(button);

  button.click();
  await expect.poll(() => portraits(host)).toEqual([`shown: ${words.photo}`]);
  expect(document.activeElement).toBe(host.querySelector("img"));
  expect(words.photo).not.toContain(ANI.name);
  expect(asked()).toEqual([PHOTO, PHOTO, PHOTO]);
});

test("a photo removed since the entry was read is said not to be held", async () => {
  answerRequests(() => refused(404, "not_found"));
  const { host } = showScreen(needs({ ...ANI, has_photo: true }));
  await expect
    .poll(() => portraits(host))
    .toEqual([`missing: ${EXAMINATIONS.invigilation.noPhoto}`]);
});

test.for(["100%", "200%"])(
  "with the text at %s, what is said of a photo that did not load stands within its frame",
  async (size) => {
    answerRequests(() => refused(500, "internal_error"));
    enlargeText(size);
    const { host } = showScreen(needs({ ...ANI, has_photo: true }));
    await shownButton(
      host,
      EXAMINATIONS.invigilation.loadPhotoAgain("Ani Wulandari", "2027-0041"),
    );
    const frame = host.querySelector(".provatia-portrait");
    const edges = frame?.getBoundingClientRect() ?? new DOMRect();
    for (const part of frame?.querySelectorAll("span, button") ?? []) {
      const { top, right, bottom, left } = part.getBoundingClientRect();
      expect(top).toBeGreaterThanOrEqual(edges.top);
      expect(right).toBeLessThanOrEqual(edges.right);
      expect(bottom).toBeLessThanOrEqual(edges.bottom);
      expect(left).toBeGreaterThanOrEqual(edges.left);
    }
  },
);

/** An administrator of an organisation that holds no photos. */
const ADMINISTRATOR: Me = {
  id: "stf_1",
  email_address: "ani@example.org",
  display_name: "Ani Wijaya",
  roles: ["administrator"],
  scopes: [],
  locale: null,
  photos_held: false,
  assignments: [],
};

test("an administrator turns photos on with a retention, is then one whose organisation holds photos, and is led to where they are chosen", async () => {
  const sent: unknown[] = [];
  const answer = (days: number | null) =>
    Response.json({
      photo_retention_days: days,
      examination_retention_days: null,
      next_examination_deletion: null,
    } satisfies Organization);
  const fetching = vi
    .spyOn(window, "fetch")
    .mockImplementation(async (input, init) => {
      const request = new Request(input, init);
      if (request.method === "GET") {
        return answer(null);
      }
      sent.push([request.method, await request.json()]);
      return answer(365);
    });
  onTestFinished(() => fetching.mockRestore());
  const changed: Me[] = [];
  const { host } = showScreen(
    <PhotoSettings me={ADMINISTRATOR} onMeChanged={(me) => changed.push(me)} />,
  );
  await expect.poll(() => host.textContent).toContain(SETTINGS.photos.notHeld);
  const choosing = () => host.querySelector("a[href='/candidates/photos']");
  expect(choosing()).toBeNull();

  await userEvent.fill(host.querySelector("input") ?? host, "365");
  buttonOf(host, SETTINGS.photos.turnOn).click();

  await expect
    .poll(() => host.textContent)
    .toContain(SETTINGS.photos.held(365));
  expect(sent).toEqual([["PATCH", { photo_retention_days: 365 }]]);
  expect(changed).toEqual([{ ...ADMINISTRATOR, photos_held: true }]);
  expect(choosing()?.textContent).toBe(SETTINGS.photos.choose);
});
