/** The entries that candidates match, each beside what it is matched with. */
import type { ReactNode } from "react";

import { useFieldIds } from "../../../../components/field-parts.tsx";
import { Button } from "../../../../components/index.ts";
import { AddButtons } from "../../../../forms/add-buttons.tsx";
import { useRemoval } from "../../../../forms/form.tsx";
import { questionStrings } from "../../../../locales/question/strings.ts";
import { TextEditor } from "../text/text-editor.tsx";
import { type DraftColumn, type DraftPairs, MAX_OPTIONS } from "./asked.ts";
import type { AnswersProps, RowsProps } from "./fields.tsx";
import { Lines } from "./lines.tsx";
import {
  extrasOf,
  shownMatches,
  withEntries,
  withMatch,
  withoutMatch,
  withPair,
} from "./pairs.ts";
import { Choose, PointsFor, Shown, Used } from "./rows.tsx";

/** The pairs of `draft`, and the matches that belong to no entry. */
export function Pairs({
  draft: { language, pairs, spent },
  place,
  faults,
  onChange,
}: AnswersProps): ReactNode {
  const words = questionStrings.useStrings();
  const ids = useFieldIds();
  const [extras, removeExtra] = useRemoval<HTMLDivElement>();
  const change = (changed: DraftPairs) => {
    onChange({ pairs: changed });
  };
  // Each pair has a match at least, and those of none are counted with them.
  const full =
    pairs.matches.length < MAX_OPTIONS
      ? undefined
      : words.atMostMatches(MAX_OPTIONS);
  const match = (
    { id, text }: DraftColumn,
    label: string,
    remove: (() => void) | undefined,
  ) => (
    <div key={id} id={place(`match-${id}`)}>
      <TextEditor
        label={label}
        isLabelHidden
        isLine
        language={language}
        value={text}
        isChecked={faults.isChecked}
        {...faults.at(place(`match-${id}`))}
        onChange={(typed) => {
          change({
            ...pairs,
            matches: pairs.matches.map((each) =>
              each.id === id ? { ...each, text: typed } : each,
            ),
          });
        }}
        more={{
          name: words.moreAbout(label),
          children:
            remove === undefined ? null : (
              <Button variant="text" onPress={remove}>
                {words.remove}
              </Button>
            ),
        }}
      />
    </div>
  );
  return (
    <>
      <div
        className="provatia-field"
        role="group"
        aria-labelledby={ids.control}
        aria-describedby={ids.description}
      >
        <span id={ids.control} className="provatia-field-label">
          {words.pairs}
        </span>
        <span id={ids.description} className="provatia-field-description">
          {words.pairsDescription}
        </span>
        <Lines
          name="entry"
          place={place}
          lines={pairs.entries}
          language={language}
          faults={faults}
          least={1}
          most={MAX_OPTIONS}
          full={full}
          label={words.entry}
          addLabel={words.addPair}
          actions={(entry) => (
            <AddButtons
              full={full}
              buttons={[
                {
                  label: words.addMatch,
                  onPress: () => {
                    change(withMatch(pairs, spent, entry));
                  },
                },
              ]}
            />
          )}
          after={({ rights }, number) => (
            <div className="staff-question-matches">
              {pairs.matches
                .filter(({ id }) => rights.includes(id))
                .map((each) =>
                  match(
                    each,
                    words.matchOf(number),
                    rights.length === 1
                      ? undefined
                      : () => {
                          change(withoutMatch(pairs, each.id));
                        },
                  ),
                )}
            </div>
          )}
          onChange={(entries) => {
            change(withEntries(pairs, entries));
          }}
          onAdd={() => {
            change(withPair(pairs, spent));
          }}
        />
      </div>
      <div ref={extras} className="provatia-field">
        {extrasOf(pairs).map((each, index) =>
          match(each, words.extra(index + 1), () => {
            removeExtra(() => {
              change(withoutMatch(pairs, each.id));
            });
          }),
        )}
        <AddButtons
          full={full}
          buttons={[
            {
              label: words.addExtra,
              onPress: () => {
                change(withMatch(pairs, spent));
              },
            },
          ]}
        />
      </div>
    </>
  );
}

/** How often the matches of `draft` are used, their order, and the points. */
export function PairRows(props: RowsProps): ReactNode {
  const {
    draft: { pairs },
    onChange,
  } = props;
  const words = questionStrings.useStrings();
  return (
    <>
      <Shown
        label={words.shown}
        lines={shownMatches(pairs)}
        shown={pairs.shown}
        onOrder={(shown) => {
          onChange({ pairs: { ...pairs, shown } });
        }}
      />
      <Used
        label={words.used}
        lines={pairs.matches}
        onChange={(matches) => {
          onChange({ pairs: { ...pairs, matches } });
        }}
      />
      <PointsFor {...props} />
      <Choose {...props} />
    </>
  );
}
