import type { Locale } from "./locale.ts";

import { INDONESIAN as FIRST } from "./first/indonesian.ts";

/** The Indonesian locale, with the strings of the first load. */
export const INDONESIAN: Locale = {
  ...FIRST,
  strings: {
    ...FIRST.strings,
    attempt: {
      title: "Ujian Anda",
      end: "Akhiri ujian",
    },
    waiting: {
      resultReleased:
        "Setelah hasil Anda dirilis, kode yang sama menampilkannya di sini.",
      resultAtEnd: "Hasil Anda ditampilkan di sini begitu Anda selesai.",
      resultTold:
        "Hasil Anda tidak ditampilkan di sini: pemberi kode Anda akan memberitahukannya.",
      earlier: (time) => `Hasil Anda pada ${time}`,
      title: "Menunggu dimulai",
      heading: (name) => `Anda sudah masuk, ${name}.`,
      explanation:
        "Pengawas akan menerima Anda sebentar lagi. Setelah itu Anda menekan Mulai ujian, dan baru saat itu waktu Anda berjalan.",
      resumes:
        "Pengawas akan mengizinkan Anda melanjutkan sebentar lagi. Ujian terbuka sendiri di sini, di tempat Anda berhenti, dengan semua jawaban yang sudah tersimpan.",
      identity: (name, reference) =>
        `${name}, ${reference}. Bukan Anda? Jangan tekan apa pun, dan beri tahu pengawas.`,
      offline:
        "Halaman ini tidak mendapat jawaban. Tempat Anda tetap ada, dan halaman ini berlanjut sendiri. Jika tetap begitu, periksa jaringan Anda.",
    },
    serviceSuspended: {
      title: "Layanan dihentikan sementara",
      explanation:
        "Layanan penyelenggara ujian ini sedang dihentikan sementara. Tanyakan kepada pemberi kode Anda apa yang harus dilakukan. Semua jawaban yang sudah tersimpan tetap ada.",
    },
    start: {
      heading: (name) => `Anda boleh mulai, ${name}.`,
      explanation: "Waktu Anda berjalan saat Anda menekan Mulai ujian.",
      start: "Mulai ujian",
      notStarted:
        "Ujian belum bisa dimulai. Beri tahu pengawas, lalu tekan Mulai ujian lagi.",
      suspended:
        "Ujian sedang dijeda. Tekan Mulai ujian setelah ujian dilanjutkan.",
      startCodeWrong:
        "Token ini bukan yang diumumkan. Periksa lagi, atau tanya pengawas.",
      startCodeNotReleased:
        "Token belum dirilis. Tunggu sampai pengawas mengumumkannya.",
      startCode: "Token",
      announced: "Pengawas mengumumkannya di ruangan.",
      automatic: {
        identity: (name, reference) =>
          `${name}, ${reference}. Bukan Anda? Jangan tekan apa pun, dan beri tahu pemberi kode ini.`,
        notStarted:
          "Ujian belum bisa dimulai. Beri tahu pemberi kode ini, lalu tekan Mulai ujian lagi.",
      },
    },
    deviceCheck: {
      heading: {
        sound: "Uji perangkat: suara",
        sound_and_microphone: "Uji perangkat: suara dan mikrofon",
      },
      listen:
        "Pasang headset, atau besarkan pengeras suara, lalu putar suaranya. Tombol Mulai ujian muncul setelah uji ini.",
      play: "Putar suara",
      playAgain: "Putar lagi",
      soundPlaying: "Suara sedang diputar.",
      soundEnded: "Suara selesai diputar.",
      soundQuestion: "Apakah Anda mendengar suaranya?",
      heard: "Ya, terdengar",
      notHeard: "Tidak",
      speak: (seconds) =>
        `Sekarang rekam suara Anda paling lama ${String(seconds)} detik, lalu dengarkan. Rekaman ini tetap di perangkat ini, dan dihapus saat Anda meninggalkan halaman ini.`,
      record: "Rekam",
      stop: "Berhenti",
      asking: "Izinkan mikrofon saat browser meminta.",
      recording: "Merekam. Bicaralah sekarang.",
      secondsLeft: (seconds) => `Sisa ${String(seconds)} detik`,
      playingBack: "Rekaman Anda sedang diputar.",
      playedBack: "Rekaman Anda selesai diputar.",
      playBackAgain: "Putar rekaman lagi",
      voiceQuestion: "Apakah Anda mendengar suara Anda?",
      passed: {
        sound: "Suara perangkat Anda berfungsi.",
        sound_and_microphone: "Suara dan mikrofon perangkat Anda berfungsi.",
      },
      soundNotHeard:
        "Suara tidak terdengar. Pastikan headset tersambung dan volumenya cukup besar, lalu uji lagi.",
      voiceNotHeard:
        "Suara Anda tidak terdengar. Pastikan mikrofon tersambung dan menyala, lalu uji lagi.",
      refused:
        "Mikrofon tidak diizinkan. Izinkan mikrofon untuk halaman ini di browser, lewat tanda di samping alamatnya, lalu uji lagi.",
      missing:
        "Mikrofon tidak ditemukan. Sambungkan mikrofon, atau izinkan browser memakainya di pengaturan perangkat Anda, lalu uji lagi.",
      tell: "Beri tahu pengawas.",
      again: "Uji lagi",
      goOn: "Lanjutkan tanpa uji perangkat",
      skipped: "Anda melanjutkan tanpa uji perangkat.",
      automatic: { tell: "Beri tahu pemberi kode ini." },
    },
    end: {
      quitSafeExamBrowser: "Keluar dari Safe Exam Browser",
      ended: "Selesai.",
      timeElapsed: "Waktu Anda habis.",
      terminated: "Ujian Anda dihentikan.",
      over: "Ujian sudah berakhir.",
      allSaved: (end) => `${end} Semua jawaban Anda tersimpan.`,
      savedKept:
        "Semua jawaban yang tersimpan sebelum ujian berakhir tetap ada. Yang belum sampai saat itu tidak tersimpan.",
      askWhy: "Jika Anda tidak tahu alasannya, tanya pemberi kode Anda.",
      readLater:
        "Anda boleh menutup halaman ini. Untuk melihat hasil setelah dirilis, masukkan lagi kode yang sama di sini.",
      toldLater:
        "Anda boleh menutup halaman ini. Hasil Anda tidak ditampilkan di sini: pemberi kode Anda akan memberitahukannya.",
    },
    choice: {
      keep: "Pertahankan hasil",
      cancel: "Batalkan hasil",
      confirmation: "Batalkan hasil ini?",
      consequence:
        "Hasil yang dibatalkan tidak pernah dirilis, dan pilihan ini tidak bisa diubah.",
      confirm: "Batalkan hasil selamanya",
      back: "Kembali",
      kept: "Anda mempertahankan hasil ini.",
      cancelled:
        "Anda membatalkan hasil ini. Hasil ini tidak akan pernah dirilis.",
    },
    result: {
      title: "Hasil Anda",
      completedAt: (time) => `Selesai pada ${time}`,
      score: "Skor",
      of: (maximum) => `dari ${maximum}`,
      yes: "Ya",
      no: "Tidak",
      awaitsMark: "Menunggu penilaian",
      awaitingMarks:
        "Sebagian jawaban masih dinilai, jadi hasil ini bisa berubah. Kode yang sama menampilkannya nanti.",
      rank: (rank, ranked) => `Peringkat Anda: ${rank} dari ${ranked}`,
      rankFrom: (time) =>
        `Peringkat Anda ditampilkan di sini mulai ${time}, saat ujian ditutup.`,
      withinCut: "Anda masuk dalam batas peringkat",
      outsideCut: "Anda di luar batas peringkat",
      cutRule:
        "Batas peringkat menandai peringkat yang lolos ke tahap berikutnya menurut aturan program ujian ini. Ini bukan keputusan pemilik program ujian.",
      review: "Lihat jawaban saya",
      unavailable:
        "Jawaban Anda tidak bisa dibuka. Coba lagi sebentar lagi. Jika tetap begitu, periksa jaringan Anda.",
      report: "Buka laporan skor",
      reportPending: "Laporan skor diterbitkan setelah hasil ini final.",
      noReport:
        "Tidak ada laporan skor untuk hasil ini: ujian Anda dihentikan.",
      reportUnavailable:
        "Laporan skor tidak bisa dibuka. Coba lagi sebentar lagi. Jika tetap begitu, periksa jaringan Anda.",
    },
    review: {
      title: "Jawaban Anda",
      toResult: "Kembali ke hasil",
    },
  },
};
