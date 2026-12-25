/**
 * The device check of the start page, in Chromium with its fake
 * microphone, which the browser grants the page as a candidate allows it.
 */
import { expect, type Page } from "@playwright/test";
import {
  ENGLISH as PLAYER_ENGLISH,
  INDONESIAN as PLAYER_INDONESIAN,
} from "@provatia/player-components/locales";
import { editedPackage } from "@provatia/platform-testing/packages";
import { checkScreen, reach } from "@provatia/platform-testing/screen-check";

import { ENGLISH } from "../../src/locales/english.ts";
import { INDONESIAN } from "../../src/locales/indonesian.ts";
import {
  admitEvery,
  CANDIDATE_NAME,
  deviceCheckOf,
  enterCode,
  expectPage,
  fakeMicrophone,
  ORGANIZATION,
  publishedExamination,
  startPage,
  test,
  withdraw,
} from "./support.ts";

/** The English strings of the pages. */
const STRINGS = ENGLISH.strings;

test.use(fakeMicrophone(true));

/** The name of the player's control of the volume, in English. */
const VOLUME = PLAYER_ENGLISH.strings.media.volume;

/** A volume as its control shows it, in either language. */
const PERCENT = /^\d{1,3}\s?%$/;

/** The sounds and microphones a page took. */
interface HeldMedia {
  /** Each microphone the browser gave it. */
  readonly streams: MediaStream[];
  /** Each audio element it made. */
  readonly elements: HTMLAudioElement[];
  /** How many sounds those elements played to their end. */
  ended: number;
  /** The addresses of the sounds it holds in memory. */
  readonly sounds: Set<string>;
  /** How many contexts of the Web Audio API it made. */
  contexts: number;
}

/**
 * Keeps in the page what it takes of {@link HeldMedia}, so that a test reads
 * how it plays, and whether all was let go.
 */
async function holdMedia(page: Page): Promise<void> {
  await page.addInitScript(() => {
    const held: HeldMedia = {
      streams: [],
      elements: [],
      ended: 0,
      sounds: new Set(),
      contexts: 0,
    };
    Object.assign(globalThis, { held });
    const devices = navigator.mediaDevices;
    const ask = devices.getUserMedia.bind(devices);
    devices.getUserMedia = async (constraints) => {
      const stream = await ask(constraints);
      held.streams.push(stream);
      return stream;
    };
    globalThis.Audio = class extends Audio {
      constructor(address?: string) {
        super(address);
        held.elements.push(this);
        this.addEventListener("ended", () => {
          held.ended += 1;
        });
      }
    };
    const create = URL.createObjectURL.bind(URL);
    const revoke = URL.revokeObjectURL.bind(URL);
    URL.createObjectURL = (sound) => {
      const address = create(sound);
      held.sounds.add(address);
      return address;
    };
    URL.revokeObjectURL = (address) => {
      held.sounds.delete(address);
      revoke(address);
    };
    globalThis.AudioContext = class extends AudioContext {
      constructor(options?: AudioContextOptions) {
        super(options);
        held.contexts += 1;
      }
    };
  });
}

/** What `holdMedia` holds of `page`. */
function heldMedia(page: Page) {
  return page.evaluate(() => {
    const { held } = globalThis as unknown as { held: HeldMedia };
    return {
      microphones: held.streams.length,
      recording: held.streams
        .flatMap((stream) => stream.getTracks())
        .filter((track) => track.readyState !== "ended").length,
      ended: held.ended,
      playing: held.elements.filter((element) => !element.paused).length,
      sounds: held.sounds.size,
      contexts: held.contexts,
    };
  });
}

for (const [browserLocale, { language, strings }, player] of [
  ["en-US", ENGLISH, PLAYER_ENGLISH],
  ["id-ID", INDONESIAN, PLAYER_INDONESIAN],
] as const) {
  const words = strings.deviceCheck;
  const { volume } = player.strings.media;

  test.describe(`with a browser that prefers ${browserLocale}`, () => {
    test.use({ locale: browserLocale });

    /**
     * platform/candidate-interface#Headset and microphone checked
     * platform/candidate-interface#Check by keyboard and screen reader
     * platform/candidate-interface#Device check
     */
    test(`a candidate in ${language} plays the sound, records 5 seconds, and hears them back with the keyboard alone, each step taking the focus and each sound said, but no second of the recording, and is then shown Start`, async ({
      page,
    }) => {
      const examination = await publishedExamination("nothing", {
        deviceCheck: "sound_and_microphone",
      });
      const { step, status, timer, button } = deviceCheckOf(page);
      const start = page.getByRole("button", { name: strings.start.start });
      const check = () =>
        checkScreen(page, strings, [
          CANDIDATE_NAME,
          examination.reference,
          examination.title,
          ORGANIZATION,
          volume,
          PERCENT,
        ]);
      const press = async (name: string) => {
        await reach(page, button(name));
        await page.keyboard.press("Enter");
      };
      await startPage(page, examination, strings);
      await expect(step).toHaveText(words.listen);
      await expect(start).toHaveCount(0);
      await check();

      await press(words.play);
      await expect(status).toHaveText(words.soundPlaying);
      await expect(status).toHaveText(words.soundEnded);
      await expect(
        page.getByRole("group", { name: words.soundQuestion }),
      ).toBeVisible();
      const range = page.getByRole("slider", { name: volume });
      await reach(page, range);
      await page.keyboard.press("ArrowLeft");
      await expect(range).toHaveAttribute("aria-valuetext", /^90\s?%$/);
      await check();
      await press(words.heard);
      await expect(step).toHaveText(words.speak(5));
      await expect(step).toBeFocused();
      await press(words.record);
      await expect(status).toHaveText(words.recording);
      await expect(timer).toHaveText(words.secondsLeft(5));
      await expect(timer).toHaveText(words.secondsLeft(4));
      // A status that counted would speak into the recording.
      await expect(status).toHaveText(words.recording);
      // The 5 seconds recorded.
      await expect(status).toHaveText(words.playingBack, { timeout: 10_000 });
      // The 5 seconds recorded, then as long played back.
      await expect(status).toHaveText(words.playedBack, { timeout: 15_000 });
      await check();
      await press(words.heard);
      await expect(step).toHaveText(words.passed.sound_and_microphone);
      await expect(step).toBeFocused();
      await check();
      await reach(page, start);
      await page.keyboard.press("Enter");
      await expectPage(page, strings.attempt.title);
    });
  });
}

/**
 * platform/candidate-interface#Recording kept in the browser
 * platform/candidate-interface#Phone set to silent
 */
test("the sample and the recording are played by an audio element, the recording is sent in no request, and the microphone, both sounds, and the check are let go", async ({
  page,
}) => {
  await holdMedia(page);
  const words = STRINGS.deviceCheck;
  const examination = await publishedExamination("nothing", {
    deviceCheck: "sound_and_microphone",
  });
  const { status, button, start } = deviceCheckOf(page);
  await startPage(page, examination);
  await button(words.play).click();
  await expect(status).toHaveText(words.soundEnded);
  await button(words.heard).click();
  const sent: string[] = [];
  page.on("request", (request) => {
    if (request.method() !== "GET") {
      sent.push(`${request.method()} ${request.url()}`);
    }
  });

  await button(words.record).click();
  await expect(status).toHaveText(words.playingBack, { timeout: 10_000 });
  const taken = { microphones: 1, recording: 0, contexts: 0 };
  expect(await heldMedia(page)).toEqual({
    ...taken,
    ended: 1,
    playing: 1,
    sounds: 1,
  });
  // The 5 seconds recorded, as long played back.
  await expect(status).toHaveText(words.playedBack, { timeout: 10_000 });
  await button(words.heard).click();
  await expect(start).toBeVisible();

  expect(sent).toEqual([]);
  expect(await heldMedia(page)).toEqual({
    ...taken,
    ended: 2,
    playing: 0,
    sounds: 0,
  });
  await start.click();
  await expectPage(page, STRINGS.attempt.title);
  await expect(page.locator("provatia-device-check")).toHaveCount(0);
});

/** platform/candidate-interface#Answer pressed twice */
test("a candidate who presses twice that they heard the sound has not started", async ({
  page,
}) => {
  const words = STRINGS.deviceCheck;
  const examination = await publishedExamination("nothing", {
    deviceCheck: "sound",
  });
  const { step, status, button, start } = deviceCheckOf(page);
  await startPage(page, examination);
  await button(words.play).click();
  await expect(status).toHaveText(words.soundEnded);

  const sent: string[] = [];
  page.on("request", (request) => {
    sent.push(`${request.method()} ${new URL(request.url()).pathname}`);
  });
  await button(words.heard).click();
  await expect(step).toHaveText(words.passed.sound);
  // Where the page scrolled so that Start stands where the answer stood.
  await start.dispatchEvent("click", { detail: 2 });

  expect(sent).not.toContain("POST /v1/entry/attempts");
  await start.click();
  await expectPage(page, STRINGS.attempt.title);
});

/** platform/candidate-interface#Sound not heard */
test("a candidate who did not hear the sound is told to tell the invigilator, and is shown Start once they go on without the check", async ({
  page,
}) => {
  const words = STRINGS.deviceCheck;
  const examination = await publishedExamination("nothing", {
    deviceCheck: "sound_and_microphone",
  });
  const { step, status, button, start } = deviceCheckOf(page);
  await startPage(page, examination);
  await button(words.play).click();
  await expect(status).toHaveText(words.soundEnded);

  await button(words.notHeard).click();

  await expect(step).toHaveText(`${words.soundNotHeard} ${words.tell}`);
  await expect(step).toBeFocused();
  await expect(button(words.again)).toBeVisible();
  await expect(start).toHaveCount(0);
  await checkScreen(page, STRINGS, [
    CANDIDATE_NAME,
    examination.reference,
    examination.title,
    ORGANIZATION,
  ]);
  await button(words.goOn).click();
  await expect(step).toHaveText(words.skipped);
  await start.click();
  await expectPage(page, STRINGS.attempt.title);
});

/** platform/candidate-interface#Computer without a sound output */
test("a candidate whose browser plays no sound to its end is asked whether they heard it all the same, and may go on without the check", async ({
  page,
}) => {
  await page.addInitScript(() => {
    globalThis.Audio = class extends Audio {
      override play(): Promise<void> {
        return new Promise(() => undefined);
      }
    };
  });
  const words = STRINGS.deviceCheck;
  const examination = await publishedExamination("nothing", {
    deviceCheck: "sound",
  });
  const { status, button, start } = deviceCheckOf(page);
  await startPage(page, examination);
  await button(words.play).click();
  await expect(status).toHaveText(words.soundEnded);
  await button(words.notHeard).click();
  await button(words.goOn).click();
  await expect(start).toBeVisible();
});

/** platform/candidate-interface#Phone that sets the volume by its buttons alone */
test("a candidate whose browser lets no page set the volume is offered no control of it", async ({
  page,
}) => {
  // What WebKit answers on an iPhone.
  await page.addInitScript(() => {
    Object.assign(CSS, {
      supports: (condition: string) => condition === "selector(:volume-locked)",
    });
    globalThis.Audio = class extends Audio {
      constructor(address?: string) {
        super(address);
        Object.assign(this, {
          matches: (selector: string) => selector === ":volume-locked",
        });
      }
    };
  });
  const words = STRINGS.deviceCheck;
  const examination = await publishedExamination("nothing", {
    deviceCheck: "sound",
  });
  const { status, button } = deviceCheckOf(page);
  await startPage(page, examination);
  await button(words.play).click();
  await expect(status).toHaveText(words.soundEnded);
  await expect(page.getByRole("slider", { name: VOLUME })).toHaveCount(0);
  await expect(page.locator("provatia-volume-control")).toBeHidden();
});

/** platform/candidate-interface#Volume set in the check */
test("a candidate who sets the volume to 50% in the check hears the first recording of the test at 50%", async ({
  page,
}) => {
  const words = STRINGS.deviceCheck;
  const examination = await publishedExamination("nothing", {
    archive: editedPackage("operations", [
      // The first item, instead of a report to write.
      { path: "test.xml", from: "items/report.xml", to: "items/tone.xml" },
    ]),
    test: "operations-mars",
    deviceCheck: "sound",
  });
  const { status, button, start } = deviceCheckOf(page);
  const range = page.getByRole("slider", { name: VOLUME });
  await startPage(page, examination);
  await range.focus();
  await page.keyboard.press("End");
  for (let presses = 0; presses < 5; presses += 1) {
    await page.keyboard.press("ArrowDown");
  }
  await expect(range).toHaveAttribute("aria-valuetext", "50%");
  await button(words.play).click();
  await expect(status).toHaveText(words.soundEnded);
  await button(words.heard).click();
  await start.click();

  await page
    .getByRole("button", {
      name: PLAYER_ENGLISH.strings.media.play,
      exact: true,
    })
    .click();
  const recording = page.locator("provatia-media-interaction audio");
  await expect(recording).toHaveJSProperty("ended", true);
  await expect(recording).toHaveJSProperty("volume", 0.5);
  await expect(range).toHaveAttribute("aria-valuetext", "50%");
});

/** platform/candidate-interface#Next candidate in the same tab */
test("a candidate who follows one who set the volume to 0% in the same tab hears the check at 100%", async ({
  page,
}) => {
  const first = await publishedExamination("nothing", { deviceCheck: "sound" });
  const next = await publishedExamination("nothing", { deviceCheck: "sound" });
  const range = page.getByRole("slider", { name: VOLUME });
  await startPage(page, first);
  await range.focus();
  await page.keyboard.press("Home");
  await expect(range).toHaveAttribute("aria-valuetext", "0%");
  await withdraw(first);
  await page
    .getByRole("button", { name: STRINGS.toEntry, exact: true })
    .click();

  await page.getByLabel(STRINGS.entry.accessCode).fill(next.accessCode);
  await expectPage(page, STRINGS.waiting.heading(CANDIDATE_NAME));
  await admitEvery(next);

  await expect(range).toHaveAttribute("aria-valuetext", "100%");
});

/** platform/candidate-interface#Sound not heard without an invigilator */
test("a candidate admitted by their code who did not hear the sound is told to tell whoever gave the code, checks again, and starts once they hear it, asked for no microphone", async ({
  page,
}) => {
  await holdMedia(page);
  const words = STRINGS.deviceCheck;
  const examination = await publishedExamination("nothing", {
    admittedBy: "automatic",
    deviceCheck: "sound",
  });
  const { step, status, button, start } = deviceCheckOf(page);
  await enterCode(page, examination.accessCode);
  await expectPage(page, STRINGS.start.heading(CANDIDATE_NAME));
  await button(words.play).click();
  await expect(status).toHaveText(words.soundEnded);

  await button(words.notHeard).click();

  await expect(step).toHaveText(
    `${words.soundNotHeard} ${words.automatic.tell}`,
  );
  await button(words.again).click();
  await expect(step).toHaveText(words.listen);
  await expect(start).toHaveCount(0);
  await button(words.play).click();
  await expect(status).toHaveText(words.soundEnded);
  await button(words.heard).click();
  await expect(step).toHaveText(words.passed.sound);
  await start.click();
  await expectPage(page, STRINGS.attempt.title);
  expect((await heldMedia(page)).microphones).toBe(0);
});
