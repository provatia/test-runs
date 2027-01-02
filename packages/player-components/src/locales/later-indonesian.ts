import type { LaterStrings } from "./locale.js";

/** The words of the components that no first question needs, in Indonesian. */
export const INDONESIAN_LATER: LaterStrings = {
  check: {
    open: (unanswered, flagged) => {
      if (unanswered === 0) {
        return `${String(flagged)} soal ditandai`;
      }
      const open = `${String(unanswered)} soal belum dijawab`;
      return flagged === 0 ? open : `${open}, ${String(flagged)} ditandai`;
    },
    complete: "Semua soal sudah dijawab",
    early: "Masih ada soal berikutnya",
    mayFollow: "Mungkin masih ada soal berikutnya",
    earlier: (next: string) =>
      `Untuk melihatnya, buka soal sebelumnya, lalu pilih “${next}” di sana.`,
    last: "Ini soal terakhir",
    lastUnanswered: "Soal ini belum Anda jawab",
    openQuestion: "Buka",
    final: "Setelah diakhiri, jawaban tidak bisa diubah lagi.",
    finalEarly:
      "Jika diakhiri sekarang, soal-soal itu tetap tidak terjawab, dan jawaban Anda tidak bisa diubah lagi.",
    finalPart: "Setelah itu, Anda tidak bisa kembali ke soal-soal ini.",
    waits:
      "Tes bisa diakhiri setelah semua soal dijawab. Bila Anda tidak tahu jawabannya, berikan yang menurut Anda paling tepat.",
    waitsOrTime:
      "Tes bisa diakhiri setelah semua soal dijawab. Tes juga berakhir sendiri saat waktu habis.",
    goOn: "Lanjut tanpa menjawab",
    back: "Kembali ke soal",
    backToLast: "Kembali ke soal",
  },
  comment: {
    label: "Komentar Anda tentang soal ini",
    save: "Simpan komentar",
    saved: "Komentar tersimpan",
    tooLong: "Komentar ini terlalu panjang untuk disimpan.",
    refused: "Komentar tidak dapat disimpan.",
  },
  submission: {
    check: "Cek jawaban saya",
    left: (checks: number) => `Sisa kesempatan: ${String(checks)}`,
    last: "Anda bisa mengeceknya satu kali. Setelah itu, jawaban Anda tidak bisa diubah lagi.",
    again: (checks) =>
      `Ubah jawaban Anda untuk mengeceknya lagi.${checks === undefined ? "" : ` Sisa kesempatan: ${String(checks)}`}`,
    lastAgain:
      "Ubah jawaban Anda untuk mengeceknya sekali lagi. Setelah itu, jawaban Anda tidak bisa diubah lagi.",
    final: "Jawaban Anda tidak bisa diubah lagi.",
    checked: "Jawaban Anda sudah dicek.",
    checkedBefore:
      "Yang sudah dicek adalah jawaban Anda sebelum diubah, bukan yang baru.",
    notChecked: "Jawaban Anda belum dicek karena tes dijeda lebih dulu.",
    notDone: "Yang Anda minta belum muncul karena tes dijeda lebih dulu.",
  },
  feedback: {
    label: "Umpan balik",
    close: "Lanjutkan",
    readAloud: "Bacakan umpan balik",
  },
  review: {
    notOpened: "Tidak dibuka",
    notShown: "Tidak ditampilkan di sini",
    response: "Jawaban Anda",
    correct: "Jawaban benar",
    right: "Jawaban Anda, benar",
    explanation: "Pembahasan",
    annulled: "Soal ini dianulir: semua peserta mendapat poinnya.",
    awaitingMarks:
      "Sebagian jawaban masih dinilai, jadi halaman ini bisa berubah.",
    awaitsMark: "Menunggu penilaian",
    score: (score, maximum) =>
      `Skor: ${score.toLocaleString("id")}${maximum === undefined ? "" : ` dari ${maximum.toLocaleString("id")}`}`,
  },
};
