/**
 * A video of a question, which is read once it is asked for: it may be larger
 * than all else of the page together.
 */
import "./question.css";
import { type ReactNode, useState } from "react";

import { useAddress, useFile } from "../../../api/file.ts";
import { ReadInPlace } from "../../../api/reads.tsx";
import { Button } from "../../../components/index.ts";
import { questionStrings } from "../../../locales/question/strings.ts";

/** The properties of a video. */
interface FilmProps {
  /** Its file, of the API. */
  readonly path: string;
  /** What it is, the name of its controls. */
  readonly label: string;
  /** The file of its captions, of the API, and their language. */
  readonly captions?:
    { readonly path: string; readonly language: string } | undefined;
}

/** The player of a video, once it is read. */
function Playing({ path, label, captions }: FilmProps): ReactNode {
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
      className="staff-question-film"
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

/** A video, behind the button that shows it. */
export function Film(props: FilmProps): ReactNode {
  const { videos: words } = questionStrings.useStrings();
  const [isAsked, setIsAsked] = useState(false);
  return isAsked ? (
    <Playing {...props} />
  ) : (
    <div>
      <Button
        label={words.showOf(props.label)}
        onPress={() => {
          setIsAsked(true);
        }}
      >
        {words.show}
      </Button>
    </div>
  );
}
