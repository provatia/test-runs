/**
 * The strings an area loads with its screens. `support.tsx` loads those of
 * every area, so nothing here takes a value from it.
 */
import type { Me } from "@provatia/platform-client";
import { flushSync } from "react-dom";
import { createRoot } from "react-dom/client";
import { expect, onTestFinished, test, vi } from "vitest";

import { ENGLISH } from "../../../src/locales/english.ts";
import { LocaleContext } from "../../../src/locales/localization.tsx";
import { preloadFirstScreen, Shell } from "../../../src/screens/shell.tsx";

const ADMINISTRATOR: Me = {
  id: "stf_ani",
  email_address: "ani@example.org",
  display_name: "Ani Wijaya",
  roles: ["administrator"],
  scopes: [
    "candidates:read",
    "examinations:read",
    "results:read",
    "audit:read",
  ],
  locale: null,
  photos_held: false,
  assignments: [],
};

/** A candidate, whose record names no access need. */
const RECORD = {
  id: "cnd_budi",
  candidate: "budi",
  reference: "2027-0042",
  name: "Budi",
  has_photo: false,
  pnp_document: null,
  access_needs: {
    breaks: false,
    interface_languages: [],
    active: [],
    offered: [],
  },
  other_needs: { stated: [], prohibited: [] },
  created_at: "2027-01-11T08:00:00Z",
};

/** The one examination the candidate took. */
const RESULTS = {
  entry: "ent_1",
  examination: "exm_1",
  examination_title: "Physics",
  reports: [],
  attempts: [
    {
      attempt: "att_1",
      number: 1,
      status: "final",
      started_at: "2027-01-11T08:00:00Z",
      outcomes: [],
      sections_cut_short: [],
      terminated: false,
      not_rescored: false,
    },
  ],
};

/** The files of strings the page has asked for. */
function stringsLoaded(): number {
  return performance
    .getEntriesByType("resource")
    .filter(({ name }) => name.includes("/src/locales/")).length;
}

/** platform/staff-interface/loading#Area opened once its link is neared */
test("the record of a candidate and the examinations they took wait for no strings once their area has loaded", async () => {
  const fetching = vi.spyOn(window, "fetch").mockImplementation((input) => {
    const path = input instanceof Request ? input.url : String(input);
    return Promise.resolve(
      Response.json(
        path.includes("/results")
          ? { data: [RESULTS] }
          : path.endsWith("/additional-times")
            ? { data: [] }
            : RECORD,
      ),
    );
  });
  window.history.replaceState(null, "", "/candidates/cnd_budi");
  await preloadFirstScreen(ADMINISTRATOR, "/candidates/cnd_budi");
  const before = stringsLoaded();
  const host = document.createElement("div");
  document.body.append(host);
  const root = createRoot(host);
  onTestFinished(() => {
    root.unmount();
    host.remove();
    fetching.mockRestore();
    window.history.replaceState(null, "", "/");
  });
  flushSync(() => {
    root.render(
      <LocaleContext value={{ language: "en", strings: ENGLISH }}>
        <Shell
          me={ADMINISTRATOR}
          onChanged={() => undefined}
          onSignedOut={() => undefined}
        />
      </LocaleContext>,
    );
  });
  await expect.poll(() => host.textContent).toContain("Physics");
  host.querySelector<HTMLElement>(".staff-actions button")?.click();
  await expect.poll(() => host.textContent).toContain(ENGLISH.whoChanged);
  expect(before).toBeGreaterThan(0);
  expect(stringsLoaded()).toBe(before);
});
