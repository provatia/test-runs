/** The strings in Indonesian about any import of comma-separated values. */
import type { CsvImportStrings } from "./strings.ts";

export const INDONESIAN: CsvImportStrings = {
  title: "Impor berkas",
  rules: { "/file": "Pilih berkas yang akan diimpor." },
  importing: "Sedang diimpor.",
  faults: "Baris yang perlu diperbaiki",
  faultsDescription:
    "Belum ada yang diambil. Baris 1 adalah baris pertama setelah nama-nama kolom.",
  row: "Baris",
  column: "Kolom",
  fault: "Yang salah",
  purpose: "Seperti apa berkasnya",
  saveAs:
    "Simpan sebagai CSV UTF-8 dari spreadsheet. Baris pertamanya persis seperti di atas.",
  wholeOrNot: "Bila satu baris tidak diterima, seluruh berkas tidak diambil.",
};
