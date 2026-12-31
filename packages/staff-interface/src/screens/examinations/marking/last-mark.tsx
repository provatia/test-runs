/**
 * The mark that the marker gave last, and the way to its response, where they
 * see the answer again and may change the mark. The address keeps the response
 * they hold meanwhile, where they go on.
 */
import type { GivenMark } from "@provatia/platform-client";
import type { ReactNode } from "react";

import { useLanguage } from "../../../locales/localization.tsx";
import {
  type ExaminationsStrings,
  examinationsStrings,
} from "../../../locales/part-strings.ts";
import { Link, useQuery } from "../../../navigation/routing.tsx";
import { questionName } from "../question.ts";

/** The parameter that names the response the marker holds. */
const HELD = "held";

/** The path of the response that the marker holds meanwhile, if any. */
export function useHeld(): string | undefined {
  return useQuery().get(HELD) ?? undefined;
}

/** The path of the response of `examination` that `given` marks. */
export function responsePath(
  examination: string,
  { item, response }: GivenMark,
): string {
  return `/examinations/${examination}/marking/${encodeURIComponent(item)}/${response}`;
}

/** What writes a mark as it may be typed, with its values of `outcomes`. */
export function useWrittenMark(): (
  values: GivenMark["values"],
  outcomes?: readonly string[],
) => string {
  const number = new Intl.NumberFormat(useLanguage(), {
    maximumFractionDigits: 20,
    useGrouping: false,
  });
  return (values, outcomes = Object.keys(values)) =>
    outcomes
      .flatMap((outcome) => values[outcome] ?? [])
      .map((value) => number.format(value))
      .join(" + ");
}

/** What `says` tells of the mark `last`, with the link to its response. */
export function LastMark({
  examination,
  last,
  says,
  shown,
  held,
}: {
  readonly examination: string;
  readonly last: GivenMark;
  readonly says: ExaminationsStrings["marking"]["lastMark"];
  /** The question on the screen, which needs no name. */
  readonly shown: {
    readonly item: string;
    readonly outcomes: readonly string[];
  };
  /** The path of the response the marker holds meanwhile, if any. */
  readonly held?: string | undefined;
}): ReactNode {
  const strings = examinationsStrings.useStrings();
  const written = useWrittenMark();
  const { item, values } = last;
  const said =
    item === shown.item
      ? says(written(values, shown.outcomes))
      : says(written(values), questionName(last, strings));
  const query =
    held === undefined
      ? ""
      : `?${new URLSearchParams({ [HELD]: held }).toString()}`;
  return (
    <>
      {said}{" "}
      <Link to={`${responsePath(examination, last)}${query}`}>
        {strings.marking.change}
      </Link>
    </>
  );
}
