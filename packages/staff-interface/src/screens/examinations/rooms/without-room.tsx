/**
 * How many candidates of an examination have no room, with the way to divide
 * them among its rooms, once it has one in which they may still start.
 */
import type { ExaminationInFull } from "@provatia/platform-client";
import type { ReactNode } from "react";

import { Highlight } from "../../../components/index.ts";
import { examinationsStrings } from "../../../locales/part-strings.ts";
import { ActionLink } from "../../../navigation/routing.tsx";
import { divisionOf, isDivisible } from "./rooms.ts";

/**
 * Those of `examination`: `primary` where to divide them is what is done
 * first, and `text` in a line of a list of its candidates.
 */
export function WithoutRoom({
  examination,
  variant,
}: {
  readonly examination: ExaminationInFull;
  readonly variant: "primary" | "secondary" | "text";
}): ReactNode {
  const words = examinationsStrings.useStrings().rooms;
  const { id, without_room: without } = examination;
  const said = <Highlight>{words.withoutRoom(without.entries)}</Highlight>;
  const way = isDivisible(examination) ? (
    <ActionLink to={`/examinations/${id}${divisionOf()}`} variant={variant}>
      {words.divide(without.without_attempt)}
    </ActionLink>
  ) : null;
  return variant === "text" ? (
    <p>
      {said} {way}
    </p>
  ) : (
    <div className="staff-step">
      <p>{said}</p>
      {way}
    </div>
  );
}
