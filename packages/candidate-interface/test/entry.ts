/** An entry of a candidate, as the platform answers it. */
import type {
  CandidateEntry,
  EndedEntryToken,
} from "@provatia/platform-client";

/** An entry that waits, in an examination that admits candidates. */
export const WAITING: CandidateEntry = {
  state: "waiting",
  attempt_open: false,
  examination_state: "published",
  admission_closed: false,
  results_readable: false,
  candidates_read: "score",
  admitted_by: "invigilator",
  device_check: "none",
  results_released: "by_staff",
  candidates_may_cancel: false,
  start_code: false,
  safe_exam_browser: false,
  name: "Ani Wulandari",
  reference: "2027-0041",
  examination_title: "Mars, second sitting",
  organization_name: "Observatorium Bosscha",
  interface_languages: ["id"],
};

/** What the entry token of that entry reads once the entry is refused. */
export const REFUSED: EndedEntryToken = {
  ended: "refused",
  admission_closed: false,
  candidates_read: "score",
  safe_exam_browser: false,
  organization_name: WAITING.organization_name,
  interface_languages: WAITING.interface_languages,
};
