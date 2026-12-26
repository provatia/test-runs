/** The download of the score reports of an examination, or of one of its rooms. */
import type { ExaminationInFull } from "@provatia/platform-client";
import { expect, test } from "vitest";
import { page } from "vitest/browser";

import { INDONESIAN as EXAMINATIONS } from "../../../../../src/locales/examinations/indonesian.ts";
import { INDONESIAN } from "../../../../../src/locales/indonesian.ts";
import { LocaleContext } from "../../../../../src/locales/localization.tsx";
import { ReportsDownload } from "../../../../../src/screens/examinations/results/reports-download.tsx";
import { showScreen } from "../../../../support.tsx";

/** An examination in two rooms. */
const EXAMINATION = {
  id: "exm_1",
  rooms: [
    { name: "Lab 1", entries: 20 },
    { name: "Lab 2", entries: 20 },
  ],
} as unknown as ExaminationInFull;

/** platform/staff-interface/results#Reports of one room */
test("the button does not say in Indonesian that it downloads every report while a room is chosen", async () => {
  const { host } = showScreen(
    <LocaleContext value={{ language: "id", strings: INDONESIAN }}>
      <ReportsDownload examination={EXAMINATION} />
    </LocaleContext>,
  );
  const rooms = page.getByLabelText(EXAMINATIONS.results.reportsOf);
  await rooms.selectOptions("Lab 2");
  await expect.element(rooms).toHaveValue("Lab 2");
  expect(host.querySelector("button")?.textContent).toBe("Unduh laporan skor");
});
