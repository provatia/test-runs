/** The parts of a question, each with its kind, its text, and its answers. */
import { type ReactNode, useRef } from "react";

import { Button, OrderedList, Select } from "../../../../components/index.ts";
import { AddButtons } from "../../../../forms/add-buttons.tsx";
import { useRemoval } from "../../../../forms/form.tsx";
import { itemBankStrings } from "../../../../locales/item-bank/strings.ts";
import { useStrings } from "../../../../locales/localization.tsx";
import { questionStrings } from "../../../../locales/question/strings.ts";
import { useToast } from "../../../../toast.tsx";
import type { Faults } from "../faults.ts";
import { AskedFields, Loading } from "./asked-fields.tsx";
import {
  type Asked,
  type DraftPart,
  hasPoints,
  isForEach,
  type Kind,
  type Place,
  withMoved,
} from "./asked.ts";
import { type AnswersProps, ROWS } from "./fields.tsx";
import { LookOfAnswers } from "./look-fields.tsx";
import { withKind } from "./marking.ts";
import {
  emptyAsked,
  freePart,
  MAX_PARTS,
  MIN_PARTS,
  PART_KINDS,
  placeInPart,
  prefixOf,
  within,
} from "./parts.ts";
import { PointsField } from "./rows.tsx";

/** The fields of `part`, as its question has it. */
function PartFields({
  part,
  isScored,
  place,
  faults,
  onChange,
}: {
  readonly part: DraftPart;
  readonly isScored: boolean;
  readonly place: Place;
  readonly faults: Faults;
  readonly onChange: (change: Partial<Asked>) => void;
}): ReactNode {
  const words = questionStrings.useStrings();
  const { questionKinds: names } = itemBankStrings.useStrings();
  const { kind, id } = part;
  const Rows = ROWS[kind];
  const props = { draft: part, isScored, place, faults, onChange };
  return (
    <div className="staff-section">
      <Select<Kind>
        label={words.kind}
        options={PART_KINDS.map((value) => ({
          value,
          label: names[value],
        }))}
        value={kind}
        onChange={(chosen) => {
          onChange(withKind(part, chosen));
        }}
      />
      <AskedFields {...props} prefix={prefixOf(id)} />
      {isScored && hasPoints(part) ? <PointsField {...props} /> : null}
      <div>
        <Loading>
          <Rows {...props} />
        </Loading>
        <LookOfAnswers {...props} />
      </div>
    </div>
  );
}

/** The parts of `draft`. */
export function PartsOfQuestion({
  draft,
  place,
  faults,
  onChange,
}: AnswersProps): ReactNode {
  const { order } = useStrings();
  const words = questionStrings.useStrings();
  const say = useToast();
  const [list, removeOne] = useRemoval<HTMLDivElement>();
  // The parts taken out, which may be taken back under the names they had.
  const gone = useRef<readonly string[]>([]);
  const { parts = [] } = draft;
  const change = (changed: readonly DraftPart[]) => {
    onChange({ parts: changed });
  };
  // What is taken back goes among the parts as they are by then.
  const now = useRef(parts);
  now.current = parts;
  return (
    <div ref={list} className="staff-section">
      <OrderedList<DraftPart>
        label={words.parts}
        items={parts}
        itemKey={({ id }) => id}
        itemName={(part) => words.part(parts.indexOf(part) + 1)}
        heading={(_, index) => <h2>{words.part(index + 1)}</h2>}
        moveUpLabel={order.moveUp}
        moveDownLabel={order.moveDown}
        movedText={order.movedTo}
        onMove={(from, to) => {
          change(withMoved(parts, from, to));
        }}
      >
        {(part, index) => (
          <>
            <PartFields
              part={within(draft, part)}
              isScored={isForEach(draft)}
              place={placeInPart(place, part.id)}
              faults={faults}
              onChange={(changed) => {
                change(parts.with(index, { ...part, ...changed }));
              }}
            />
            {parts.length <= MIN_PARTS ? null : (
              <Button
                variant="text"
                label={words.removePart(index + 1)}
                onPress={() => {
                  gone.current = [...gone.current, part.id];
                  removeOne(() => {
                    change(parts.toSpliced(index, 1));
                  });
                  say(words.removedPart(index + 1), () => {
                    change(now.current.toSpliced(index, 0, part));
                  });
                }}
              >
                {words.remove}
              </Button>
            )}
          </>
        )}
      </OrderedList>
      <AddButtons
        full={parts.length < MAX_PARTS ? undefined : words.atMost(MAX_PARTS)}
        variant="secondary"
        buttons={[
          {
            label: words.addPart,
            onPress: () => {
              change([
                ...parts,
                {
                  ...emptyAsked(draft.language, words.trueAndFalse),
                  id: freePart([
                    ...parts.map(({ id }) => id),
                    ...gone.current,
                    ...(draft.spent ?? []),
                  ]),
                },
              ]);
            },
          },
        ]}
      />
    </div>
  );
}
