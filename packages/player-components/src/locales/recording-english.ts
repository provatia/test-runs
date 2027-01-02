import { counted } from "./english.js";

/** The words of the recording interaction, in English. */
export const ENGLISH_RECORDING = {
  asking:
    "Your answer is recorded with the microphone. Allow it when the browser asks; recording starts after the preparation time.",
  /** For an interaction without time to prepare. */
  askingUnprepared: (most: number) =>
    `Your answer is recorded with the microphone. There is no time to prepare: be ready to speak after the short tone, for up to ${counted(most, "second")}, then allow the microphone when the browser asks.`,
  impossible:
    "This page cannot record your answer. Go on, and tell whoever gave you the test.",
  refused:
    "Your answer cannot be recorded without the microphone. Allow the microphone for this page in the browser, by the sign beside its address, then press Ask again.",
  missing:
    "No microphone was found. Connect one, or allow the browser to use it in the settings of your device, then press Ask again.",
  askAgain: "Ask again",
  listening: "Listen first. Your preparation starts after the recording.",
  /** For an interaction without time to prepare. */
  listeningUnprepared: (most: number) =>
    `Listen first. There is no time to prepare: speak after the short tone at its end, for up to ${counted(most, "second")}.`,
  /** Where the recording waits for the candidate to play it. */
  playFirst:
    "Press Play to listen first. Your preparation starts after the recording.",
  playFirstUnprepared: (most: number) =>
    `Press Play to listen first. There is no time to prepare: speak after the short tone at its end, for up to ${counted(most, "second")}.`,
  /** Before a preparation too short for a screen reader to speak in. */
  playFirstBriefly: (seconds: number, most: number) =>
    `Press Play to listen first. You then have ${counted(seconds, "second")} to prepare, and speak after the short tone, for up to ${counted(most, "second")}.`,
  readyToPrepare: (seconds: number, most: number) =>
    `Press Start the preparation once you are ready. You then have ${counted(seconds, "second")} to prepare, and speak after the short tone, for up to ${counted(most, "second")}.`,
  /** Without time to prepare, where a screen reader still says so. */
  ready: (most: number) =>
    `There is no time to prepare. Press Start recording now once you are ready, then speak after the short tone, for up to ${counted(most, "second")}.`,
  preparing: (seconds: number, most: number) =>
    `Prepare your answer. Recording starts in ${counted(seconds, "second")}, with a short tone. Then speak for up to ${counted(most, "second")}.`,
  recording: (seconds: number) =>
    `Recording. Speak now, for up to ${counted(seconds, "second")}.`,
  /** While it records, for a dead microphone and for somebody who is quiet. */
  unheard:
    "Nothing is heard so far. Speak up, or check your microphone. Your answer is still being recorded.",
  recorded: "The answer is recorded.",
  /** Once a pause is over, or the microphone was gone. */
  cut: "Your answer was cut short. What you said until then is recorded. You may answer again from the start: once the new answer is recorded, it takes its place.",
  answerAgain: "Answer again",
  /** Beside that, where a time limit leaves fewer seconds than the answer has. */
  leftAgain: (most: number) =>
    most === 0
      ? "There is no time left to answer again."
      : `In the time left you could speak for up to ${counted(most, "second")}.`,
  /** Once recording again has failed. */
  kept: "What you said before is still recorded.",
  prepare: "Start the preparation",
  begin: "Start recording now",
  end: "Stop recording",
  play: "Play your recording",
  stopPlaying: "Stop playing",
  unplayed:
    "Your recording could not be played. Your answer is recorded all the same.",
  empty:
    "Nothing was recorded. Check your microphone, then press Ask again to record once more.",
  unrecorded: "No answer was recorded.",
  lost: "Your earlier recording was not saved, so you record again.",
  preparationLeft: "Preparation left",
  recordingLeft: "Recording left",
};
