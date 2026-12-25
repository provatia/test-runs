import type { PartScheduleStrings } from "./locale.js";

/** The words of what the schedule of test parts tells, in Indonesian. */
export const INDONESIAN_PART_SCHEDULE: PartScheduleStrings = {
  untitled: "Bagian berikutnya",
  opensAt: (time) => `Dibuka pukul ${time}`,
  left: (time) => `Tinggal ${time} lagi`,
  waiting:
    "Soal pertamanya akan muncul sendiri di sini saat bagian ini dibuka.",
  opened: (part) =>
    `Bagian ${part === undefined ? "berikutnya" : `“${part}”`} sudah dibuka.`,
  closedBeforeStart: (parts) =>
    `Sudah ditutup sebelum Anda mulai: ${parts}. Tidak ada tambahan waktu untuk bagian tersebut.`,
};
