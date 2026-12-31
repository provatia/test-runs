/** The strings of the score board's page, in each language. */
import type { Language } from "./locale.ts";

/** The English strings of the score board. */
const ENGLISH = {
  title: "Score board",
  /** Shown once loading has lasted for a second. */
  reading: "Loading. If this lasts, check your network.",
  explanation: "Released results, by entry number. This page updates itself.",
  number: "Entry number",
  closed: "This examination is closed.",
  awaitingScores: (count: string) =>
    `Results awaiting a score, listed last: ${count}`,
  empty: "No result is released yet.",
  pages: "Pages",
  page: (page: string) => `Page ${page}`,
  gone: {
    title: "This score board is not shown",
    explanation:
      "It was turned off, or its address is not right. Ask whoever gave you the address.",
  },
  unavailable:
    "The score board could not be loaded. This page tries again by itself.",
};

/** The strings of the score board, by language. */
export const BOARD_STRINGS: Readonly<Record<Language, typeof ENGLISH>> = {
  en: ENGLISH,
  id: {
    title: "Papan skor",
    reading: "Sedang dimuat. Jika lama, periksa jaringan Anda.",
    explanation:
      "Hasil yang sudah dirilis, menurut nomor ujian. Halaman ini diperbarui sendiri.",
    number: "Nomor ujian",
    closed: "Ujian ini sudah ditutup.",
    awaitingScores: (count) =>
      `Hasil yang menunggu skor, di urutan terakhir: ${count}`,
    empty: "Belum ada hasil yang dirilis.",
    pages: "Halaman",
    page: (page) => `Halaman ${page}`,
    gone: {
      title: "Papan skor ini tidak ditampilkan",
      explanation:
        "Papan ini sudah dimatikan, atau alamatnya tidak tepat. Tanyakan kepada pemberi alamat ini.",
    },
    unavailable:
      "Papan skor tidak bisa dimuat. Halaman ini mencoba lagi sendiri.",
  },
};
