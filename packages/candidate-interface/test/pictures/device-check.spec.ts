/**
 * The device check of the start page, in Chromium with its fake
 * microphone, which the browser grants the page as a candidate allows it.
 */
import { expect, type Page, test } from "@playwright/test";
import { fakeMicrophone } from "@provatia/browser-testing/microphone";
import type { CandidateEntry } from "@provatia/platform-client";
import { checkScreen, reach } from "@provatia/platform-testing/screen-check";
import { refusal } from "@provatia/platform-testing/stand-in";
import { ENGLISH as PLAYER_ENGLISH } from "@provatia/player-components/locales";

import { ENGLISH } from "../../src/locales/english.ts";
import { expectPage } from "../page.ts";
import { admitted, answerWith, OPEN_ATTEMPT, REFUSED } from "./stand-in.ts";
import { CODE, DATA, WITH_CODE, WORDS } from "./states.ts";

test.use({ launchOptions: fakeMicrophone(true) });

/** The words of the check. */
const CHECK = ENGLISH.deviceCheck;

/**
 * The start page of an entry `more` differs in, on `page`: its device check,
 * and Start.
 */
async function startPage(page: Page, more: Partial<CandidateEntry>) {
  await answerWith(page, { ...admitted(more), ...OPEN_ATTEMPT });
  await page.goto(WITH_CODE);
  const check = page.locator("provatia-device-check");
  const button = (name: string) =>
    page.getByRole("button", { name, exact: true });
  return {
    step: check.locator("#step"),
    status: check.getByRole("status"),
    timer: check.getByRole("timer"),
    button,
    start: button(ENGLISH.start.start),
    volume: page.getByRole("slider", {
      name: PLAYER_ENGLISH.strings.media.volume,
    }),
  };
}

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

/**
 * platform/candidate-interface#Headset and microphone checked
 * platform/candidate-interface#Check by keyboard and screen reader
 * platform/candidate-interface#Device check
 */
test("a candidate plays the sound, records 5 seconds, and hears them back with the keyboard alone, each step taking the focus and the end of each sound said, but nothing over a sound or the recording, and is then shown Start", async ({
  page,
}) => {
  const { step, status, timer, button, start, volume } = await startPage(page, {
    device_check: "sound_and_microphone",
  });
  const press = async (name: string) => {
    await reach(page, button(name));
    await page.keyboard.press("Enter");
  };
  await expect(step).toHaveText(CHECK.listen);
  await expect(start).toHaveCount(0);

  await press(CHECK.play);
  await expect(status).toHaveText(CHECK.soundPlaying);
  await expect(status).toHaveAttribute("aria-live", "off");
  await expect(status).toHaveText(CHECK.soundEnded);
  await expect(status).not.toHaveAttribute("aria-live");
  await expect(
    page.getByRole("group", { name: CHECK.soundQuestion }),
  ).toBeVisible();
  await reach(page, volume);
  await page.keyboard.press("ArrowLeft");
  await expect(volume).toHaveAttribute("aria-valuetext", "90%");
  await press(CHECK.heard);
  await expect(step).toHaveText(CHECK.speak(5));
  await expect(step).toBeFocused();
  await press(CHECK.record);
  await expect(status).toHaveText(CHECK.recording);
  await expect(timer).toHaveText(CHECK.secondsLeft(5));
  await expect(timer).toHaveText(CHECK.secondsLeft(4));
  // A screen reader would speak into the recording.
  await expect(status).toHaveText(CHECK.recording);
  await expect(status).toHaveAttribute("aria-live", "off");
  // The 5 seconds recorded, then as long played back.
  await expect(status).toHaveText(CHECK.playingBack);
  await expect(status).toHaveAttribute("aria-live", "off");
  await expect(status).toHaveText(CHECK.playedBack);
  await expect(status).not.toHaveAttribute("aria-live");
  await checkScreen(
    page,
    { ...WORDS.en, player: PLAYER_ENGLISH.strings },
    DATA,
  );
  await press(CHECK.heard);
  await expect(step).toHaveText(CHECK.passed.sound_and_microphone);
  await expect(step).toBeFocused();
  await press(ENGLISH.start.start);
  await expectPage(page, ENGLISH.attempt.title);
});

/**
 * platform/candidate-interface#Recording kept in the browser
 * platform/candidate-interface#Phone set to silent
 */
test("the sample and the recording are played by an audio element, the recording is sent in no request, and the microphone, both sounds, and the check are let go", async ({
  page,
}) => {
  await holdMedia(page);
  const { status, button, start } = await startPage(page, {
    device_check: "sound_and_microphone",
  });
  await button(CHECK.play).click();
  await expect(status).toHaveText(CHECK.soundEnded);
  await button(CHECK.heard).click();
  const sent: string[] = [];
  page.on("request", (request) => {
    if (request.method() !== "GET") {
      sent.push(`${request.method()} ${request.url()}`);
    }
  });

  await button(CHECK.record).click();
  await expect(status).toHaveText(CHECK.playingBack, { timeout: 10_000 });
  const taken = { microphones: 1, recording: 0, contexts: 0 };
  expect(await heldMedia(page)).toEqual({
    ...taken,
    // The sample, and the tone before the recording.
    ended: 2,
    playing: 1,
    sounds: 1,
  });
  // The 5 seconds recorded, as long played back.
  await expect(status).toHaveText(CHECK.playedBack, { timeout: 10_000 });
  await button(CHECK.heard).click();
  await expect(start).toBeVisible();

  expect(sent).toEqual([]);
  expect(await heldMedia(page)).toEqual({
    ...taken,
    ended: 3,
    playing: 0,
    sounds: 0,
  });
  await start.click();
  await expectPage(page, ENGLISH.attempt.title);
  await expect(page.locator("provatia-device-check")).toHaveCount(0);
});

/** platform/candidate-interface#Answer pressed twice */
test("a candidate who presses twice that they heard the sound has not started", async ({
  page,
}) => {
  const { step, status, button, start } = await startPage(page, {
    device_check: "sound",
  });
  await button(CHECK.play).click();
  await expect(status).toHaveText(CHECK.soundEnded);

  const sent: string[] = [];
  page.on("request", (request) => {
    sent.push(`${request.method()} ${new URL(request.url()).pathname}`);
  });
  await button(CHECK.heard).click();
  await expect(step).toHaveText(CHECK.passed.sound);
  // Where the page scrolled so that Start stands where the answer stood.
  await start.dispatchEvent("click", { detail: 2 });

  expect(sent).not.toContain("POST /v1/entry/attempts");
  await start.click();
  await expectPage(page, ENGLISH.attempt.title);
});

/** platform/candidate-interface#Sound not heard */
test("a candidate who did not hear the sound is told to tell the invigilator, and is shown Start once they go on without the check", async ({
  page,
}) => {
  const { step, status, button, start } = await startPage(page, {
    device_check: "sound_and_microphone",
  });
  await button(CHECK.play).click();
  await expect(status).toHaveText(CHECK.soundEnded);

  await button(CHECK.notHeard).click();

  await expect(step).toHaveText(`${CHECK.soundNotHeard} ${CHECK.tell}`);
  await expect(step).toBeFocused();
  await expect(button(CHECK.again)).toBeVisible();
  await expect(start).toHaveCount(0);
  await button(CHECK.goOn).click();
  await expect(step).toHaveText(CHECK.skipped);
  await start.click();
  await expectPage(page, ENGLISH.attempt.title);
});

/**
 * platform/candidate-interface#Computer without a sound output
 * platform/candidate-interface#Microphone gone as the recording starts
 */
test("a candidate whose browser plays no sound to its end, and starts no recording, is asked whether they heard the one, told that the other was not heard, and may go on without the check", async ({
  page,
}) => {
  await page.addInitScript(() => {
    globalThis.Audio = class extends Audio {
      override play(): Promise<void> {
        return new Promise(() => undefined);
      }
    };
    MediaRecorder.prototype.start = () => {
      throw new DOMException("There was an error.", "NotSupportedError");
    };
  });
  const { step, status, button, start } = await startPage(page, {
    device_check: "sound_and_microphone",
  });
  await button(CHECK.play).click();
  await expect(status).toHaveText(CHECK.soundEnded);
  await button(CHECK.heard).click();
  await button(CHECK.record).click();
  await expect(step).toHaveText(`${CHECK.voiceNotHeard} ${CHECK.tell}`);
  await button(CHECK.goOn).click();
  await expect(start).toBeVisible();
});

/** platform/candidate-interface#Next candidate in the same tab */
test("a candidate who follows one who set the volume to 0% in the same tab hears the check at 100%", async ({
  page,
}) => {
  const { volume, status, button, start } = await startPage(page, {
    device_check: "sound",
  });
  await volume.focus();
  await page.keyboard.press("Home");
  await expect(volume).toHaveAttribute("aria-valuetext", "0%");
  await answerWith(page, {
    "POST /v1/entry/attempts": refusal(401, "unauthenticated"),
    "GET /v1/entry": REFUSED,
  });
  await button(CHECK.play).click();
  await expect(status).toHaveText(CHECK.soundEnded);
  await button(CHECK.heard).click();
  await start.click();
  await button(ENGLISH.toEntry).click();

  await answerWith(page, admitted({ device_check: "sound" }));
  await page.getByLabel(ENGLISH.entry.accessCode).fill(CODE);
  await expect(volume).toHaveAttribute("aria-valuetext", "100%");
});

/** platform/candidate-interface#Sound not heard without an invigilator */
test("a candidate admitted by their code who did not hear the sound is told to tell whoever gave the code, checks again, and starts once they hear it, asked for no microphone", async ({
  page,
}) => {
  await holdMedia(page);
  const { step, status, button, start } = await startPage(page, {
    admitted_by: "automatic",
    device_check: "sound",
  });
  await button(CHECK.play).click();
  await expect(status).toHaveText(CHECK.soundEnded);

  await button(CHECK.notHeard).click();

  await expect(step).toHaveText(
    `${CHECK.soundNotHeard} ${CHECK.automatic.tell}`,
  );
  await button(CHECK.again).click();
  await expect(step).toHaveText(CHECK.listen);
  await expect(start).toHaveCount(0);
  await button(CHECK.play).click();
  await expect(status).toHaveText(CHECK.soundEnded);
  await button(CHECK.heard).click();
  await expect(step).toHaveText(CHECK.passed.sound);
  await start.click();
  await expectPage(page, ENGLISH.attempt.title);
  expect((await heldMedia(page)).microphones).toBe(0);
});
