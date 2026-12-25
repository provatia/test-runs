/**
 * The code budget of `specs/player/performance` "First item on the
 * reference device": the bundle's files the host page requests before the
 * frame that first shows the first item's prompt, each compressed as the
 * page's server sends it. It counts what the browser fetched, so a part
 * that any code imports as the attempt opens is counted with the rest.
 */
import { readFileSync } from "node:fs";
import { gzipSync } from "node:zlib";

import { expect, type Page, test } from "@playwright/test";
import { startAttemptOf } from "@provatia/kernel-testing/management";
import { pnpDocument } from "@provatia/kernel-testing/pnp-document";
import { PLANETS } from "@provatia/kernel-testing/test-packages";
import { openHostPage } from "@provatia/player-testing/host-page";

import { FIRST_ITEM_BUDGET_BYTES } from "../../../../scripts/bundles/player-budget.ts";
import { promptVisibleAt, watchPrompt } from "./prompt-visible.ts";

/** The directory of the bundle the host page loads. */
const BUNDLE = new URL("../../dist/bundle/", import.meta.url);

/** A PNP document that gives more time, and Indonesian as interface language. */
const INDONESIAN_INTERFACE = pnpDocument(
  '<language-of-interface xml:lang="id"/><additional-testing-time><time-multiplier>1.5</time-multiplier></additional-testing-time>',
);

/** The path of a file of the bundle within it, from its URL. */
function bundleFile(url: string): string | undefined {
  return /^\/bundle\/((?:assets\/)?[\w.-]+\.(?:css|js))$/.exec(
    new URL(url).pathname,
  )?.[1];
}

/**
 * The bytes, compressed with gzip at its highest level as
 * `scripts/serve-page.ts` sends them, of the bundle's files `page` requests
 * before it shows the first item of the attempt `candidateSessionToken` is
 * for, on a host page in `language`, or that names none.
 */
async function codeBeforeFirstItem(
  page: Page,
  candidateSessionToken: string,
  language: string | undefined,
): Promise<number> {
  const requested = new Set<string>();
  page.on("request", (request) => {
    const file = bundleFile(request.url());
    if (file !== undefined) {
      requested.add(file);
    }
  });
  await page.addInitScript(watchPrompt);
  await openHostPage(page, candidateSessionToken, language);
  await expect(page.locator('[part="prompt"]')).toBeVisible();
  // Every request the page sent before its prompt showed has reached this
  // side; its timing entry, whose start says whether it came before, is
  // written once its file has arrived.
  const sent = requested.size;
  const timed = () =>
    page.evaluate(
      () =>
        performance
          .getEntriesByType("resource")
          .filter(({ name }) => new URL(name).pathname.startsWith("/bundle/"))
          .length,
    );
  await expect.poll(timed).toBeGreaterThanOrEqual(sent);
  const before = await page.evaluate(
    (visibleAt) =>
      performance
        .getEntriesByType("resource")
        .filter(({ startTime }) => startTime < visibleAt)
        .map(({ name }) => name),
    await promptVisibleAt(page),
  );
  const files = new Set(
    before.map(bundleFile).filter((file) => file !== undefined),
  );
  expect(files.size).toBeGreaterThan(0);
  let bytes = 0;
  for (const file of files) {
    bytes += gzipSync(readFileSync(new URL(file, BUNDLE)), { level: 9 }).length;
  }
  return bytes;
}

for (const [name, language, document] of [
  ["on a page in English", "en", undefined],
  ["on a page in Indonesian", "id", undefined],
  [
    "in Indonesian from the PNP document, on a page that names no language",
    undefined,
    INDONESIAN_INTERFACE,
  ],
] as const) {
  /** player/performance#First item on the reference device */
  test(`at most 56.9 kB of compressed code loads before the first item ${name}`, async ({
    page,
  }) => {
    const { candidateSessionToken } = await startAttemptOf(PLANETS, {
      pnpDocument: document,
    });
    const bytes = await codeBeforeFirstItem(
      page,
      candidateSessionToken,
      language,
    );
    console.log(
      `code before the first item ${name}: ${String(bytes)} bytes compressed, budget ${String(FIRST_ITEM_BUDGET_BYTES)}`,
    );
    expect(bytes).toBeLessThanOrEqual(FIRST_ITEM_BUDGET_BYTES);
  });
}
