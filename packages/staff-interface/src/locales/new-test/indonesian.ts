/**
 * The strings in Indonesian that only the ways to a new test and its
 * templates show.
 */
import { shown } from "../indonesian.ts";
import type { ENGLISH } from "./english.ts";

export const INDONESIAN: typeof ENGLISH = {
  ways: {
    fromTemplate: "Dari templat",
    fromScratch: "Dari nol",
    fromScratchPurpose: "Anda menentukan sendiri bagian, waktu, dan soalnya.",
  },
  templates: {
    title: "Pilih templat",
    independence: "Provatia tidak terkait dengan penyelenggara tes aslinya.",
    find: "Cari templat",
    groups: {
      civil_service: "Pegawai negeri dan sekolah kedinasan",
      higher_education: "Masuk perguruan tinggi",
      school: "Sekolah",
      school_subject: "Sekolah: satu pelajaran pilihan",
      english: "Bahasa Inggris",
      japanese_and_korean: "Bahasa Jepang dan Korea",
      indonesian: "Bahasa Indonesia",
    },
    subjects: (count) => `Tampilkan ${shown(count)} pelajaran`,
    found: (count) => `${shown(count)} templat ditemukan`,
    noneFound:
      "Tidak ada templat dengan kata itu. Templat dinamai menurut kegunaan tesnya, bukan menurut nama tesnya. Semua templat ada di sini, atau buat tesnya dari nol.",
  },
  template: {
    time: "Waktu",
    timeForAll: (time) =>
      `${time} untuk semua bagian; peserta membaginya sendiri`,
    timeInParts: (parts) =>
      `Masing-masing dari ${shown(parts)} bagian punya waktunya sendiri`,
    timeOfEach: (time) => `${time} tiap soal`,
    count: (count) => `${shown(count)} soal`,
    estimatedScores: "Skor perkiraan",
    whyEstimated:
      "Penyelenggara tes aslinya tidak mengumumkan semua yang dipakai untuk menghitungnya. Peserta juga membaca bahwa ini perkiraan.",
    contents: "Soal tesnya",
    instructions: "Halaman petunjuk, sudah tersedia",
    partsHeading: (first, last) =>
      `Bagian ${shown(first)} ${last === first + 1 ? "dan" : "sampai"} ${shown(last)}`,
    costs: (points) => `jawaban salah mengurangi ${shown(points)} poin`,
    eachGives: (least, most) =>
      `tiap pilihan bernilai ${shown(least)} sampai ${shown(most)} poin`,
    points: (given, asked) => `${shown(given)} dari ${shown(asked)} poin`,
    choose: "Pilih soal",
    chooseFor: (section) => `Pilih soal ${section}`,
    change: "Ubah",
    changeFor: (section) => `Ubah soal ${section}`,
    title: "Judul tes",
    titleDescription: "Dilihat peserta. Misalnya: Latihan April, kelas malam.",
    titleRule: "Isi judul dengan 1 sampai 200 karakter.",
    theTitle: "judul tes",
    missing: "Masih kurang",
    tooMany: "Kelebihan",
    more: (count) => `${shown(count)} lagi`,
    whole: "Semuanya lengkap.",
    create: "Buat tes",
    created: "Tes sudah dibuat.",
    createdBefore:
      "Tes ini dibuat sebelum perubahan terakhir Anda, yang masih tersimpan di templatnya. Tukar soalnya di sini, atau hapus lalu buat lagi.",
    otherScoring: "Ada soal yang penskorannya lain",
    unknownScoring: "Ada soal yang nilai jawaban salahnya tidak diketahui",
    asks: (points) => `Harus tepat ${shown(points)} poin.`,
    refused: (question) =>
      `“${question}” tidak bisa dipakai lagi di sini: soalnya sudah diubah atau dihapus. Pilih yang lain.`,
    kept: "Pilihan Anda tersimpan di browser ini. Untuk beberapa hari atau bersama rekan, pakai kumpulan soal.",
    startOver: "Buang dan mulai dari awal",
    discarded: "Pilihan Anda dibuang.",
    isGone: "sudah dihapus sejak Anda memilihnya",
    lacks: {
      everything: () => "Belum ada soal.",
      points: (count) => `kurang ${shown(count)} poin`,
      tooManyPoints: (count) => `kelebihan ${shown(count)} poin`,
      questions: (count) => `kurang ${shown(count)} soal`,
      otherScoring: (count) => `${shown(count)} soal penskorannya lain`,
    },
  },
  section: {
    title: (section) => `Soal untuk ${section}`,
    whole: "Lengkap",
    done: "Selesai",
    none: "Belum ada soal yang dipilih.",
    chosen: (count, last) => `${shown(count)} dipilih, terakhir ${last}`,
    add: "Tambah soal",
    paste: "Tempel soal",
    from: "Asal soalnya",
    questions: "Soal",
    sets: "Kumpulan soal",
    pasted: (_, section) => `Sudah dipilih untuk ${section}.`,
    isChosen: "dipilih",
    points: (points) => `${shown(points)} poin`,
    usedIn: (section) => `dipakai di ${section}`,
    noPoints: "poinnya tidak tercatat, jadi tidak bisa dihitung di sini",
    otherPoints: (points) => `di sini tiap soal harus ${shown(points)} poin`,
    scoresOtherwise: (must) =>
      `Penskorannya lain: ${must}. Buka di Soal dan ubah poinnya, atau hapus dari sini.`,
    otherKind: (kinds) => `bentuknya lain dari aslinya: ${kinds}`,
    allTaken: (places) =>
      places === 1
        ? "Satu-satunya tempat sudah terisi. Hapus soalnya untuk memilih yang lain."
        : `Ke-${shown(places)} tempat sudah terisi. Hapus satu soal untuk memilih yang lain.`,
    freePlaces: "Tempat kosong",
    place: (number, weight) =>
      weight === 1
        ? `Tugas ${shown(number)}`
        : `Tugas ${shown(number)}, dihitung ${weight === 2 ? "dua" : shown(weight)} kali`,
    asksFor: (points) => `kosong, untuk soal bernilai ${shown(points)} poin`,
    free: (places, points) =>
      `${shown(places)} tempat masih kosong, masing-masing untuk soal bernilai ${shown(points)} poin.`,
    someOfSet: (set, given, held) =>
      `${set} memberi ${shown(given)} dari ${shown(held)} soal secara acak, jadi poinnya tidak pasti. Ubah kumpulannya agar memberi semua soal.`,
    setWithoutPoints: (set) =>
      `${set} punya soal yang poinnya tidak tercatat, jadi tidak bisa dihitung di sini.`,
    setOfOtherPoints: (set, points) =>
      `Poin soal di ${set} berbeda. Di sini tiap soal harus ${shown(points)} poin.`,
    setScoredOtherwise: (set, must) =>
      `Di ${set} ada soal yang penskorannya lain: ${must}. Buka di Soal dan ubah poinnya, atau pilih yang lain.`,
    tooLongSet: (set, held, free) =>
      `${set} berisi ${shown(held)} soal, dan tinggal ${shown(free)} tempat.`,
  },
};
