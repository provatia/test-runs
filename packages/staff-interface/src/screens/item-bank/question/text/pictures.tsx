/** The descriptions of the pictures of a text, below its words. */
import { directionOf } from "@provatia/player-components/direction";
import type { Node } from "prosemirror-model";
import { type ReactNode, useState } from "react";

import { Checkbox, TextField } from "../../../../components/index.ts";
import { textEditorStrings } from "../../../../locales/part-strings.ts";

/** A picture of a text. */
export interface Picture {
  /** Where it stands in the text. */
  readonly at: number;
  /** What it shows, empty where it only decorates, `null` until it is said. */
  readonly alt: string | null;
}

/** The pictures of `text`, in their order. */
export function picturesOf(text: Node): readonly Picture[] {
  const pictures: Picture[] = [];
  text.descendants(({ type, attrs }, at) => {
    if (type.name === "picture") {
      pictures.push({ at, alt: attrs["alt"] as string | null });
    }
  });
  return pictures;
}

/** Whether two lists of pictures are the same. */
export function arePictures(
  some: readonly Picture[],
  others: readonly Picture[],
): boolean {
  return (
    some.length === others.length &&
    some.every(({ at, alt }, index) => {
      const other = others[index];
      return other?.at === at && other.alt === alt;
    })
  );
}

/** What the picture `number` of `count` shows, which is `alt`. */
function Description({
  alt,
  number,
  count,
  language,
  isChecked,
  onDescribe,
}: {
  readonly alt: string | null;
  readonly number: number;
  readonly count: number;
  readonly language: string;
  readonly isChecked: boolean;
  readonly onDescribe: (alt: string | null) => void;
}): ReactNode {
  const words = textEditorStrings.useStrings();
  // For an author who takes back that it only decorates.
  const [described, setDescribed] = useState<string | null>(null);
  return (
    <div className="staff-text-description">
      <TextField
        label={words.describe(number, count)}
        autoComplete="off"
        lang={language}
        dir={directionOf(language)}
        value={alt ?? ""}
        isDisabled={alt === ""}
        onChange={(typed) => onDescribe(typed.trim() === "" ? null : typed)}
        {...(isChecked && alt === null
          ? { errorMessage: words.describeRule }
          : { description: words.describePurpose })}
      />
      <Checkbox
        label={words.decorates(number, count)}
        isSelected={alt === ""}
        onChange={(decorates) => {
          setDescribed(alt);
          onDescribe(decorates ? "" : described);
        }}
      />
    </div>
  );
}

/** What each of `pictures` shows, as it is said for whoever does not see it. */
export function Descriptions({
  pictures,
  onDescribe,
  ...text
}: {
  readonly pictures: readonly Picture[];
  /** The language the text and its descriptions are written in. */
  readonly language: string;
  /** Whether a picture that is not described is refused. */
  readonly isChecked: boolean;
  readonly onDescribe: (picture: Picture, alt: string | null) => void;
}): ReactNode {
  return pictures.map((picture, index) => (
    <Description
      // Another count is another picture at some of the places.
      key={`${String(index)} of ${String(pictures.length)}`}
      {...text}
      alt={picture.alt}
      number={index + 1}
      count={pictures.length}
      onDescribe={(alt) => onDescribe(picture, alt)}
    />
  ));
}
