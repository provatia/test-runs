import type { HighlightStrings } from "./locale.js";

/** The words of highlights and notes in Indonesian. */
export const INDONESIAN_HIGHLIGHTS: HighlightStrings = {
  choosing: "Pilih kata yang akan disorot",
  keys: "Blok kata-katanya di teks, lalu tekan Sorot lagi. Atau pilih dengan papan ketik: panah kiri dan kanan berpindah satu kata, panah atas dan bawah satu baris, dan Shift menambah pilihan. Enter menyorot, Escape berhenti.",
  highlighted: (text) => `Disorot: ${text}`,
  removed: "Sorotan dihapus.",
  full: (most) =>
    `Tidak bisa menyorot lagi: paling banyak ${most.toLocaleString("id")} sorotan.`,
  nothing: "Tidak ada teks untuk disorot.",
  named: (text) => `Sorotan “${text}”`,
  noted: (text) => `Sorotan “${text}”, dengan catatan`,
  note: "Catatan",
  noteFull: (most) =>
    `Catatan memuat paling banyak ${most.toLocaleString("id")} karakter.`,
  onDevice:
    "Catatan hanya tersimpan di perangkat ini, tidak di perangkat lain.",
  remove: "Hapus sorotan",
  close: "Tutup",
};
