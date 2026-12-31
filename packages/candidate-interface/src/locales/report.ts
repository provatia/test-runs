/**
 * The strings of the lookup page of score reports, in each language, apart
 * from those of the candidate pages. The labels of what a report shows are
 * those of its PDF document too.
 */
import type { Language } from "./locale.ts";

const ENGLISH = {
  number: "Report number",
  organization: "Issued by",
  examination: "Examination",
  name: "Name",
  entryNumber: "Entry number",
  completed: "Completed on",
  issued: "Issued on",
  replaces: (number: string, day: string) =>
    `Replaces report ${number}, withdrawn on ${day}.`,
  scores: "Scores",
  lookUp: {
    title: "Check a score report",
    description:
      "Type the number printed on the report: 16 letters and digits.",
    empty: "Type the number first: 16 letters and digits.",
    check: "Check",
    checking: "Checking…",
    isIssued: "This report is issued, and shows the following.",
    withdrawn: (time: string) =>
      `This report was withdrawn on ${time}. It shows nothing more.`,
    /** After the line above, where one of the same result is issued. */
    isReplaced:
      "A newer report of the same result has taken its place. Ask whoever gave you this one for its number.",
    /** After the revocation of a report key. */
    signedAgain: (time: string) =>
      `It was signed again on ${time}. A QR code printed before then no longer verifies without a connection: only this page verifies it.`,
    unknown: "No report has this number. Check it, and type it again.",
    unavailable:
      "The report could not be checked. Try again in a moment. If this lasts, check your network.",
  },
};

export const REPORT_STRINGS: Readonly<Record<Language, typeof ENGLISH>> = {
  en: ENGLISH,
  id: {
    number: "Nomor laporan",
    organization: "Diterbitkan oleh",
    examination: "Ujian",
    name: "Nama",
    entryNumber: "Nomor ujian",
    completed: "Selesai pada",
    issued: "Diterbitkan pada",
    replaces: (number, day) =>
      `Menggantikan laporan ${number}, yang ditarik pada ${day}.`,
    scores: "Skor",
    lookUp: {
      title: "Periksa laporan skor",
      description:
        "Ketik nomor yang tercetak pada laporan: 16 huruf dan angka.",
      empty: "Ketik nomornya dulu: 16 huruf dan angka.",
      check: "Periksa",
      checking: "Memeriksa…",
      isIssued: "Laporan ini berlaku, dan memuat yang berikut.",
      withdrawn: (time) =>
        `Laporan ini ditarik pada ${time}. Tidak ada isi lain yang ditampilkan.`,
      isReplaced:
        "Laporan yang lebih baru atas hasil yang sama telah menggantikannya. Mintalah nomornya kepada orang yang memberi Anda laporan ini.",
      signedAgain: (time) =>
        `Laporan ini ditandatangani ulang pada ${time}. Kode QR yang dicetak sebelumnya tidak lagi dapat diverifikasi tanpa koneksi: hanya halaman ini yang memverifikasinya.`,
      unknown:
        "Tidak ada laporan dengan nomor ini. Periksa nomornya, lalu ketik lagi.",
      unavailable:
        "Laporan tidak bisa diperiksa. Coba lagi sebentar lagi. Jika tetap begitu, periksa jaringan Anda.",
    },
  },
};
