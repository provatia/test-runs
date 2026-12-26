/** What the item bank says of the items and question sets that a draft holds. */
import type { ListedContent } from "@provatia/platform-client";
import { useCallback, useState } from "react";

import type { Refusal } from "../../../api/refusal.tsx";
import { type Contents, useListed } from "../listed.ts";

/** The content objects of a draft, as far as they are read. */
interface ContentsOfDraft {
  readonly contents: Contents;
  /** Whether those the draft was opened with are awaited. */
  readonly isOpening: boolean;
  /** Why the others were not read, if they were not. */
  readonly refusal: Refusal | undefined;
  /** Takes those a list has shown, which need no request of their own. */
  readonly add: (found: Iterable<ListedContent>) => void;
}

/** The content objects `ids`, of which those `known` are read already. */
export function useContents(
  ids: readonly string[],
  known: Contents,
): ContentsOfDraft {
  const [contents, setContents] = useState(known);
  const add = useCallback((found: Iterable<ListedContent>) => {
    setContents(
      (before) =>
        new Map([
          ...before,
          ...Array.from(found, (content) => [content.id, content] as const),
        ]),
    );
  }, []);
  const missing = ids.filter((id) => !contents.has(id));
  const [wasMissing] = useState(missing.length > 0);
  const { value, refusal } = useListed(
    missing.length === 0 ? undefined : missing,
  );
  const [taken, setTaken] = useState(value);
  if (value !== undefined && value !== taken) {
    setTaken(value);
    setContents((before) => new Map([...before, ...value]));
  }
  return {
    contents,
    isOpening: wasMissing && value === undefined && refusal === undefined,
    refusal,
    add,
  };
}
