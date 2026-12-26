/**
 * A video of a question, which is read once it is asked for: it may be larger
 * than all else of the page together.
 */
import "./question.css";
import { type ReactNode, useState } from "react";

import { useAddress, useFile } from "../../../api/file.ts";
import { ReadInPlace } from "../../../api/reads.tsx";
import { Button } from "../../../components/index.ts";
import { questionStrings } from "../../../locales/part-strings.ts";

/** The properties of a video. */
interface VideoPlayerProps {
  /** Its file, of the API. */
  readonly path: string;
  /** What it is, the name of its controls. */
  readonly label: string;
  /** The file of its captions, of the API, and their language. */
  readonly captions?:
    { readonly path: string; readonly language: string } | undefined;
}

/** The player of a video, once it is read. */
function Playing({ path, label, captions }: VideoPlayerProps): ReactNode {
  const { file, refusal, retry } = useFile(path);
  const source = useAddress(file);
  return source === undefined ? (
    <ReadInPlace
      isAwaited={refusal === undefined}
      refusal={refusal}
      onRetry={retry}
    />
  ) : (
    <video
      className="staff-question-video"
      controls
      aria-label={label}
      src={source}
    >
      {captions === undefined ? null : (
        <track
          key={captions.path}
          kind="captions"
          src={captions.path}
          srcLang={captions.language}
          default
        />
      )}
    </video>
  );
}

/** Gives the focus to `shown`, which takes the place of what had it. */
function takeFocus(shown: HTMLElement | null): void {
  shown?.focus();
}

/** A video, behind the button that shows it. */
export function VideoPlayer(props: VideoPlayerProps): ReactNode {
  const { videos: words } = questionStrings.useStrings();
  const [isAsked, setIsAsked] = useState(false);
  return isAsked ? (
    <div ref={takeFocus} role="group" aria-label={props.label} tabIndex={-1}>
      <Playing {...props} />
    </div>
  ) : (
    <div>
      <Button
        label={words.showOf(props.label)}
        onPress={() => setIsAsked(true)}
      >
        {words.show}
      </Button>
    </div>
  );
}
