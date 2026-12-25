/** The words of what the schedule of test parts tells, in English. */
export const ENGLISH_PART_SCHEDULE = {
  /** Names the test part awaited where it declares no title. */
  untitled: "The next part",
  opensAt: (time: string) => `Opens at ${time}`,
  left: (time: string) => `${time} until it opens`,
  waiting: "Its first question appears here by itself as it opens.",
  opened: (part: string) => `${part} is open.`,
  /** `parts` are the names of `count` test parts. */
  closedBeforeStart: (parts: string, count: number) =>
    `${parts} closed before you started. No time is added for ${count === 1 ? "it" : "them"}.`,
};
