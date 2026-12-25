import type {
  Me,
  ObservedEntry,
  Organization,
} from "@provatia/platform-client";
import { expect, onTestFinished, test, vi } from "vitest";
import { userEvent } from "vitest/browser";

import { Portrait } from "../../../src/components/portrait.tsx";
import { ENGLISH as EXAMINATIONS } from "../../../src/locales/examinations/english.ts";
import { ENGLISH as SETTINGS } from "../../../src/locales/settings/english.ts";
import { Needs } from "../../../src/screens/examinations/invigilation/needs.tsx";
import { PhotoSettings } from "../../../src/screens/settings/photos.tsx";
import { buttonOf, showScreen } from "../../support.tsx";

/** A PNG of one pixel. */
const PIXEL =
  "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==";

/** Ani, who waits. */
const ANI: ObservedEntry = {
  id: "ent_ani",
  candidate_record: "cnd_ani",
  name: "Ani Wulandari",
  reference: "2027-0041",
  state: "waiting",
  room: null,
  waiting_began_at: "2027-01-11T08:01:00Z",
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

/** platform/staff-interface/invigilation#Entry without a photo */
test("who waits is shown beside their photo, named as the candidate's, where photos are shown, and is told of where there is none", async () => {
  const words = EXAMINATIONS.invigilation;
  const needs = (isShowingPhotos: boolean) => (
    <Needs
      id="exm_1"
      entries={[ANI]}
      left={[]}
      isAdmitting
      isIntervening
      isShowingPhotos={isShowingPhotos}
      onServed={() => undefined}
      onAdmitAll={() => undefined}
    />
  );
  const { host, show } = showScreen(needs(false));
  expect(portraits(host)).toEqual([]);

  show(needs(true));
  const photo = host.querySelector("img");
  expect(photo?.getAttribute("src")).toBe(
    "/v1/examinations/exm_1/entries/ent_ani/photo",
  );
  expect(photo?.alt).toBe(words.photo);
  expect(words.photo).not.toContain(ANI.name);
  // The test's server holds no photo at the address.
  await expect
    .poll(() => portraits(host))
    .toEqual([`missing: ${words.noPhoto}`]);
});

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

test("an administrator turns photos on with a retention, and is then one whose organisation holds photos", async () => {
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

  await userEvent.fill(host.querySelector("input") ?? host, "365");
  buttonOf(host, SETTINGS.photos.turnOn).click();

  await expect
    .poll(() => host.textContent)
    .toContain(SETTINGS.photos.held(365));
  expect(sent).toEqual([["PATCH", { photo_retention_days: 365 }]]);
  expect(changed).toEqual([{ ...ADMINISTRATOR, photos_held: true }]);
});
