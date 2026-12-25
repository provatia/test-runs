import type { PartScheduleStrings } from "./locale.js";

/** The words of what the schedule of test parts tells, in Indonesian. */
export const INDONESIAN_PART_SCHEDULE: PartScheduleStrings = {
  untitled: "Bagian berikutnya",
  opensAt: (time) => `Dibuka pukul ${time}`,
  left: (time) => `Tinggal ${time} lagi`,
  waiting:
    "Soal pertamanya akan muncul sendiri di sini saat bagian ini dibuka.",
  opened: (part) => `${part} sudah dibuka.`,
  closedBeforeStart: (parts) =>
    `${parts} sudah ditutup sebelum Anda mulai. Tidak ada tambahan waktu untuk bagian tersebut.`,
};
