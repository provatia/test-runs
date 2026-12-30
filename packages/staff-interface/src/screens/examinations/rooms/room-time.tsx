/**
 * Until when the candidates of a room write
 * (`specs/platform/staff-interface/examinations` "Longer time in a room on the
 * screens"): it says that somebody may take longer, and never who.
 */
import type { ExaminationInFull } from "@provatia/platform-client";
import type { ReactNode } from "react";

import { Highlight } from "../../../components/index.ts";
import { useLanguage } from "../../../locales/localization.tsx";
import { examinationsStrings } from "../../../locales/part-strings.ts";
import { shownAt, shownEnd, shownMinutes } from "../../../time/shown.ts";

/**
 * When whoever starts last in the room `name`, where nobody starts after
 * `closes`, has finished, and whether everyone stops before: sentences, each
 * with a space after it. In a list they stand below what is said of a room in
 * which somebody may take longer than the test gives everyone, and are none
 * for another.
 */
export function RoomTime({
  examination,
  name,
  closes,
  isListed = false,
}: {
  readonly examination: ExaminationInFull;
  readonly name: string;
  readonly closes: string;
  readonly isListed?: boolean;
}): ReactNode {
  const { examinations, rooms: words } = examinationsStrings.useStrings();
  const language = useLanguage();
  const {
    maximum_seconds: usual,
    ends_at: end,
    part_schedule: schedule,
  } = examination;
  const longer = examination.longer_times?.find(({ room }) => room === name);
  // A schedule ends each test part, whenever a candidate started.
  if (schedule !== undefined || (isListed && longer === undefined)) {
    return null;
  }
  const minutes = (seconds: number) =>
    shownMinutes(Math.ceil(seconds / 60), language);
  const seconds = longer === undefined ? usual : longer.maximum_seconds;
  const last =
    seconds === undefined
      ? undefined
      : new Date(Date.parse(closes) + seconds * 1000).toISOString();
  const isStopped =
    end !== undefined &&
    (last === undefined || Date.parse(last) > Date.parse(end));
  const said: ReactNode[] = [];
  if (usual !== undefined && !isListed) {
    said.push(
      longer !== undefined || isStopped || last === undefined
        ? words.takes(minutes(usual))
        : words.finishes(minutes(usual), shownAt(last, language)),
    );
  }
  if (longer !== undefined) {
    said.push(
      last === undefined
        ? words.takesAnyTime
        : words.takesLonger(shownEnd(last, language)),
    );
  }
  if (isStopped) {
    const stop = examinations.everyoneStops(shownAt(end, language));
    said.push(
      longer === undefined ? stop : <Highlight key="stop">{stop}</Highlight>,
    );
  }
  return (
    <>
      {isListed ? <br /> : null}
      {said.flatMap((sentence) => [sentence, " "])}
    </>
  );
}
