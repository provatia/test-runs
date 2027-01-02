/** The strings in Indonesian that only the item bank shows. */
import { INDONESIAN as SHARED, shown } from "../indonesian.ts";
import type { ENGLISH } from "./english.ts";

const { typed, essay, spoken, gaps, words } = SHARED.content.questionKinds;

export const INDONESIAN: typeof ENGLISH = {
  questionKinds: {
    one_answer: "Pilihan ganda, satu jawaban",
    several_answers: "Pilihan ganda, beberapa jawaban",
    statements: "Pernyataan",
    typed,
    essay,
    spoken,
    pairs: "Menjodohkan",
    gaps,
    words,
    places: "Memilih tempat pada gambar",
    labels: "Memberi label pada gambar",
    parts: "Soal berbagian",
  },
  contentPage: {
    created: (day) => `dibuat ${day}`,
    change: "Ubah",
    changePassage: "Ubah bacaan",
    addQuestion: "Tambah soal",
    makeLike: "Buat soal lain seperti ini",
    explanation: "Pembahasan",
    testsListening:
      "Suaranya menguji kemampuan mendengar: peserta yang tidak bisa mendengarnya tidak mendapat penggantinya.",
    savedMeanwhile: (yours, theirs) =>
      `Versi Anda adalah versi ${String(yours)}. Sementara itu versi ${String(theirs)} disimpan, dan tetap ada:`,
  },
  used: {
    heading: "Dipakai di mana",
    nowhere: "Belum dipakai di tes mana pun.",
    itsQuestions: "Soal-soalnya",
    noQuestion: "Belum ada soal tentang bacaan ini.",
    forTheNext: "Untuk ujian berikutnya",
    reached:
      "Tes tetap memakai versi saat tes itu dibuat. Ubah tesnya lalu simpan untuk memakai versi terbaru.",
    reachedByPassage:
      "Soal menampilkan versi terbaru di tes yang dibuat atau diubah mulai sekarang.",
    holds: (versions) => `Versi ${versions}`,
    keeps: (versions) => `Masih memakai versi ${versions}`,
    examinations: (count) => `${String(count)} ujian`,
    changeTest: "Ubah tes",
    changeSet: "Ubah kumpulan",
    of: (action, title) => `${action}: ${title}`,
    setFirst: (sets) => `Mengambilnya dari ${sets}: ubah dulu kumpulan soalnya`,
    examinationsOf: "Ujian dengan soal ini",
    noneOnPage: "Tidak ada di halaman ini.",
    examinationsOfPassage: "Ujian dengan bacaan ini",
    keptEarlier: "Ujian yang tetap memakai versi sebelumnya",
    keptAsPublished:
      "Semuanya tetap berjalan seperti saat diterbitkan, dengan batas waktu, urutan, dan petunjuk versi itu. Hitung ulang hanya mengambil penilaian, soal, dan bacaan yang sudah dibetulkan, tidak yang lain. Ujian lain yang dibuat seperti ujian itu memakai versi terbaru. Setelah ujian yang pertama ditutup, halamannya memasukkan semua yang belum mengerjakannya ke ujian baru itu, dengan kode baru.",
    makeLike: "Buat ujian lain seperti ini",
    useCorrected: "Pakai soal yang sudah dibetulkan",
    usePassage: "Pakai bacaan yang sudah diperbaiki",
    reachesWhoBegins: (version) =>
      `Yang mulai dari sekarang membaca versi ${String(version)}. Yang sudah mulai tetap memakai versi saat mereka mulai, dan tidak ada skor yang berubah.`,
    reachesExaminations: (version) =>
      `Skor semua yang sudah mulai dihitung dengan versi ${String(version)}. Peserta yang belum mulai mendapat versi yang sudah diperbaiki.`,
    byAdministrator: "Administrator yang melakukannya.",
    withoutRightAnswer:
      "Bila tidak ada jawaban yang benar, semua bisa mendapat poinnya.",
    rescore: "Hitung ulang",
    useVersion: (version) => `Pakai versi ${String(version)}`,
    opens: (moment) => `Mulai ${moment}`,
    unclosed: "Belum ditutup",
    released: "Hasil sudah dirilis",
    unreleased: "Hasil belum dirilis",
    started: (count) =>
      count === 0
        ? "Belum ada yang mulai"
        : `${shown(count)} orang sudah mulai`,
    annulled: "Dianulir: semua dapat poinnya",
    annul: "Semua dapat poinnya",
    annulOf: (title) => `Semua dapat poinnya di “${title}”`,
    annulment: {
      title: (title, points) =>
        `Semua dapat ${points === undefined ? "poinnya" : `${shown(points)} poin`} di “${title}”?`,
      reaches:
        "Apa pun jawabannya, semua yang mendapat soal ini mendapat poinnya.",
      released:
        "Hasilnya sudah dirilis, jadi mereka langsung melihat skor barunya.",
      stillWriting: (count) =>
        `${shown(count)} orang masih mengerjakan, dan mendapatnya setelah selesai.`,
      keepsQuestion: "Soalnya tidak berubah, hanya poinnya.",
      comparesCandidates:
        "Yang membandingkan peserta satu sama lain, misalnya peringkat atau skor baku, dihitung ulang: yang menjawab soal ini dengan benar bisa turun, dan yang salah bisa naik.",
      leavesEngineScore:
        "Skor yang dihitung mesin CAT, misalnya kemampuan, tidak ikut berubah. Hasil ujian lalu menampilkan skor siapa saja itu, dan apa yang perlu dilakukan.",
      reason: "Alasan",
      reasonDescription:
        "Misalnya \u201cPilihan B dan C sama-sama benar\u201d. Staf membacanya di setiap hasil.",
      give: (count, points) =>
        `Beri ${points === undefined ? "poinnya" : `${shown(points)} poin`} ke ${shown(count)} orang`,
      done: (title) =>
        `Semua yang mendapat soal ini di “${title}” mendapat poinnya.`,
      doneBefore: (title) =>
        `Semua yang mendapat soal ini di “${title}” sudah diberi poinnya.`,
      rules: { "/reason": "Isi alasan 1 sampai 500 karakter." },
      scoredNow: (versions) =>
        `Skor ujian ini sekarang dihitung dengan versi ${versions} soal ini.`,
      refusals: {
        marked: {
          title: "Poin soal ini diberikan oleh penilai",
          remedy: "Betulkan setiap nilainya di hasil ujian.",
        },
        no_highest_score: {
          title: "Tidak jelas berapa poin soal ini",
          remedy:
            "Penilaiannya harus memberi poin saja, tanpa angka lain, dan menyebutkan poin paling banyak. Ubah soalnya begitu, lalu hitung ulang ujian dengan versi itu. Setelah itu semua bisa mendapat poinnya.",
        },
      },
      toResults: "Buka hasil ujian",
      close: "Tutup",
    },
  },
  notChanged: {
    reasons: {
      slider:
        "Soal ini tidak bisa diubah di sini, karena peserta menjawabnya dengan menggeser penunjuk.",
      drawing:
        "Soal ini tidak bisa diubah di sini, karena peserta menjawabnya dengan menggambar.",
      upload:
        "Soal ini tidak bisa diubah di sini, karena peserta menjawabnya dengan berkas.",
      program:
        "Soal ini tidak bisa diubah di sini, karena peserta menjawabnya di program tersendiri.",
      weight:
        "Soal ini tidak bisa diubah di sini, karena tingkat kesulitannya diukur dengan isi yang sekarang.",
      other:
        "Isinya tidak bisa diubah di sini, karena ada bagian yang akan hilang.",
    },
    works: "Di tes tetap berfungsi seperti biasa.",
    remedy: "Untuk memperbaikinya, ubah di program asalnya, lalu impor lagi.",
  },
  itemBank: {
    newQuestion: "Soal baru",
    newTest: "Tes baru",
    writeQuestion: "Tulis soal",
    pasteQuestions: "Tempel soal",
    pastePurpose: "Salin banyak soal sekaligus dari dokumen atau spreadsheet.",
    beginning:
      "Belum ada isinya. Tulis soal pertama Anda, lihat seperti yang akan dilihat peserta, lalu masukkan ke tes.",
    existing: "Sudah punya soal?",
    import: "Impor paket",
    newPassage: "Tulis bacaan",
    passagePurpose: "Teks yang dipakai beberapa soal sekaligus.",
    importPurpose: "Dari sistem ujian lain, berupa paket QTI 3.",
    testFromTemplate: "Tes baru dari templat",
    templatePurpose:
      "Bagian, waktu, dan penskorannya sudah jadi. Anda mengisi soalnya.",
    kinds: {
      item: "Soal",
      test: "Tes",
      section: "Kumpulan soal",
      stimulus: "Bacaan",
    },
    tests: "Tes",
    items: "Soal",
    sections: "Kumpulan soal",
    stimuli: "Bacaan",
    qtiIdentifier: "Pengenal QTI",
    versions: "Versi",
    topicDescription: "Agar mudah ditemukan lagi. Kosongkan jika tidak perlu.",
    topicRules: { "/topic": "Isi topik paling banyak 100 karakter." },
    noMatch: "Tidak ada judul yang memuat ini.",
    chosen: (count) =>
      count === 0
        ? "Pilih soal yang akan diekspor."
        : `${shown(count)} soal dipilih`,
    exportSome: "Ekspor beberapa soal",
    exportChosen: "Ekspor yang dipilih",
    rules: { "/items": "Pilih paling banyak 1.000 soal." },
    fileDescription: "Paket QTI 3: berkas ZIP, paling besar 128 MiB.",
    importing:
      "Sedang diimpor. Paket besar perlu beberapa menit: biarkan halaman ini terbuka.",
    importRules: { "/file": "Pilih paket yang akan diimpor." },
    unreadPackage:
      "Ini bukan paket QTI 3 yang bisa dibaca, atau terlalu besar. Pilih berkas ZIP seperti yang disimpan program pembuatnya.",
    sameNames: {
      pairs: "Nama yang sama",
      identifier: "Nama",
      inPackage: "Di paket",
      here: "Di sini",
      more: (count) => `Dan ${shown(count)} lagi.`,
      inUse: () => "Nama berikut sudah dipakai di sini.",
      titledAlike:
        "Judulnya sama, jadi belum tentu soalnya juga sama. Buka yang ada di sini, lalu bandingkan dengan isi paketnya.",
      opensBeside: "Judul di kolom “Di sini” terbuka di tab baru.",
      question: "Apakah ini soal yang sama?",
      notYet: (count, name) =>
        `Belum ada yang diimpor: ${shown(count)} nama ${name === "" ? "di paket ini" : `dengan “${name}”`} sudah dipakai di sini, untuk isi yang berbeda.`,
      same: "Soal yang sama, dalam versi lain",
      sameDescription:
        "Yang ada di sini mendapat versi ini. Ujian tetap memakai versinya.",
      others: "Soal lain, hanya namanya yang sama",
      othersDescription:
        "Disimpan di samping yang ada di sini, dengan nama paket di depan namanya.",
      name: "Nama paket",
      nameDescription:
        "Bila versi sebelumnya dari paket ini diimpor dengan sebuah nama, isi nama itu lagi: pengenal QTI setiap soalnya diawali nama itu, di “Dokumen QTI” pada halaman soalnya. Spasi menjadi “-”, dan nama yang diawali angka mendapat “_” di depannya.",
      nameMissing: "Isi nama yang memuat huruf atau angka.",
      nameRule: "Isi nama selain yang sudah dipakai.",
      noName:
        "Paket ini tidak bisa diberi nama, dan tidak ada yang disimpan: tesnya memanggil sebuah bagian dengan nama bagian itu sendiri, di tempat-tempat di bawah. Di sana tertulis bahwa bagian itu tidak ada di tesnya, karena nama paket mengubah nama bagian itu. Pembuat paketnya perlu memakai nama yang diberikan tes itu kepada bagian tersebut. Bila ternyata soalnya sama, pilihlah jawaban itu.",
    },
    imported: (count) => `${shown(count)} isi sudah diimpor.`,
    nothingNew: "Tidak ada yang baru: semua isi paket ini sudah ada di sini.",
    storedHeading: "Isi paketnya",
    broughtBack: (count) => `${shown(count)} kembali ke versi lama`,
    broughtBackWarning:
      "Paket ini lebih lama daripada yang ada di sini, dan membatalkan perubahan sesudahnya. Bila perubahannya benar, lihat versi yang digantikan, lalu buat lagi perubahannya.",
    isAgain: (earlier) => `Sama dengan versi ${String(earlier)}`,
    replacedVersion: (version) => `Lihat versi ${String(version)}`,
    replacedVersionOf: (version, title) =>
      `Lihat versi ${String(version)} dari ${title}`,
    unchanged: "Tidak berubah, sudah ada di sini",
    toCheck: (count) => `${shown(count)} perlu diperiksa`,
    rest: "Isi lainnya",
    faults: {
      scores_nobody: "Tidak ada peserta yang bisa mendapat poin",
      unmatched_key:
        "Kuncinya memuat jawaban yang tidak bisa diberikan siapa pun",
      companion_materials: "Peserta tidak mendapat alat bantunya",
    },
    wrongKeys: {
      unknown: "Kuncinya menunjuk pilihan yang tidak ada",
      unmade:
        "Kuncinya memuat pasangan yang tidak bisa dibuat, mungkin karena terbalik",
      excess:
        "Kuncinya memuat lebih banyak jawaban daripada yang boleh diberikan peserta",
    },
    unknownOptions: (values, options, place) =>
      `${values}, padahal pilihannya ${options} (${place}).`,
    unmadePairs: (values, place) => `${values} (${place}).`,
    mostAnswers: (most, place) => `Paling banyak ${shown(most)} (${place}).`,
    keyRemedy:
      "Untuk memperbaikinya, ubah soalnya, lalu tentukan jawaban yang benar.",
    excessRemedy:
      "Untuk memperbaikinya, ubah soalnya: naikkan banyaknya yang dipilih, atau kurangi jawaban yang benar.",
    notGiven:
      "Provatia tidak menampilkan ini kepada peserta. Bagikan di ruang ujian, atau masukkan ke dalam soalnya:",
    materials: {
      calculator: "Kalkulator",
      rule: "Penggaris",
      protractor: "Busur derajat",
      digital_material: "Dokumen",
      physical_material: "Benda",
    },
    materialNamed: (material, title) => `${material}, ${title}`,
    laterVersion: "Ini versi lama. Yang terbaru",
    putInNewTest: () => "Masukkan ke tes baru",
    useInExamination: "Pakai untuk ujian",
    export: "Ekspor",
    testTimeLimit: "Batas waktu tes",
    leastTime: (time) => `paling sedikit ${time}`,
    noTimeLimit: "Tidak ada",
    partHeading: (number, part) => `Bagian ${String(number)}: ${part}`,
    navigation: "Cara peserta berpindah soal",
    timeLimit: "Batas waktu",
    section: "Bagian",
    presented: (presented, held) =>
      `${shown(presented)} dari ${shown(held)}, dipilih acak`,
    atMost: (held) => `paling banyak ${shown(held)}`,
    cannotRun:
      "Sebagian isinya dibuat untuk sistem lain, dan Provatia tidak dapat menjalankannya. Isinya disimpan, dan diekspor apa adanya, tetapi tidak ada pratinjaunya, dan ujian yang memuatnya tidak dapat diterbitkan.",
    extensions: {
      "qti-custom-interaction": "Sebuah soal",
      "qti-custom-operator": "Sebuah langkah penskoran",
      "qti-ordering": "Urutan soal sebuah bagian",
      "qti-selection": "Pemilihan soal sebuah bagian",
    },
    extensionAt: (extension, place, title) =>
      `${extension} ${place}${title === undefined ? "" : ` dalam “${title}”`}`,
    unreachedEntries: (outcome, entries) =>
      `Tabel ${outcome} tidak pernah memakai yang ditulis untuk ${entries}, karena baris sebelumnya sudah mengambil semua skor itu. Tabel batas bawah dimulai dari batas tertinggi.`,
    hiddenEntries: (variable, answers) =>
      `Pemetaan ${variable} tidak pernah memberikan poin untuk ${answers}, karena baris sebelumnya sudah mengambil semua jawaban itu. Baris yang membedakan huruf besar ditulis sebelum yang tidak membedakannya.`,
    outcomes: "Skor",
    outcome: "Skor",
    minimum: "Terkecil",
    maximum: "Terbesar",
    notDeclared: "Tidak dinyatakan",
    scoredBy: "Skor diberikan oleh",
    scorers: {
      response_processing: "Tesnya sendiri",
      human: "Penilai",
      external_machine: "Program lain",
    },
    documentHeading: "Dokumen QTI",
    delete: "Hapus",
    deleteTitle: (title) => `Hapus “${title}”?`,
    deleteConsequences: (versions) =>
      versions === 1
        ? "Ini hilang selamanya. Ekspor dulu bila mungkin masih Anda perlukan."
        : `Seluruh ${String(versions)} versinya hilang selamanya. Ekspor dulu bila mungkin masih Anda perlukan.`,
    isDeleted: (title) => `“${title}” sudah dihapus.`,
    changedBeforeDeletion:
      "Isinya berubah setelah Anda membukanya, jadi belum dihapus. Halaman ini menampilkan yang sekarang: lihat dulu, lalu hapus lagi.",
    deletedAfterPreview:
      "Sedang dihapus. Pratinjau atau ujian terhapus yang memakainya dibersihkan dulu.",
    keptByPreview:
      "Belum dihapus, karena pratinjau atau ujian terhapus yang memakainya masih dibersihkan. Hapus lagi sebentar lagi.",
    usedByExaminations: "Ujian yang memakainya",
    usedByNoneNow: "Sudah tidak ada.",
    usedByTests: "Tes yang memakainya",
    usedByQuestions: "Soal dan kumpulan soal yang memakainya",
    usedByDeliveries: "Penyajian program lain yang memakainya",
    preview: "Pratinjau",
    previewTitle: (title) => `Pratinjau “${title}”`,
    previewPurpose:
      "Inilah yang dilihat peserta. Jawaban Anda di sini tidak disimpan.",
    previewStarting: "Sedang dimulai.",
    previewCompleted: "Anda sudah sampai di akhir.",
    previewTestEnd:
      "Yang dikatakan tes itu sendiri di akhirnya, misalnya siapa yang lulus, dibaca peserta di atas jawaban mereka, dan hanya bila ujiannya mengizinkan mereka membaca jawaban itu.",
    previewDeleted: "Pratinjau ini berakhir, karena isinya sedang dihapus.",
    previewAgain: "Mulai lagi",
    previewOptions: "Atur konteks",
    previewStart: "Mulai",
  },
  questionSet: {
    make: "Buat kumpulan soal",
    purpose:
      "Soal yang dipakai bersama oleh beberapa tes. Perbaiki sekali di sini; tiap tes tetap memakai versinya sampai tesnya Anda ubah.",
    title: "Judul kumpulan soal",
    unnamed: "kumpulan ini",
    instructions: "Dibaca peserta bersama setiap soal kumpulan ini.",
    save: "Simpan kumpulan soal",
    saved: "Kumpulan soal sudah disimpan.",
    itsQuestions: "Soal di dalamnya",
    all: "Tiap peserta mendapat semuanya, sesuai urutan ini.",
    allShuffled: "Tiap peserta mendapat semuanya, diacak.",
    some: (given, held) =>
      `Tiap peserta mendapat ${shown(given)} dari ${shown(held)} soal, sesuai urutan ini.`,
    someShuffled: (given, held) =>
      `Tiap peserta mendapat ${shown(given)} dari ${shown(held)} soal, diacak.`,
    add: "Tambah kumpulan soal",
    found: "Kumpulan soal yang ditemukan",
    none: "Belum ada kumpulan soal.",
    isCutOff:
      "Penyimpanan versi ini terputus, jadi tidak bisa dipakai di tes mana pun. Ubah lagi kumpulan soal ini untuk menyimpan versi yang utuh.",
    isImported: (title) =>
      `“${title}” berasal dari paket, di dalam tesnya sendiri, dan tidak bisa ditambahkan ke tes lain.`,
    rules: {
      items: "Tambahkan 1 sampai 200 soal.",
      select:
        "Isi bilangan bulat dari 1 sampai banyaknya soal di kumpulan ini, atau kosongkan.",
      placed:
        "Kumpulan soal ini sudah tidak ada, atau tes ini sudah memakainya. Hapus, atau pilih versi lain.",
      withoutMaximum:
        "Ada soal di kumpulan ini yang tidak menyebutkan poin tertingginya, atau kumpulan ini sudah tidak ada atau sudah dipakai tes ini. Hapus, pilih versi lain, atau pilih Poin di pengaturan tes.",
    },
  },
  answers: {
    mustGive: (least, most) =>
      least > 0
        ? `di sini tiap pilihan harus punya poinnya sendiri, dari ${shown(least)} sampai ${shown(most)}`
        : least < 0
          ? `di sini jawaban benar harus bernilai ${shown(most)} poin, dan jawaban salah mengurangi ${shown(-least)}`
          : "di sini jawaban salah tidak boleh bernilai atau mengurangi poin",
    areUnknown: "nilai jawaban salahnya tidak diketahui",
  },
  exchange: {
    offer: "Tukar soal",
    refusals: {
      test_changed:
        "Tes ini sudah berubah setelah Anda membukanya, jadi perubahan Anda belum disimpan. Sekarang soalnya ditampilkan seperti adanya: periksa, lalu simpan lagi.",
    },
    purpose: (version) =>
      `Tes ini tetap memakai bagian, waktu, dan cara menilainya. Soal penggantinya masuk ke versi ${String(version)}. Ujian yang sudah dibuat tetap memakai versinya.`,
    points: (points) => `${shown(points)} poin`,
    ofQuestionSet:
      "Ini bagian dari kumpulan soal, yang di sini tetap apa adanya.",
    exchange: "Tukar",
    exchangeTitle: (title) => `Tukar “${title}”`,
    inPlaceOf: (title) => `Menggantikan “${title}”`,
    laterVersion: (later, held) =>
      `Versi ${String(later)} menggantikan versi ${String(held)}`,
    notCompared:
      "Salah satu dari kedua soal ini tidak menyebutkan semua penskorannya, jadi keduanya tidak dibandingkan. Pastikan penskorannya sama.",
    putBack: "Kembalikan",
    putBackTitle: (title) => `Kembalikan “${title}”`,
    isPutBack: (title) => `“${title}” kembali ke tempatnya.`,
    pickerTitle: (title) => `Pengganti untuk “${title}”`,
    hasLater: (latest, held) =>
      `Soal ini sudah diubah: tes memakai versi ${String(held)}, dan yang terbaru versi ${String(latest)}.`,
    isAgain: (latest, earlier) =>
      `Versi ${String(latest)} sama lagi dengan versi ${String(earlier)}.`,
    useVersion: (version) => `Pakai versi ${String(version)}`,
    use: "Pakai",
    useTitle: (title) => `Pakai “${title}”`,
    isTaken: "sudah ada di tes",
    noPoints: "poinnya tidak tercatat",
    mustGive: (points) => `di sini harus ${shown(points)} poin`,
    otherPoints: (title, points, before) =>
      `“${title}” ${points === undefined ? "tidak menyebutkan poinnya" : `bernilai ${shown(points)} poin`}, sedangkan soal yang digantikan ${shown(before)} poin. Poinnya harus sama.`,
    scoresOtherwise: (title, must) =>
      `Penskoran “${title}” lain dari soal yang digantikan: ${must}.`,
    takesPlace: (title, before) => `“${title}” menggantikan “${before}”.`,
    count: (count) =>
      count === 0
        ? "Belum ada soal yang ditukar."
        : `${shown(count)} soal ditukar.`,
    none: "Belum ada soal yang ditukar. Tukar dulu satu soal, lalu simpan.",
    takesPassages: () =>
      "Versi yang disimpan juga memakai bacaan yang sudah diperbaiki",
    notTaken: (title) =>
      `“${title}” tidak bisa dipakai lagi. Tukar dengan soal lain.`,
    saved: (version) => `Versi ${String(version)} tersimpan.`,
  },
  assembly: {
    assemble: "Tes dari nol",
    purpose:
      "Pilih soal dan urutkan. Tesnya bisa diubah nanti: ujian tetap memakai versi yang sudah diberikan.",
    revise: "Ubah",
    reviseTitle: (title) => `Ubah “${title}”`,
    revisePurpose: (version) =>
      `Anda mulai dari versi ${String(version)}, yang tetap seperti sekarang. Ujian yang sudah dibuat tetap memakai versinya.`,
    title: "Judul tes",
    navigation: "Cara peserta berpindah soal",
    navigations: {
      nonlinear: {
        label: "Bebas",
        description: "Ke soal mana saja, dengan urutan apa saja.",
      },
      linear: {
        label: "Berurutan",
        description: "Dari satu soal ke soal berikutnya, tanpa kembali.",
      },
    },
    explanations: "Kapan peserta membaca pembahasan",
    explanationsWhen: {
      after_test: {
        label: "Setelah tes",
        description: "Bersama jawabannya, jika ujiannya menampilkannya.",
      },
      after_each_item: {
        label: "Setelah tiap soal",
        description:
          "Selama tes, begitu peserta mengirim tiap jawaban, apa pun yang ditampilkan ujiannya. Soal yang memberi langkah berikutnya setelah dijawab memerlukan ini.",
      },
    },
    timeLimit: "Batas waktu",
    timeLimitDescription:
      "Dalam menit, misalnya 100, atau menit dan detik, misalnya 42:30. Kosongkan jika tanpa batas.",
    leastTime: "Waktu paling cepat",
    leastTimeDescription:
      "Sebelum itu peserta tidak bisa menyelesaikan tes. Dalam menit, misalnya 30, atau menit dan detik, misalnya 42:30. Kosongkan jika tidak ada.",
    instructions: "Petunjuk",
    testInstructions: "Dibaca peserta bersama setiap soal tes ini.",
    sectionInstructions: "Dibaca peserta bersama setiap soal bagian ini.",
    answering: {
      triesAtEach: "Berapa kali tiap soal boleh dijawab",
      tries: (count) =>
        count === 0 ? "Berapa kali pun" : `${shown(count)} kali`,
      needsAnswers: "Setiap soal wajib dijawab lengkap",
      mayComment: "Peserta boleh menulis komentar",
      others:
        "Sistem lain memberi tes ini aturan menjawab yang lain. Aturan itu tetap berlaku.",
    },
    said: {
      navigations: {
        nonlinear: "bebas berpindah soal",
        linear: "soal berurutan",
      },
      scoreScales: { out_of_100: "skor dari 100", points: "skor dalam poin" },
      scoresOf: {
        total: "peserta melihat totalnya",
        section: "peserta melihat skor tiap bagian",
        topic: "peserta melihat skor tiap topik",
        passed: "peserta hanya melihat lulus atau tidaknya",
      },
      passScore: (score) => `lulus mulai ${score}`,
      explained: "pembahasan setelah tiap soal",
      leastTime: (time) => `selesai paling cepat ${time}`,
      instructed: "dengan petunjuk",
      givenAll: "semua soal",
      givenSome: (given, held) => `${given} dari ${shown(held)} soal`,
      inThisOrder: "sesuai urutan ini",
      shuffled: "diacak",
      tries: (count) =>
        count === 0
          ? "boleh mencoba berkali-kali"
          : `${shown(count)} kali menjawab`,
      complete: "wajib dijawab lengkap",
      commented: "boleh berkomentar",
      closesBefore: "tidak bisa kembali ke bagian sebelumnya",
      otherRules: "ada aturan menjawab lain",
      isUsual: "seperti biasa",
    },
    scoreScale: "Skor tes",
    scoreScales: {
      out_of_100: {
        label: "Dari 100",
        description:
          "Poin peserta dibanding poin tertinggi, misalnya 26 dari 35 menjadi 74,29.",
      },
      points: {
        label: "Poin",
        description: "Jumlah poin dari semua soal.",
      },
    },
    passScoreOutOf100: "Skor minimal untuk lulus, dari 100",
    passScore: "Poin minimal untuk lulus",
    passScoreDescription:
      "Disebut juga nilai ambang batas atau passing grade. Peserta lalu membaca apakah mereka lulus. Kosongkan jika tes ini tidak punya batas lulus.",
    sectionPassScore: "Poin minimal untuk lulus bagian ini",
    sectionPassScoreDescription:
      "Disebut juga nilai ambang batas atau passing grade. Yang poinnya kurang tidak lulus tes. Peserta yang melihat totalnya juga melihat skor bagian ini dan batasnya. Kosongkan jika tidak ada.",
    passLabel: "Tulisan tentang kelulusan bagi peserta",
    passLabelDescription:
      "Tertulis sebelum Ya atau Tidak di hasil mereka. Kalau kosong, mereka membaca “Lulus” dalam bahasa mereka sendiri.",
    proposed: { total: "Total", withoutTopic: "Lainnya" },
    scoresShown: "Skor yang dilihat peserta",
    scoresOf: {
      total: "Totalnya",
      section: "Total dan skor tiap bagian",
      topic: "Total dan skor tiap topik",
      passed: "Hanya lulus atau tidaknya",
    },
    noTopics: "Belum ada soal bertopik di sini.",
    ofTopic: (topic, count) => `${topic}: ${shown(count)} soal`,
    ofNoTopic: (count) => `tanpa topik: ${shown(count)} soal`,
    withoutTopicLabel: "Nama bagi soal tanpa topik",
    withoutTopicDescription:
      "Peserta membacanya di samping topik, agar jumlah skornya pas.",
    sectionTimeLimit: "Batas waktu bagian",
    sectionTimeLimitDescription:
      "Dalam menit, misalnya 100, atau menit dan detik, misalnya 42:30. Kosongkan jika tidak punya batas waktu sendiri.",
    closesBefore: "Peserta tidak bisa kembali ke bagian sebelumnya",
    closesBeforeDescription:
      "Bagian ini baru terbuka setelah bagian sebelumnya selesai, dan yang sebelumnya itu lalu tertutup.",
    questions: "Soal",
    sections: "Bagian tes",
    sectionNumber: (number) => `Bagian ${String(number)}`,
    thisTest: "tes ini",
    addSection: "Tambah bagian",
    sectionTitle: "Judul bagian",
    sectionTitleDescription: "Dilihat peserta.",
    sectionSettings: "Pengaturan bagian",
    itemSettings: "Pengaturan soal",
    testSettings: "Pengaturan tes",
    itemsOf: (section) => `Soal di ${section}`,
    deletedItem: "Soal yang sudah dihapus",
    noItems: "Belum ada soal.",
    itemsHeld: (count, points) =>
      points === undefined
        ? `${shown(count)} soal`
        : `${shown(count)} soal, ${shown(points)} poin`,
    addItems: "Tambah soal",
    addItemsTo: (section) => `Tambah soal ke ${section}`,
    stopAdding: "Selesai menambah",
    stopAddingTo: (section) => `Selesai menambah ke ${section}`,
    pickerTitle: (section) => `Soal untuk ${section}`,
    add: "Tambah",
    addItem: (title) => `Tambah “${title}”`,
    addShown: (count) => `Tambah semua ${shown(count)} yang tampil`,
    added: (title) => `“${title}” ditambahkan.`,
    addedTogether: (count) => `${shown(count)} soal ditambahkan.`,
    isTaken: "sudah ditambahkan",
    closePreview: "Tutup pratinjau",
    versionOf: (title) => `Versi “${title}”`,
    latestVersion: "Versi terbaru",
    version: (version) => `Versi ${String(version)}`,
    toSection: "Ke bagian lain",
    toNumber: "Ke nomor tertentu",
    moveItem: (where, title) => `${where}: ${title}`,
    moveToSection: "Bagian",
    moveToNumber: "Nomor",
    moveHere: "Pindahkan ke sini",
    movedToSection: (name, place, section) =>
      `“${name}” sekarang nomor ${String(place)} di ${section}.`,
    remove: "Hapus",
    removeItem: (title) => `Hapus “${title}”`,
    removed: (title) => `“${title}” dihapus.`,
    shuffle: "Acak urutannya untuk tiap peserta",
    select: "Sajikan sebagian saja: berapa",
    selectDescription:
      "Dipilih secara acak untuk tiap peserta. Kosongkan untuk menyajikan semua. Pisahkan soal mudah dan soal sulit di bagian atau kumpulan soal sendiri-sendiri, lalu undi dari masing-masing: bila dicampur, undian menentukan siapa yang mendapat soal mudah.",
    removeSection: "Hapus bagian ini",
    removeSectionNamed: (section) => `Hapus bagian ini: ${section}`,
    summary: (sections, items) =>
      `${sections > 1 ? `${shown(sections)} bagian, ` : ""}${shown(items)} soal.`,
    submitNew: "Buat tes",
    submitRevision: (version) => `Simpan versi ${String(version)}`,
    sending: "Sedang disimpan.",
    saved: "Tes sudah disimpan.",
    rules: {
      settings: {
        "/title": "Isi judul dengan 1 sampai 200 karakter.",
        "/time_limit_seconds":
          "Isi menit, misalnya 100, atau menit dan detik, misalnya 42:30, sampai 24 jam, atau kosongkan.",
        "/least_time_seconds":
          "Isi menit, misalnya 10, atau menit dan detik, misalnya 0:25, tidak lebih dari batas waktunya, atau kosongkan.",
        "/instructions":
          "Pakai kata, daftar, tabel, dan rumus yang lengkap saja, atau persingkat petunjuknya.",
        "/pass_score":
          "Isi poin berupa angka dengan paling banyak 2 desimal, tidak lebih dari poin tes, atau kosongkan.",
        "/score_scale":
          "Sebagian peserta bisa hanya mendapat soal tanpa poin. Pilih Poin, atau tambahkan soal yang memberi poin.",
        "/pass_label": "Isi paling banyak 100 karakter.",
        "/scores_shown":
          "Peserta membaca paling banyak 20 skor. Pilih totalnya saja, atau kurangi bagian atau topiknya.",
        "/scores_shown/without_topic_label":
          "Isi nama dengan 1 sampai 100 karakter.",
        "/parts":
          "Satu tes berisi paling banyak 1.000 soal dalam paling banyak 100 bagian. Peserta tidak bisa kembali ke bagian sebelumnya di paling banyak 49 di antaranya.",
      },
      title: "Isi judul dengan 1 sampai 200 karakter.",
      timeLimit:
        "Isi menit, misalnya 100, atau menit dan detik, misalnya 42:30, sampai 24 jam, atau kosongkan.",
      passScoreOutOf100:
        "Isi angka paling besar 100, dengan paling banyak 2 desimal, atau kosongkan.",
      sectionPassScore:
        "Isi poin berupa angka dengan paling banyak 2 desimal, tidak lebih dari poin bagian, atau kosongkan.",
      instructions:
        "Pakai kata, daftar, tabel, dan rumus yang lengkap saja, atau persingkat petunjuknya.",
      items: "Tambahkan setidaknya satu soal.",
      select:
        "Isi bilangan bulat dari 1 sampai jumlah soal di bagian ini, atau kosongkan.",
      item: "Soal ini sudah tidak ada. Hapus, atau pakai versi lain.",
      itemWithoutMaximum:
        "Soal ini tidak menyebutkan poin tertingginya, atau sudah tidak ada. Hapus, pakai versi lain, atau pilih Poin di pengaturan tes.",
    },
  },
};
