/**
 * That the slips printed before a change of rooms, or of the examination's
 * times, still say what it changed, as the address names it, with the way to
 * print them again.
 */
import type { ReactNode } from "react";

import { Notice } from "../../../components/index.ts";
import { examinationsStrings } from "../../../locales/part-strings.ts";
import { ActionLink, useQuery } from "../../../navigation/routing.tsx";

/** What the address names it as. */
const PRINTED = "printed";

/**
 * The end of an address that says that slips printed before say `printed`, or
 * name no room where that is empty.
 */
export function printedQuery(printed: string): string {
  return `?${new URLSearchParams({ [PRINTED]: printed }).toString()}`;
}

/** What the address says of slips printed before, `null` where nothing. */
export function usePrinted(): string | null {
  return useQuery().get(PRINTED);
}

/** The notice, with the way `to` the `count` slips to print again. */
export function PrintedBefore({
  to,
  count,
}: {
  readonly to: string;
  readonly count: number;
}): ReactNode {
  const words = examinationsStrings.useStrings().rooms;
  const printed = usePrinted();
  return printed === null ? null : (
    <Notice>
      <p>
        {printed === "" ? words.printedNoRoom : words.printedBefore(printed)}
      </p>
      <ActionLink to={to}>{words.printAgain(count)}</ActionLink>
    </Notice>
  );
}
