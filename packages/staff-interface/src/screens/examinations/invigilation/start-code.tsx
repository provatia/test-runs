/**
 * The start code of an examination that asks for one, as the invigilator
 * announces it to the room: large, with when it changes, read again as it
 * changes; and, before it is released, who releases it, with the control
 * that does to a staff member who may.
 */
import type { StartCode } from "@provatia/platform-client";
import type { ReactNode } from "react";

import { useLoaded } from "../../../api/loading.ts";
import { useOperation } from "../../../api/operation.ts";
import { RefusalNotice } from "../../../api/refusal.tsx";
import { Button } from "../../../components/index.ts";
import { shownClock } from "../../../language/time.ts";
import { examinationsStrings } from "../../../locales/examinations/strings.ts";
import { useLanguage } from "../../../locales/localization.tsx";
import { OBSERVED_AFTER_MILLISECONDS } from "./observation.ts";

/**
 * The start code of the examination `id`, released by a staff member who
 * `mayRelease`.
 */
export function StartCodePanel({
  id,
  mayRelease,
}: {
  readonly id: string;
  readonly mayRelease: boolean;
}): ReactNode {
  const words = examinationsStrings.useStrings().invigilation.startCode;
  const language = useLanguage();
  const path = `/v1/examinations/${id}/start-code`;
  // Read as often as the room, by no clock of the browser's: a change is
  // shown within 5 seconds, also where one reading of it failed.
  const { value, refusal, reload } = useLoaded<StartCode>(path, {
    isAside: true,
    followedAfter: OBSERVED_AFTER_MILLISECONDS,
  });
  const release = useOperation();
  if (value === undefined && refusal === undefined) {
    return null;
  }
  return (
    <section className="staff-section" aria-labelledby="start-code">
      <h2 id="start-code">{words.title}</h2>
      {value === undefined ? (
        refusal?.problem?.code !== "start_code_not_released" ? (
          <RefusalNotice refusal={refusal} />
        ) : (
          <>
            <p>{mayRelease ? words.toRelease : words.byCoordinator}</p>
            {mayRelease ? (
              <Button
                onPress={() => {
                  // The operation shows a refusal, and never rejects.
                  void release.send<StartCode>("POST", path).then(reload);
                }}
              >
                {words.release}
              </Button>
            ) : null}
            <RefusalNotice refusal={release.refusal} isAlone />
          </>
        )
      ) : (
        // Said as it changes, since the invigilator announces it then.
        <div role="status">
          <p className="staff-start-code">{value.code}</p>
          <p>{words.changesAt(shownClock(value.changes_at, language))}</p>
        </div>
      )}
    </section>
  );
}
