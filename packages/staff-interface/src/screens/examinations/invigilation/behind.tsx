/**
 * What an invigilator is told while the observation is not read, which is
 * asked for again by itself. It says the same whether the kernel, the
 * platform, or the network is away, which the page cannot tell apart, and so
 * not that the candidates' time stands still: only without the kernel it does.
 */
import { type ReactNode, useEffect, useState } from "react";

import { NO_ANSWER, SILENT_AFTER_MILLISECONDS } from "../../../api/loading.ts";
import { mayPass } from "../../../api/reads.tsx";
import { type Refusal, RefusalNotice } from "../../../api/refusal.tsx";
import { Notice } from "../../../components/index.ts";
import { examinationsStrings } from "../../../locales/part-strings.ts";
import { Page, type Parent } from "../../../navigation/page.tsx";

/** The notice of `refusal`, that of the last reading; none without one. */
export function Behind({
  refusal,
}: {
  readonly refusal: Refusal | undefined;
}): ReactNode {
  const { isBehind } = examinationsStrings.useStrings().invigilation;
  return refusal !== undefined && mayPass(refusal) ? (
    <Notice tone="error">{isBehind}</Notice>
  ) : (
    <RefusalNotice refusal={refusal} />
  );
}

/** The screen in whose place nothing is read yet, or was refused. */
export function UnreadObservation({
  title,
  parent,
  refusal,
}: {
  readonly title: string;
  readonly parent: Parent;
  readonly refusal: Refusal | undefined;
}): ReactNode {
  const [isSilent, setIsSilent] = useState(false);
  useEffect(() => {
    const timer = setTimeout(
      () => setIsSilent(true),
      SILENT_AFTER_MILLISECONDS,
    );
    return () => clearTimeout(timer);
  }, []);
  const said = refusal ?? (isSilent ? NO_ANSWER : undefined);
  return said === undefined ? null : (
    <Page title={title} parent={parent}>
      <Behind refusal={said} />
    </Page>
  );
}
