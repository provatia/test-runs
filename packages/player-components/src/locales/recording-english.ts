import type { RecordingStrings } from "./locale.js";

/** The words of the recording interaction, in English. */
export const ENGLISH_RECORDING: RecordingStrings = {
  asking:
    "Your answer is recorded with the microphone. Allow it when the browser asks; recording starts after the preparation time.",
  impossible:
    "This page cannot record your answer. Go on, and tell whoever gave you the test.",
  refused:
    "Your answer cannot be recorded without the microphone. Allow the microphone for this page in the browser, by the sign beside its address, then press Ask again.",
  missing:
    "No microphone was found. Connect one, or allow the browser to use it in the settings of your device, then press Ask again.",
  askAgain: "Ask again",
  listening: "Listen first. Your preparation starts after the recording.",
  preparing: (seconds) =>
    `Prepare your answer. Recording starts in ${String(seconds)} ${seconds === 1 ? "second" : "seconds"}.`,
  recording: (seconds) =>
    `Recording. Speak now, for up to ${String(seconds)} ${seconds === 1 ? "second" : "seconds"}.`,
  recorded: "Your answer is recorded.",
  unrecorded: "No answer was recorded.",
  lost: "Your earlier recording was not saved, so you record again.",
  preparationLeft: "Preparation left",
  recordingLeft: "Recording left",
};
