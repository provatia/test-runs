/** The warning before files of a candidate, which nothing has scanned. */
import type { ReactNode } from "react";

import { useStrings } from "../../locales/localization.tsx";

/** What a staff member reads once before the files they may save. */
export function UnscannedFiles(): ReactNode {
  return <p>{useStrings().unscannedFiles}</p>;
}
