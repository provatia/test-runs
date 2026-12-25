/** Why a question or a passage is not changed here, in plain words. */
import type { ContentDescription } from "@provatia/platform-client";
import type { ReactNode } from "react";

import type { Refusal } from "../../../api/refusal.tsx";
import { Notice } from "../../../components/index.ts";
import { itemBankStrings } from "../../../locales/part-strings.ts";
import { Faults, faultsOf } from "../description.tsx";

/** What keeps a question from being changed that has a name of its own. */
const REASONS = [
  ["slider", /\bqti-slider-interaction\b/],
  ["drawing", /\bqti-drawing-interaction\b/],
  ["upload", /\bqti-upload-interaction\b/],
  ["program", /\bqti-(portable-)?custom-interaction\b/],
  ["weight", /\bthe weight\b/],
] as const;

/**
 * Says why, from what `problem` names, or else that this screen has no fields
 * for it, and how a corrected one is brought in. Where its `description` is
 * at hand, it says first what will not work in it, or else that it works as
 * it is, unless a part of it is another system's.
 */
export function NotChangedHere({
  problem,
  description,
}: {
  readonly problem?: Refusal["problem"];
  readonly description?: ContentDescription;
}): ReactNode {
  const { notChanged: words } = itemBankStrings.useStrings();
  const [reason] =
    REASONS.find(([, named]) =>
      problem?.errors?.some(({ detail }) => named.test(detail)),
    ) ?? [];
  const isFaulty =
    description !== undefined && faultsOf(description).length > 0;
  const works =
    !isFaulty && description?.vendor_extensions.length === 0
      ? `${words.works} `
      : "";
  const why = (
    <p>
      {words.reasons[reason ?? "other"]} {works}
      {words.remedy}
    </p>
  );
  return isFaulty ? (
    <Faults description={description}>{why}</Faults>
  ) : (
    <Notice>{why}</Notice>
  );
}
