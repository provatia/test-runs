/**
 * The question who a staff member is, over the screen they are on, whenever a
 * request asks it (`specs/platform/staff-interface/actions` "Confirmation where
 * it is asked for").
 */
import { type ReactNode, useEffect, useRef, useState } from "react";
import { flushSync } from "react-dom";

import { onConfirmationRequired } from "../../api/api.ts";
import { importedOnce } from "../../locales/imported-once.ts";
import type { IdentityQuestion } from "./question.tsx";

/** The question's code. */
const question = importedOnce(() => import("./question.tsx"));

/** The question as it is asked. */
interface Asked {
  /** What the staff member is about to do, where it has a name. */
  readonly act: string | undefined;
  readonly Question: typeof IdentityQuestion;
}

/** Asks the question once for every request that waits for its answer. */
export function IdentityAsking(): ReactNode {
  const [asked, setAsked] = useState<Asked>();
  const waiting = useRef<((isConfirmed: boolean) => void)[]>([]);
  useEffect(() => {
    // It loads before it is asked, since an update of the assessment platform
    // takes away what a page has yet to load. What fails is loaded then.
    void question.begin().catch(() => undefined);
    return onConfirmationRequired(async (act) => {
      const { IdentityQuestion: Question } = await question.begin();
      return new Promise((resolve) => {
        waiting.current.push(resolve);
        setAsked((before) => before ?? { act, Question });
      });
    });
  }, []);
  return asked === undefined ? null : (
    <asked.Question
      act={asked.act}
      onAnswered={(isConfirmed) => {
        // The focus is back where it was before the requests go on.
        flushSync(() => setAsked(undefined));
        for (const goOn of waiting.current.splice(0)) {
          goOn(isConfirmed);
        }
      }}
    />
  );
}
