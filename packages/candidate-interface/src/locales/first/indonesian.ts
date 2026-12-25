import type { FirstStrings } from "../locale.ts";

/** The Indonesian strings of the pages that the first load shows. */
export const INDONESIAN: FirstStrings = {
  product: "Provatia",
  language: "Bahasa",
  languages: { en: "English", id: "Bahasa Indonesia" },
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
      `Kode ini tidak dipakai lagi, karena Anda dipindahkan ke ujian lain. Minta kode barunya kepada pemberi kode ini. Ujiannya dibuka pada ${time}:`,
    withdrawn:
      "Anda tidak lagi terdaftar di ujian ini. Jika Anda tidak tahu alasannya, tanya pemberi kode Anda.",
    noAttemptLeft:
      "Anda sudah mengerjakan ujian ini, dan jawaban Anda tersimpan. Jika hasilnya nanti dirilis untuk Anda, kode yang sama menampilkannya.",
    terminated:
      "Ujian Anda dihentikan, dan jawaban Anda tersimpan. Anda tidak punya kesempatan lagi. Jika Anda tidak tahu alasannya, tanya pemberi kode Anda.",
    unavailable:
      "Kode ini belum bisa diperiksa. Coba lagi sebentar lagi. Jika tetap begitu, periksa jaringan Anda. Kode Anda masih ada di sini.",
    expired:
      "Sudah lebih dari 12 jam sejak kode Anda dimasukkan di sini. Masukkan lagi untuk melanjutkan.",
    safeExamBrowser:
      "Ujian ini dikerjakan di Safe Exam Browser. Buka dengan tautan di bawah, lalu masukkan kode Anda di sana.",
    openSafeExamBrowser: "Buka Safe Exam Browser",
    withoutSafeExamBrowser:
      "Jika tidak ada yang terbuka, Safe Exam Browser belum terpasang di komputer ini: beri tahu pemberi kode Anda.",
  },
  toEntry: "Masukkan kode lagi",
  refused: {
    title: "Anda tidak diterima masuk",
    explanation: "Jika Anda tidak tahu alasannya, tanya pemberi kode Anda.",
  },
  waitingElsewhere: {
    title: "Anda menunggu di halaman lain",
    explanation:
      "Kode Anda dimasukkan lagi, di tab lain atau di perangkat lain, dan Anda menunggu di sana. Jika itu bukan Anda, beri tahu pemberi kode Anda.",
  },
  admissionOver: {
    title: "Ujian ini sudah tidak dibuka",
    explanation:
      "Jika Anda sudah mengerjakannya, jawaban Anda tersimpan. Jika belum, hubungi pemberi kode Anda.",
  },
  elsewhere: {
    title: "Ujian Anda berlanjut di tempat lain",
    explanation:
      "Ujian ini dibuka di perangkat atau browser lain, jadi halaman ini tidak menampilkannya lagi. Jika itu bukan Anda, segera beri tahu pemberi kode Anda.",
  },
  closed: {
    title: "Ujian ini sudah ditutup",
    notReleased: "Hasilnya belum dirilis. Masukkan kode yang sama lagi nanti.",
    notShown:
      "Hasilnya tidak ditampilkan di sini. Pemberi kode Anda akan memberitahukannya.",
  },
  unanswered: {
    title: "Halaman ini tidak bisa dimuat",
    explanation:
      "Coba lagi sebentar lagi. Jika tetap begitu, periksa jaringan Anda. Semua jawaban yang sudah tersimpan tetap ada.",
  },
};
