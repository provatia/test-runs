/**
 * The strings of the score board's page, in each language, apart from those
 * of the candidate pages, whose first load is without them.
 */
import type { Language } from "./locale.ts";

/** The English strings of the score board. */
const ENGLISH = {
  title: "Score board",
  explanation: "Released results, by entry number. This page updates itself.",
  number: "Entry number",
  closed: "This examination is closed.",
  awaitingMarks: (count: string) =>
    `Results that still await a mark, listed last: ${count}`,
  empty: "No result is released yet.",
  pages: "Pages",
  page: (page: string) => `Page ${page}`,
  gone: {
    title: "This score board is not shown",
    explanation:
      "It was turned off, or its address is not right. Ask whoever gave you the address.",
  },
  unavailable:
    "The score board could not be loaded. The page tries again by itself.",
  /** On the start page, before the address of the board. */
  told: (number: string) =>
    `Your entry number is ${number}. Once your result is released, the number and your scores appear on a public score board, without your name. Anyone with its address can read it:`,
  /** On the end and result pages, with the link to the board. */
  yourNumber: (number: string) => `Your entry number: ${number}`,
  toBoard: "Open the score board",
};

/** The strings of the score board, by language. */
export const BOARD_STRINGS: Readonly<Record<Language, typeof ENGLISH>> = {
  en: ENGLISH,
  id: {
    title: "Papan skor",
    explanation:
      "Hasil yang sudah dirilis, menurut nomor ujian. Halaman ini diperbarui sendiri.",
    number: "Nomor ujian",
    closed: "Ujian ini sudah ditutup.",
    awaitingMarks: (count) =>
      `Hasil yang masih menunggu penilaian, di urutan terakhir: ${count}`,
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
    told: (number) =>
      `Nomor ujian Anda ${number}. Setelah hasil Anda dirilis, nomor ini dan skor Anda tampil di papan skor umum, tanpa nama Anda. Siapa pun yang tahu alamatnya dapat membacanya:`,
    yourNumber: (number) => `Nomor ujian Anda: ${number}`,
    toBoard: "Buka papan skor",
  },
};
