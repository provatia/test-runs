import type { PartScheduleStrings } from "./locale.js";

/** The words of what the schedule of test parts tells, in English. */
export const ENGLISH_PART_SCHEDULE: PartScheduleStrings = {
  untitled: "The next part",
  opensAt: (time) => `Opens at ${time}`,
  left: (time) => `${time} until it opens`,
  waiting: "Its first question appears here by itself as it opens.",
  opened: (part) => `${part} is open.`,
  closedBeforeStart: (parts, count) =>
    `${parts} closed before you started. No time is added for ${count === 1 ? "it" : "them"}.`,
};
