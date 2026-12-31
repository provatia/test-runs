import type { Locale, QuestionNumbers } from "./locale.js";

/** The numbers of a question, or of the questions of an item. */
function numbers({ first, last }: QuestionNumbers): string {
  return first === last
    ? String(first)
    : `${String(first)} sampai ${String(last)}`;
}

/** The question of the numbers or the title `place`, or one the page does not know. */
function question(place: QuestionNumbers | string | undefined): string {
  return typeof place === "object"
    ? `soal ${numbers(place)}`
    : place === undefined
      ? "soal sebelumnya"
      : `“${place}”`;
}

/**
 * The Indonesian locale, which `loadLocale` loads with a part of its own; a
 * module of the host's build takes it from
 * `@provatia/player-components/locales`.
 */
export const INDONESIAN: Locale = {
  language: "id",
  strings: {
    navigation: {
      label: "Pindah soal",
      previous: "Kembali",
      next: "Lanjut",
      check: "Periksa",
      endTestPart: "Lanjut ke bagian berikutnya",
      endTest: "Akhiri tes",
    },
    save: {
      saving: "Menyimpan",
      kept: "Di perangkat ini",
      saved: "Tersimpan",
      unsaved: "Tidak tersimpan",
    },
    notices: {
      noReturn:
        "Setelah lanjut dari sebuah soal, Anda tidak bisa kembali ke soal itu.",
      offline:
        "Jaringan terputus. Teruskan menjawab soal ini: jawaban Anda disimpan di perangkat ini, dan dikirim begitu jaringan kembali.",
      offlineUnstored:
        "Jaringan terputus, dan perangkat ini tidak bisa menyimpan jawaban terakhir Anda. Jangan tutup halaman ini sampai jawaban itu tersimpan.",
      offlineTimeUp:
        "Menurut jam halaman ini waktu habis, dan jaringan terputus. Jawaban yang belum tersimpan saat itu hanya dihitung jika waktu Anda bertambah. Jangan pergi dulu: cari jaringan sekarang, atau lanjutkan dari perangkat lain. Tesnya bisa berjalan terus tanpa halaman ini.",
      offlineMove:
        "Jaringan terputus. Soalnya terbuka sendiri begitu jaringan kembali. Jawaban Anda disimpan di perangkat ini.",
      offlineEnd:
        "Jaringan terputus. Pengerjaan diakhiri begitu jaringan kembali: jangan tutup halaman ini sampai saat itu. Jawaban Anda disimpan di perangkat ini.",
      slow: "Ini lebih lama dari biasanya. Jangan tutup halaman ini: prosesnya berlanjut sendiri.",
      unloaded:
        "Halaman berikutnya tidak termuat. Periksa jaringan Anda, lalu muat ulang halaman ini: jawaban Anda disimpan di perangkat ini.",
      unavailable:
        "Tes sedang sibuk sebentar. Jangan tutup halaman ini: jawaban Anda disimpan di perangkat ini, dan semuanya berlanjut sendiri sebentar lagi.",
      unavailableUnstored:
        "Tes sedang sibuk sebentar, dan perangkat ini tidak bisa menyimpan jawaban terakhir Anda. Jangan tutup halaman ini sampai jawaban itu tersimpan.",
      unavailableTimeUp:
        "Menurut jam halaman ini waktu habis, dan tes sedang sibuk. Jawaban yang belum tersimpan saat itu hanya dihitung jika waktu Anda bertambah. Jangan tutup halaman ini: prosesnya berlanjut sendiri.",
      tenantSuspended:
        "Layanan tes ini sedang dihentikan sementara, sedangkan batas waktu tetap berjalan. Jangan tutup halaman ini: jawaban Anda disimpan di perangkat ini, dan dikirim begitu layanannya kembali. Tanyakan kepada pemberi tes apa yang harus dilakukan.",
      tenantSuspendedUnstored:
        "Layanan tes ini sedang dihentikan sementara, sedangkan batas waktu tetap berjalan, dan perangkat ini tidak bisa menyimpan jawaban terakhir Anda. Jangan tutup halaman ini sampai jawaban itu tersimpan, dan tanyakan kepada pemberi tes apa yang harus dilakukan.",
      online: "Jaringan sudah kembali, dan semuanya tersimpan.",
      onlineUnsaved: "Jaringan sudah kembali.",
      timeLeft: (time) =>
        `Tinggal ${time}. Saat waktu habis, Anda tidak perlu menekan apa pun: semua jawaban yang sudah tersimpan tetap ada.`,
      question: (place) => `soal ${numbers(place)}`,
      timeLeftFor: (time, units) => `Tinggal ${time} untuk ${units}.`,
      moreTime: "Waktu Anda bertambah.",
      lessTime: "Waktu Anda berkurang.",
      ended: (units) =>
        `Waktu untuk ${units} habis. Jawaban Anda yang sudah tersimpan di sana tetap ada.`,
      unsaved: {
        closed: (place) =>
          `Perubahan terakhir Anda pada ${question(place)} tidak tersimpan, karena soalnya sudah ditutup. Yang tersimpan sebelumnya tetap ada.`,
        ended: (place) =>
          `Perubahan terakhir Anda pada ${question(place)} belum sampai saat semuanya berakhir, jadi tidak tersimpan. Yang tersimpan sebelumnya tetap ada.`,
        unconfirmed: (place) =>
          `Perubahan terakhir Anda pada ${question(place)} belum dipastikan tersimpan sebelum semuanya berakhir. Kalau belum tersimpan, perubahan itu tidak dihitung.`,
        elsewhere: (place) =>
          `Perubahan terakhir Anda pada ${question(place)} tidak tersimpan, karena soal itu juga dijawab di perangkat atau jendela lain. Yang tersimpan dari sana tetap ada.`,
        other: (place) =>
          `Perubahan terakhir Anda pada ${question(place)} tidak tersimpan. Jawab sekali lagi.`,
        comment: (place) =>
          `Yang terakhir Anda tulis di komentar untuk ${question(place)} tidak tersimpan.`,
        commentElsewhere: (place) =>
          `Yang terakhir Anda tulis di komentar untuk ${question(place)} tidak tersimpan, karena komentar itu juga diubah di perangkat atau jendela lain. Yang tersimpan dari sana tetap ada.`,
      },
      invalid:
        "Jawaban ini perlu diubah dulu sebelum lanjut. Yang perlu diubah tertulis di dekatnya.",
      held: "Jawab dulu soal ini.",
      offlineCheck:
        "Jaringan terputus. Jawaban Anda dicek begitu jaringan kembali: jangan tutup halaman ini sampai saat itu. Jawaban Anda disimpan di perangkat ini.",
      endAfterMinimumTime: (time) =>
        `Tes baru bisa diakhiri ${time} lagi. Sampai saat itu, Anda bisa melanjutkan menjawab.`,
      partAfterMinimumTime: (time) =>
        `Bagian berikutnya baru bisa dibuka ${time} lagi. Sampai saat itu, Anda bisa melanjutkan menjawab.`,
      moveAfterMinimumTime: (time) => `Anda baru bisa lanjut ${time} lagi.`,
      endAllowed: "Sekarang tes sudah bisa diakhiri.",
      partAllowed: "Sekarang bagian berikutnya sudah bisa dibuka.",
      moveAllowed: "Sekarang Anda sudah bisa lanjut.",
      unsent: (place) =>
        `Jawaban terakhir Anda untuk ${question(place)} tidak bisa dikirim. Jawab sekali lagi sebelum melanjutkan.`,
      suspended:
        "Sedang dijeda. Jawaban Anda aman, dan Anda bisa melanjutkan di sini begitu jeda selesai.",
      suspendedUnsent:
        "Sedang dijeda. Perubahan terakhir Anda belum tersimpan. Jangan tutup halaman ini sampai tersimpan: perubahan itu dikirim sendiri, paling lambat setelah jeda selesai.",
      closes: (time) => `Tes ditutup untuk semua peserta ${time} lagi.`,
      resumed: "Jeda sudah selesai. Anda bisa melanjutkan.",
    },
    item: {
      region: "Soal",
      stimuli: "Bacaan",
      timeCounts:
        "Waktu yang Anda pakai untuk soal ini ikut menentukan skornya.",
      unloaded:
        "Sebagian soal ini tidak bisa ditampilkan. Periksa jaringan Anda, lalu coba lagi. Jika tetap begitu, lanjutkan saja, dan beri tahu pemberi tes.",
      retry: "Coba lagi",
      formulaLoading: "(rumus sedang dimuat…)",
      wide: "Masih ada lanjutannya di samping. Geser ke samping untuk membacanya.",
    },
    answer: {
      label: "Jawaban",
      place: (place, count) => `Jawaban ${String(place)} dari ${String(count)}`,
      choose: "Pilih jawaban",
      none: "Belum dijawab",
      clear: "Kosongkan jawaban",
      cleared: "Jawaban dikosongkan.",
      restore: "Kembalikan jawaban",
      restored: "Jawaban dikembalikan.",
      number: "Tulis angka seperti 1500 atau 3.7.",
      notNumber:
        "Belum tersimpan: tulis angkanya saja, seperti 1500 atau 3.7, tanpa satuan dan tanpa pemisah ribuan.",
      notWhole: (example) =>
        `Belum tersimpan: tulis bilangan bulat dengan angkanya saja, seperti ${example}.`,
      twoNumbers: (whole, decimal) =>
        `Belum tersimpan: ini bisa berarti ${whole} atau ${decimal}. Tulis salah satunya.`,
    },
    constraints: {
      min_choices: "Pilih lebih banyak jawaban.",
      max_choices: "Tidak ada lagi jawaban yang dapat dipilih.",
      min_associations: "Cocokkan lebih banyak pilihan.",
      max_associations: "Tidak ada lagi pilihan yang dapat dicocokkan.",
      match_min: "Beberapa pilihan perlu dicocokkan lebih banyak.",
      match_max:
        "Sebuah pilihan dicocokkan lebih sering daripada yang diizinkan.",
      required_gap: "Isi setiap bagian kosong yang wajib dijawab.",
      min_strings: "Tulis lebih banyak jawaban.",
      max_strings: "Tulis lebih sedikit jawaban.",
      pattern_mask: "Jawaban ini tidak sesuai dengan bentuk yang diminta.",
      min_plays: "Putar media ini dulu sebelum melanjutkan.",
    },
    choice: {
      place: (place, count) => `${String(place)} dari ${String(count)}`,
    },
    order: {
      up: "Naik",
      down: "Turun",
      left: "Kiri",
      right: "Kanan",
      add: "Tambah",
      remove: "Hapus",
      choices: "Pilihan",
      answer: "Urutan",
      placed: (choice, place, count) =>
        `${choice}, ${String(place)} dari ${String(count)}`,
      untouched: "Urutan ini belum menjadi jawaban Anda.",
      take: "Jawab dengan urutan ini",
      taken: "Urutan ini menjadi jawaban Anda.",
    },
    association: {
      pairs: "Pasangan",
      joint: "dengan",
      remove: "Hapus",
      unpairable: "Keduanya tidak dapat dipasangkan.",
      matched: (choice, others) =>
        `Pilihan “${choice}” sudah dicocokkan dengan ${others}.`,
    },
    gapMatch: {
      choices: "Pilihan",
      empty: "Isian kosong",
      usedUp: "Pilihan ini sudah terpakai.",
      takenOut: (choice) => `“${choice}” dikeluarkan.`,
    },
    point: {
      label: "Titik",
      remove: "Hapus",
      at: (x, width, y, height) =>
        `${String(x)} dari ${String(width)} ke kanan, ${String(y)} dari ${String(height)} ke bawah.`,
      placed: "Titik ditempatkan.",
      removed: "Titik dihapus.",
      keys: "Tombol panah menggerakkan kursor, sepuluh langkah dengan Shift; Enter atau spasi menempatkan titik di kursor, atau menghapus titik di sana.",
    },
    upload: {
      choose: "Pilih berkas",
      reading: "Membaca berkas",
      chosen: "Terpilih:",
      refused: "Jenis berkas ini tidak diterima.",
      tooLarge: (megabytes) =>
        `Berkas ini lebih besar dari ${String(megabytes)} MB, ukuran terbesar yang bisa dikirim.`,
      unreadable: "Berkas ini tidak dapat dibaca.",
    },
    drawing: {
      keys: "Tombol panah menggerakkan pena, sepuluh langkah dengan Shift; Enter atau spasi menambahkan titik pada garis, dan Escape mengakhirinya.",
      endLine: "Akhiri garis",
      takeBack: "Batalkan garis terakhir",
      takenBack: "Garis terakhir dibatalkan.",
      loading: "Gambarnya sedang dimuat.",
    },
    endAttempt: {
      label: "Kirim jawaban ini",
    },
    counter: {
      left: (count) => `Sisa ${String(count)} karakter`,
      over: (count) => `Lebih ${String(count)} karakter`,
      characters: (count) => `${String(count)} karakter`,
      words: (count) => `${String(count)} kata`,
      hide: "Sembunyikan hitungan",
      show: "Tampilkan hitungan",
    },
    media: {
      play: "Putar",
      pause: "Jeda",
      rewind: "Putar ulang",
      plays: "Diputar",
      captions: "Takarir",
      captionsOff: "Tanpa takarir",
      audioDescription: "Deskripsi",
      refused: "Media ini tidak mulai sendiri. Tekan Putar.",
      unloaded:
        "Media ini tidak bisa dimuat. Periksa jaringan Anda, lalu tekan Putar lagi.",
      unplayable:
        "Media ini tidak bisa diputar. Pastikan headset atau pengeras suara tersambung, lalu tekan Putar lagi.",
      volume: "Volume suara",
    },
    portableCustom: {
      frame: (place) => `Jawaban ${String(place)}`,
      answer: (text) => `Jawaban Anda: ${text}`,
      invalid: "Jawaban ini tidak valid.",
      unanswered:
        "Jawaban ini tidak dapat diperiksa. Lihat sekali lagi, lalu lanjutkan.",
      unreadable:
        "Jawaban ini tidak bisa dibaca, jadi tidak tersimpan. Jawab sekali lagi. Jika tetap begitu, lanjutkan saja, dan beri tahu pemberi tes.",
      silent:
        "Bagian soal ini belum berjalan. Tunggu sebentar. Jika tetap begitu, lanjutkan saja, dan beri tahu pemberi tes.",
    },
    progress: {
      place: (place, last) => `Soal ${numbers(place)} dari ${String(last)}`,
      numbers,
      shortPlace: (place, last) => `${numbers(place)} dari ${String(last)}`,
      list: "Daftar soal",
      loading: "Daftar soal sedang dimuat.",
      unloaded:
        "Daftar soal tidak termuat. Periksa jaringan Anda, lalu tekan lagi.",
      unanswered:
        "Daftar soal tidak termuat. Periksa jaringan Anda, lalu muat ulang halaman ini: jawaban Anda disimpan di perangkat ini.",
      answered: (answered, count) =>
        `${String(answered)} dari ${String(count)} sudah dijawab`,
      tally: (answered, unanswered) =>
        `${String(answered)} dijawab, ${String(unanswered)} belum`,
      question: (place) => `Soal ${numbers(place)}`,
      answeredWith: (labels) => `sudah dijawab dengan ${labels}`,
      states: {
        answered: "sudah dijawab",
        unanswered: "belum dijawab",
        flagged: "ditandai",
      },
      flag: "Tandai",
    },
    timers: {
      label: (times) => `Sisa waktu: ${times}`,
      whole: "Seluruhnya",
      part: (number) => `Bagian ${String(number)}`,
      hide: "Sembunyikan waktu",
      show: "Tampilkan waktu",
      separator: ".",
    },
    toolbar: {
      label: "Alat bantu",
      highlight: "Sorot",
    },
    readAloud: {
      start: "Bacakan soal",
      startFeedback: "Bacakan umpan balik",
      stop: "Berhenti membacakan",
      noVoice: (language) =>
        `Perangkat ini tidak punya suara untuk ${language === undefined ? "membacakan" : `bahasa ${language}`}. Beri tahu pemberi tes.`,
    },
    masking: {
      masked: (place) => `Pilihan ${String(place)}, tersembunyi`,
      reveal: (place) => `Tampilkan pilihan ${String(place)}`,
    },
    cards: {
      download: (file) => `Unduh ${file}`,
      downloadFailed: (file) =>
        `Berkas “${file}” tidak dapat diunduh. Coba lagi.`,
      glossary: (term) => ["Definisi ", term],
    },
    player: {
      noAttempt: "Tidak ada tes untuk ditampilkan di sini.",
      awaitingStage:
        "Soal berikutnya sedang dipilih, dan akan muncul sendiri di sini.",
      timeRests: "Waktu tes Anda tidak berkurang.",
      lateStage:
        "Ini lebih lama dari biasanya. Jangan tutup halaman ini, dan beri tahu pemberi tes.",
      handedIn: "Soal ini sudah dikumpulkan dan tidak ditampilkan lagi.",
      opening:
        "Tes Anda sedang dibuka. Jika lama, periksa jaringan Anda: tes terbuka sendiri begitu jaringan kembali.",
      over: {
        ended: "Selesai.",
        time_limit_elapsed: "Waktu Anda habis.",
        terminated: "Pengerjaan Anda dihentikan.",
        delivery_ended: "Waktu untuk semua peserta habis.",
        section_cut_short: "Tes Anda berakhir lebih awal karena gangguan.",
      },
      allSaved: "Semua jawaban Anda tersimpan.",
      sending: "Jawaban terakhir Anda masih dikirim. Jangan tutup halaman ini.",
    },
  },
};
