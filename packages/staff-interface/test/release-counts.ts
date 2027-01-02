import type { ReleaseCounts } from "@provatia/platform-client";

/** What a release counts of an examination without a result. */
export const NO_RESULT: ReleaseCounts = {
  releasable: 0,
  releasable_entries: [],
  releasable_with_incidents: [],
  not_final: 0,
  held: 0,
  held_entries: [],
  released: 0,
  results: 0,
  not_rescored: 0,
  keys_to_check: [],
  keys_unchecked: [],
  keys_counted: true,
  wrong_options_lead: false,
};
