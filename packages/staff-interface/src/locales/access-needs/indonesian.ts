/** The strings of the access needs in Indonesian. */
import { SIGN_LANGUAGES } from "../sign-languages/indonesian.ts";
import type { ENGLISH } from "./english.ts";

/** What stands beside a support that needs content of its own. */
const IN_QUESTIONS = "Tampil hanya bila soalnya memuatnya.";

export const INDONESIAN: typeof ENGLISH = {
  heading: "Kebutuhan khusus",
  none: "Tidak ada, misalnya waktu tambahan atau teks yang lebih besar.",
  purpose:
    "Berlaku di setiap ujian yang dimulai dari sekarang. Kalau suatu ujian memberinya waktu tambahan sendiri untuk sebuah batas waktu, waktu itu yang berlaku, bukan waktu tambahan dari sini.",
  ownTimes:
    "Ujian ini memberinya waktu tambahan sendiri, yang berlaku sebagai ganti waktu tambahan dari sini:",
  earlyEnds:
    "Di ujian ini semua peserta mungkin sudah harus berhenti sebelum waktu tambahan atau istirahatnya habis. Yang boleh mengubah pengaturan ujiannya bisa mengundurkan akhirnya:",
  everyoneStops: (end) => `Semua berhenti ${end}`,
  change: "Ubah kebutuhan khusus",
  save: "Simpan kebutuhan khusus",
  saved: "Kebutuhan khususnya tersimpan.",
  remove: "Hapus kebutuhan khusus",
  removed: "Kebutuhan khususnya dihapus.",
  time: "Waktu tambahan",
  timeDescription:
    "Untuk setiap batas waktu dalam ujian, kecuali yang sudah diberi waktu tambahan sendiri.",
  times: {
    none: "Tidak ada",
    quarter: "Tambah seperempat",
    half: "Tambah setengah",
    double: "Dua kali lipat",
    share: "Persentase lain",
    minutes: "Sejumlah menit",
    unlimited: "Tanpa batas waktu",
  },
  share: "Waktu tambahan, dalam persen",
  shareDescription: "50 berarti tambah setengah.",
  shareRule: "Isi angka mulai dari 0.",
  minutes: "Menit yang ditambahkan ke setiap batas waktu",
  minutesRule: "Isi bilangan bulat mulai dari 0.",
  breaks: "Boleh beristirahat",
  breaksDescription:
    "Peserta menjeda tes dan kembali sendiri. Lamanya diatur di ujian.",
  interfaceLanguage: "Bahasa tombol dan pesan",
  interfaceLanguageDescription: "Soal tetap dalam bahasanya sendiri.",
  ownChoice: "Seperti biasa",
  more: (given) =>
    given === 0
      ? "Dukungan lainnya"
      : `Dukungan lainnya, ${String(given)} diberikan`,
  start: (support) => `${support}: cara mulai`,
  starts: {
    active: "Menyala sejak awal",
    offered: "Boleh dinyalakan peserta",
  },
  supports: {
    "text-appearance": { label: "Teks lebih besar" },
    "high-contrast": { label: "Kontras tinggi" },
    spoken: {
      label: "Pembacaan nyaring",
      description: "Suara dari browser peserta membacakan soal.",
    },
    "screen-reader": {
      label: "Memakai pembaca layar",
      description:
        "Rekaman menunggu sampai peserta menekan Putar, jadi tidak mulai saat pembaca layarnya berbicara.",
    },
    magnification: {
      label: "Semuanya lebih besar",
      description: "Termasuk gambar.",
    },
    "invert-display-polarity": { label: "Teks terang di latar gelap" },
    "line-reader": {
      label: "Penanda baris",
      description: "Pita menandai baris yang sedang dibaca.",
    },
    "layout-single-column": {
      label: "Satu kolom",
      description: "Bacaan berada di atas soalnya, tidak di sampingnya.",
    },
    "answer-masking": {
      label: "Pilihan tertutup",
      description: "Peserta membuka pilihan satu per satu.",
    },
    "spell-checker-on-screen": { label: "Pemeriksa ejaan" },
    "note-taking-on-screen": { label: "Catatan pada teks yang disorot" },
    "glossary-on-screen": {
      label: "Penjelasan kata",
      description: IN_QUESTIONS,
    },
    "keyword-translation": {
      label: "Terjemahan kata",
      description: IN_QUESTIONS,
    },
    captions: { label: "Takarir video", description: IN_QUESTIONS },
    transcript: {
      label: "Transkrip suara dan video",
      description: IN_QUESTIONS,
    },
    "sign-language": { label: "Bahasa isyarat", description: IN_QUESTIONS },
  },
  oneOfTwo: (other) =>
    `Hanya satu dari keduanya yang bisa dipilih. Hapus dulu centang “${other}”.`,
  fontSize: "Ukuran teks, dalam poin",
  fontSizeDescription: "Tanpa dukungan ini ukurannya 12.",
  zoom: "Berapa kali lebih besar",
  aboveZeroRule: "Isi angka di atas 0.",
  language: "Bahasa",
  chooseLanguage: "Pilih bahasa",
  languageRule: "Pilih bahasanya.",
  signLanguages: SIGN_LANGUAGES,
  phrases: {
    quarter: "waktu tambah seperempat",
    half: "waktu tambah setengah",
    double: "waktu dua kali lipat",
    share: (percent) => `waktu tambah ${percent}%`,
    minutes: (minutes) => `tambah ${String(minutes)} menit`,
    unlimited: "tanpa batas waktu",
    breaks: "boleh beristirahat",
    interfaceLanguage: (languages) => `tombol dan pesan dalam ${languages}`,
    inLanguage: (support, language) => `${support} (${language})`,
    mayTurnOn: (supports) => `boleh menyalakan: ${supports}`,
  },
  alsoStated: "Dokumen PNP juga memuat:",
  alsoProhibited: "Dokumen PNP juga mematikan:",
  kept: "Ini tetap disimpan saat kebutuhannya diubah.",
  document: "Dokumen PNP",
  documentPurpose:
    "Berkas dari sistem lain yang memuat kebutuhan khusus. Isinya menggantikan yang di atas.",
  documentFile: "Berkas XML, paling besar 64 KiB.",
  documentRule: "Pilih dokumen PNP menurut profil QTI 3.",
  addDocument: "Tambahkan dokumen",
  replaceDocument: "Ganti dokumen",
};
