import { readdirSync } from "node:fs";

import {
  attemptResult,
  startAttemptOf,
} from "@provatia/kernel-testing/management";
import { pnpDocument } from "@provatia/kernel-testing/pnp-document";
import { PLANETS } from "@provatia/kernel-testing/test-packages";
import type { Locale } from "@provatia/player-components";
import { expect, type Page, test } from "@playwright/test";
import { endTest } from "@provatia/player-testing/end-test";
import { openHostPage } from "@provatia/player-testing/host-page";
import { planetsItems } from "@provatia/kernel-testing/planets-package";

import {
  bundleManifest,
  chunk,
  type Manifest,
  staticImportClosure,
} from "../../../../scripts/bundles/manifest.ts";

/** The directory of the bundle the host page loads. */
const BUNDLE = new URL("../../dist/bundle/", import.meta.url);

/**
 * The PNP document of the example's attempt, which activates the
 * calculator and offers the line reader.
 */
const PNP_DOCUMENT = pnpDocument(
  "<line-reader/><calculator-on-screen/><activate-as-option-set><line-reader/></activate-as-option-set><activate-at-initialization-set><calculator-on-screen/></activate-at-initialization-set>",
);

/**
 * The files of the bundle's chunks that hold the code of read-aloud and of
 * the speech it and the typing echo use, as Vite's manifest names them.
 */
function readAloudChunks(): string[] {
  return Object.entries(bundleManifest(BUNDLE))
    .filter(([source]) =>
      /\/accessibility\/(read-aloud|speech)\.js$/.test(source),
    )
    .map(([, { file }]) => file);
}

/**
 * The files of the chunk `key` of `manifest` and of the chunks it imports
 * statically, directly or not: what a browser downloads to run it.
 */
function chunkFiles(manifest: Manifest, key: string): Set<string> {
  return new Set(
    [...staticImportClosure(manifest, key)].map(
      (imported) => chunk(manifest, imported).file,
    ),
  );
}

/**
 * Records the file of each chunk of the bundle `page` requests, once, in
 * the order of its first request.
 */
function recordChunks(page: Page): Set<string> {
  const downloaded = new Set<string>();
  page.on("request", (request) => {
    const file = /^\/bundle\/((?:assets\/)?[\w.-]+\.js)$/.exec(
      new URL(request.url()).pathname,
    )?.[1];
    if (file !== undefined) {
      downloaded.add(file);
    }
  });
  return downloaded;
}

/** The strings of the Indonesian locale, as the bundle `page` loads holds them. */
async function indonesianStrings(page: Page): Promise<Locale["strings"]> {
  return page.evaluate(async () => {
    const bundle = "/bundle/provatia-player.js";
    const { loadLocale } = (await import(
      bundle
    )) as typeof import("../../src/index.ts");
    return (await loadLocale(["id"])).strings;
  });
}

/**
 * Answers each item of the planets test on `page` with its correct choice,
 * and ends the test.
 */
async function answerPlanets(page: Page): Promise<void> {
  const next = page.locator('[part="next"]');
  const items = planetsItems();
  for (const [index, { prompt, correct }] of items.entries()) {
    await expect(page.getByText(prompt, { exact: true })).toBeVisible();
    await page.locator(`[data-choice-identifier="${correct}"]`).check();
    if (index < items.length - 1) {
      await next.click();
    }
  }
  await endTest(page);
  await expect(
    page.locator('provatia-item [part="body"] .qti-item-body'),
  ).toHaveCount(0);
}

/** player/composition#Embedding in a plain page */
test("the example page of the player guide runs the planets test in Indonesian, in the host's colours, with its calculator and the line reader the PNP document offers", async ({
  page,
}) => {
  const { attempt, candidateSessionToken } = await startAttemptOf(PLANETS, {
    pnpDocument: PNP_DOCUMENT,
  });
  await openHostPage(page, candidateSessionToken);
  const { navigation } = await indonesianStrings(page);
  await page.getByRole("textbox", { name: "Kalkulator" }).fill("687 + 365");
  await expect(page.locator('[slot="tool-calculator"] output')).toHaveText(
    "1.052",
  );
  await expect(
    page.getByRole("button", { name: "Penanda baris" }),
  ).toHaveAttribute("aria-pressed", "false");
  const next = page.locator('[part="next"]');
  await expect(next).toHaveText(navigation.next);
  await expect(next).toHaveCSS("background-color", "rgb(15, 92, 77)");
  await answerPlanets(page);
  expect(await attemptResult(attempt)).toMatchObject({
    test_outcomes: { SCORE: { base: { float: 3 } } },
  });
});

/** player/performance#Support not offered */
test("a candidate whose PNP document neither activates nor offers spoken completes the test without downloading the code of read-aloud", async ({
  page,
}) => {
  const chunks = readAloudChunks();
  expect(chunks).not.toEqual([]);
  const downloaded = recordChunks(page);
  const { candidateSessionToken } = await startAttemptOf(PLANETS, {
    pnpDocument: PNP_DOCUMENT,
  });
  await openHostPage(page, candidateSessionToken);
  await answerPlanets(page);
  expect([...downloaded].filter((file) => chunks.includes(file))).toEqual([]);
});

/** player/performance#Test with only choice items */
test("a candidate who completes a test of only choice items downloads the initial code, the words of the page's language, the choice interaction's, what loads after the first question, and the review, and no code of another interaction, language, or of the portable custom interaction host", async ({
  page,
}) => {
  const manifest = bundleManifest(BUNDLE);
  const choice = "../player-components/dist/interactions/choice-interaction.js";
  // Outside the manifest, as the build writes it from the chunks.
  const lateParts = readdirSync(new URL("assets/", BUNDLE)).filter((file) =>
    /^late-parts-[\w-]+\.js$/.test(file),
  );
  // The example page names Indonesian.
  const expected = new Set([
    ...chunkFiles(manifest, "src/index.ts"),
    ...chunkFiles(manifest, "../player-components/dist/locales/indonesian.js"),
    ...chunkFiles(manifest, choice),
    // What loads once the first item shows.
    ...lateParts.map((file) => `assets/${file}`),
    ...chunkFiles(
      manifest,
      "../player-components/dist/shell/later-components.js",
    ),
    ...chunkFiles(manifest, "../player-components/dist/shell/question-list.js"),
    ...chunkFiles(
      manifest,
      "../player-components/dist/locales/later-indonesian.js",
    ),
    ...chunkFiles(manifest, "../attempt-controller/dist/highlight-holding.js"),
    ...chunkFiles(manifest, "src/bars.ts"),
    // The review the end of the test shows, which loads with it.
    ...chunkFiles(
      manifest,
      "../player-components/dist/shell/review-content.js",
    ),
  ]);
  // The chunks each other interaction, and the portable custom interaction
  // host, are loaded by, which a static import of the choice interaction's
  // would also bring into the expected chunks.
  const others = Object.entries(manifest)
    .filter(
      ([source, { isDynamicEntry }]) =>
        isDynamicEntry === true &&
        source.includes("/interactions/") &&
        source !== choice,
    )
    .map(([, { file }]) => file);
  expect(others).not.toEqual([]);
  const downloaded = recordChunks(page);
  const { candidateSessionToken } = await startAttemptOf(PLANETS);
  await openHostPage(page, candidateSessionToken);
  await answerPlanets(page);
  // The review's code renders its frame once it has loaded, after the end;
  // this test's review shows nothing within it.
  await expect(page.locator('provatia-review [part="review"]')).toBeAttached();
  expect([...downloaded].toSorted()).toEqual([...expected].toSorted());
  expect([...downloaded].filter((file) => others.includes(file))).toEqual([]);
});
