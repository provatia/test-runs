/** The text of a question or of a part of one, and its answers. */
import { type ReactNode, Suspense, useRef } from "react";

import { useLanguage } from "../../../../locales/localization.tsx";
import { questionStrings } from "../../../../locales/question/strings.ts";
import {
  Parts,
  reloadPage,
  Unavailable,
} from "../../../../navigation/parts.tsx";
import { TextFields, usePlaceRows } from "../text-fields.tsx";
import type { PlacesHandle, TextPlaces } from "../text/text-editor.tsx";
import { type AnswersProps, FIELDS, HEADS } from "./fields.tsx";
import { rightOf, withGapFor } from "./gaps.ts";
import { MARKS } from "./marking.ts";

/** What loads once its kind is chosen, while the rest stays in its place. */
export function Loading({
  children,
}: {
  readonly children: ReactNode;
}): ReactNode {
  return (
    <Parts
      failed={<Unavailable language={useLanguage()} onRetry={reloadPage} />}
    >
      <Suspense fallback={null}>{children}</Suspense>
    </Parts>
  );
}

/** What `draft` asks, and what is right of it. */
export function AskedFields({
  prefix,
  ...props
}: Omit<AnswersProps, "onUnmark" | "rowRef"> & {
  /** What the `id` of each place that is made in its text begins with. */
  readonly prefix: string;
}): ReactNode {
  const { draft, place, faults, onChange } = props;
  const { kind, text, sounds, language, gaps, rightWords, spent = [] } = draft;
  const words = questionStrings.useStrings();
  const handle = useRef<PlacesHandle>(null);
  const { rowRef, show } = usePlaceRows(place);
  const marks = MARKS[kind];
  const places: Readonly<Record<"gap" | "word", TextPlaces>> = {
    gap: {
      kind: "gap",
      label: words.makeGap,
      prefix,
      taken: [...Object.keys(gaps.asked), ...spent],
      wordsOf: (id) => rightOf(gaps, id),
      onMade: ({ id, words: before }) => {
        onChange({ gaps: withGapFor(gaps, id, before, spent) });
      },
      onShow: (id) => {
        show(`gap-${id}`);
      },
    },
    word: {
      kind: "word",
      label: words.markWords,
      prefix,
      taken: [...rightWords, ...spent],
      onMade: () => undefined,
      onShow: (id) => {
        show(`marked-${id}`);
      },
    },
  };
  const Head = HEADS[kind];
  const Answers = FIELDS[kind];
  const answers: AnswersProps = {
    ...props,
    rowRef,
    onUnmark: (id) => {
      if (marks !== undefined) {
        handle.current?.unmake(marks, id);
      }
    },
  };
  return (
    <>
      {Head === undefined ? null : (
        <Loading>
          <Head {...answers} />
        </Loading>
      )}
      <TextFields
        label={
          kind === "parts"
            ? words.textBefore
            : marks === undefined
              ? words.text
              : words.markedText
        }
        {...(kind === "parts" ? { description: words.emptyForNone } : {})}
        {...(marks === undefined
          ? {}
          : { description: words.marking[marks], places: [places[marks]] })}
        text={text}
        onText={(changed) => {
          onChange({ text: changed });
        }}
        language={language}
        sounds={sounds}
        onSounds={(changed) => {
          onChange({ sounds: changed });
        }}
        arePlayed
        place={place}
        faults={faults}
        prefix={prefix}
        handle={handle}
      />
      <Loading>
        <Answers {...answers} />
      </Loading>
    </>
  );
}
