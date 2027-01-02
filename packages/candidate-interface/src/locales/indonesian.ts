import { INDONESIAN as FIRST } from "./first/indonesian.ts";
import type { Strings } from "./locale.ts";
import { SCORE_STRINGS } from "./score.ts";

/** The Indonesian strings, with those of the first load. */
export const INDONESIAN: Strings = {
  ...FIRST,
  toEntry: "Masukkan kode lagi",
  refused: {
    title: "Anda tidak diterima masuk",
    explanation: "Jika Anda tidak tahu alasannya, tanya pemberi kode Anda.",
  },
  waitingElsewhere: {
    title: "Anda tidak lagi menunggu di sini",
    explanation:
      "Kode Anda sudah diganti, atau dimasukkan lagi di tab atau perangkat lain. Jika bukan Anda yang melakukannya, beri tahu pemberi kode Anda.",
  },
  admissionOver: {
    title: "Ujian ini sudah tidak dibuka",
    explanation:
      "Jika Anda sudah mengerjakannya, jawaban Anda tersimpan. Jika belum, hubungi pemberi kode Anda.",
  },
  elsewhere: {
    title: "Ujian Anda berlanjut di tempat lain",
    explanation:
      "Kode Anda sudah diganti, atau dimasukkan lagi di tab atau perangkat lain, jadi halaman ini tidak menampilkan ujian Anda lagi. Jika bukan Anda yang melakukannya, segera beri tahu pemberi kode Anda.",
  },
  scoreBoard: {
    told: (number) =>
      `Nomor ujian Anda ${number}. Setelah hasil Anda dirilis, nomor ini dan skor Anda tampil di papan skor umum, tanpa nama Anda. Siapa pun yang tahu alamatnya dapat membacanya:`,
    yourNumber: (number) => `Nomor ujian Anda: ${number}`,
    toBoard: "Buka papan skor",
  },
  otherCode: {
    title: (name) => `${name} sedang memakai halaman ini`,
    explanation:
      "Untuk masuk dengan kode lain, tutup dulu tab ini, lalu buka lagi kode itu.",
    goOn: (name) => `Lanjutkan sebagai ${name}`,
  },
  closed: {
    title: "Ujian ini sudah ditutup",
    notReleased: "Hasilnya belum dirilis. Masukkan kode yang sama lagi nanti.",
    notShown:
      "Hasilnya tidak ditampilkan di sini. Pemberi kode Anda akan memberitahukannya.",
    notTaken:
      "Belum ada yang mengerjakannya dengan kode ini, jadi tidak ada hasilnya. Tanyakan kepada pemberi kode Anda apa yang bisa dilakukan sekarang.",
  },
  attempt: {
    title: "Ujian Anda",
    end: "Akhiri ujian",
  },
  waiting: {
    title: "Menunggu dimulai",
    heading: (name) => `Tunggu sampai diterima, ${name}.`,
    explanation:
      "Pengawas akan menerima Anda sebentar lagi, lalu Anda menekan Mulai ujian.",
    resumes:
      "Pengawas akan mengizinkan Anda melanjutkan sebentar lagi. Ujian terbuka sendiri di sini, di tempat Anda berhenti, dengan semua jawaban yang sudah tersimpan.",
    timeGoesOn:
      "Kecuali pengawas menjeda ujian Anda, waktunya terus berjalan selama Anda menunggu: beri tahu pengawas bahwa Anda di sini.",
    identity: (name, reference) =>
      `${name}, ${reference}. Bukan Anda? Jangan tekan apa pun, dan beri tahu pengawas.`,
    offline: (until) =>
      `Halaman ini tidak mendapat jawaban. Tempat Anda tetap ada${until === undefined ? "" : ` sampai ${until}`}, dan halaman ini berlanjut sendiri. Jika tetap begitu, periksa jaringan Anda.`,
    offlineLate:
      "Halaman ini tidak mendapat jawaban, dan batas waktu untuk mulai sudah lewat. Beri tahu pengawas, atau pemberi kode Anda.",
  },
  serviceSuspended: {
    title: "Layanan dihentikan sementara",
    explanation:
      "Layanan penyelenggara ujian ini sedang dihentikan sementara. Tanyakan kepada pemberi kode Anda apa yang harus dilakukan. Semua jawaban yang sudah tersimpan tetap ada.",
  },
  start: {
    heading: (name) => `Anda boleh mulai, ${name}.`,
    suspendedHeading: (name) => `Mohon tunggu, ${name}.`,
    start: "Mulai ujian",
    notStarted:
      "Ujian belum bisa dimulai. Beri tahu pengawas, lalu tekan Mulai ujian lagi.",
    nothingPresented:
      "Belum ada bagian ujian yang terbuka untuk Anda. Beri tahu pengawas, lalu tekan Mulai ujian lagi.",
    suspended:
      "Ujian sedang dijeda. Halaman ini memberi tahu Anda saat ujian dilanjutkan. Setelah itu, tekan Mulai ujian.",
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
      nothingPresented:
        "Belum ada bagian ujian yang terbuka untuk Anda. Beri tahu pemberi kode ini, lalu tekan Mulai ujian lagi.",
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
      `Sekarang rekam suara Anda setelah nada pendek, paling lama ${String(seconds)} detik, lalu dengarkan. Rekaman ini tetap di perangkat ini, dan dihapus saat Anda meninggalkan halaman ini.`,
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
    moved: "Anda dipindahkan ke ujian lain.",
    allSaved: (end) => `${end} Semua jawaban Anda tersimpan.`,
    savedKept:
      "Semua jawaban yang tersimpan sebelum ujian berakhir tetap ada. Yang belum sampai saat itu tidak tersimpan.",
    askWhy: "Jika Anda tidak tahu alasannya, tanya pemberi kode Anda.",
    cutShort: "Ujian Anda berakhir lebih awal karena gangguan.",
    askWhatFollows:
      "Soal berikutnya tidak bisa dipilih. Tanyakan kelanjutannya kepada pemberi kode Anda.",
  },
  choice: {
    keep: "Pertahankan hasil",
    cancel: "Batalkan hasil",
    confirmation: "Batalkan hasil ini?",
    until: (closes) =>
      `Anda bisa memilih sampai ujian ditutup${closes === undefined ? "" : `, ${closes}`}. Bila Anda tidak memilih, hasilnya dipertahankan.`,
    consequence:
      "Hasil yang dibatalkan tidak dirilis. Pilihan ini hanya bisa diubah bila nanti ada koreksi yang mengubah skor Anda.",
    confirm: "Ya, batalkan hasil",
    back: "Kembali",
    kept: "Anda mempertahankan hasil ini.",
    cancelled: "Anda membatalkan hasil ini. Hasil ini tidak akan dirilis.",
    reopened:
      "Anda membatalkan hasil ini. Setelah itu skor ujian ini dihitung ulang, dan skor Anda berubah. Hasil ini tetap batal, kecuali Anda mempertahankannya, sekarang atau dengan kode yang sama sampai skor Anda berubah lagi.",
    tooLate:
      "Hasil ini tidak dibatalkan: ujiannya sudah ditutup, dan hasilnya dipertahankan.",
    changed:
      "Hasil ini berubah setelah Anda membacanya, jadi pilihan Anda tidak disimpan. Silakan pilih lagi.",
    scoredAgain:
      "Skor ujian ini dihitung ulang, jadi pilihan Anda tidak disimpan. Baca lagi hasil Anda, lalu pilih.",
  },
  result: {
    ...SCORE_STRINGS.id,
    title: "Hasil Anda",
    heading: (time) => `Hasil Anda pada ${time}`,
    completedAt: (time) => `Selesai pada ${time}`,
    corrected: (time) => `Hasil ini dikoreksi pada ${time}.`,
    awaitsMark: "Menunggu penilaian",
    awaitingMarks:
      "Sebagian jawaban masih dinilai, jadi hasil ini bisa berubah. Kode yang sama menampilkannya nanti.",
    stillToCome: "Menyusul",
    awaitingScore:
      "Salah satu skor Anda menyusul, jadi hasil ini bisa berubah. Kode yang sama menampilkannya nanti.",
    beingComputed: "Sedang dihitung",
    noScore: "Tidak ada skor",
    withoutScore:
      "Skor dari jawaban Anda tidak bisa dihitung. Tanyakan kelanjutannya kepada pemberi kode Anda.",
    computedAgain:
      "Skor ujian ini sedang dihitung ulang. Kode yang sama menampilkan skor Anda nanti.",
    cutShort:
      "Sebagian ujian ini berakhir lebih awal karena gangguan. Tanyakan pengaruhnya pada hasil ini kepada pemberi kode Anda.",
    rank: (rank, ranked) => `Peringkat ${rank} dari ${ranked}`,
    rankSoFar: (rank, ranked) => `Peringkat ${rank} dari ${ranked} sejauh ini`,
    rankedBy: {
      first: "Dari kesempatan pertama tiap orang.",
      last: "Dari kesempatan terakhir tiap orang.",
    },
    rankOpenUntil: (closes) =>
      `Bisa berubah sampai ujian ditutup${closes === undefined ? "" : `, ${closes}`}.`,
    rankAwaits: (count, shown) =>
      `${
        count === 0
          ? "Masih bisa berubah."
          : `${shown} hasil masih ditunggu, jadi masih bisa berubah.`
      } Kode yang sama menampilkan peringkat akhirnya nanti.`,
    rankChanged: (time) =>
      `Posisi Anda di antara yang diperingkat berubah pada ${time}.`,
    standingChanged: (time) =>
      `Peringkat Anda, atau apakah Anda masuk dalam batasnya, berubah pada ${time}.`,
    rankToCome: "Peringkat Anda menyusul. Kode yang sama menampilkannya nanti.",
    withinCut: "Anda masuk dalam batas peringkat",
    outsideCut: "Anda di luar batas peringkat",
    cutRule: (organization) =>
      `${organization} menerapkan aturan ini pada peringkat ujian ini.`,
    cutUnmet:
      "Yang dihitung hanya peserta yang juga memenuhi syaratnya selain peringkat, misalnya skor minimum untuk lulus. Anda tidak memenuhinya.",
    review: "Lihat jawaban saya",
    reviewWithSolutions: "Lihat jawaban dan pembahasan",
    attemptsLeft: (left) =>
      `Masih bisa Anda kerjakan ${String(left)} kali lagi, dengan kode yang sama.`,
    unavailable:
      "Jawaban Anda tidak bisa dibuka. Coba lagi sebentar lagi. Jika tetap begitu, periksa jaringan Anda.",
    report: "Unduh laporan skor",
    reportFile: (number) => `Laporan skor ${number}`,
    reportReplaces: (number, time) =>
      `Laporan skor ini menggantikan laporan ${number}, yang ditarik pada ${time} dan tidak berlaku lagi.`,
    reportPending: "Laporan skor diterbitkan setelah hasil ini final.",
    noReport: "Tidak ada laporan skor untuk hasil ini: ujian Anda dihentikan.",
    noReportWithoutScore: "Laporan skor tidak diterbitkan bila tidak ada skor.",
    reportUnprintable:
      "Laporan skor memuat huruf yang tidak bisa dicetak. Minta pemberi kode Anda agar huruf itu ditulis dengan huruf Latin.",
    reportWithdrawn:
      "Laporan skor ini sudah ditarik. Masukkan kode yang sama lagi untuk melihat hasil Anda yang sekarang.",
    reportFailed:
      "Laporan skor tidak bisa diunduh. Coba lagi sebentar lagi. Jika tetap begitu, periksa jaringan Anda.",
    reportElsewhere:
      "Unduh laporan skor di browser Anda sendiri, dengan kode yang sama.",
  },
  review: {
    title: "Jawaban Anda",
    toResult: "Kembali ke hasil",
  },
};
