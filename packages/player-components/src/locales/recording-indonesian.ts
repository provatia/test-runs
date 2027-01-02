import type { RecordingStrings } from "./locale.js";

/** The words of the recording interaction, in Indonesian. */
export const INDONESIAN_RECORDING: RecordingStrings = {
  asking:
    "Jawaban Anda direkam dengan mikrofon. Izinkan saat browser meminta; perekaman dimulai setelah waktu persiapan.",
  askingUnprepared:
    "Jawaban Anda direkam dengan mikrofon. Tidak ada waktu persiapan: bersiaplah untuk berbicara, lalu izinkan mikrofon saat browser meminta.",
  impossible:
    "Halaman ini tidak dapat merekam jawaban Anda. Lanjutkan saja, dan beri tahu pemberi tes.",
  refused:
    "Jawaban Anda tidak dapat direkam tanpa mikrofon. Izinkan mikrofon untuk halaman ini di browser, lewat tanda di samping alamatnya, lalu tekan Minta lagi.",
  missing:
    "Mikrofon tidak ditemukan. Sambungkan mikrofon, atau izinkan browser memakainya di pengaturan perangkat Anda, lalu tekan Minta lagi.",
  askAgain: "Minta lagi",
  listening:
    "Dengarkan dahulu. Waktu persiapan dimulai setelah rekaman selesai.",
  listeningUnprepared:
    "Dengarkan dahulu. Tidak ada waktu persiapan: bicaralah begitu rekaman selesai.",
  playFirst:
    "Tekan Putar untuk mendengarkan dahulu. Waktu persiapan dimulai setelah rekaman selesai.",
  playFirstUnprepared:
    "Tekan Putar untuk mendengarkan dahulu. Tidak ada waktu persiapan: bicaralah begitu rekaman selesai.",
  preparing: (seconds) =>
    `Siapkan jawaban Anda. Perekaman dimulai dalam ${String(seconds)} detik.`,
  recording: (seconds) =>
    `Merekam. Bicaralah sekarang, paling lama ${String(seconds)} detik.`,
  unheard:
    "Belum ada suara yang terdengar. Bicaralah lebih keras, atau periksa mikrofon Anda. Jawaban Anda tetap direkam.",
  recorded: "Jawaban Anda sudah direkam.",
  begin: "Mulai merekam sekarang",
  end: "Selesai merekam",
  play: "Putar rekaman Anda",
  stopPlaying: "Hentikan pemutaran",
  unplayed:
    "Rekaman Anda tidak dapat diputar. Jawaban Anda tetap sudah direkam.",
  empty:
    "Tidak ada yang terekam. Periksa mikrofon Anda, lalu tekan Minta lagi untuk merekam sekali lagi.",
  unrecorded: "Tidak ada jawaban yang direkam.",
  lost: "Rekaman Anda sebelumnya tidak tersimpan, jadi Anda merekam lagi.",
  preparationLeft: "Sisa waktu persiapan",
  recordingLeft: "Sisa waktu rekam",
};
