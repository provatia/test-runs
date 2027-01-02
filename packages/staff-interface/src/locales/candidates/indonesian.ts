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
    "Paling banyak 10.000 peserta. Peserta yang sudah ada mendapat grup di barisnya, dan keluar dari grup lain.",
  fileName: "peserta",
  toImport: (count) => `${shown(count)} peserta akan dimasukkan`,
  import: (count) => `Masukkan ${shown(count)} peserta`,
  notYet: (file) => `Belum ada yang dimasukkan dari ${file}.`,
  changedSince:
    "Seseorang mengubah peserta di daftar ini setelah Anda membukanya, jadi belum ada yang dimasukkan. Periksa apa yang kini akan diubah daftar ini, lalu lanjutkan.",
  wouldImport: {
    created: (count) => `${shown(count)} baru.`,
    renamed: (count) => `${shown(count)} berganti nama.`,
    regrouped: (count) =>
      `${shown(count)} mendapat grup di barisnya, dan keluar dari grup lain.`,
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
    `Semua hasilnya memakai nama baru.${
      reports === 0
        ? ""
        : ` ${shown(reports)} laporan skor ditarik, lalu diterbitkan lagi.`
    }`,
  replaceNamesRule:
    "Centang ini jika orangnya memang sama. Jika bukan, beri nomor lain di berkasnya.",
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
    "JPEG atau PNG. Yang disimpan salinan 400 piksel, tanpa keterangan tempat dan waktu foto diambil.",
  photoRule: "Pilih JPEG atau PNG.",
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
  photos: {
    link: "Foto",
    title: "Foto peserta",
    lead: (most) =>
      `Beri nama setiap foto dengan nomor pesertanya, misalnya 2027-0042.jpg. JPEG atau PNG, paling banyak ${shown(most)} sekaligus.`,
    choose: "Pilih foto",
    tooMany: (most, count) =>
      `Pilih paling banyak ${shown(most)} sekaligus. Ini ${shown(count)}.`,
    reading: (read, count) =>
      `${shown(read)} dari ${shown(count)} foto sudah dibaca.`,
    stored: (count) => `${shown(count)} foto sudah disimpan.`,
    leftOut: (count) => `${shown(count)} berkas tidak ikut disimpan`,
    leftOutRule: "Perbaiki, lalu pilih lagi berkas itu saja.",
    nobody: "Tidak ada peserta dengan nomor ini.",
    second: (first, name) => `Sudah ada ${first} untuk ${name}.`,
    lacking: "Belum punya foto",
    lackingNote: "Peserta yang ujiannya belum ditutup.",
    nobodyLacks: "Semua peserta yang ujiannya belum ditutup sudah punya foto.",
    toStore: (count) => `${shown(count)} foto akan disimpan`,
    toReplace: (count) => `${shown(count)} menggantikan foto lama.`,
    notYet: "Belum ada yang disimpan.",
    store: (count) => `Simpan ${shown(count)} foto`,
    storing: (stored, count) =>
      `${shown(stored)} dari ${shown(count)} foto sudah disimpan.`,
    compare: "Cocokkan wajah dan namanya",
    replaces: "Menggantikan foto lama",
  },
  copy: "Unduh semua tentang orang ini",
  copyPurpose:
    "Untuk peserta yang meminta datanya. Hasil sebuah ujian ada di dalamnya setelah dirilis.",
  erase: "Hapus semua tentang orang ini",
  eraseTitle: (name, reference) => `Hapus ${name}, ${reference}?`,
  eraseConsequences:
    "Nama, nomor, foto, dan kebutuhan khususnya dihapus, beserta kode aksesnya, catatan tentang orang ini, dan semua jawaban, nilai, hasil, dan laporan skornya: siapa pun yang memeriksa nomor laporannya tidak menemukannya lagi. Ujian yang sedang dikerjakannya berakhir tanpa hasil. Tidak bisa dikembalikan. Skor dan peringkat peserta lain tidak berubah.",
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
  memberRemoved: (name) =>
    `${name} sudah keluar dari grup, tetapi tetap terdaftar di ujian yang sudah dibuat.`,
  addMembers: "Tambah peserta",
  found: "Peserta yang ditemukan",
  add: "Tambah",
  addMember: (name) => `Tambah ${name}`,
  addShown: (count) => `Tambah semua ${shown(count)} yang tampil`,
  membersAdded: (count) =>
    count === 0
      ? "Sudah ada di grup ini."
      : `${shown(count)} peserta ditambahkan. Untuk ujian yang sudah berisi grup ini, tambahkan grupnya sekali lagi di sana.`,
};
