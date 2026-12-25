/**
 * A player of a recording in the page, and the two recordings of
 * `../../recordings/`, each of 45 seconds: `opus-in-webm.webm`, Opus in WebM
 * without its length, as Chromium's recorder writes it, recorded by Chromium
 * from its fake microphone; and `aac-in-mp4.m4a`, AAC in MP4, the format
 * Safari records, written by `ffmpeg -f lavfi -i
 * sine=frequency=440:duration=45:sample_rate=8000 -ac 1 -c:a aac -b:a 8k
 * -movflags +faststart`.
 */
import { AudioPlayer } from "../../../src/components/audio-player.tsx";
import { showScreen } from "../../support.tsx";

/**
 * How long a recording takes to play to its end at 16 times its speed,
 * 45 / 16 = 2.8 s: at most 3.2 s measured in WebKit and Chromium on an
 * Apple M5, and three times that.
 */
export const PLAYED_MILLISECONDS = 10_000;

/** The recordings, by the browser that records in their format. */
export const RECORDINGS = {
  chrome: new URL("../../recordings/opus-in-webm.webm", import.meta.url).href,
  safari: new URL("../../recordings/aac-in-mp4.m4a", import.meta.url).href,
};

/** A player of the recording at `source`, and its parts. */
export function player(source: string) {
  const playing = (file: string) => (
    <AudioPlayer
      source={file}
      label="Recording 1"
      playLabel="Play"
      pauseLabel="Pause"
      backLabel="Back 10 seconds"
      forwardLabel="Forward 10 seconds"
      placeText={(reached, length) => `${reached} of ${length}`}
      unplayableText="This browser cannot play this recording."
    />
  );
  const { host, show } = showScreen(playing(source));
  const audio = host.querySelector("audio");
  if (audio === null) {
    throw new Error("the player holds no audio");
  }
  return {
    host,
    audio,
    /** Gives the player the recording at `other` in its place. */
    replace: (other: string) => show(playing(other)),
    place: () => host.querySelector(".provatia-audio-place")?.textContent,
    buttons: () =>
      [...host.querySelectorAll("button")].map((button) => button.textContent),
  };
}
