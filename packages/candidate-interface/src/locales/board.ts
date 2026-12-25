/**
 * The strings of the score board's page, in each language, apart from those
 * of the candidate pages, whose first load is without them.
 */
import type { Language, Message } from "./locale.ts";

/** The strings of the score board. */
export interface BoardStrings {
  /** The title of the browser's tab, and what the page is. */
  readonly title: string;
  /** What the board shows. */
  readonly explanation: string;
  /** Heads the column of the entries' numbers. */
  readonly number: string;
  /** Says that the examination is closed. */
  readonly closed: string;
  /** How many results await a mark, which the board lists last. */
  readonly awaitingMarks: (count: string) => string;
  /** Where no result is released yet. */
  readonly empty: string;
  /** Names the list of the board's pages, and each of them. */
  readonly pages: string;
  readonly page: (page: string) => string;
  /** The board is off, or its address names none. */
  readonly gone: Message;
  /** The board could not be read; the page tries again. */
  readonly unavailable: string;
  /**
   * On the start page: that the entry's number `number` and its released
   * scores appear on the board, before its address.
   */
  readonly told: (number: string) => string;
  /** On the end and result pages: the entry's number, and the link. */
  readonly yourNumber: (number: string) => string;
  readonly toBoard: string;
}

/** The strings of the score board, by language. */
export const BOARD_STRINGS: Readonly<Record<Language, BoardStrings>> = {
  en: {
    title: "Score board",
    explanation: "Released results, by entry number. This page updates itself.",
    number: "Entry number",
    closed: "This examination is closed.",
    awaitingMarks: (count) =>
      `Results that still await a mark, listed last: ${count}`,
    empty: "No result is released yet.",
    pages: "Pages",
    page: (page) => `Page ${page}`,
    gone: {
      title: "This score board is not shown",
      explanation:
        "It was turned off, or its address is not right. Ask whoever gave you the address.",
    },
    unavailable:
      "The score board could not be loaded. The page tries again by itself.",
    told: (number) =>
      `Your entry number is ${number}. Once your result is released, the number and your scores appear on a public score board, without your name. Anyone with its address can read it:`,
    yourNumber: (number) => `Your entry number: ${number}`,
    toBoard: "Open the score board",
  },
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
