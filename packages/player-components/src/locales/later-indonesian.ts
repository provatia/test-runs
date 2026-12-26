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
    waits: "Tes bisa diakhiri setelah semua soal dijawab.",
    waitsTimed: "Sampai saat itu, tes berakhir sendiri ketika waktu habis.",
    waitsUntimed:
      "Bila Anda tidak tahu jawabannya, berikan yang menurut Anda paling tepat.",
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
  feedback: {
    label: "Umpan balik",
    close: "Lanjutkan",
  },
  review: {
    notOpened: "Tidak dibuka",
    notShown: "Tidak ditampilkan di sini",
    response: "Jawaban Anda",
    correct: "Jawaban benar",
    explanation: "Pembahasan",
    awaitingMarks:
      "Sebagian jawaban masih dinilai, jadi halaman ini bisa berubah.",
    awaitsMark: "Menunggu penilaian",
    score: (score, maximum) =>
      `Skor: ${score.toLocaleString("id")}${maximum === undefined ? "" : ` dari ${maximum.toLocaleString("id")}`}`,
  },
};
