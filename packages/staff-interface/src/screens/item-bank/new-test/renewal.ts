/**
 * What was chosen for a template days ago, read again as the item bank holds
 * it now: a question may have been changed or deleted since.
 */
import type {
  ListedContent,
  QuestionSetVersion,
} from "@provatia/platform-client";
import {
  type Dispatch,
  type SetStateAction,
  useEffect,
  useRef,
  useState,
} from "react";

import { request } from "../../../api/api.ts";
import { readListed } from "../listed.ts";
import {
  type Chosen,
  chosenOf,
  type Filled,
  idsIn,
  renewed,
} from "./filled.ts";

/**
 * Reads what `filled` has again as the screen shows, and once more for each
 * other `occasion`, such as a refusal, and gives `setFilled` what is another
 * now. What cannot be read stays as it was.
 */
export function useRenewal(
  filled: Filled,
  setFilled: Dispatch<SetStateAction<Filled>>,
  occasion?: object,
): void {
  // One that goes, as a refusal does before the next request, is none.
  const [last, setLast] = useState(occasion);
  if (occasion !== undefined && occasion !== last) {
    setLast(occasion);
  }
  const shown = useRef(filled);
  useEffect(() => {
    shown.current = filled;
  }, [filled]);
  useEffect(() => {
    const controller = new AbortController();
    const { signal } = controller;
    const known = new Map(
      Object.values(shown.current.sections)
        .flat()
        .map((chosen) => [chosen.id, chosen]),
    );
    const heldNow = async (content: ListedContent): Promise<Chosen> => {
      const before = known.get(content.id);
      if (content.kind !== "section") {
        return chosenOf(content, content.points ?? 0);
      }
      if (before?.version === content.version) {
        return { ...before, isGone: false };
      }
      const set = await request<QuestionSetVersion>(
        "GET",
        `/v1/question-sets/${content.id}`,
        { signal },
      );
      return chosenOf(
        content,
        content.points ?? 0,
        set.ok ? set.value.question_set.items.length : before?.questions,
      );
    };
    const renew = async (ids: readonly string[]) => {
      const answer = await readListed(ids.join(","), signal);
      if (answer.ok) {
        const held = await Promise.all(
          [...answer.value.values()]
            .filter((content) => content !== undefined)
            .map(heldNow),
        );
        if (!signal.aborted) {
          setFilled((before) =>
            renewed(
              before,
              new Set(ids),
              new Map(held.map((chosen) => [chosen.id, chosen])),
            ),
          );
        }
      }
    };
    // readListed never rejects, so neither does renew.
    void renew(idsIn(shown.current));
    return () => controller.abort();
  }, [setFilled, last]);
}
