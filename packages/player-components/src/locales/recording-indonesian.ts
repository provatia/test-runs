import type { RecordingStrings } from "./locale.js";

/** The words of the recording interaction, in Indonesian. */
export const INDONESIAN_RECORDING: RecordingStrings = {
  asking:
    "Jawaban Anda direkam dengan mikrofon. Izinkan saat browser meminta; perekaman dimulai setelah waktu persiapan.",
  askingUnprepared: (most) =>
    `Jawaban Anda direkam dengan mikrofon. Tidak ada waktu persiapan: bersiaplah untuk berbicara setelah nada pendek, paling lama ${String(most)} detik, lalu izinkan mikrofon saat browser meminta.`,
  impossible:
    "Halaman ini tidak dapat merekam jawaban Anda. Lanjutkan saja, dan beri tahu pemberi tes.",
  refused:
    "Jawaban Anda tidak dapat direkam tanpa mikrofon. Izinkan mikrofon untuk halaman ini di browser, lewat tanda di samping alamatnya, lalu tekan Minta lagi.",
  missing:
    "Mikrofon tidak ditemukan. Sambungkan mikrofon, atau izinkan browser memakainya di pengaturan perangkat Anda, lalu tekan Minta lagi.",
  askAgain: "Minta lagi",
  listening:
    "Dengarkan dahulu. Waktu persiapan dimulai setelah rekaman selesai.",
  listeningUnprepared: (most) =>
    `Dengarkan dahulu. Tidak ada waktu persiapan: bicaralah setelah nada pendek di akhir rekaman, paling lama ${String(most)} detik.`,
  playFirst:
    "Tekan Putar untuk mendengarkan dahulu. Waktu persiapan dimulai setelah rekaman selesai.",
  playFirstUnprepared: (most) =>
    `Tekan Putar untuk mendengarkan dahulu. Tidak ada waktu persiapan: bicaralah setelah nada pendek di akhir rekaman, paling lama ${String(most)} detik.`,
  playFirstBriefly: (seconds, most) =>
    `Tekan Putar untuk mendengarkan dahulu. Setelah itu Anda punya ${String(seconds)} detik untuk bersiap, lalu bicaralah setelah nada pendek, paling lama ${String(most)} detik.`,
  readyToPrepare: (seconds, most) =>
    `Tekan Mulai persiapan bila Anda siap. Setelah itu Anda punya ${String(seconds)} detik untuk bersiap, lalu bicaralah setelah nada pendek, paling lama ${String(most)} detik.`,
  ready: (most) =>
    `Tidak ada waktu persiapan. Tekan Mulai merekam sekarang bila Anda siap, lalu bicaralah setelah nada pendek, paling lama ${String(most)} detik.`,
  preparing: (seconds, most) =>
    `Siapkan jawaban Anda. Perekaman dimulai dalam ${String(seconds)} detik, dengan nada pendek. Setelah itu bicaralah, paling lama ${String(most)} detik.`,
  recording: (seconds) =>
    `Merekam. Bicaralah sekarang, paling lama ${String(seconds)} detik.`,
  unheard:
    "Belum ada suara yang terdengar. Bicaralah lebih keras, atau periksa mikrofon Anda. Jawaban Anda tetap direkam.",
  recorded: "Jawaban sudah direkam.",
  cut: "Jawaban Anda terpotong. Yang sempat Anda ucapkan tersimpan. Anda boleh menjawab lagi dari awal: setelah selesai direkam, jawaban yang baru menggantikannya.",
  answerAgain: "Jawab lagi",
  leftAgain: (most) =>
    most === 0
      ? "Tidak ada lagi waktu untuk menjawab lagi."
      : `Dalam sisa waktu, Anda dapat berbicara paling lama ${String(most)} detik.`,
  kept: "Yang Anda ucapkan sebelumnya tetap tersimpan.",
  prepare: "Mulai persiapan",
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
