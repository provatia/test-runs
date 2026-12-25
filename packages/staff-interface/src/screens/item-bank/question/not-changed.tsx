/** Why a question or a passage is not changed here, in plain words. */
import type { ReactNode } from "react";

import type { Refusal } from "../../../api/refusal.tsx";
import { Notice } from "../../../components/index.ts";
import { itemBankStrings } from "../../../locales/item-bank/strings.ts";

/** What keeps a question from being changed that has a name of its own. */
const REASONS = [
  ["slider", /\bqti-slider-interaction\b/],
  ["drawing", /\bqti-drawing-interaction\b/],
  ["upload", /\bqti-upload-interaction\b/],
  ["program", /\bqti-(portable-)?custom-interaction\b/],
  ["weight", /\bthe weight\b/],
] as const;

/**
 * Says that it works as it is and how a corrected one is brought in; and why,
 * from what `problem` names, or else that this screen has no fields for it.
 */
export function NotChangedHere({
  problem,
}: {
  readonly problem?: Refusal["problem"];
}): ReactNode {
  const { notChanged: words } = itemBankStrings.useStrings();
  const [reason] =
    REASONS.find(([, named]) =>
      problem?.errors?.some(({ detail }) => named.test(detail)),
    ) ?? [];
  return (
    <Notice>
      <p>
        {words.reasons[reason ?? "other"]} {words.works}
      </p>
    </Notice>
  );
}
