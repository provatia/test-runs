/** The passage that the address of the screens of new questions may name. */
import type { StoredPassage } from "@provatia/platform-client";

import { useLoaded } from "../../../api/loading.ts";
import type { Refusal } from "../../../api/refusal.tsx";
import { useStrings } from "../../../locales/localization.tsx";
import { questionStrings } from "../../../locales/part-strings.ts";
import type { Parent } from "../../../navigation/page.tsx";
import { useQuery } from "../../../navigation/routing.tsx";

/** What the address says that new questions are about. */
export interface NamedPassage {
  /** The identifier of the passage, if it names one. */
  readonly passage: string | undefined;
  /** The passage, once it is read. */
  readonly about: StoredPassage | undefined;
  /** Whether it names one that is not read, and why where that is known. */
  readonly isUnread: boolean;
  readonly refusal: Refusal | undefined;
  /** The page of the passage, or that of the questions where it names none. */
  readonly parent: Parent;
}

/** The passage that the address names. */
export function useNamedPassage(): NamedPassage {
  const strings = useStrings();
  const words = questionStrings.useStrings();
  const passage = useQuery().get("passage") ?? undefined;
  const { value: about, refusal } = useLoaded<StoredPassage>(
    passage && `/v1/passages/${encodeURIComponent(passage)}`,
  );
  return {
    passage,
    about,
    isUnread: passage !== undefined && about === undefined,
    refusal,
    parent:
      passage === undefined
        ? { to: "/item-bank", title: strings.areas.itemBank }
        : {
            to: `/item-bank/${passage}`,
            title: about?.passage.title ?? words.passage.one,
          },
  };
}
