/**
 * The strings of a score report, in each language: those of the report
 * itself, printed and in its PDF document, and those of its lookup page,
 * apart from those of the candidate pages, whose first load is without
 * them.
 */
import type { Language } from "./locale.ts";

/** The English strings of a score report and of its lookup page. */
const ENGLISH = {
  /** The report's heading, and the title of its document. */
  title: "Score report",
  number: "Report number",
  organization: "Issued by",
  examination: "Examination",
  name: "Name",
  reference: "Reference",
  entryNumber: "Entry number",
  completed: "Completed on",
  issued: "Issued on",
  scores: "Scores",
  inZone: (time: string, zone: string) => `${time} (${zone})`,
  qrCode: "QR code of this report",
  verified:
    "Its QR code holds a signed statement of what it shows, which a reader verifies without a connection, or on its page.",
  verifiedOnPage: "It is verified on its page, which its QR code opens.",
  page: "Report page",
  keys: "Keys that verify it",
  download: "Download the PDF",
  downloadFailed:
    "The PDF could not be downloaded. Try again in a moment. If this lasts, check your network.",
  /** The name of the file of the PDF document, without its extension. */
  file: (number: string) => `Score report ${number}`,
  print: "Print",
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
    /** After the revocation of a report key. */
    signedAgain: (time: string) =>
      `It was signed again on ${time}. A QR code printed before then no longer verifies without a connection: only this page verifies it.`,
    unknown: "No report has this number. Check it, and type it again.",
    unavailable:
      "The report could not be checked. Try again in a moment. If this lasts, check your network.",
  },
};

/** The strings of a score report, by language. */
export const REPORT_STRINGS: Readonly<Record<Language, typeof ENGLISH>> = {
  en: ENGLISH,
  id: {
    title: "Laporan skor",
    number: "Nomor laporan",
    organization: "Diterbitkan oleh",
    examination: "Ujian",
    name: "Nama",
    reference: "Nomor pendaftaran",
    entryNumber: "Nomor ujian",
    completed: "Selesai pada",
    issued: "Diterbitkan pada",
    scores: "Skor",
    inZone: (time, zone) => `${time} (${zone})`,
    qrCode: "Kode QR laporan ini",
    verified:
      "Kode QR-nya memuat pernyataan bertanda tangan atas isinya, yang dapat diverifikasi tanpa koneksi atau di halamannya.",
    verifiedOnPage:
      "Laporan ini diverifikasi di halamannya, yang dibuka oleh kode QR-nya.",
    page: "Halaman laporan",
    keys: "Kunci yang memverifikasinya",
    download: "Unduh PDF",
    downloadFailed:
      "PDF tidak bisa diunduh. Coba lagi sebentar lagi. Jika tetap begitu, periksa jaringan Anda.",
    file: (number) => `Laporan skor ${number}`,
    print: "Cetak",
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
      signedAgain: (time) =>
        `Laporan ini ditandatangani ulang pada ${time}. Kode QR yang dicetak sebelumnya tidak lagi dapat diverifikasi tanpa koneksi: hanya halaman ini yang memverifikasinya.`,
      unknown:
        "Tidak ada laporan dengan nomor ini. Periksa nomornya, lalu ketik lagi.",
      unavailable:
        "Laporan tidak bisa diperiksa. Coba lagi sebentar lagi. Jika tetap begitu, periksa jaringan Anda.",
    },
  },
};
