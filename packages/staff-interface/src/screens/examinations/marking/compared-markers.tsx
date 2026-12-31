/**
 * The markers of an examination beside each other, by question: a marker who
 * is stricter than the others shows by their mean
 * (`specs/platform/staff-interface/results` "Markers beside each other").
 */
import type { MarkersCompared } from "@provatia/platform-client";
import type { ReactNode } from "react";

import { actorName, useActorNames } from "../../../api/actor-names.tsx";
import { useLoaded } from "../../../api/loading.ts";
import { RefusalNotice } from "../../../api/refusal.tsx";
import { Row, Rows } from "../../../components/index.ts";
import { useStrings } from "../../../locales/localization.tsx";
import { examinationsStrings } from "../../../locales/part-strings.ts";
import { questionName } from "../question.ts";
import { FOLLOWED_AFTER_MILLISECONDS } from "../stage.ts";
import { useWrittenMark } from "./last-mark.tsx";

/** `means` to two decimals. */
function rounded(
  means: Readonly<Record<string, number>>,
): Record<string, number> {
  return Object.fromEntries(
    Object.entries(means).map(([outcome, mean]) => [
      outcome,
      Math.round(mean * 100) / 100,
    ]),
  );
}

/**
 * The markers of each question of the examination `id` that several marked, or
 * gave back, read again as the counts above them are.
 */
export function ComparedMarkers({ id }: { readonly id: string }): ReactNode {
  const { actors } = useStrings();
  const areaStrings = examinationsStrings.useStrings();
  const words = areaStrings.marking.compared;
  const names = useActorNames();
  const written = useWrittenMark();
  const { value, refusal } = useLoaded<MarkersCompared>(
    `/v1/examinations/${id}/markers/comparison`,
    { isAside: true, followedAfter: FOLLOWED_AFTER_MILLISECONDS },
  );
  if (value === undefined) {
    return <RefusalNotice refusal={refusal} />;
  }
  return value.items.map((item) => {
    const question = questionName(item, areaStrings);
    return (
      <section key={item.item} className="staff-section">
        <h2>{words.title(question)}</h2>
        {Object.keys(item.means).length === 0 ? null : (
          <>
            <p>{words.meanOfAll(written(rounded(item.means)))}</p>
            {value.markers_of_each === 1 ? <p>{words.ofOthers}</p> : null}
          </>
        )}
        <Rows
          label={words.title(question)}
          rows={item.markers}
          rowKey={({ marker }) => marker}
        >
          {({ marker, means, ...counts }) => (
            <Row title={actorName(marker, names, actors) ?? marker}>
              {words.given(
                counts,
                Object.keys(means).length === 0
                  ? undefined
                  : written(rounded(means)),
              )}
            </Row>
          )}
        </Rows>
      </section>
    );
  });
}
