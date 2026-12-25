/**
 * A recording that the API answers with, such as the spoken answer of a
 * response a marker took (`specs/platform/marking` "Recorded spoken answer
 * heard by the marker"), or a sound of a question. Where it stands, it says
 * that it loads, or that it could not be read, with the button that reads it
 * again.
 */
import type { ReactNode } from "react";

import { useAddress, useFile } from "../api/file.ts";
import { ReadInPlace } from "../api/reads.tsx";
import { AudioPlayer } from "../components/index.ts";
import { useStrings } from "../locales/localization.tsx";

/**
 * The player of the recording at `path`, the file of the API that answers
 * with it, once it is read.
 */
export function Recording({
  path,
  label,
}: {
  readonly path: string;
  /** What it is, the name of its controls. */
  readonly label: string;
}): ReactNode {
  const words = useStrings().recording;
  const { file, refusal, retry } = useFile(path);
  const source = useAddress(file);
  return source === undefined ? (
    <ReadInPlace
      isAwaited={refusal === undefined}
      refusal={refusal}
      onRetry={retry}
    />
  ) : (
    <AudioPlayer
      source={source}
      label={label}
      playLabel={words.play}
      pauseLabel={words.pause}
      backLabel={words.back}
      forwardLabel={words.forward}
      placeText={words.place}
      unplayableText={words.unplayable}
    />
  );
}
