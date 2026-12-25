/**
 * The question who a staff member is, over the screen they are on, whenever
 * a request asks it (`specs/platform/staff-interface` "Confirmation where it
 * is asked for"). It loads when it is first asked.
 */
import { type ReactNode, useEffect, useRef, useState } from "react";
import { flushSync } from "react-dom";

import { onConfirmationRequired } from "../../api/api.ts";
import type { IdentityQuestion } from "./question.tsx";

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
  useEffect(
    () =>
      onConfirmationRequired(async (act) => {
        const { IdentityQuestion: Question } = await import("./question.tsx");
        return new Promise((resolve) => {
          waiting.current.push(resolve);
          setAsked((before) => before ?? { act, Question });
        });
      }),
    [],
  );
  return asked === undefined ? null : (
    <asked.Question
      act={asked.act}
      onAnswered={(isConfirmed) => {
        // The focus is back where it was before the requests go on.
        flushSync(() => {
          setAsked(undefined);
        });
        for (const goOn of waiting.current.splice(0)) {
          goOn(isConfirmed);
        }
      }}
    />
  );
}
