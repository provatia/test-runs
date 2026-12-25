import { expect, type Page } from "@playwright/test";
import { endTest } from "@provatia/browser-testing/end-test";
import { asStaff } from "@provatia/platform-testing/staff-session";

import { ENGLISH } from "../../src/locales/english.ts";
import {
  admitEvery,
  CANDIDATE_NAME,
  completion,
  endAdmission,
  enterCode,
  entryOf,
  expectPage,
  grouped,
  PAGES,
  pressStart,
  publishedExamination,
  refuse,
  startAttempt,
  test,
} from "./support.ts";

/** The English strings of the pages. */
const { strings: STRINGS } = ENGLISH;

/** The heading once a candidate has ended and every answer is saved. */
const DONE = STRINGS.end.allSaved(STRINGS.end.ended);

/** The time zone of the candidate's browser. */
const TIME_ZONE = "Asia/Jakarta";

/** Expects `page` to go back to the entry page at a press. */
async function expectWayToEntry(page: Page): Promise<void> {
  await page.getByRole("button", { name: STRINGS.toEntry }).click();
  await expectPage(page, STRINGS.entry.title);
  await expect(page.getByLabel(STRINGS.entry.accessCode)).toBeVisible();
}

test.use({ timezoneId: TIME_ZONE });

/** platform/candidate-interface#Code that enters itself */
test("an access code typed in small letters shows in groups and enters by itself, as one pasted with hyphens does", async ({
  page,
}) => {
  const { accessCode } = await publishedExamination("nothing");
  const field = page.getByLabel(STRINGS.entry.accessCode);
  await page.goto(PAGES);
  await expect(field).toBeFocused();
  await expect(page.getByText(STRINGS.entry.description)).toBeVisible();

  await page.keyboard.type(accessCode.slice(0, 11).toLowerCase());
  await expect(field).toHaveValue(grouped(accessCode.slice(0, 11)));
  await page.keyboard.type(accessCode.slice(11).toLowerCase());
  await expectPage(page, STRINGS.waiting.heading(CANDIDATE_NAME));

  await page.evaluate(() => {
    sessionStorage.clear();
  });
  await page.goto(PAGES);
  await field.fill(accessCode.replace(/.{4}(?=.)/g, "$&-"));
  await expectPage(page, STRINGS.waiting.heading(CANDIDATE_NAME));
});

/** platform/candidate-interface#Code in the address */
test("an access code in the fragment of the address enters by itself, once, and stays in neither the address nor another request", async ({
  page,
}) => {
  const { accessCode } = await publishedExamination("nothing");
  // What the browser sends, as its network stack tells: the page's own
  // address comes with its fragment apart, which is not sent.
  const network = await page.context().newCDPSession(page);
  await network.send("Network.enable");
  const sent: string[] = [];
  const entered: string[] = [];
  network.on("Network.requestWillBeSent", ({ request }) => {
    const text = JSON.stringify({ ...request, urlFragment: undefined });
    if (request.method === "POST" && text.includes(accessCode)) {
      entered.push(page.url());
    } else {
      sent.push(text);
    }
  });
  network.on("Network.requestWillBeSentExtraInfo", ({ headers }) => {
    sent.push(JSON.stringify(headers));
  });
  const reported: string[] = [];
  page.on("console", (message) => reported.push(message.text()));
  page.on("pageerror", (error) => reported.push(String(error)));

  await page.goto("about:blank");
  await page.goto(`${PAGES}#${accessCode}`);
  await expectPage(page, STRINGS.waiting.heading(CANDIDATE_NAME));
  const address = page.url();
  expect(new URL(address).hash).toBe("");

  await page.reload();
  await expectPage(page, STRINGS.waiting.heading(CANDIDATE_NAME));
  await page.goBack();
  await page.goForward();
  await expectPage(page, STRINGS.waiting.heading(CANDIDATE_NAME));
  expect(page.url()).toBe(address);

  // The address had lost the code by the one request that carries it.
  expect(entered).toEqual([address]);
  expect(sent.length).toBeGreaterThan(0);
  const { entries } = await network.send("Page.getNavigationHistory");
  const kept = await page.evaluate(() =>
    JSON.stringify([sessionStorage, localStorage, document.cookie]),
  );
  // The browser's own list of visited addresses, which no page can change,
  // is the limit that docs/threat-model.md states.
  const visited = entries.map(({ url }) => url);
  for (const text of [...sent, ...reported, ...visited, kept]) {
    expect(text).not.toContain(accessCode);
  }
});

test("an access code opened in a tab that shows the entry page enters, and leaves the address", async ({
  page,
}) => {
  const { accessCode } = await publishedExamination("nothing");
  await page.goto(PAGES);
  const field = page.getByLabel(STRINGS.entry.accessCode);
  await field.fill("7K3M");
  await page.goto(`${PAGES}#0000AAAA0000`);
  await expect(page.getByText(STRINGS.entry.unknownCode)).toBeVisible();
  await expect(field).toHaveValue("0000 AAAA 0000");
  await page.goto(`${PAGES}#${accessCode}`);
  await expectPage(page, STRINGS.waiting.heading(CANDIDATE_NAME));
  expect(new URL(page.url()).hash).toBe("");
});

test("an access code opened in a tab whose candidate has done enters", async ({
  page,
}) => {
  const examination = await publishedExamination("nothing");
  await enterCode(page, examination.accessCode);
  await expectPage(page, STRINGS.waiting.heading(CANDIDATE_NAME));
  await refuse(examination);
  await expectPage(page, STRINGS.refused.title);
  await page.goto(`${PAGES}#${examination.accessCode}`);
  await expectPage(page, STRINGS.waiting.heading(CANDIDATE_NAME));
});

/** platform/candidate-interface#Moved to another examination */
test("the access code of a candidate who was moved names the other examination, in a language not stated, and when it opens", async ({
  page,
}) => {
  const moved = await publishedExamination("nothing");
  const other = await publishedExamination("nothing");
  const { id } = await entryOf(moved);
  await asStaff("POST", `/v1/examinations/${moved.id}/entries/${id}/move`, {
    examination: other.id,
    reason: "Taken ill, 09:20",
  });

  await enterCode(page, moved.accessCode);

  const notice = page.locator(".provatia-notice");
  await expect(notice).toContainText("you were moved to another examination");
  await expect(notice.locator("span")).toHaveText(other.title);
  await expect(notice.locator("span")).toHaveAttribute("lang", "");
  await expect(
    page.getByRole("button", { name: STRINGS.entry.retry }),
  ).toHaveCount(0);
});

test("a wrong access code in the address is refused under the field, which shows it", async ({
  page,
}) => {
  await page.goto(`${PAGES}#0000AAAA0000`);
  await expect(page.getByText(STRINGS.entry.unknownCode)).toBeVisible();
  await expect(page.getByLabel(STRINGS.entry.accessCode)).toHaveValue(
    "0000 AAAA 0000",
  );
  expect(new URL(page.url()).hash).toBe("");
});

/** platform/candidate-interface#Mistake in the code */
test("a mistake in the access code is told under the field, which keeps it, selected, and a correction in its middle enters by itself", async ({
  page,
}) => {
  const { accessCode } = await publishedExamination("nothing");
  // Another symbol in place of the sixth.
  const wrong = `${accessCode.slice(0, 5)}${accessCode[5] === "X" ? "Y" : "X"}${accessCode.slice(6)}`;
  const field = page.getByLabel(STRINGS.entry.accessCode);
  await enterCode(page, wrong);

  await expect(page.getByText(STRINGS.entry.unknownCode)).toBeVisible();
  await expect(field).toHaveAttribute("aria-invalid", "true");
  await expect(field).toHaveValue(grouped(wrong));
  await expect(field).toBeFocused();
  expect(
    await field.evaluate((input: HTMLInputElement) => [
      input.selectionStart,
      input.selectionEnd,
    ]),
  ).toEqual([0, 14]);

  await page.keyboard.press("Home");
  for (let symbol = 0; symbol < 6; symbol += 1) {
    await page.keyboard.press("ArrowRight");
  }
  await page.keyboard.press("Delete");
  await expect(field).toHaveValue(grouped(wrong.slice(0, 5) + wrong.slice(6)));
  await page.keyboard.type(accessCode[5] ?? "");
  await expectPage(page, STRINGS.waiting.heading(CANDIDATE_NAME));
});

test("an access code entered before it is whole is told what is missing", async ({
  page,
}) => {
  await page.goto(PAGES);
  // The page gives the field the focus once it shows, in the candidate's
  // language.
  await expectPage(page, STRINGS.entry.title);
  await page.keyboard.type("7K3M 9QX2 T4");
  await page.keyboard.press("Enter");
  await expect(page.getByText(STRINGS.entry.incomplete(2))).toBeVisible();
  // The button comes into sight as the keyboard reaches it.
  const enter = page.getByRole("button", { name: STRINGS.entry.enter });
  await page.keyboard.press("Tab");
  await expect(enter).toBeFocused();
  expect((await enter.boundingBox())?.height).toBeGreaterThanOrEqual(44);
});

/** platform/candidate-interface#Waiting without a connection */
test("a waiting candidate whose page has no connection is told that they keep their place, until it is back", async ({
  page,
}) => {
  const examination = await publishedExamination("nothing");
  const entry = /\/v1\/entry(\?|$)/;
  await page.route(entry, (route) =>
    route.request().method() === "GET" ? route.abort() : route.continue(),
  );
  await enterCode(page, examination.accessCode);
  await expectPage(page, STRINGS.waiting.heading(CANDIDATE_NAME));
  const offline = page.getByText(STRINGS.waiting.offline);
  await expect(offline).toBeVisible({ timeout: 10_000 });
  await page.unroute(entry);
  await expect(offline).toHaveCount(0, { timeout: 10_000 });
  await admitEvery(examination);
  await pressStart(page);
  await expect(page.locator("provatia-item [part=body]")).toBeVisible();
});

/** platform/candidate-interface#Too early */
test("an access code entered 20 minutes early is answered with when the examination opens, in the candidate's time zone", async ({
  page,
}) => {
  const opensAt = new Date(Date.now() + 1_200_000);
  const examination = await publishedExamination("nothing", { opensAt });

  await enterCode(page, examination.accessCode);

  const clock = new Intl.DateTimeFormat("en-GB", {
    timeZone: TIME_ZONE,
    hour: "2-digit",
    minute: "2-digit",
  }).format(opensAt);
  const refusal = page.locator(".provatia-notice");
  await expect(refusal).toContainText("This examination opens on");
  await expect(refusal).toContainText(clock);
  // The code stands in its field, to be tried again.
  await expect(page.getByLabel(STRINGS.entry.accessCode)).toHaveValue(
    grouped(examination.accessCode),
  );
  await page.getByRole("button", { name: STRINGS.entry.retry }).click();
  await expect(refusal).toContainText(clock);
});

/** platform/candidate-interface#Code that could not be checked */
test("a code that could not be checked stands in its field, not marked as wrong, with why above Try again", async ({
  page,
}) => {
  const examination = await publishedExamination("nothing");
  await page.route("**/v1/entry", (route) =>
    route.fulfill({ status: 429, contentType: "text/html", body: "" }),
  );
  await enterCode(page, examination.accessCode);

  const notice = page.locator(".provatia-notice");
  await expect(notice).toHaveText(STRINGS.entry.unavailable);
  await expect(notice).toContainText("Try again in a moment.");
  const field = page.getByLabel(STRINGS.entry.accessCode);
  await expect(field).not.toHaveAttribute("aria-invalid");
  await expect(field).toHaveValue(grouped(examination.accessCode));
  await expect(notice.locator("+ button")).toHaveText(STRINGS.entry.retry);
  await page.unroute("**/v1/entry");
  await notice.locator("+ button").click();
  await expectPage(page, STRINGS.waiting.heading(CANDIDATE_NAME));
});

test("the access code of an entry that has made its attempts is answered with that none is left", async ({
  page,
}) => {
  const examination = await publishedExamination("nothing");
  await startAttempt(page, examination);
  await endTest(page);
  await expectPage(page, DONE);
  await completion(examination);

  await enterCode(page, examination.accessCode);

  await expect(page.locator(".provatia-notice")).toHaveText(
    STRINGS.entry.noAttemptLeft,
  );
});

/** platform/candidate-interface#After the end of admission */
test("the access code of a candidate without an attempt says, after the end of admission, that the examination admits no one, shows no score, and offers the entry page", async ({
  page,
}) => {
  const examination = await publishedExamination("score");
  await endAdmission(examination);

  await enterCode(page, examination.accessCode);

  await expectPage(page, STRINGS.admissionOver.title);
  await expect(page.getByText(STRINGS.admissionOver.explanation)).toBeVisible();
  await expect(page.locator(".score")).toHaveCount(0);
  await expect(
    page.getByRole("button", { name: STRINGS.toEntry }),
  ).toBeVisible();
  // The tab keeps no token of the entry.
  await page.reload();
  await expectPage(page, STRINGS.entry.title);
});

test("a candidate who still waits when admission ends is told so, and not that they were refused", async ({
  page,
}) => {
  const examination = await publishedExamination("nothing");
  await enterCode(page, examination.accessCode);
  await expectPage(page, STRINGS.waiting.heading(CANDIDATE_NAME));

  await endAdmission(examination);

  // The platform refuses the entries that wait in a run of its own.
  await expect(page.getByRole("heading", { level: 1 })).toHaveText(
    STRINGS.admissionOver.title,
    { timeout: 60_000 },
  );
  await expect(page.getByText(STRINGS.admissionOver.explanation)).toBeVisible();
  await expectWayToEntry(page);
});

/** platform/candidate-interface#Refused while waiting */
test("a waiting candidate who is refused is told that they were not admitted, and goes back to the entry page", async ({
  page,
}) => {
  const examination = await publishedExamination("nothing");
  await enterCode(page, examination.accessCode);
  await expectPage(page, STRINGS.waiting.heading(CANDIDATE_NAME));

  await refuse(examination);

  await expectPage(page, STRINGS.refused.title);
  await expect(page.getByText(STRINGS.refused.explanation)).toBeVisible();
  await expectWayToEntry(page);
});

/** platform/candidate-interface#Code entered in another tab */
test("a candidate who enters the access code in a second tab waits there, and the first tab says so and offers the entry page", async ({
  page,
  context,
}) => {
  const examination = await publishedExamination("nothing");
  await enterCode(page, examination.accessCode);
  await expectPage(page, STRINGS.waiting.heading(CANDIDATE_NAME));

  const second = await context.newPage();
  await enterCode(second, examination.accessCode);

  await expectPage(second, STRINGS.waiting.heading(CANDIDATE_NAME));
  await expectPage(page, STRINGS.waitingElsewhere.title);
  await expectWayToEntry(page);
  // The second goes on waiting.
  await admitEvery(examination);
  await pressStart(second);
  await expect(second.locator("provatia-item [part=body]")).toBeVisible();
});

/** platform/candidate-interface#Refused while the page asks nothing */
test("a candidate refused while their page had lost its connection is told that they were not admitted", async ({
  page,
}) => {
  const examination = await publishedExamination("nothing");
  const entry = /\/v1\/entry(\?|$)/;
  await page.route(entry, (route) =>
    route.request().method() === "GET" ? route.abort() : route.continue(),
  );
  await enterCode(page, examination.accessCode);
  await expectPage(page, STRINGS.waiting.heading(CANDIDATE_NAME));
  await refuse(examination);
  await page.unroute(entry);
  await expectPage(page, STRINGS.refused.title);
});

test("the entry page that a refused candidate goes back to keeps no code of the address", async ({
  page,
}) => {
  const examination = await publishedExamination("nothing");
  await page.goto(`${PAGES}#${examination.accessCode}`);
  await expectPage(page, STRINGS.waiting.heading(CANDIDATE_NAME));
  await refuse(examination);
  await expectPage(page, STRINGS.refused.title);
  await expectWayToEntry(page);
  await expect(page.getByLabel(STRINGS.entry.accessCode)).toHaveValue("");
});

test("a candidate whose browser keeps nothing for a site enters and waits all the same", async ({
  page,
}) => {
  await page.addInitScript(() => {
    Object.defineProperty(window, "sessionStorage", {
      get: () => {
        throw new DOMException("Access is denied", "SecurityError");
      },
    });
  });
  const { accessCode } = await publishedExamination("nothing");
  await enterCode(page, accessCode);
  await expectPage(page, STRINGS.waiting.heading(CANDIDATE_NAME));
});
