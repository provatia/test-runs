/**
 * The budgets of `specs/kernel/performance` and `specs/platform/performance`
 * that a load is held to.
 */

/**
 * "Kernel performance budget": the operations a second that one instance
 * sustains, and their 99th percentile latency.
 */
export const BUDGETS = {
  start: { rate: 75, latencyMilliseconds: 150 },
  retrieve: { rate: 500, latencyMilliseconds: 30 },
  save: { rate: 500, latencyMilliseconds: 30 },
  navigate: { rate: 250, latencyMilliseconds: 50 },
  submit: { rate: 125, latencyMilliseconds: 80 },
  complete: { rate: 25, latencyMilliseconds: 250 },
} as const;

/** A budgeted operation of a candidate. */
export type Operation = keyof typeof BUDGETS;

/** "Entry budget": access codes a second, and their 99th percentile latency. */
export const ENTRY = { rate: 75, latencyMilliseconds: 50 };

/**
 * "Admitting an examination room": the time to the last candidate's start
 * page, and to the answer of each start that follows.
 */
export const ADMISSION_SECONDS = 15;
export const START_SECONDS = 5;

/** "A room that finishes together": the time to the last completed attempt. */
export const END_SECONDS = 60;

/** "Cohort scores of a large examination": the time to the last one written. */
export const COHORT_SCORES_SECONDS = 60;
