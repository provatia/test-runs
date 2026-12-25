/** The descriptions of the pictures of a text, below its words. */
import type { Node } from "prosemirror-model";
import type { ReactNode } from "react";

import { Checkbox, TextField } from "../../../../components/index.ts";
import { textEditorStrings } from "../../../../locales/part-strings.ts";
import { directionOf } from "./direction.ts";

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

/** What each of `pictures` shows, as it is said for whoever does not see it. */
export function Descriptions({
  pictures,
  language,
  isChecked,
  onDescribe,
}: {
  readonly pictures: readonly Picture[];
  /** The language the text and its descriptions are written in. */
  readonly language: string;
  /** Whether a picture that is not described is refused. */
  readonly isChecked: boolean;
  readonly onDescribe: (picture: Picture, alt: string | null) => void;
}): ReactNode {
  const words = textEditorStrings.useStrings();
  return pictures.map((picture, index) => {
    const { alt } = picture;
    return (
      <div key={index} className="staff-text-description">
        <TextField
          label={words.describe(index + 1, pictures.length)}
          autoComplete="off"
          lang={language}
          dir={directionOf(language)}
          value={alt ?? ""}
          isDisabled={alt === ""}
          onChange={(described) => {
            onDescribe(picture, described === "" ? null : described);
          }}
          {...(isChecked && alt === null
            ? { errorMessage: words.describeRule }
            : { description: words.describePurpose })}
        />
        <Checkbox
          label={words.decorates(index + 1, pictures.length)}
          isSelected={alt === ""}
          onChange={(decorates) => onDescribe(picture, decorates ? "" : null)}
        />
      </div>
    );
  });
}
