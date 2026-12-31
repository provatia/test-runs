/** The Indonesian strings of the text editor, which load with it. */
import type { ENGLISH } from "./english.ts";

export const INDONESIAN: typeof ENGLISH = {
  toolbar: (text) => `Format ${text}`,
  styles: {
    strong: "Tebal",
    em: "Miring",
    underline: "Garis bawah",
    sup: "Superskrip",
    sub: "Subskrip",
  },
  insert: "Sisipkan",
  formula: "Rumus",
  picture: "Gambar",
  sound: "Suara",
  video: "Video",
  kept: "Dibiarkan apa adanya",
  storing: "Berkas sedang disimpan.",
  fileRule:
    "Pakai gambar JPEG atau PNG paling besar 10 MB, suara MP3, M4A, atau WAV paling besar 50 MB, atau video MP4 paling besar 95 MB.",
  describe: (number, count) =>
    count === 1 ? "Keterangan gambar" : `Keterangan gambar ${String(number)}`,
  describePurpose:
    "Apa yang terlihat di situ, bagi yang tidak bisa melihatnya.",
  describeRule:
    "Tulis apa yang terlihat di situ, bagi yang tidak bisa melihatnya.",
  decorates: (number, count) =>
    count === 1 ? "Hanya hiasan" : `Gambar ${String(number)} hanya hiasan`,
  bulletedList: "Daftar berpoin",
  numberedList: "Daftar bernomor",
  table: "Tabel",
  addRow: "Tambah baris",
  addColumn: "Tambah kolom",
  deleteRow: "Hapus baris",
  deleteColumn: "Hapus kolom",
  toggleHeaders: "Judul di baris pertama",
  deleteTable: "Hapus tabel",
  languageOfWords: "Bahasa kata yang dipilih",
  languageOfParagraph: "Bahasa paragraf ini",
  languageOfText: "Sama dengan seluruh teks",
  unreadFormula:
    "Ada bagian rumus yang belum ada atau tidak dikenal. Tekan rumusnya untuk melengkapinya, atau hapus rumusnya.",
  unmarked: "Pilih dulu kata-kata dalam satu paragraf.",
  leftOut: {
    picture: "Gambarnya tidak ikut ditempel. Sisipkan di sini dari berkasnya.",
    table: "Tabelnya tidak ikut ditempel, tetapi kata-katanya ada.",
    media:
      "Suara atau videonya tidak ikut ditempel. Sisipkan di sini dari berkasnya.",
    kept: "Bagian yang dibiarkan apa adanya di sana dimasukkan sebagai kata-katanya.",
    strike: "Coretannya tidak ikut ditempel.",
    color:
      "Warna atau stabilonya tidak ikut ditempel. Tandai kata-katanya dengan cara lain, misalnya garis bawah.",
  },
};
