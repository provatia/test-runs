/** The warning before files of a candidate, which nothing has scanned. */
import type { ReactNode } from "react";

import { examinationsStrings } from "../../locales/part-strings.ts";

/** What a staff member reads once before the files they may save. */
export function UnscannedFiles(): ReactNode {
  const words = examinationsStrings.useStrings().examinations;
  return <p>{words.unscannedFiles}</p>;
}
