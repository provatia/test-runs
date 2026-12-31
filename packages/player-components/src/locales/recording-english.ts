import { counted } from "./english.js";

/** The words of the recording interaction, in English. */
export const ENGLISH_RECORDING = {
  asking:
    "Your answer is recorded with the microphone. Allow it when the browser asks; recording starts after the preparation time.",
  /** For an interaction without time to prepare. */
  askingUnprepared:
    "Your answer is recorded with the microphone. There is no time to prepare: be ready to speak, then allow the microphone when the browser asks.",
  impossible:
    "This page cannot record your answer. Go on, and tell whoever gave you the test.",
  refused:
    "Your answer cannot be recorded without the microphone. Allow the microphone for this page in the browser, by the sign beside its address, then press Ask again.",
  missing:
    "No microphone was found. Connect one, or allow the browser to use it in the settings of your device, then press Ask again.",
  askAgain: "Ask again",
  listening: "Listen first. Your preparation starts after the recording.",
  /** For an interaction without time to prepare. */
  listeningUnprepared:
    "Listen first. There is no time to prepare: speak as soon as it has ended.",
  /** Where the recording waits for the candidate to play it. */
  playFirst:
    "Press Play to listen first. Your preparation starts after the recording.",
  playFirstUnprepared:
    "Press Play to listen first. There is no time to prepare: speak as soon as it has ended.",
  preparing: (seconds: number) =>
    `Prepare your answer. Recording starts in ${counted(seconds, "second")}.`,
  recording: (seconds: number) =>
    `Recording. Speak now, for up to ${counted(seconds, "second")}.`,
  /** While it records, for a dead microphone and for somebody who is quiet. */
  unheard:
    "Nothing is heard so far. Speak up, or check your microphone. Your answer is still being recorded.",
  recorded: "Your answer is recorded.",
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
