/** The strings in Indonesian about any list that is entered from a file. */
import { shown } from "../indonesian.ts";
import type { ENGLISH } from "./english.ts";

export const INDONESIAN: typeof ENGLISH = {
  title: "Masukkan daftar",
  steps: "Cara memasukkan daftar",
  empty: "1. Isi daftar kosong ini",
  emptyNote: (columns) => `Berkas Excel dengan kolom ${columns}.`,
  downloadEmpty: "Unduh daftar kosong",
  filled: "2. Masukkan yang sudah diisi",
  filledNote: "Excel atau CSV.",
  own: "Daftar yang sudah ada juga bisa dipakai, dengan kolom seperti “NIS” dan “Nama Siswa”.",
  enter: "Masukkan daftar",
  reading: "Daftar sedang dibaca.",
  unreadable:
    "Tidak ada daftar yang bisa dibaca dari berkas ini. Simpan sebagai buku kerja Excel, .xlsx, lalu pilih berkas itu.",
  noRows: "Berkas ini tidak berisi baris di bawah nama kolomnya.",
  toCorrect: (count) => `${shown(count)} baris perlu dibetulkan`,
  ofLines: (count, file, taken) =>
    `Dari ${shown(count)} baris di ${file}. ${taken ?? "Belum ada yang dimasukkan."}`,
  nothingEntered: (file) => `${file} sudah dibaca. Belum ada yang dimasukkan.`,
  row: "Baris",
  column: "Kolom",
  content: "Isinya",
  accepted: "Yang bisa dimasukkan",
  others: (count) => `Dan ${shown(count)} lagi.`,
  chooseCorrected: "Pilih berkas yang sudah dibetulkan",
  missing: "Berkas harus punya kolom ini",
  once: "Hanya satu kolom yang bisa memakai judul ini",
  alsoAt: (row) => `Nomor ini juga ada di baris ${shown(row)}`,
  shortened:
    "Nomor dengan semua digitnya. Atur format kolom ini sebagai teks, lalu ketik atau tempel lagi nomornya",
  formulaError:
    "Isi yang seharusnya. Rumus di sel ini malah menghasilkan kesalahan",
  date: "Isi yang seharusnya. Spreadsheet menganggapnya tanggal. Atur format kolom ini sebagai teks, lalu ketik lagi",
  broken:
    "Grup dalam satu baris, dengan ; di antara dua grup. Ganti baris atau tab di sel ini membuat batas grupnya tidak jelas",
  quote:
    'Teks yang berisi " disimpan di antara dua tanda itu, seperti di berkas Excel',
  firstLines: "Beberapa baris pertama daftar, dan yang terakhir",
  between: (count) => `Dan ${shown(count)} lagi di antaranya.`,
  named: (name, heading) => `${name} (${heading})`,
  hidden: (count) =>
    `Termasuk ${shown(count)} baris yang disembunyikan di berkas.`,
  notRead: (parts) => `Tidak dibaca: ${parts}.`,
  unread: {
    heading: (name) => `“${name}”`,
    column: (letters) => `kolom ${letters}`,
    sheet: (name) => `lembar “${name}”`,
  },
  headings: {
    reference: "Nomor",
    name: "Nama",
    groups: "Grup",
    room: "Ruang",
    context_values: "Bagian pilihan",
    email_address: "Alamat email",
    roles: "Tugas",
    examination: "Ujian",
  },
  rules: {
    reference: "1 sampai 100 karakter, tidak diawali = + - @",
    name: "1 sampai 200 karakter, tidak diawali = + - @",
    groups:
      "Nama grup, dengan ; di antara dua grup, tidak ada yang diawali = + - @, atau kosong. Satu berkas menyebut paling banyak 1.000 grup",
    room: "1 sampai 100 karakter, tidak diawali = + - @, atau kosong",
  },
};
