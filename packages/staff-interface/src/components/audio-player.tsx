/**
 * A player of a recording, with controls that play it, pause it, and move
 * within it by 10 seconds, each a button, and its length as the browser
 * reads it from the file.
 */
import "./audio-player.css";
import { type ReactNode, useEffect, useRef, useState } from "react";

import { MINUTE_SECONDS } from "../time-units.ts";
import { Button } from "./button.tsx";

/**
 * The seconds a control moves the recording by. Chosen: one press repeats
 * what was said last, and 5 cross a spoken answer of 45 seconds.
 */
const STEP_SECONDS = 10;

/** `seconds`, to the nearest, as minutes and seconds, as `0:45`. */
function clock(seconds: number): string {
  const whole = Math.round(seconds);
  return `${String(Math.floor(whole / MINUTE_SECONDS))}:${String(whole % MINUTE_SECONDS).padStart(2, "0")}`;
}

/** The properties of a player of a recording. */
export interface AudioPlayerProps {
  /** The address of the recording, as an object URL of its file. */
  readonly source: string;
  /** Names the group of the controls, as `Recording 1`. */
  readonly label: string;
  /** Plays the recording. */
  readonly playLabel: string;
  /** Pauses the recording while it plays. */
  readonly pauseLabel: string;
  /** Moves the recording 10 seconds back. */
  readonly backLabel: string;
  /** Moves the recording 10 seconds on. */
  readonly forwardLabel: string;
  /** The place reached and the length, as `0:12 of 0:45`. */
  readonly placeText: (reached: string, length: string) => string;
  /** Tells that the browser cannot play the recording. */
  readonly unplayableText: string;
}

/**
 * The player. A recording that its recorder wrote without its length, as
 * Chromium writes WebM, is read to its end once, which the browser then
 * knows the length of, and returned to its start.
 */
export function AudioPlayer({
  source,
  label,
  playLabel,
  pauseLabel,
  backLabel,
  forwardLabel,
  placeText,
  unplayableText,
}: AudioPlayerProps): ReactNode {
  const audio = useRef<HTMLAudioElement>(null);
  const [length, setLength] = useState<number>();
  const [reached, setReached] = useState(0);
  const [isPlaying, setPlaying] = useState(false);
  const [isUnplayable, setUnplayable] = useState(false);
  useEffect(() => {
    setLength(undefined);
    setReached(0);
    // Another file ends the play of the last without the event of a pause.
    setPlaying(false);
    setUnplayable(false);
  }, [source]);
  const measured = (media: HTMLAudioElement) => {
    if (Number.isFinite(media.duration)) {
      if (length === undefined && media.currentTime > 0 && !isPlaying) {
        media.currentTime = 0;
      }
      setLength(media.duration);
    } else {
      // Read to its end, where the browser learns its length.
      media.currentTime = Number.MAX_SAFE_INTEGER;
    }
  };
  const move = (seconds: number) => {
    const media = audio.current;
    if (media !== null && length !== undefined) {
      media.currentTime = Math.min(
        length,
        Math.max(0, media.currentTime + seconds),
      );
    }
  };
  const isReady = length !== undefined && !isUnplayable;
  return (
    <div
      className="provatia-audio-player"
      role="group"
      aria-label={label}
      aria-busy={length === undefined && !isUnplayable}
    >
      <audio
        ref={audio}
        src={source}
        preload="metadata"
        onLoadedMetadata={(event) => {
          measured(event.currentTarget);
        }}
        onDurationChange={(event) => {
          measured(event.currentTarget);
        }}
        onTimeUpdate={(event) => {
          const media = event.currentTarget;
          // WebKit may give a last time short of the end it reached.
          setReached(media.ended ? media.duration : media.currentTime);
        }}
        onPlay={() => {
          setPlaying(true);
        }}
        onPause={() => {
          setPlaying(false);
        }}
        onEnded={(event) => {
          setReached(event.currentTarget.duration);
        }}
        onError={() => {
          setUnplayable(true);
        }}
      />
      {isUnplayable ? (
        <p className="provatia-notice" data-tone="error">
          {unplayableText}
        </p>
      ) : (
        <>
          <Button
            isDisabled={!isReady}
            onPress={() => {
              const media = audio.current;
              if (media === null) {
                return;
              }
              if (media.paused) {
                // A play the browser refuses leaves the control as it was.
                media.play().catch(() => undefined);
              } else {
                media.pause();
              }
            }}
          >
            {isPlaying ? pauseLabel : playLabel}
          </Button>
          <Button
            isDisabled={!isReady}
            onPress={() => {
              move(-STEP_SECONDS);
            }}
          >
            {backLabel}
          </Button>
          <Button
            isDisabled={!isReady}
            onPress={() => {
              move(STEP_SECONDS);
            }}
          >
            {forwardLabel}
          </Button>
          <span className="provatia-audio-place">
            {length === undefined
              ? null
              : placeText(clock(reached), clock(length))}
          </span>
        </>
      )}
    </div>
  );
}
