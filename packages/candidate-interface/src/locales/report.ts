/**
 * The strings of a score report, in each language: those of the report
 * itself, printed and in its PDF document, and those of its lookup page,
 * apart from those of the candidate pages, whose first load is without
 * them.
 */
import type { Language } from "./locale.ts";

/** The strings of a score report and of its lookup page. */
export interface ReportStrings {
  /** The report's heading, and the title of its document. */
  readonly title: string;
  /** Names each value the report holds. */
  readonly number: string;
  readonly organization: string;
  readonly examination: string;
  readonly name: string;
  readonly reference: string;
  readonly entryNumber: string;
  readonly completed: string;
  readonly issued: string;
  /** Heads the outcomes. */
  readonly scores: string;
  /** A date or a time, with the time zone it is in. */
  readonly inZone: (time: string, zone: string) => string;
  /** Describes the image of the QR code. */
  readonly qrCode: string;
  /**
   * How the report is verified: by the statement its QR code holds, or on
   * its lookup page alone.
   */
  readonly verified: string;
  readonly verifiedOnPage: string;
  /** Names the addresses of its lookup page and of the report keys. */
  readonly page: string;
  readonly keys: string;
  /** Saves the report's PDF document. */
  readonly download: string;
  /** The PDF document was not downloaded. */
  readonly downloadFailed: string;
  /** The name of the file of the PDF document, without its extension. */
  readonly file: (number: string) => string;
  /** Prints the report. */
  readonly print: string;
  /** The lookup page. */
  readonly lookUp: {
    readonly title: string;
    /** Says what to type in the field of the number. */
    readonly description: string;
    /** Check was pressed with no number typed. */
    readonly empty: string;
    /** Looks the number up. */
    readonly check: string;
    /** Shown while the number is looked up. */
    readonly checking: string;
    /** The report is issued, and shows what follows. */
    readonly isIssued: string;
    /** The report was withdrawn at `time`, and shows nothing more. */
    readonly withdrawn: (time: string) => string;
    /**
     * The report was signed again at `time`, after a revocation: a QR code
     * printed before verifies on this page alone.
     */
    readonly signedAgain: (time: string) => string;
    /** No report has the number. */
    readonly unknown: string;
    /** The lookup was not answered. */
    readonly unavailable: string;
  };
}

/** The strings of a score report, by language. */
export const REPORT_STRINGS: Readonly<Record<Language, ReportStrings>> = {
  en: {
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
    inZone: (time, zone) => `${time} (${zone})`,
    qrCode: "QR code of this report",
    verified:
      "Its QR code holds a signed statement of what it shows, which a reader verifies without a connection, or on its page.",
    verifiedOnPage: "It is verified on its page, which its QR code opens.",
    page: "Report page",
    keys: "Keys that verify it",
    download: "Download the PDF",
    downloadFailed:
      "The PDF could not be downloaded. Try again in a moment. If this lasts, check your network.",
    file: (number) => `Score report ${number}`,
    print: "Print",
    lookUp: {
      title: "Check a score report",
      description:
        "Type the number printed on the report: 16 letters and digits.",
      empty: "Type the number first: 16 letters and digits.",
      check: "Check",
      checking: "Checking…",
      isIssued: "This report is issued, and shows the following.",
      withdrawn: (time) =>
        `This report was withdrawn on ${time}. It shows nothing more.`,
      signedAgain: (time) =>
        `It was signed again on ${time}. A QR code printed before then no longer verifies without a connection: only this page verifies it.`,
      unknown: "No report has this number. Check it, and type it again.",
      unavailable:
        "The report could not be checked. Try again in a moment. If this lasts, check your network.",
    },
  },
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
