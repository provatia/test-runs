/** The strings in Indonesian about candidates. */
import { shown } from "../indonesian.ts";
import type { ENGLISH } from "./english.ts";

export const INDONESIAN: typeof ENGLISH = {
  register: "Tambah peserta",
  name: "Nama",
  reference: "Nomor",
  referenceDescription:
    "Nomor yang dipakai organisasi Anda, misalnya nomor induk siswa. Tiap peserta punya nomor sendiri.",
  submit: "Tambahkan",
  rules: {
    "/name":
      "Isi nama dengan 1 sampai 200 karakter, yang tidak diawali =, +, -, atau @.",
    "/reference":
      "Isi nomor dengan 1 sampai 100 karakter, yang tidak diawali =, +, -, atau @.",
  },
  groupRules: {
    "/name":
      "Isi nama dengan 1 sampai 200 karakter, yang tidak diawali =, +, -, atau @. Jangan pakai titik koma (;), karena tanda itu memisahkan dua grup di daftar peserta.",
  },
  registered: (name) => `${name} ditambahkan.`,
  groups: "Grup",
  startsWith: "Cari awal nama atau nomor",
  hasNeeds: "punya kebutuhan khusus",
  none: "Belum ada peserta. Masukkan daftar peserta, atau tambahkan satu per satu.",
  noMatch: "Tidak ada nama atau nomor yang diawali ini.",
  importTitle: "Masukkan daftar peserta",
  importNote:
    "Paling banyak 10.000 peserta. Peserta yang sudah ada mendapat grup di barisnya.",
  fileName: "peserta",
  toImport: (count) => `${shown(count)} peserta akan dimasukkan`,
  import: (count) => `Masukkan ${shown(count)} peserta`,
  notYet: (file) => `Belum ada yang dimasukkan dari ${file}.`,
  wouldImport: {
    created: (count) => `${shown(count)} baru.`,
    changed: (count) => `${shown(count)} berubah.`,
    unchanged: (count) => `${shown(count)} sama dengan yang sudah ada.`,
  },
  imported: {
    created: (count) => `${shown(count)} ditambahkan.`,
    changed: (count) => `${shown(count)} diubah.`,
    unchanged: (count) => `${shown(count)} tetap seperti semula.`,
  },
  otherNames: (count) => `${shown(count)} nomor sudah milik orang lain di sini`,
  becomes: (before, after) => `${before} menjadi ${after}`,
  replaceNames: (count) => `Ganti nama ${shown(count)} peserta ini`,
  replaceNamesConsequence: (reports) =>
    `Semua hasil mereka memakai nama baru.${
      reports === 0
        ? ""
        : ` ${shown(reports)} laporan skor ditarik, lalu diterbitkan lagi.`
    }`,
  replaceNamesRule:
    "Centang ini jika orangnya memang sama. Jika bukan, beri mereka nomor lain di berkasnya.",
  examinationsTaken: "Ujian",
  tookNone: "Belum mengikuti ujian.",
  detailsHeading: "Nama dan nomor",
  detailsConsequence:
    "Laporan skor yang memuat nama atau nomor lama ditarik, lalu diterbitkan lagi.",
  photo: "Foto",
  photoHeld: "Fotonya disimpan.",
  noPhoto: "Belum ada foto.",
  photoShown:
    "Foto ditampilkan kepada yang menerima peserta ini, sejak sehari sebelum setiap ujian sampai ujian ditutup.",
  choosePhoto: "Pilih foto",
  photoFile:
    "JPEG atau PNG paling besar 10 MB. Yang disimpan salinan 400 piksel, tanpa keterangan tempat dan waktu foto diambil.",
  photoRule: "Pilih JPEG atau PNG paling besar 10 MB.",
  photoToStore: "Foto yang akan disimpan",
  notAPhoto: "Berkas ini tidak berisi foto.",
  storePhoto: "Simpan foto",
  replacePhoto: "Ganti foto",
  photoStored: "Fotonya disimpan.",
  removePhoto: "Hapus foto",
  removePhotoTitle: (name) => `Hapus foto ${name}?`,
  removePhotoConsequences:
    "Foto langsung dihapus. Yang menerima peserta ini tidak melihat foto sampai foto lain disimpan.",
  photoRemoved: "Fotonya dihapus.",
  copy: "Unduh semua tentang orang ini",
  copyPurpose:
    "Untuk peserta yang meminta datanya. Hasil sebuah ujian ada di dalamnya setelah dirilis.",
  erase: "Hapus semua tentang orang ini",
  eraseTitle: (name, reference) => `Hapus ${name}, ${reference}?`,
  eraseConsequences:
    "Nama, nomor, dan kebutuhan khususnya dihapus, beserta semua jawaban, nilai, dan hasilnya. Tidak bisa dikembalikan.",
  isErased: (name) => `${name} sudah dihapus, beserta semua hasilnya.`,
  groupsPurpose: "Peserta yang dimasukkan bersama, misalnya satu kelas.",
  noGroups: "Belum ada grup.",
  newGroup: "Grup baru",
  groupName: "Nama",
  createGroup: "Buat grup",
  renameGroup: "Nama grup",
  renameGroupDescription:
    "Berkas yang masih memakai nama lama akan membuat grup dengan nama itu.",
  deleteGroup: "Hapus grup",
  deleteGroupTitle: (name) => `Hapus grup ${name}?`,
  deleteGroupConsequences:
    "Peserta di dalamnya tetap ada, begitu juga ujian yang mereka ikuti. Grupnya tidak bisa dikembalikan.",
  groupDeleted: (name) => `Grup ${name} dihapus.`,
  members: "Di grup ini",
  noMembers: "Belum ada orang di grup ini.",
  remove: "Keluarkan",
  removeMember: (name) => `Keluarkan ${name}`,
  memberRemoved: (name) => `${name} sudah keluar dari grup.`,
  addMembers: "Tambah peserta",
  found: "Peserta yang ditemukan",
  add: "Tambah",
  addMember: (name) => `Tambah ${name}`,
  addShown: (count) => `Tambah semua ${shown(count)} yang tampil`,
  membersAdded: (count) =>
    count === 0
      ? "Sudah ada di grup ini."
      : `${shown(count)} peserta ditambahkan.`,
};
