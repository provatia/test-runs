import type { SupportStrings } from "./locale.js";

/** The names of the supports, and the words of their cards, in Indonesian. */
export const INDONESIAN_SUPPORTS: SupportStrings = {
  "high-contrast": "Kontras tinggi",
  "layout-single-column": "Satu kolom",
  "line-reader": "Penanda baris",
  "answer-masking": "Penyembunyian pilihan",
  captions: "Takarir",
  "long-description": "Deskripsi panjang",
  "additional-directions": "Petunjuk tambahan",
  "audio-description": "Deskripsi audio",
  braille: "Huruf Braille",
  "glossary-on-screen": "Glosarium",
  "keyboard-directions": "Petunjuk papan ketik",
  "keyword-translation": "Terjemahan",
  "linguistic-guidance": "Panduan bahasa",
  "sign-language": "Bahasa isyarat",
  "simplified-graphics": "Gambar sederhana",
  "simplified-language-portions": "Bahasa sederhana",
  tactile: "Panduan taktil",
  transcript: "Transkrip",
  spoken: "Pembacaan nyaring",
  "screen-reader": "Putar rekaman sendiri",
  "spell-checker-on-screen": "Pemeriksa ejaan",
  "note-taking-on-screen": "Catatan",
  cards: {
    download: (file) => `Unduh ${file}`,
    downloadFailed: (file) =>
      `Berkas “${file}” tidak dapat diunduh. Coba lagi.`,
    glossary: (term) => ["Definisi ", term],
  },
};
