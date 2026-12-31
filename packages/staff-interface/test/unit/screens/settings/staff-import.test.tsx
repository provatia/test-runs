/** Entering staff members from a list, and the links it gives. */
import { expect, test, vi } from "vitest";
import { userEvent } from "vitest/browser";

import { ENGLISH } from "../../../../src/locales/english.ts";
import { ENGLISH as LISTS } from "../../../../src/locales/list-entry/english.ts";
import { ENGLISH as SETTINGS } from "../../../../src/locales/settings/english.ts";
import { IdentityAsking } from "../../../../src/screens/identity/asking.tsx";
import { ImportStaffMembers } from "../../../../src/screens/settings/staff-members/import.tsx";
import {
  answerRequests,
  buttonOf,
  cellsOf,
  giveList,
  savedFiles,
  shownButton,
  showScreen,
} from "../../../support.tsx";

const WORDS = SETTINGS.staffImport;

/** The first row of an answer to an import. */
const COLUMNS =
  "name,email_address,roles,examination,room,invitation_link,expires_at";

/** The screen, once a list of one person is chosen on it. */
async function withList() {
  const { host } = showScreen(
    <main>
      <ImportStaffMembers />
      <IdentityAsking />
    </main>,
  );
  giveList(
    host,
    'Name;Email address;Roles\nBudi Santoso;budi@example.org;"Marker; author"\n',
    "staff.csv",
  );
  await shownButton(host, WORDS.import(1));
  return host;
}

test("roles are taken by their names, and a list whose people have all set up their sign-in gives no file", async () => {
  const saved = savedFiles();
  const requests = answerRequests(() => new Response(`${COLUMNS}\r\n`));
  const host = await withList();
  await userEvent.click(buttonOf(host, WORDS.import(1)));
  await expect.poll(() => host.textContent).toContain(WORDS.noLinks);
  expect(saved).toEqual([]);
  const sent = vi.mocked(window).fetch.mock.calls[0]?.[1]?.body as Blob;
  expect(await sent.text()).toBe(
    "name,email_address,roles,examination,room\r\nBudi Santoso,budi@example.org,marker;author,,\r\n",
  );
  expect(requests()).toEqual(["/v1/staff-members/import"]);
});

test("the error of a formula is refused as the name of a staff member", async () => {
  const { host } = showScreen(<ImportStaffMembers />);
  const list = "Name,Email address,Roles\n#VALUE!,budi@example.org,Marker\n";
  giveList(host, list, "staff.csv");
  const cells = () =>
    [...host.querySelectorAll("tbody tr > *")].map((cell) => cell.textContent);
  await expect
    .poll(cells)
    .toEqual(["2", LISTS.headings.name, "#VALUE!", LISTS.formulaError]);
});

/** platform/staff-interface/settings#Links given before */
test("whoever was given a link before is counted once, and given another without the links given here losing their use", async () => {
  const saved = savedFiles();
  const until = "2027-01-14T08:00:00Z";
  const ani = "Ani,ani@example.org,invigilator,Final 2027";
  const requests = answerRequests((path) => {
    const link = (secret: string) =>
      `https://provatia.example/invitation#${secret},${until}`;
    return new Response(
      [
        COLUMNS,
        ...(path.includes("new_links")
          ? [`${ani},Lab 1,${link("ani")}`, `${ani},Lab 2,${link("ani")}`]
          : [
              `${ani},Lab 1,,${until}`,
              `${ani},Lab 2,,${until}`,
              `Budi Santoso,budi@example.org,marker;author,,,${link("budi")}`,
              "Citra,citra@example.org,marker,,,,",
            ]),
        ...(path.includes("new_links")
          ? [`Citra,citra@example.org,marker,,,${link("citra")}`]
          : []),
      ]
        .map((row) => `${row}\r\n`)
        .join(""),
    );
  });
  const linksIn = async (file: Blob | undefined) =>
    (await cellsOf(file)).slice(1).map((cells) => cells[5]?.split("#")[1]);

  const host = await withList();
  await userEvent.click(buttonOf(host, WORDS.import(1)));
  await expect.poll(() => host.textContent).toContain(WORDS.waiting(2));
  await expect.poll(() => document.activeElement?.tagName).toBe("H1");
  expect(await linksIn(saved[0])).toEqual(["budi"]);

  await userEvent.click(buttonOf(host, WORDS.newLinks(2)));
  await expect.poll(() => host.textContent).not.toContain(WORDS.waiting(2));
  expect(await linksIn(saved[1])).toEqual(["budi", "ani", "ani", "citra"]);
  expect(saved).toHaveLength(2);
  expect(document.activeElement?.tagName).toBe("H1");
  expect(requests()).toEqual([
    "/v1/staff-members/import",
    "/v1/staff-members/import?new_links=true",
  ]);
  const sent = vi.mocked(window).fetch.mock.calls[1]?.[1]?.body as Blob;
  expect(await sent.text()).toBe(
    [
      "name,email_address,roles,examination,room",
      `${ani},Lab 1`,
      `${ani},Lab 2`,
      "Citra,citra@example.org,marker,,",
      "",
    ].join("\r\n"),
  );
});

test("a list whose people were all given a link before, as by a first answer that was lost, does not say that they have set up their sign-in", async () => {
  const saved = savedFiles();
  answerRequests(
    () =>
      new Response(
        `${COLUMNS}\r\nBudi Santoso,budi@example.org,marker;author,,,,2027-01-14T08:00:00Z\r\n`,
      ),
  );
  const host = await withList();
  await userEvent.click(buttonOf(host, WORDS.import(1)));
  await expect.poll(() => host.textContent).toContain(WORDS.waiting(1));
  expect(host.textContent).toContain(WORDS.entered);
  expect(host.textContent).not.toContain(WORDS.noLinks);
  expect(saved).toEqual([]);
});

/** platform/staff-interface/actions#Answer to a list lost */
test("a list whose answer was lost is not said to be left out", async () => {
  answerRequests(() => {
    throw new TypeError("Failed to fetch");
  });
  const host = await withList();
  expect(host.textContent).toContain(WORDS.notYet("staff.csv"));
  await userEvent.click(buttonOf(host, WORDS.import(1)));
  await expect.poll(() => host.textContent).toContain(ENGLISH.unavailable);
  expect(host.textContent).not.toContain(WORDS.notYet("staff.csv"));
});

test("an import that asks who enters the list says what for", async () => {
  answerRequests(() =>
    Response.json(
      { status: 403, code: "confirmation_required" },
      { status: 403, headers: { "Content-Type": "application/problem+json" } },
    ),
  );
  const host = await withList();
  await userEvent.click(buttonOf(host, WORDS.import(1)));
  await expect
    .poll(() => document.querySelector("dialog:modal")?.textContent)
    .toContain(WORDS.confirmTitle);
});
