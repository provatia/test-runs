import type { FirstStrings } from "../locale.ts";

/** The Indonesian strings of the pages that the first load shows. */
export const INDONESIAN: FirstStrings = {
  reading: "Sedang dimuat. Jika lama, periksa jaringan Anda.",
  entry: {
    title: "Masuk ke ujian",
    accessCode: "Kode di kartu login Anda",
    description: "Begitu kodenya lengkap, Anda langsung masuk.",
    entering: "Memeriksa kode",
    enter: "Masuk",
    retry: "Coba lagi",
    incomplete: (missing) =>
      `Kodenya terdiri dari 12 huruf dan angka. Kurang ${String(missing)} lagi.`,
    unknownCode:
      "Kode ini tidak dikenal. Periksa lagi, atau tanya pemberi kode ini.",
    notOpen: (time, room) =>
      `Giliran Anda mulai ${time}${room ? `, di ruang ${room}` : ""}. Masukkan kodenya lagi saat itu.`,
    moved: (time) =>
      `Kode ini tidak dipakai lagi, karena Anda dipindahkan ke ujian lain. Minta kode barunya kepada pemberi kode ini. Giliran Anda mulai ${time}:`,
    begins: (wait) => `Giliran Anda mulai ${wait}.`,
    withdrawn:
      "Anda tidak lagi terdaftar di ujian ini. Jika Anda tidak tahu alasannya, tanya pemberi kode Anda.",
    noAttemptLeft:
      "Anda sudah mengerjakan ujian ini, dan jawaban Anda tersimpan. Jika hasilnya nanti dirilis untuk Anda, kode yang sama menampilkannya.",
    terminated:
      "Ujian Anda dihentikan, dan jawaban Anda tersimpan. Anda tidak punya kesempatan lagi. Jika Anda tidak tahu alasannya, tanya pemberi kode Anda.",
    unavailable:
      "Kode ini belum bisa diperiksa. Coba lagi sebentar lagi. Jika tetap begitu, periksa jaringan Anda. Kode Anda masih ada di sini.",
    unknownToken:
      "Kode yang dimasukkan di sini berlaku paling lama 12 jam. Masukkan lagi untuk melanjutkan. Jika kode Anda tidak dikenal lagi, tanya pemberi kode Anda.",
    safeExamBrowser:
      "Ujian ini dikerjakan di Safe Exam Browser. Buka dengan tautan di bawah, lalu masukkan kode Anda di sana.",
    openSafeExamBrowser: "Buka Safe Exam Browser",
    withoutSafeExamBrowser:
      "Jika tidak ada yang terbuka, Safe Exam Browser belum terpasang di komputer ini: beri tahu pemberi kode Anda.",
    otherConfiguration:
      "Safe Exam Browser ini tidak dibuka untuk ujian ini. Beri tahu pemberi kode Anda.",
    otherVersion:
      "Ujian ini tidak menerima versi Safe Exam Browser ini. Beri tahu pemberi kode Anda.",
  },
  unanswered: {
    title: "Halaman ini tidak bisa dimuat",
    explanation:
      "Coba lagi sebentar lagi. Jika tetap begitu, periksa jaringan Anda. Semua jawaban yang sudah tersimpan tetap ada.",
  },
};
