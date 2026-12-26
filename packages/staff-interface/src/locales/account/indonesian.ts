/** The strings in Indonesian of the screen of one's own account. */
import { shown } from "../indonesian.ts";
import type { ENGLISH } from "./english.ts";

export const INDONESIAN: typeof ENGLISH = {
  account: {
    title: "Akun Anda",
    purpose: "Bahasa, kata sandi, dan tempat Anda masuk.",
    signOut: "Keluar",
    signOutTitle: "Keluar dan kehilangan yang belum disimpan?",
    signOutConsequences:
      "Ada isian di halaman lain yang belum disimpan. Isian itu masih ada bila Anda kembali ke sana sekarang.",
    language: "Bahasa",
    browserLanguage: "Bahasa browser Anda",
    keys: "Tombol papan ketik mengerjakan tugas tombol di layar",
    keysDescription:
      "Misalnya angka yang memberi nilai. Matikan bila Anda berbicara kepada komputer, atau sering menekan tombol tanpa sengaja. Pilihan ini disimpan di browser ini.",
    passwordHeading: "Ganti kata sandi",
    currentPassword: "Kata sandi sekarang",
    newPassword: "Kata sandi baru",
    change: "Ganti kata sandi",
    changed: "Kata sandi Anda sudah diganti. Semua browser lain sudah keluar.",
    rules: {
      "/current_password": "Isi kata sandi Anda sekarang.",
      "/password": "Isi kata sandi dengan 15 sampai 128 karakter.",
      "/code": "Isi 6 angka dari aplikasi autentikator Anda.",
    },
  },
  ownSessions: {
    heading: "Tempat Anda masuk",
    purpose:
      "Keluarkan yang tidak Anda kenal, atau yang tertinggal terbuka di tempat lain.",
    browserOn: (browser, system) => `${browser} di ${system}`,
    unknown: "Browser tidak dikenal",
    current: "Yang ini",
    times: (start, last) => `Masuk: ${start}. Terakhir dipakai: ${last}.`,
    end: "Keluarkan",
    endOf: (name) => `Keluarkan ${name}`,
    endTitle: (name) => `Keluarkan ${name}?`,
    endOthers: "Keluarkan semua yang lain",
    endOthersTitle: "Keluarkan semua yang lain?",
    ended: (count) => `Sudah keluar di ${shown(count)} browser lain.`,
  },
};
