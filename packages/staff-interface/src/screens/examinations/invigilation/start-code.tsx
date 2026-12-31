/**
 * The start code of an examination that asks for one, as the invigilator
 * announces it to the room: large, with when it changes, read again as it
 * changes; and, before it is released, who releases it, with the control
 * that does to a staff member who may.
 */
import type { StartCode } from "@provatia/platform-client";
import type { ReactNode } from "react";

import { type Loaded, useLoaded } from "../../../api/loading.ts";
import { useOperation } from "../../../api/operation.ts";
import { RefusalNotice } from "../../../api/refusal.tsx";
import { Button } from "../../../components/index.ts";
import { handOver } from "../../../heading.ts";
import { useLanguage } from "../../../locales/localization.tsx";
import { examinationsStrings } from "../../../locales/part-strings.ts";
import { shownClock } from "../../../time/shown.ts";
import { OBSERVED_AFTER_MILLISECONDS } from "./observation.ts";

/** The path of the start code of the examination `id`. */
function pathOf(id: string): string {
  return `/v1/examinations/${id}/start-code`;
}

/** The start code of the examination `id`, followed where it `asks` for one. */
export function useStartCode(id: string, asks: boolean): Loaded<StartCode> {
  // Read as often as the room, by no clock of the browser's: a change is
  // shown within 5 seconds, also where one reading of it failed.
  return useLoaded<StartCode>(asks ? pathOf(id) : undefined, {
    isAside: true,
    followedAfter: OBSERVED_AFTER_MILLISECONDS,
  });
}

/** Whether nobody has released the start code that was read. */
export function isUnreleased({ refusal }: Loaded<StartCode>): boolean {
  return refusal?.problem?.code === "start_code_not_released";
}

/**
 * The start code `read` of the examination `id`, released by a staff member
 * who `mayRelease`, first of all where it `isAwaited`.
 */
export function StartCodePanel({
  id,
  read,
  mayRelease,
  isAwaited,
}: {
  readonly id: string;
  readonly read: Loaded<StartCode>;
  readonly mayRelease: boolean;
  /** Whether its release is what the room needs next. */
  readonly isAwaited: boolean;
}): ReactNode {
  const words = examinationsStrings.useStrings().invigilation.startCode;
  const language = useLanguage();
  const { value, refusal, reload } = read;
  const release = useOperation();
  if (value === undefined && refusal === undefined) {
    return null;
  }
  return (
    <section className="staff-section" aria-labelledby="start-code">
      <h2 id="start-code">{words.title}</h2>
      {value === undefined ? (
        !isUnreleased(read) ? (
          <RefusalNotice refusal={refusal} />
        ) : (
          <>
            {/* Whoever releases it reads the code next, to announce it. */}
            <div ref={handOver} className="staff-section">
              <p>{mayRelease ? words.toRelease : words.byCoordinator}</p>
              {mayRelease ? (
                <Button
                  variant={isAwaited ? "primary" : "secondary"}
                  onPress={() =>
                    release.send<StartCode>("POST", pathOf(id)).then(reload)
                  }
                >
                  {words.release}
                </Button>
              ) : null}
            </div>
            <RefusalNotice
              refusal={release.refusal}
              rules={{ start_code_closed: words.releaseRule }}
            />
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
