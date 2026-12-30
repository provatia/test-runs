/**
 * The recording interaction where the browser refuses the microphone, as a
 * candidate refuses it when the browser asks.
 */
import { expect, test, vi } from "vitest";
import { userEvent } from "vitest/browser";

import { ENGLISH_RECORDING } from "../../src/locales/recording-english.ts";
import { placeRecording, said, timer, waitToSay } from "./placed-recording.ts";

/** What the interaction says of a refused microphone. */
const REFUSED =
  "Your answer cannot be recorded without the microphone. Allow the microphone for this page in the browser, by the sign beside its address, then press Ask again.";

/** player/rendering#Microphone refused */
test("refused the microphone, the interaction says how to allow it, starts no countdown, and asks again at its control", async () => {
  const { component, item } = await placeRecording({
    preparation: 20,
    response: 40,
  });
  await waitToSay(component, REFUSED);
  expect(timer(component)).toBeUndefined();
  const askAgain = component.shadowRoot?.querySelector("button");
  expect(askAgain?.textContent.trim()).toBe("Ask again");
  askAgain?.click();
  // Asked again, as the first time, which a granted microphone answers
  // with the preparation (the project "recording").
  await waitToSay(
    component,
    "Your answer is recorded with the microphone. Allow it when the browser asks; recording starts after the preparation time.",
  );
  await waitToSay(component, REFUSED);
  item.remove();
});

test("where the browser finds no microphone, the interaction says to connect one", async () => {
  const { component, item } = await placeRecording();
  await waitToSay(component, REFUSED);
  const frame = component.shadowRoot?.querySelector("iframe")?.contentWindow as
    (Window & typeof globalThis) | null | undefined;
  if (!frame) {
    throw new Error("the interaction shows no frame");
  }
  // The browser refuses with an exception of the frame that asks.
  vi.spyOn(frame.navigator.mediaDevices, "getUserMedia").mockRejectedValue(
    new frame.DOMException("", "NotFoundError"),
  );
  component.shadowRoot?.querySelector("button")?.click();
  await waitToSay(component, ENGLISH_RECORDING.missing);
  item.remove();
});

test("pressed by the keyboard, the control that asks again leaves the focus on what the interaction says, as it goes", async () => {
  const { component, item } = await placeRecording();
  await waitToSay(component, REFUSED);
  component.shadowRoot?.querySelector("button")?.focus();
  await userEvent.keyboard("{Enter}");
  await expect
    .poll(() => component.shadowRoot?.activeElement?.getAttribute("role"))
    .toBe("status");
  await waitToSay(component, REFUSED);
  expect(component.shadowRoot?.activeElement?.getAttribute("role")).toBe(
    "status",
  );
  await userEvent.tab();
  expect(component.shadowRoot?.activeElement?.textContent.trim()).toBe(
    "Ask again",
  );
  item.remove();
});

/** player/rendering#Focus on a control that goes */
test("as the question closes, the control that asks again leaves the focus on what the interaction says", async () => {
  const { component, item } = await placeRecording();
  await waitToSay(component, REFUSED);
  component.shadowRoot?.querySelector("button")?.focus();
  item.readOnly = true;
  await item.updateComplete;
  await component.updateComplete;
  expect(component.shadowRoot?.querySelector("button")).toBeNull();
  expect(component.shadowRoot?.activeElement?.getAttribute("role")).toBe(
    "status",
  );
  item.remove();
});

/** player/rendering#Recorded answer met again */
test("a response that holds a recording is shown as recorded, and the interaction neither counts down nor asks for the microphone", async () => {
  const { component, reported } = await placeRecording({
    responses: {
      RESPONSE: {
        base: { file: { mime: "audio/mp4", data: "AAAA", name: "a.m4a" } },
      },
    },
  });
  await component.updateComplete;
  // A request for the microphone would have been refused by now.
  await new Promise(requestAnimationFrame);
  expect(said(component)).toBe("Your answer is recorded.");
  expect(timer(component)).toBeUndefined();
  expect(reported).toEqual([]);
});
