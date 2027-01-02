import type { BreakStrings } from "./locale.js";

/** The words of breaks, in Indonesian. */
export const INDONESIAN_BREAKS: BreakStrings = {
  take: "Istirahat",
  cancel: "Batal istirahat",
  waiting:
    "Istirahat Anda belum dimulai. Sampai dimulai, waktu tetap berjalan.",
  overtaken:
    "Istirahat Anda tidak jadi dimulai karena tes dijeda lebih dulu. Setelah jeda, Anda bisa memintanya lagi.",
  usedUp: "Waktu istirahat habis",
  endsRecording:
    "Istirahat akan mengakhiri rekaman Anda sekarang. Yang sudah terekam untuk soal ini disimpan sebagai jawaban.",
  keepRecording: "Lanjut merekam",
  endRecording: "Akhiri dan istirahat",
  running: "Anda sedang istirahat. Waktu tes Anda tidak berkurang.",
  left: (time) => `Sisa waktu istirahat ${time}`,
  untilEnd: (time) => `Tes ditutup untuk semua peserta ${time} lagi`,
  lastMinute:
    "Waktu istirahat Anda tinggal satu menit terakhir. Setelah itu, waktu tes berjalan lagi dengan sendirinya.",
  offline:
    "Jaringan terputus. Anda bisa melanjutkan tes begitu jaringan kembali.",
  returning: "Anda sudah meminta melanjutkan tes.",
  returningOffline:
    "Jaringan terputus. Soal terbuka sendiri begitu jaringan kembali. Waktu tes mungkin sudah berjalan.",
  over: "Istirahat Anda selesai. Waktu tes sedang berjalan.",
  testLeft: (time) => `Sisa waktu tes ${time}`,
  return: "Lanjutkan tes",
};
