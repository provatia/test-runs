/** The recording module for other players, with a tone for the microphone. */
import { nextEvent } from "@provatia/browser-testing/events";
import { afterEach, expect, test, vi } from "vitest";
import { userEvent } from "vitest/browser";

import {
  type FileResponse,
  placeModule,
  said,
  startOf,
} from "../../placed-module.ts";

/** The longest a phase of these tests takes, and more, in milliseconds. */
const PHASE_MILLISECONDS = 8000;

/** A test of what needs a recorder, which Playwright's WebKit has on a Mac alone. */
const testRecorder = test.skipIf(!("MediaRecorder" in window));

afterEach(() => {
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
});

/**
 * A microphone that hears a tone, given each time the page asks, once
 * `allowed`, in the place of the device's: of one channel, as Chromium gives a
 * voice. On a busy machine the sound of Chromium stood still for its first two
 * seconds, and nothing was heard: it is given once the tone sounds.
 */
function standInMicrophone(allowed: Promise<unknown> = Promise.resolve()): {
  readonly given: MediaStreamTrack[];
} {
  const given: MediaStreamTrack[] = [];
  vi.spyOn(navigator.mediaDevices, "getUserMedia").mockImplementation(
    async () => {
      await allowed;
      const context = new AudioContext();
      const tone = context.createOscillator();
      const heard = context.createMediaStreamDestination();
      heard.channelCount = 1;
      tone.connect(heard);
      tone.start();
      await vi.waitUntil(() => context.currentTime > 0.1, PHASE_MILLISECONDS);
      given.push(...heard.stream.getTracks());
      return heard.stream;
    },
  );
  return { given };
}

/** Each recorder that the module makes, with the options it gives. */
function recordersMade() {
  const made: {
    recorder: MediaRecorder;
    options: MediaRecorderOptions | undefined;
  }[] = [];
  vi.stubGlobal(
    "MediaRecorder",
    class extends MediaRecorder {
      constructor(stream: MediaStream, options?: MediaRecorderOptions) {
        super(stream, options);
        made.push({ recorder: this, options });
      }
    },
  );
  return made;
}

/** Starts the module in `dom`, and waits until it has recorded for 2 of its 40 seconds. */
async function recordTwoSeconds(dom: HTMLElement): Promise<void> {
  await userEvent.click(startOf(dom) ?? dom);
  await expect
    .poll(() => dom.querySelector('[role="timer"]')?.textContent, {
      timeout: PHASE_MILLISECONDS,
    })
    .toBe("38 s");
  expect(said(dom)).toMatch(/^Recording/);
}

/** Waits until the browser is ready to play `response` to its end. */
async function untilPlayed(response: FileResponse | undefined): Promise<void> {
  const { data = "", mime = "" } = response?.base.file ?? {};
  const audio = new Audio(`data:${mime};base64,${data}`);
  await expect
    .poll(() => audio.readyState, { timeout: PHASE_MILLISECONDS })
    .toBe(HTMLMediaElement.HAVE_ENOUGH_DATA);
}

/** platform/questions#Spoken question answered in another player */
testRecorder(
  "started by the keyboard, the module counts down the preparation, records for the response time, and gives the recording as a file, which it restores",
  async () => {
    const microphone = standInMicrophone();
    const recorders = recordersMade();
    const { dom, interaction, module, reported } = placeModule();
    expect([module.typeIdentifier, interaction.typeIdentifier]).toEqual([
      "urn:provatia:interaction:recording",
      "urn:provatia:interaction:recording",
    ]);
    expect(said(dom)).toMatch(/Press Start/);
    expect(
      dom.querySelector('[role="status"] [lang="id"]')?.textContent,
    ).toMatch(/Tekan Mulai/);
    expect(interaction.getResponse()).toBeUndefined();
    startOf(dom)?.focus();
    await userEvent.keyboard("{Enter}");
    await expect.poll(() => said(dom)).toMatch(/^Prepare your answer/);
    expect(document.activeElement).toBe(dom.querySelector('[role="status"]'));
    expect(dom.querySelector('[role="timer"]')?.textContent).toBe("1 s");
    await expect
      .poll(() => said(dom), { timeout: PHASE_MILLISECONDS })
      .toMatch(/^Recording/);
    await expect
      .poll(() => said(dom), { timeout: PHASE_MILLISECONDS })
      .toBe("Your answer is recorded.");
    const response = interaction.getResponse();
    const { mime, name } = response?.base.file ?? {};
    expect(mime).toMatch(/^audio\/[a-z0-9]+$/);
    expect(name).toBe(`recording.${mime?.split("/")[1] ?? ""}`);
    await untilPlayed(response);
    expect(recorders.map(({ options }) => options?.audioBitsPerSecond)).toEqual(
      [32_000],
    );
    expect(
      reported.map(({ cancelable, detail }) => ({ cancelable, detail })),
    ).toEqual([
      {
        cancelable: true,
        detail: {
          interaction,
          responseIdentifier: "RESPONSE",
          value: response,
        },
      },
    ]);
    expect(startOf(dom)).toBeUndefined();
    expect(microphone.given.map((track) => track.readyState)).toEqual([
      "ended",
    ]);

    const again = placeModule({}, interaction.getState());
    expect(said(again.dom)).toBe("Your answer is recorded.");
    expect(startOf(again.dom)).toBeUndefined();
    expect(again.interaction.getResponse()).toEqual(response);
    expect(microphone.given).toHaveLength(1);
  },
);

/** An answer as a player keeps it that drops the name of a file. */
const KEPT = { base: { file: { data: "AAAA", mime: "audio/mp4" } } };

/** platform/questions#Answer kept without a state by another player */
test.for([
  { how: "as the value", boundTo: KEPT },
  { how: "under its identifier", boundTo: { RESPONSE: KEPT } },
])(
  "an answer that the player gives $how, without a state, is shown as recorded and given back, in review too",
  ({ boundTo }) => {
    for (const status of ["interacting", "review"]) {
      const { dom, interaction } = placeModule({ boundTo, status });
      expect(said(dom)).toBe("Your answer is recorded.");
      expect(startOf(dom)).toBeUndefined();
      expect(interaction.getResponse()).toEqual(KEPT);
      expect(JSON.parse(interaction.getState())).toEqual(KEPT);
    }
  },
);

test.for([
  null,
  { base: null },
  { RESPONSE: { base: null } },
  { RESPONSE: { base: { file: null } } },
])("a response without a value, %j, is no answer", (boundTo) => {
  const { dom, interaction } = placeModule({ boundTo, status: "review" });
  expect(said(dom)).toBe("No answer was recorded.");
  expect(interaction.getResponse()).toBeUndefined();
});

/** platform/questions#Microphone refused in another player */
testRecorder(
  "refused the microphone, the module says what to do and offers to start again",
  async () => {
    vi.spyOn(navigator.mediaDevices, "getUserMedia").mockRejectedValue(
      new DOMException("refused", "NotAllowedError"),
    );
    const { dom, interaction, reported } = placeModule();
    await userEvent.click(startOf(dom) ?? dom);
    await expect
      .poll(() => said(dom))
      .toMatch(/^Nothing was recorded\. Allow the microphone/);
    expect(startOf(dom)).toBeDefined();
    expect(interaction.getResponse()).toBeUndefined();
    expect(reported).toEqual([]);
  },
);

/** platform/questions#Microphone refused in another player */
testRecorder(
  "the microphone unplugged in the 40 seconds to prepare, the module says at once that nothing was recorded, and offers to start again",
  async () => {
    const microphone = standInMicrophone();
    const { dom } = placeModule({
      properties: { preparationSeconds: "40", responseSeconds: "1" },
    });
    await userEvent.click(startOf(dom) ?? dom);
    await expect.poll(() => said(dom)).toMatch(/^Prepare/);
    // Its track ends, as that of a microphone unplugged.
    microphone.given[0]?.stop();
    await expect.poll(() => said(dom)).toMatch(/^Nothing was recorded/);
    expect(startOf(dom)).toBeDefined();
  },
);

/** platform/questions#Microphone gone while another player records */
testRecorder(
  "the microphone unplugged while it records, the module gives what it recorded until then",
  async () => {
    const microphone = standInMicrophone();
    const { dom, interaction, reported } = placeModule({
      properties: { preparationSeconds: "0", responseSeconds: "40" },
    });
    await recordTwoSeconds(dom);
    microphone.given[0]?.stop();
    await expect.poll(() => said(dom)).toBe("Your answer is recorded.");
    await untilPlayed(interaction.getResponse());
    expect(reported).toHaveLength(1);
  },
);

/** platform/questions#Microphone refused in another player */
test("a recorder that ends at once and heard nothing gives no answer, and the module says so at once", async () => {
  standInMicrophone();
  vi.stubGlobal(
    "MediaRecorder",
    class {
      readonly state = "inactive";
      ondataavailable?: (event: { data: Blob }) => void;
      onstop?: () => void;
      static isTypeSupported = () => true;
      start() {
        this.ondataavailable?.({ data: new Blob([]) });
        this.onstop?.();
      }
    },
  );
  const { dom, interaction, reported } = placeModule({
    properties: { preparationSeconds: "0", responseSeconds: "40" },
  });
  await userEvent.click(startOf(dom) ?? dom);
  await expect.poll(() => said(dom)).toMatch(/^Nothing was recorded/);
  expect(interaction.getResponse()).toBeUndefined();
  expect(reported).toEqual([]);
});

/** platform/questions#Spoken question left while another player records */
testRecorder(
  "left while it records, the module frees the microphone and gives nothing",
  async () => {
    const microphone = standInMicrophone();
    const recorders = recordersMade();
    const read = vi.spyOn(FileReader.prototype, "readAsDataURL");
    const { dom, interaction, reported } = placeModule({
      properties: { preparationSeconds: "0", responseSeconds: "40" },
    });
    // A recorder stopped as it starts hands nothing over.
    await recordTwoSeconds(dom);
    const [made] = recorders;
    if (made === undefined) {
      throw new Error("the module records with no recorder");
    }
    const stopped = nextEvent(made.recorder, "stop");
    interaction.oncompleted();
    dom.remove();
    expect(microphone.given.map((track) => track.readyState)).toEqual([
      "ended",
    ]);
    // The recorder hands what it has over before it says that it stopped.
    await stopped;
    expect(read).not.toHaveBeenCalled();
    expect(interaction.getResponse()).toBeUndefined();
    expect(reported).toEqual([]);
  },
);

/** platform/questions#Spoken question left while another player records */
testRecorder(
  "left while the browser asks for the microphone, the module frees it as it is allowed, and starts nothing",
  async () => {
    const allowed = Promise.withResolvers<undefined>();
    const microphone = standInMicrophone(allowed.promise);
    const { dom, interaction } = placeModule({
      properties: { preparationSeconds: "40", responseSeconds: "40" },
    });
    await userEvent.click(startOf(dom) ?? dom);
    interaction.oncompleted();
    allowed.resolve(undefined);
    await expect
      .poll(() => microphone.given.map((track) => track.readyState))
      .toEqual(["ended"]);
    expect(said(dom)).toMatch(/Press Start/);
  },
);

/** platform/questions#Another player that cannot record */
test("where the browser has no recorder, or the question is closed without an answer, the module says so and offers no start", () => {
  vi.stubGlobal("MediaRecorder", undefined);
  const without = placeModule();
  expect(said(without.dom)).toBe("This player cannot record a spoken answer.");
  expect(startOf(without.dom)).toBeUndefined();
  vi.unstubAllGlobals();
  const closed = placeModule({ status: "closed" });
  expect(said(closed.dom)).toBe("No answer was recorded.");
  expect(startOf(closed.dom)).toBeUndefined();
});
