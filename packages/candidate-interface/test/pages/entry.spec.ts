import { expect } from "@playwright/test";

import { ENGLISH } from "../../src/locales/english.ts";
import { expectPage, PAGES } from "../page.ts";
import { CANDIDATE_NAME, publishedExamination, test } from "./support.ts";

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
  await expectPage(page, ENGLISH.waiting.heading(CANDIDATE_NAME));
  const address = page.url();
  expect(new URL(address).hash).toBe("");

  await page.reload();
  await expectPage(page, ENGLISH.waiting.heading(CANDIDATE_NAME));
  await page.goBack();
  await page.goForward();
  await expectPage(page, ENGLISH.waiting.heading(CANDIDATE_NAME));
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

/**
 * platform/candidate-interface#Test of English on a phone set to Indonesian
 * platform/candidate-interface#Page pulled down at its top
 */
test("the page asks the browser to offer no translation, and not to load it again as it is pulled down", async ({
  page,
}) => {
  await page.goto(PAGES);
  await expect(page.locator('meta[name="google"]')).toHaveAttribute(
    "content",
    "notranslate",
  );
  await expect(page.locator("html")).toHaveCSS(
    "overscroll-behavior-y",
    "contain",
  );
});
