import { once } from "node:events";
import { createServer } from "node:http";

import {
  type Browser,
  type CDPSession,
  expect,
  type Page,
  test,
} from "@playwright/test";
import { openHostPage } from "@provatia/browser-testing/host-page";
import { listeningPort } from "@provatia/browser-testing/ports";
import {
  benchmarkIndex,
  calibrate,
  type Calibration,
} from "@provatia/browser-testing/reference-device";
import { MOONS } from "@provatia/kernel-testing/management";

import {
  startPackageAttempt,
  startPlanetsAttempt,
} from "../started-attempts.ts";
import { promptVisibleAt, watchPrompt } from "./prompt-visible.ts";

/** How many times the frame's answer to the validity check is timed. */
const VALIDITY_CHECKS = 20;

/** The size of the file the download scenario times, in bytes. */
const DOWNLOAD_BYTES = 200_000;

/** The calibration of the worker's machine, once measured. */
let machineCalibration: Promise<Calibration> | undefined;

/**
 * The calibration of the machine `browser` runs on, measured on a page of
 * its own throttled at each rate the search tries.
 */
async function calibrateMachine(browser: Browser): Promise<Calibration> {
  const page = await browser.newPage();
  try {
    const session = await page.context().newCDPSession(page);
    return await calibrate(async (rate) => {
      await session.send("Emulation.setCPUThrottlingRate", { rate });
      return page.evaluate(benchmarkIndex);
    });
  } finally {
    await page.close();
  }
}

/**
 * Emulates on `page` the reference device's network: 1.6 Mbit/s down,
 * 750 kbit/s up, and 150 ms added to each round trip.
 */
async function throttleNetwork(page: Page): Promise<CDPSession> {
  const session = await page.context().newCDPSession(page);
  await session.send("Network.enable");
  await session.send("Network.emulateNetworkConditions", {
    offline: false,
    latency: 150,
    downloadThroughput: 1_600_000 / 8,
    uploadThroughput: 750_000 / 8,
  });
  return session;
}

/**
 * Emulates on `page` the reference device of `specs/player/performance`:
 * its network, and the processor slowed at the calibration of the machine,
 * measured at the worker's first budget and printed. On a machine that
 * cannot be calibrated, skips the running test, which measures a budget,
 * and prints why. code.spec.ts checks the code budget before the first
 * item, and scripts/check-bundle-size.ts that of each part.
 */
async function emulateReferenceDevice(page: Page): Promise<void> {
  const browser = page.context().browser();
  if (browser === null) {
    throw new Error("the page has no browser to measure the machine with");
  }
  machineCalibration ??= calibrateMachine(browser).then((calibration) => {
    console.log(
      "report" in calibration
        ? calibration.report
        : `Lighthouse BenchmarkIndex of the machine: ${String(calibration.machineIndex)}; at the rate ${String(calibration.rate)}: ${String(calibration.rateIndex)}; processor slowed at the rate ${String(calibration.slowdown)}`,
    );
    return calibration;
  });
  const calibration = await machineCalibration;
  if ("report" in calibration) {
    test.skip(true, calibration.report);
    return;
  }
  const session = await throttleNetwork(page);
  await session.send("Emulation.setCPUThrottlingRate", {
    rate: calibration.slowdown,
  });
}

/**
 * Opens the player for a new attempt on the reference device, or skips the
 * test on a machine slower than the device.
 */
async function openPlayer(page: Page, name: string): Promise<void> {
  await emulateReferenceDevice(page);
  const { candidateSessionToken } = await startPlanetsAttempt(`budget-${name}`);
  await openHostPage(page, candidateSessionToken);
}

/** player/performance#Download on the reference device */
test("a file of 200,000 bytes takes at least 1.15 seconds to download on the reference device", async ({
  page,
}) => {
  const server = createServer((request, response) => {
    if (request.url === "/file") {
      response
        .writeHead(200, { "Content-Type": "application/octet-stream" })
        .end(Buffer.alloc(DOWNLOAD_BYTES));
    } else {
      response
        .writeHead(200, { "Content-Type": "text/html; charset=utf-8" })
        .end("<!doctype html><title>Download</title>");
    }
  }).listen(0, "127.0.0.1");
  await once(server, "listening");
  try {
    await page.goto(`http://127.0.0.1:${String(listeningPort(server))}/`);
    await throttleNetwork(page);
    const { bytes, duration } = await page.evaluate(async () => {
      const started = performance.now();
      const response = await fetch("/file", { cache: "no-store" });
      const body = await response.arrayBuffer();
      return { bytes: body.byteLength, duration: performance.now() - started };
    });
    console.log(
      `${String(bytes)} bytes downloaded in ${duration.toFixed(0)} ms`,
    );
    expect(bytes).toBe(DOWNLOAD_BYTES);
    expect(duration).toBeGreaterThanOrEqual(1150);
  } finally {
    server.closeAllConnections();
    server.close();
  }
});

/** player/performance#First item on the reference device */
test("the first item is visible within 2.5 seconds on the reference device", async ({
  page,
}) => {
  await page.addInitScript(watchPrompt);
  await openPlayer(page, "first-item");
  await expect(page.locator('[part="prompt"]')).toBeVisible({
    timeout: 10_000,
  });
  const visibleAt = await promptVisibleAt(page);
  console.log(`first item visible after ${visibleAt.toFixed(0)} ms`);
  expect(visibleAt).toBeLessThanOrEqual(2500);
});

/** player/performance#Responding to input */
test("selecting a choice is followed by the next paint within 200 ms on the reference device", async ({
  page,
}) => {
  await openPlayer(page, "input");
  const choice = page.locator('[data-choice-identifier="ChoiceB"]');
  await expect(choice).toBeVisible({ timeout: 10_000 });
  await page.evaluate(() => {
    const durations: number[] = [];
    window.interactionDurations = durations;
    const observer = new PerformanceObserver((list) => {
      for (const entry of list.getEntries()) {
        if ((entry as PerformanceEventTiming).interactionId > 0) {
          durations.push(entry.duration);
        }
      }
    });
    // Event Timing's threshold, which TypeScript's DOM library lacks: without
    // it, only interactions longer than 104 ms are reported.
    interface EventTimingInit extends PerformanceObserverInit {
      durationThreshold: number;
    }
    const init: EventTimingInit = {
      type: "event",
      buffered: true,
      durationThreshold: 16,
    };
    observer.observe(init);
  });
  await choice.click();
  await expect
    .poll(() => page.evaluate(() => window.interactionDurations.length))
    .toBeGreaterThan(0);
  const interactionToNextPaint = await page.evaluate(() =>
    Math.max(...window.interactionDurations),
  );
  console.log(
    `interaction to next paint: ${interactionToNextPaint.toFixed(0)} ms`,
  );
  expect(interactionToNextPaint).toBeLessThanOrEqual(200);
});

/**
 * The answer a portable custom interaction's frame gives the validity
 * check, which the component waits for for 1 second before it takes the
 * response as invalid (`specs/player/portable-custom-interactions`
 * "Unanswered validity check"): timed on the reference device, so that
 * `performance/baseline.md` records how far within that second it comes.
 */
test("the frame of a portable custom interaction answers the validity check well within 1 second on the reference device", async ({
  page,
}) => {
  const { candidateSessionToken } = await startPackageAttempt(
    MOONS,
    "validity",
  );
  await emulateReferenceDevice(page);
  await openHostPage(page, candidateSessionToken);
  // The field stays empty, which the interaction calls invalid: an answer
  // of the frame's, where an interaction still to be constructed would be
  // taken as valid without one.
  await expect(
    page.frameLocator("iframe").getByLabel("Number of moons"),
  ).toBeVisible({ timeout: 10_000 });
  const durations = await page.evaluate(async (checks) => {
    const item = document
      .querySelector("provatia-player")
      ?.shadowRoot?.querySelector("provatia-item");
    if (item === null || item === undefined) {
      throw new Error("the player shows no item");
    }
    const measured: number[] = [];
    for (let check = 0; check < checks; check += 1) {
      const started = performance.now();
      if (await item.reportValidity()) {
        throw new Error("the interaction calls its empty field valid");
      }
      measured.push(performance.now() - started);
    }
    return measured;
  }, VALIDITY_CHECKS);
  const sorted = durations.toSorted((first, second) => first - second);
  const median = sorted[Math.floor(sorted.length / 2)] ?? Infinity;
  const slowest = sorted.at(-1) ?? Infinity;
  console.log(
    `validity answered in a median of ${median.toFixed(1)} ms, the slowest in ${slowest.toFixed(1)} ms, of ${String(durations.length)}`,
  );
  expect(slowest).toBeLessThan(1000);
});

declare global {
  interface Window {
    /** The durations of the interactions the page observed, in ms. */
    interactionDurations: number[];
  }
}
