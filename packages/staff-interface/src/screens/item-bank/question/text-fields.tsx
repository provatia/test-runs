/**
 * The text of a question, a part, or a passage, with what stands below it for
 * what it plays and for the words that have help.
 */
import type { PlayedSound, Sound } from "@provatia/platform-client";
import { type ReactNode, type RefObject, useRef } from "react";

import { useStableCallback } from "../../../components/index.ts";
import { questionStrings } from "../../../locales/question/strings.ts";
import { HelpWithWords, useAids, Videos } from "./aids-fields.tsx";
import type { Place } from "./answers/asked.ts";
import { soundsOf } from "./answers/texts.ts";
import type { Faults } from "./faults.ts";
import { Sounds } from "./sounds.tsx";
import {
  type PlacesHandle,
  TextEditor,
  type TextPlaces,
} from "./text/text-editor.tsx";

/** The rows below a text, one for each place that it marks. */
interface PlaceRows {
  /** Takes each row, of which one just made gets the focus. */
  readonly rowRef: (row: HTMLElement | null) => void;
  /** Gives the focus to the row `name`, which may be still to come. */
  readonly show: (name: string) => void;
}

/** The rows of a text whose fields are at `place`. */
export function usePlaceRows(place: Place): PlaceRows {
  // The row that takes the focus, which appears after its place is made.
  const sought = useRef<string>(undefined);
  const rowRef = useStableCallback((row: HTMLElement | null) => {
    if (sought.current !== undefined && row?.id === place(sought.current)) {
      sought.current = undefined;
      row.querySelector("details")?.setAttribute("open", "");
      row.querySelector<HTMLElement>("summary, input")?.focus();
    }
  });
  return {
    rowRef,
    show: (name) => {
      sought.current = name;
      rowRef(document.getElementById(place(name)));
    },
  };
}

/** The properties of the fields of a text. */
interface TextFieldsProps<Each extends Sound> {
  readonly label: string;
  readonly description?: string;
  /** What is said of a text that is missing, instead of the usual. */
  readonly rule?: string;
  readonly text: string;
  readonly onText: (text: string) => void;
  readonly language: string;
  readonly sounds: readonly Each[];
  readonly onSounds: (sounds: readonly (Each | Sound)[]) => void;
  /** Whether it is stated how candidates play its sounds. */
  readonly arePlayed: boolean;
  readonly place: Place;
  readonly faults: Faults;
  /** What the `id` of each place that is made in it begins with. */
  readonly prefix: string;
  /** The places it marks beside those of help. */
  readonly places?: readonly TextPlaces[];
  /** What is done with its places from outside of it. */
  readonly handle: RefObject<PlacesHandle | null>;
}

/** The fields of a text. */
export function TextFields<Each extends Sound | PlayedSound>({
  label,
  description,
  rule,
  text,
  onText,
  language,
  sounds,
  onSounds,
  arePlayed,
  place,
  faults,
  prefix,
  places = [],
  handle,
}: TextFieldsProps<Each>): ReactNode {
  const { help } = questionStrings.useStrings();
  const { aids } = useAids();
  const { rowRef, show } = usePlaceRows(place);
  const { errorMessage } = faults.at(place("text"));
  const of = { text, language, place, faults };
  return (
    <>
      <div id={place("text")}>
        <TextEditor
          label={label}
          {...(description === undefined ? {} : { description })}
          places={[
            ...places,
            {
              kind: "help",
              label: help.make,
              prefix,
              taken: Object.keys(aids.help),
              onMade: () => undefined,
              onShow: (id) => {
                show(`help-${id}`);
              },
            },
          ]}
          placesRef={handle}
          language={language}
          takesMedia
          isChecked={faults.isChecked}
          value={text}
          onChange={onText}
          {...(errorMessage === undefined
            ? {}
            : { errorMessage: rule ?? errorMessage })}
        />
      </div>
      <Sounds
        sounds={soundsOf(text, sounds)}
        language={language}
        arePlayed={arePlayed}
        place={place}
        faults={faults}
        onChange={onSounds}
      />
      <Videos {...of} />
      <HelpWithWords {...of} handle={handle} rowRef={rowRef} />
    </>
  );
}
