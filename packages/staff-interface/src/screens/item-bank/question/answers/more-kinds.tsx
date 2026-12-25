/** The kinds of question behind "More kinds", each with what candidates do. */
import type { ReactNode } from "react";

import { itemBankStrings } from "../../../../locales/item-bank/strings.ts";
import { questionStrings } from "../../../../locales/question/strings.ts";
import { FURTHER_KINDS, type FurtherKind } from "./asked.ts";
import { Drawing } from "./drawings.tsx";

/** The further kinds, of which one is chosen. */
export function MoreKinds({
  onChoose,
}: {
  readonly onChoose: (kind: FurtherKind) => void;
}): ReactNode {
  const words = questionStrings.useStrings();
  const { questionKinds: names } = itemBankStrings.useStrings();
  return (
    <ul className="staff-question-kinds">
      {FURTHER_KINDS.map((kind) => (
        <li key={kind}>
          <button
            type="button"
            className="provatia-button staff-question-kind"
            onClick={() => {
              onChoose(kind);
            }}
          >
            <Drawing kind={kind} />
            <span>
              <strong>{names[kind]}</strong>
              <span>{words.kindDescriptions[kind]}</span>
            </span>
          </button>
        </li>
      ))}
    </ul>
  );
}
