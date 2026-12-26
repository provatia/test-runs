/** The words of what the schedule of test parts tells, in English. */
export const ENGLISH_PART_SCHEDULE = {
  /** Names the test part awaited where it declares no title. */
  untitled: "The next part",
  opensAt: (time: string) => `Opens at ${time}`,
  left: (time: string) => `${time} until it opens`,
  waiting: "Its first question appears here by itself as it opens.",
  /** `part` is the title of the test part, where it declares one. */
  opened: (part: string | undefined) =>
    `${part === undefined ? "The next part" : `The part “${part}”`} is open.`,
  /** `parts` are the names of `count` test parts. */
  closedBeforeStart: (parts: string, count: number) =>
    `Closed before you started: ${parts}. No time is added for ${count === 1 ? "it" : "them"}.`,
};
