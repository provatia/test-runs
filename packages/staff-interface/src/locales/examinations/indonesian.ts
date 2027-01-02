/** The strings in Indonesian that only the examinations show. */
import { shown } from "../indonesian.ts";
import type { ENGLISH } from "./english.ts";

/** Between which numbers a score may be, or nothing. */
function bounds(minimum?: string, maximum?: string): string {
  if (minimum === undefined) {
    return maximum === undefined ? "" : ` paling besar ${maximum}`;
  }
  return maximum === undefined
    ? ` paling kecil ${minimum}`
    : ` dari ${minimum} sampai ${maximum}`;
}

export const INDONESIAN: typeof ENGLISH = {
  examinations: {
    now: "Sekarang",
    next: "Berikutnya",
    done: "Selesai",
    nothingNow: "Tidak ada yang perlu Anda kerjakan sekarang.",
    create: "Ujian baru",
    none: "Belum ada ujian.",
    noTest: "Ujian memerlukan tes. Buat dulu tesnya.",
    noTestYet: "Belum ada tes. Minta penyusun soal membuatnya.",
    unscannedFiles:
      "Berkas dari peserta tidak diperiksa dari virus. Perlindungan di komputer Anda yang harus melakukannya.",
    refresh: "Muat ulang",
    findPerson: "Cari nama atau nomor",
    nobody: "Tidak ada orang di sini.",
    nobodyFound: "Tidak ada yang bernama atau bernomor itu di sini.",
    makeTest: "Tes baru",
    importTest: "Impor tes",
    noCandidate: "Ujian memerlukan peserta. Tambahkan sekarang.",
    isDraft: "Belum terbit.",
    openUntil: (time) => `Dibuka sampai ${time}.`,
    neverOpened: "Tidak sempat dibuka.",
    startsNobody:
      "Tidak ada lagi yang bisa mulai. Ujian tertutup setelah tidak ada yang mengerjakan lagi.",
    waiting: (count) => `${shown(count)} orang menunggu`,
    toMark: (count) => `${shown(count)} jawaban belum dinilai`,
    toRelease: (count) => `${shown(count)} hasil siap dirilis`,
    awaitScore: (count) =>
      `${shown(count)} hasil masih menunggu nilai atau skor`,
    keysInDoubt: (count) => `Kunci ${shown(count)} soal mungkin salah`,
    cohortRefused: (reason) => `Skor kohortnya tidak dapat dihitung: ${reason}`,
    finish: "Selesaikan",
    shareCodes: "Bagikan kode",
    openInvigilation: "Awasi ujiannya",
    mark: "Nilai",
    release: "Rilis",
    results: "Hasil",
    ofExamination: (action, title) => `${action}: ${title}`,
    stages: {
      draft: "Belum terbit, jadi belum ada yang bisa masuk.",
      published: "Sudah terbit.",
      marking: "Sudah ditutup.",
      releasing: "Sudah ditutup.",
      checking: "Sudah ditutup.",
      awaiting: "Sudah ditutup.",
      scoring: "Sudah ditutup, dan skor kohortnya tidak dapat dihitung.",
      done: "Sudah ditutup.",
    },
    cohortScores: "Skor kohort",
    nobodyEntered: "Belum ada pesertanya.",
    nobodyInRoom: "Belum ada peserta di ruang Anda.",
    codesReady: (count) =>
      `${shown(count)} peserta bisa masuk begitu dibuka, masing-masing dengan kodenya.`,
    codesUnused: (count) =>
      `${shown(count)} peserta bisa masuk, masing-masing dengan kodenya. Belum ada yang masuk.`,
    nobodyWaits: "Tidak ada yang menunggu diterima.",
    enterAlone:
      "Peserta masuk cukup dengan kodenya. Tidak perlu ada yang menerima.",
    stillTaking: (count, isEndless) =>
      `${shown(count)} peserta masih mengerjakan${isEndless ? ", tanpa batas waktu" : ""}.`,
    peopleWait: (count) => `${shown(count)} orang menunggu`,
    lookAndRelease: "Lihat dan rilis",
    checkKeys: "Periksa kuncinya",
    everything: "Semua tentang ujian ini",
    entries: "Peserta ujian ini",
    accessCodes: "Kode akses",
    settings: "Pengaturan",
    sentence: [
      "Ujikan",
      { blank: "test" },
      "kepada",
      { blank: "takers" },
      ",",
      { blank: "day" },
      "pukul",
      { blank: "time" },
      ",",
      { blank: "length" },
      ". Yang dilihat peserta setelah dirilis:",
      { blank: "reads" },
      ".",
    ],
    whichTest: "tes apa",
    whom: "siapa",
    whomRule: "Pilih siapa pesertanya.",
    later: "Pilih nanti",
    laterChosen: "yang saya pilih nanti",
    findTest: "Cari judul tes",
    noSuchTest: "Tidak ada tes dengan judul itu.",
    testMade: (name, time) =>
      `dibuat${name === undefined ? "" : ` oleh ${name}`}, ${time}`,
    noGroup: "Belum ada grup. Berkas berisi peserta akan membuatnya.",
    enterGroups: "Masukkan daftar peserta",
    findGroup: "Cari nama grup",
    noSuchGroup: "Tidak ada grup dengan nama itu.",
    allGroups: (count) => `Pilih semua ${shown(count)} grup`,
    groupCount: (count) => `${shown(count)} grup`,
    anotherDay: "Hari lain",
    anotherTime: "Jam lain",
    anotherLength: "Menit",
    anotherLengthRule: (most) =>
      `Isi bilangan bulat dari 1 sampai ${shown(most)}.`,
    lasting: (length) => `selama ${length}`,
    until: (time) => `sampai ${time}`,
    lastDay: "Sampai akhir tanggal",
    lastDayRule: "Isi tanggal yang memang ada, dan tidak sebelum pembukaan.",
    startsUntil: (time) => `Peserta bisa mulai sampai ${time}.`,
    goesOn: "Yang sudah mulai mengerjakan sampai waktunya sendiri habis.",
    everyoneStops: (end) => `Semua berhenti ${end}, selesai atau belum.`,
    endless:
      "Tes ini tanpa batas waktu keseluruhan: tanpa waktu berhenti bersama, ujian tetap terbuka sampai peserta terakhir selesai.",
    stopEveryone: (end) => `Hentikan semua ${end}`,
    hoursPassed:
      "Waktu ini sudah lewat, jadi tidak ada yang bisa mulai. Pilih waktu lain.",
    moreSettings: "Pengaturan lain",
    submitCreate: "Buat ujian",
    notEntered: (groups) =>
      `Ujiannya sudah dibuat, tetapi ${groups} belum masuk. Tambahkan pesertanya di sini.`,
    notEnteredOfOtherRooms: (groups) =>
      `Ujiannya sudah dibuat, tetapi ${groups} belum masuk, karena sebagian pesertanya ada di ruang yang tidak ditugaskan kepada Anda. Minta administrator memasukkannya.`,
    offers: "Tesnya",
    changePurpose:
      "Skor dan jawaban mana yang dilihat peserta, serta peringkatnya, bisa diubah sampai hasil pertama dirilis.",
    title: "Judul",
    usualTitle: (title) => `Dilihat peserta. Bila dikosongkan: ${title}`,
    test: "Tes",
    testVersion: "Versi tes",
    attemptLimit: "Berapa kali tiap peserta boleh mengikuti",
    opensAt: "Dibuka",
    closesAt: "Tidak ada yang mulai setelah",
    closesAtDescription: (isUntimed) =>
      `Yang sudah mulai mengerjakan sampai ${isUntimed ? "selesai" : "waktunya sendiri habis"}, atau sampai semua berhenti.`,
    endsAt: "Semua berhenti",
    endsAtDescription:
      "Berapa pun sisa waktunya. Kosongkan bila tidak ada batas bersama.",
    breakMinutes: "Paling lama istirahat setiap peserta, dalam menit",
    breaksOfWhom: "Untuk peserta yang kebutuhan khususnya memberi istirahat.",
    breaksUnlimited:
      "Istirahat tidak dibatasi selain oleh akhir ujian, dan peserta bisa berada di luar pandangan pengawas selama istirahat.",
    breaksLimited: (minutes) =>
      minutes === "0"
        ? "Tidak ada yang boleh beristirahat."
        : `Tes berjalan lagi sendiri setelah ${minutes} menit istirahat seluruhnya, sudah kembali atau belum pesertanya.`,
    mayBeCutShort: (count, end) =>
      `${shown(count)} peserta dengan waktu tambahan atau istirahat mungkin belum selesai saat semua berhenti ${end}.`,
    wouldFinishBy: (end) => `Bila semua berhenti ${end}, waktunya cukup.`,
    noEndSurelyDoes:
      "Waktu atau istirahatnya tidak dibatasi, jadi tidak ada akhir yang pasti cukup.",
    cutShortUnchecked:
      "Belum bisa diperiksa apakah waktu tambahan dan istirahat cukup sebelum ujian berakhir. Buka lagi halaman ini untuk memeriksanya.",
    endLater: (end) => `Ubah akhir menjadi ${end}`,
    wasAway: (window) => `Provatia tidak dapat dihubungi: ${window}.`,
    timeStoodStill:
      "Waktu semua peserta yang sedang mengerjakan berhenti selama itu.",
    isScoredOutOf100: "Tes ini punya versi baru, dengan skor dari 100.",
    admissionGroup: "Penerimaan peserta",
    admission: "Siapa yang menerima peserta",
    admissions: {
      invigilator: "Pengawas, yang memeriksa tiap peserta",
      automatic: "Kodenya sendiri, saat dimasukkan",
    },
    startCodeMinutes: "Menit sampai token berganti",
    startCodeMinutesDescription:
      "Dari 5 sampai 120. Peserta lalu hanya bisa mulai dengan token yang dirilis koordinator dan diumumkan pengawas. Kosongkan jika tanpa token.",
    noStartCodeFixed: "Peserta mulai tanpa token.",
    startCodeFixed: (minutes) =>
      `Peserta mulai dengan token yang diumumkan pengawas, yang berganti tiap ${String(minutes)} menit.`,
    deviceCheck: "Uji perangkat sebelum Mulai ujian",
    deviceChecks: {
      none: "Tidak ada",
      sound: "Suara: peserta mendengar bunyi contoh",
      sound_and_microphone:
        "Suara dan mikrofon: peserta juga merekam suaranya dan mendengarnya diputar kembali",
    },
    questionScreen: "Layar soal",
    endWaits: "Ujian baru bisa diakhiri setelah semua soal dijawab",
    endWaitsDescription:
      "Sebelum itu, ujian berakhir pada batas waktu atau saat semua berhenti, bila ada. Halaman petunjuk tidak perlu dijawab.",
    endWaitsFixed:
      "Peserta baru bisa mengakhiri ujian setelah semua soal dijawab. Sebelum itu, ujian berakhir pada batas waktu atau saat semua berhenti, bila ada.",
    endFreeFixed:
      "Peserta boleh mengakhiri ujian dengan soal yang belum dijawab.",
    offeredSupports: "Setiap peserta boleh menyalakan",
    offeredSupportsDescription:
      "Selain yang diberikan oleh kebutuhan masing-masing peserta. Perubahan berlaku bagi ujian yang dimulai sesudahnya.",
    supportsFixed: (supports) =>
      `Setiap peserta boleh menyalakan: ${supports}.`,
    noSupportsFixed:
      "Tidak ada dukungan yang ditawarkan kepada setiap peserta.",
    warningMinutes: "Sisa menit saat peserta diingatkan",
    warningMinutesDescription:
      "Waktu lalu tampil sendiri, juga bagi yang menyembunyikannya.",
    warningMinutesFixed: (minutes) =>
      `Peserta diingatkan saat waktu tersisa ${String(minutes)} menit.`,
    sharedItems: "Soalnya yang juga bisa muncul di ujian lain",
    sharedWith: (title, count) => `${title}: ${shown(count)} soal`,
    sameTestAs: (title) => `Tes yang sama dengan ${title}`,
    sharedConsequences: "Peserta ujian-ujian ini bisa mendapat soal yang sama.",
    annulledConsequences:
      "Soal yang dianulir di sana bermasalah. Perbaiki atau tukar soal itu sebelum menerbitkan.",
    annulledThere: (count) => `${shown(count)} soal dianulir di sana`,
    correctedSince:
      "Sudah diperbaiki, tetapi tes ini masih memakai versi sebelumnya",
    correctedCount: {
      item: (count) => `${shown(count)} soal`,
      stimulus: (count) => `${shown(count)} bacaan`,
      section: (count) => `${shown(count)} kumpulan soal`,
    },
    useCorrected: "Pakai perbaikannya",
    putBackSince: "Sudah kembali ke versi lama",
    isVersionAgain: (latest, earlier) =>
      `versi ${String(latest)} sama lagi dengan versi ${String(earlier)}`,
    isInTest: (version) => `dan dipakai versi ${String(version)} tesnya`,
    passagesComeAlong: "Versi baru tesnya selalu memakai bacaan yang terbaru.",
    usePutBack: () => "Pakai lagi versi lamanya",
    givesOtherPoints:
      "Tidak dipakai, karena poin versi yang diperbaiki berbeda",
    givePointsBefore:
      "Samakan lagi poinnya dengan yang sebelumnya, lalu tekan tombolnya sekali lagi.",
    pointsNotCompared:
      "Dipakai tanpa membandingkan poinnya, karena salah satu dari kedua versinya tidak menyebutkan semua penskorannya",
    comparePoints: "Pastikan penskorannya sama.",
    authorCorrects:
      "Orang dengan peran Penyusun soal bisa memasukkan perbaikannya ke tes.",
    publishUncorrected: "Terbitkan tanpa perbaikannya",
    earlierVersion: (version, latest) =>
      `Ujian ini memakai versi ${String(version)} tesnya. Yang terbaru versi ${String(latest)}.`,
    useTestVersion: (version) => `Pakai versi ${String(version)} tesnya`,
    hasVersion: (version) =>
      `Ujian ini memakai versi ${String(version)} tesnya.`,
    hasLatest: (version) =>
      `Ujian ini memakai versi ${String(version)} tesnya, dengan versi terbaru setiap soal yang versinya tidak dipilih sendiri.`,
    sharedLatest: (named) =>
      `Hanya ${String(named)} ujian yang disebut: yang soalnya ada yang dianulir, lalu yang dibuka paling akhir.`,
    sharedUnchecked:
      "Belum bisa diperiksa apakah ada isinya yang sudah diperbaiki atau juga bisa muncul di ujian lain. Buka lagi halaman ini sebelum menerbitkan.",
    scheduled: "Setiap bagian dibuka dan ditutup pada waktunya sendiri",
    scheduledDescription:
      "Peserta yang terlambat mulai di bagian yang sedang dibuka, dan bagian yang sudah ditutup dihitung tidak dijawab. Jeda dan tambahan waktu memundurkan penutupannya. Waktunya dapat diubah sampai peserta pertama mulai.",
    partOpensAt: "Dibuka",
    partClosesAt: "Ditutup",
    roomOutside: (room) =>
      `Jam ruang ${room} di luar waktu ini. Ubah dulu jamnya di halaman ruang itu.`,
    scheduleRules: {
      testPart:
        "Tes ini tidak punya bagian ini. Matikan lalu nyalakan lagi waktunya untuk memakai bagian-bagian tesnya.",
      opensAt:
        "Isi waktu yang tidak lebih awal dari penutupan bagian sebelumnya.",
      closesAt: "Isi waktu yang lebih lambat dari pembukaannya.",
    },
    released: "Peserta melihat hasilnya",
    releasedWhen: {
      by_staff: "Setelah Anda merilisnya, sesudah ujian ditutup",
      at_completion: "Begitu mereka selesai",
    },
    fixedSince: {
      published: "Yang tetap seperti saat diterbitkan",
      closed: "Yang tetap seperti saat ditutup",
    },
    fixedByRelease: "Hasil sudah dirilis, jadi ini tetap seperti sekarang.",
    solutionsShown: "Peserta melihat kunci jawaban dan pembahasan",
    solutionsWhen: {
      at_close: "Sesudah ujian ditutup",
      at_completion: "Bersama hasilnya",
    },
    solutionsTold:
      "Yang sudah selesai bisa memberi tahu jawabannya kepada yang belum.",
    noSolutions:
      "Tes ini tidak mengizinkan kunci jawabannya ditampilkan, jadi peserta melihat skor dan jawabannya tanpa kunci itu.",
    toShowSolutions:
      "Untuk menampilkannya, atur “show-solution” menjadi true di program asal tes ini, lalu impor dan pilih lagi tesnya.",
    releasedByReleasers:
      "Hanya yang boleh merilis hasil yang dapat mengubah ini.",
    releasedForPractice:
      "Hanya yang boleh merilis hasil yang dapat mengubah ini. Anda juga dapat bila peserta masuk cukup dengan kodenya, asalkan mereka tidak melihat pembahasan atau Anda juga penyusun soal.",
    solutionsByReleasers:
      "Hanya penyusun soal, atau yang boleh merilis hasil, yang dapat menambahkan pembahasan, karena peserta melihat hasilnya begitu selesai.",
    mayCancel: "Peserta boleh membatalkan hasilnya",
    mayCancelDescription:
      "Mereka melihatnya begitu selesai, lalu mempertahankan atau membatalkannya sampai ujian ditutup. Hasil yang dibatalkan tidak dirilis dan tidak diberi peringkat. Mereka masih bisa mempertahankannya bila penskoran ulang mengubahnya.",
    cancelling: {
      offered: "Peserta boleh membatalkan hasilnya begitu selesai.",
      notOffered: "Peserta mempertahankan semua hasil.",
    },
    cohortStated: (count) =>
      count === 0
        ? "Tidak ada skor yang dihitung dari semua pesertanya."
        : `${shown(count)} skor kohort dihitung dari semua pesertanya setelah ujian ditutup.`,
    standardisedCompare:
      "Skor terstandar hanya membandingkan peserta ujian ini. Sesi yang akan dibandingkan harus berada dalam satu ujian, masing-masing di ruang dengan jamnya sendiri.",
    comparedElsewhere:
      "Skor terstandar di sana hanya membandingkannya dengan peserta ujian itu. Ruang di ujian ini dengan jam yang lebih akhir membuat skornya tetap bisa dibandingkan dengan peserta di sini.",
    changeCohortScores: "Ubah skor kohort",
    cohortLost: (count) =>
      `Dengan tes ini, ${shown(count)} skor kohort yang diatur untuk tes sebelumnya dihapus dari ujian ini. Ujian ini memakai skor kohort dari templat tes ini, jika ada.`,
    contextLost: "Isian sistem lain untuk tes sebelumnya juga dihapus.",
    safeExamBrowser: "Safe Exam Browser",
    inSafeExamBrowser: "Dikerjakan di Safe Exam Browser",
    safeExamBrowserWarning:
      "Peserta masuk dan menjawab hanya di Safe Exam Browser. Permintaan dari browser lain menjeda ujiannya sampai pengawas melanjutkannya.",
    safeExamBrowserOn: "Dikerjakan di Safe Exam Browser.",
    safeExamBrowserOff: "Dikerjakan di browser apa saja.",
    browserExamKeys: "Browser Exam Key",
    browserExamKeysDescription:
      "Satu per baris, untuk tiap versi Safe Exam Browser yang dipakai peserta. Simpan konfigurasinya, buka di versi itu pada komputer acuan, lalu isi kunci yang dihitung browser untuknya. Kunci hanya berlaku untuk ujian ini, dan dihitung ulang setelah tes atau uji perangkatnya diubah.",
    browserExamKeysLater:
      "Ujian ini memerlukan Browser Exam Key sebelum diterbitkan. Setelah ini disimpan, pengaturannya menyediakan konfigurasi yang dipakai browser untuk menghitungnya.",
    browserExamKeyTakenOut:
      "Setelah ini disimpan, ujian yang sedang dikerjakan di versi Safe Exam Browser yang kuncinya Anda hapus dijeda. Pesertanya hanya bisa lanjut di versi yang kuncinya tercantum, setelah pengawas melanjutkan ujiannya.",
    browserExamKeyOutdated: (place) =>
      `Kunci ke-${shown(place)} dihitung dari konfigurasi sebelumnya. Isi kunci yang dihitung browser untuk konfigurasi yang terakhir disimpan.`,
    configKey: "Config Key",
    saveConfiguration: "Simpan konfigurasi",
    configurationRule:
      "Konfigurasi bisa disimpan sejak 30 menit sebelum ujian dibuka sampai ujian ditutup, setelah ujian diterbitkan.",
    configurationServed:
      "Simpan untuk menghitung kuncinya sebelum penerbitan. Yang hanya membaca ujian dapat menyimpannya sejak 30 menit sebelum ujian dibuka, untuk membuka Safe Exam Browser dengannya di setiap komputer di ruang. Peserta yang memasukkan kode di browser lain juga diberi konfigurasi ini.",
    scoreBoard: "Papan skor",
    boardNeeds:
      "Papan skor memerlukan hasil yang dilihat peserta begitu mereka selesai.",
    boardAddress: "Alamat papan skor",
    boardShown: "Tampilkan papan skor",
    boardWarning:
      "Siapa pun yang tahu alamatnya dapat membaca hasil yang sudah dirilis menurut nomor ujian, tanpa nama. Baris yang muncul tak lama setelah orang yang dikenal selesai dapat menunjukkan milik siapa baris itu.",
    commentsShown: "Peserta membaca komentar penilai",
    commentsDescription:
      "Bersama hasil yang sudah dirilis: komentar dari setiap nilai yang menjadi dasar skornya. Dari dua nilai, itu yang lebih tinggi, atau keduanya bila sama atau bila rata-ratanya yang dipakai. Penilai diberi tahu di samping kolom komentarnya. Komentar yang ditulis saat pilihan ini mati tidak pernah menyertai hasil.",
    scoreReports: "Laporan skor",
    reportsRetitled: (goesOn) =>
      `Setelah ini disimpan, setiap laporan skor yang sudah terbit ditarik karena memuat judul lama${goesOn ? ". Yang baru terbit dengan nomor baru" : ""}.`,
    reportsIssued: "Terbitkan setiap hasil final sebagai laporan skor",
    reportsDescription:
      "Peserta mengunduhnya, dan siapa pun yang tahu nomornya dapat memeriksanya di halaman umum yang menampilkan nama dan skornya.",
    reportsStay:
      "Laporan yang sudah terbit tetap berlaku sampai ada isinya yang berubah, misalnya skor atau nama. Laporan itu lalu ditarik, tanpa pengganti.",
    reportsOn: "Setiap hasil final diterbitkan sebagai laporan skor.",
    reportsOff: "Tidak ada laporan skor yang diterbitkan.",
    boardOn: "Papan skor ditampilkan.",
    boardOff: "Papan skor tidak ditampilkan.",
    chooseOutcome: "Pilih satu",
    rank: "Peringkat",
    notRanked: "Tidak ada peringkat.",
    needsTest: "Pilih tesnya dahulu.",
    noRank:
      "Tidak ada peringkat. Tambahkan skor untuk memeringkat peserta menurutnya, yang tertinggi dahulu.",
    rankInOrder:
      "Peserta diperingkat menurut skor ini, yang tertinggi dahulu; tiap skor berikutnya membedakan yang sama pada skor sebelumnya.",
    rankOutcome: "Skor pemeringkat",
    addToRank: "Tambahkan ke peringkat",
    rankAwaits: (score) => `“${score}” belum masuk peringkat.`,
    rankHasAll: "Semua skor tes sudah masuk peringkat.",
    removeRankOutcome: (outcome) => `Hapus ${outcome} dari peringkat`,
    rankOutcomeRemoved: (outcome) => `${outcome} tidak lagi memeringkat.`,
    rankShown: "Peserta melihat peringkatnya",
    rankNotShown: "Peserta tidak melihat peringkatnya",
    rankedByAttempt: {
      first: "Dari percobaan pertama tiap peserta.",
      last: "Dari percobaan terakhir tiap peserta.",
    },
    rankSeenAtOnce:
      "Peringkat sejauh ini begitu mereka selesai, dan yang final setelah ujian ditutup dan semua hasil masuk.",
    rankRules: {
      outcome: "Tes ini tidak punya skor berupa satu angka ini.",
      places: "Isi bilangan bulat dari 1 sampai 1.000.000.",
      multiple: "Isi angka dari 1 sampai 100, dengan paling banyak 2 desimal.",
      label: "Isi 1 sampai 200 karakter.",
      eligible: "Tes ini tidak punya skor benar atau salah ini.",
    },
    cut: "Peserta dalam batas peringkat lolos ke tahap berikutnya",
    noCut: "Tanpa batas peringkat",
    cutPlaces: "Jumlah tempat di tahap berikutnya",
    cutMultiple: "Kelipatan jumlah tempat yang lolos",
    cutMultipleDescription:
      "Peserta yang peringkatnya dalam jumlah tempat dikali angka ini lolos, begitu juga setiap peserta yang sama peringkatnya di batas itu, misalnya 3 atau 1,5.",
    cutLabel: "Aturan yang diterapkan batas ini",
    cutLabelDescription:
      "Peserta membacanya di samping peringkatnya, dengan keterangan bahwa organisasi Anda menerapkannya pada peringkat ujian ini.",
    cutEligible: "Hanya hasil yang skor ini benar",
    anyResult: "Hasil apa pun",
    cutOfAnyResult:
      "Dengan pilihan ini, peserta yang tidak lulus pun bisa masuk dalam batas peringkat.",
    candidatesRead: "Yang dilihat peserta setelah dirilis",
    reads: {
      nothing: "tidak ada",
      score: "skornya saja",
      score_and_responses: "skor dan jawabannya",
      score_responses_and_solutions: "skor, jawaban, dan pembahasannya",
    },
    marking: "Penilaian",
    markers: "Siapa yang menilai tiap jawaban",
    markersDescription: "Hanya untuk yang dinilai orang, misalnya esai.",
    oneMarker: "Satu penilai",
    twoMarkers: "Dua penilai",
    tolerance: "Selisih terbesar kedua nilai",
    toleranceDescription:
      "Bila selisihnya tidak lebih dari ini, kedua nilai langsung menentukan skornya. Yang lain diputuskan penilai ketiga.",
    resolution: "Skor dari kedua nilai",
    chooseResolution: "Pilih satu",
    resolutions: {
      higher: "Yang lebih tinggi",
      mean: "Rata-ratanya",
    },
    rules: {
      "/title": "Isi judul dengan 1 sampai 200 karakter.",
      "/test": "Pilih tesnya.",
      "/test_version": "Pilih versi tesnya.",
      "/opens_at": "Isi tanggal dan jam yang ada.",
      "/closes_at": "Isi waktu setelah ujian dibuka.",
      "/ends_at":
        "Isi waktu yang akan datang, setelah batas mulai, atau kosongkan semuanya.",
      "/attempt_limit": "Isi bilangan bulat dari 1 sampai 10.",
      "/safe_exam_browser":
        "Safe Exam Browser membutuhkan pengawas yang mempersilakan peserta masuk.",
      "/browser_exam_keys":
        "Isi 1 sampai 20 kunci berisi 64 huruf a sampai f dan angka, satu per baris.",
      "/time_warning_minutes": "Isi bilangan bulat dari 1 sampai 60.",
      "/break_minutes":
        "Isi bilangan bulat dari 0 sampai 1.440, atau kosongkan.",
      "/start_code_minutes":
        "Isi bilangan bulat dari 5 sampai 120, atau kosongkan.",
      "/candidates_read": "Pilih salah satu.",
      "/results_released":
        "Sebagian skor tes ini dihitung dari hasil semua peserta setelah ujian ditutup, jadi hasilnya dirilis oleh staf.",
      "/solutions_shown":
        "Kunci jawaban yang dilihat bersama hasilnya memerlukan hasil yang dilihat begitu peserta selesai.",
      "/candidates_may_cancel":
        "Peserta yang tidak melihat hasilnya tidak bisa membatalkannya.",
      "/rank/outcomes": "Peringkatkan menurut paling banyak 5 skor.",
      "/rank/shown_to_candidates":
        "Peserta yang tidak melihat hasilnya juga tidak melihat peringkatnya.",
      "/marking/markers": "Pilih satu atau dua penilai.",
      "/marking/tolerance": "Isi bilangan 0 atau lebih.",
      "/marking/resolution": "Pilih skor dari kedua nilai.",
      "/part_schedule":
        "Beri waktu untuk setiap bagian tes, sesuai urutannya. Matikan lalu nyalakan lagi waktunya untuk memakai bagian-bagian tesnya.",
    },
    findOrAdd: "Cari peserta di sini, atau yang akan ditambahkan",
    notEnteredYet: "Belum terdaftar di ujian ini",
    enteredCount: (count) => `${shown(count)} peserta`,
    entryStates: {
      absent: "belum datang",
      refused: "ditolak",
      waiting: "menunggu",
      admitted: "sudah diterima",
      completed: "selesai",
      withdrawn: "dikeluarkan",
    },
    didNotCome: "tidak hadir",
    leave: "Keluarkan dari ujian ini",
    goesWithout: "Tanpa skor ini",
    scoreless: "Tidak punya skornya",
    noScoreOf: (score) => `Tanpa ${score}`,
    scorelessDescription:
      "Hasilnya dihitung tanpa skor itu, dan tidak menunggunya.",
    noScoreYet: "Belum ada",
    scoreReason: "Alasan perubahan",
    scoreReasonDescription:
      "Hasilnya sudah dirilis. Alasan ini disimpan bersama perubahannya.",
    scoreReasonRule: "Isi alasannya, 1 sampai 2.000 karakter.",
    chosenParts: "Bagian pilihan",
    noPartChosen: "tidak ada",
    untilStart: "Bisa diubah sampai ia mulai.",
    noTimeOfOwn: "Tidak ada",
    needsUnread:
      "Yang perlu diisi untuk tiap peserta belum bisa dibaca sekarang.",
    additionalTime: "Waktu tambahan sendiri",
    additionalTimeDescription:
      "Ditambahkan pada tiap batas waktu di bawah, sebagai ganti tambahan dari kebutuhan khususnya. Dalam menit, misalnya 30, atau menit dan detik, misalnya 7:30.",
    noTimeLimit: "Tes ini tidak punya batas waktu yang bisa ditambah.",
    additionalTimeOf: (title) => `Tambahan untuk ${title}`,
    timeOfNeeds: (time) =>
      `Dari kebutuhan khususnya: ${time}. Waktu tambahan sendiri berlaku sebagai gantinya.`,
    endsBefore: (end) =>
      `Semua berhenti ${end}, mungkin sebelum waktu tambahan atau istirahatnya habis. Yang boleh mengubah pengaturan bisa mengundurkannya.`,
    additionalTimeRule:
      "Isi menit, misalnya 30, atau menit dan detik, misalnya 7:30, atau kosongkan.",
    contextSaved: (name) => `Disimpan untuk ${name}.`,
    withdrawn: (name) =>
      `${name} sudah dikeluarkan. Kodenya sekarang tidak berlaku.`,
    reinstate: "Masukkan kembali",
    reinstated: (name) =>
      `${name} sudah masuk kembali, dan kodenya berlaku lagi.`,
    finishedIsKept: "Yang sudah dikerjakannya tetap tersimpan.",
    removed: (name) => `${name} sudah dihapus dari ujian ini.`,
    changedBeforeRemoval:
      "Data peserta ini berubah setelah Anda membukanya, jadi belum dikeluarkan dari ujian ini. Periksa dulu, lalu keluarkan lagi.",
    addCandidates: "Tambah peserta",
    addGroup: "Tambah satu grup",
    groupOfOtherRooms:
      "Belum ada peserta grup ini yang masuk, karena sebagian ada di ruang yang tidak ditugaskan kepada Anda. Minta administrator memasukkan grup ini.",
    entered: (count) =>
      count === 0 ? "Semuanya sudah masuk." : `${shown(count)} peserta masuk.`,
    enteredWithoutAll: (name) =>
      `${name} sudah masuk, tetapi datanya belum lengkap seperti semula. Periksa bagian pilihan, skor, dan waktu tambahan sendirinya.`,
    eachNeeds: (all) => `Tiap peserta perlu ${all}.`,
    scoreWithin: (label, minimum, maximum) => {
      const within = bounds(minimum, maximum);
      return within === "" ? label : `${label},${within}`;
    },
    thousandsRule: (isWhole) =>
      `Tulis ${isWhole ? "" : "paling banyak 2 desimal, dan "}seribu sebagai 1000`,
    eachChooses: "Tiap peserta memilih bagian yang diikutinya.",
    without: (count, label) => `${shown(count)} belum punya ${label}.`,
    withoutPart: (count) =>
      `${shown(count)} belum memilih bagian, padahal tes ini tidak punya bagian lain.`,
    showThemOnly: "Tampilkan mereka saja",
    showEveryone: "Tampilkan semua",
    taking: (entries, parts) =>
      parts === 0
        ? `${shown(entries)} tidak memilih`
        : `${shown(entries)} ikut ${shown(parts)} bagian`,
    list: {
      download: "Unduh daftar",
      fileName: "peserta-ujian",
      many: "Banyak orang sekaligus",
      note: "Siapa yang belum terdaftar ikut didaftarkan.",
      registered: "Orang yang sudah terdaftar",
      groupsUnread:
        "Grup, misalnya kelas, berasal dari daftar di Peserta. Masukkan juga berkas ini di sana.",
      nameRule:
        "Nama yang terdaftar untuk nomor ini, atau kosong. Nomor baru perlu nama",
      scoreRule: (isWhole, minimum, maximum) =>
        `${isWhole ? "Bilangan bulat" : "Angka"}${bounds(minimum, maximum)}, - untuk peserta yang tidak punya, atau kosong`,
      partsRule: (titles) =>
        `${titles}, dengan ; di antara dua bagian, atau kosong. Bisa diubah sampai pesertanya mulai`,
      wouldEnter: (count) => `${shown(count)} orang masuk ke ujian ini`,
      wouldChange: (count) => `${shown(count)} peserta berubah`,
      wouldChangeScores: (count, label) => `${shown(count)} ${label} berubah`,
      wouldChangeNothing: "Tidak ada yang berubah",
      changes: "Yang berubah",
      registers: (count) => `${shown(count)} di antaranya ikut didaftarkan.`,
      same: (count) => `${shown(count)} baris sama dengan yang sudah ada.`,
      stayWithdrawn: (count) =>
        `${shown(count)} orang sudah dikeluarkan dan tetap begitu.`,
      newRooms: (count, rooms) => `${shown(count)} ruang baru: ${rooms}.`,
      alikeRooms: (rooms) =>
        `Nama-nama ini hanya berbeda huruf besar atau spasi, dan masing-masing menjadi ruang sendiri: ${rooms}.`,
      usualRoom: (room) =>
        `Yang tidak punya ruang di daftar ini masuk ke ${room}.`,
      nothing: "Kosong",
      enter: (count) => `Masukkan ${shown(count)} orang`,
      change: (count) => `Ubah ${shown(count)} peserta`,
      changeScores: (count) => `Ubah ${shown(count)} skor`,
      enterAndChange: (entered, changed) =>
        `Masukkan ${shown(entered)} dan ubah ${shown(changed)}`,
      entered: (entered, changed) =>
        `${shown(entered)} orang masuk, ${shown(changed)} berubah.`,
      changedSince:
        "Seseorang mengubah peserta di daftar ini setelah Anda membukanya. Periksa apa yang kini akan diubah daftar ini, lalu lanjutkan.",
    },
    publicationPurpose: "Setelah terbit, tiap peserta mendapat kode.",
    browserExamKeyNeeded:
      "Ujian yang dikerjakan di Safe Exam Browser memerlukan Browser Exam Key sebelum diterbitkan. Isi di pengaturannya.",
    browserExamKeysOutdated:
      "Browser Exam Key yang diisi dihitung dari konfigurasi lain, bukan yang dimiliki ujian ini sekarang. Simpan lagi konfigurasinya di pengaturan, buka di Safe Exam Browser, lalu isi kunci yang dihitungnya.",
    publicationBeforeCandidates:
      "Ujian ini juga bisa diterbitkan dulu. Peserta bisa ditambahkan sampai ujian ditutup, dan masing-masing langsung mendapat kode.",
    fixedByPublication: "Setelah terbit, ini tidak bisa diubah lagi:",
    usualOtherwise:
      "Yang tidak disebut di sini seperti biasanya, atau masih bisa diubah nanti.",
    changeSettings: "Ubah pengaturan",
    makeLike: "Buat ujian lain seperti ini",
    likeness: (title) =>
      `Dengan pengaturan ${title}. Peserta, ruang, kode, dan jadwalnya tidak ikut disalin.`,
    likeLatest: (version) =>
      `Versi ${String(version)} tesnya, yang diubah setelah ujian itu.`,
    publish: (count) =>
      count === 0
        ? "Terbitkan tanpa peserta"
        : `Terbitkan untuk ${shown(count)} peserta`,
    publishTitle: (title) => `Terbitkan ${title}?`,
    isPublished: "Sudah terbit. Tiap peserta punya kodenya sendiri.",
    isPublishedForNobody: "Sudah terbit. Belum ada pesertanya.",
    accessCodesPurpose: (address) =>
      `Tiap peserta memasukkan kodenya sendiri di ${address}`,
    saveAccessCodes: "Unduh",
    accessCodesFile: "kode-akses",
    entryNumber: "Nomor ujian",
    accessCode: "Kode akses",
    entryLink: "Tautan",
    print: "Cetak kartu",
    copyLinkOf: (name) => `Salin tautan ${name}`,
    linkCopied: (name) => `Tautan ${name} tersalin.`,
    linkNotCopied:
      "Browser tidak mengizinkan tautannya disalin. Berkas unduhan memuatnya.",
    replaceCode: "Ganti",
    replaceCodeOf: (name) => `Ganti kode ${name}`,
    replaceCodeTitle: (name) => `Ganti kode ${name}?`,
    replaceCodeConsequences:
      "Kode yang sekarang tidak berlaku lagi. Berikan yang baru.",
    codeInUse:
      "Seseorang sudah masuk dengan kode ini dan sedang mengerjakan. Ia tetap bisa melanjutkan, kecuali Anda hentikan.",
    stopOther: (name) => `Hentikan: itu bukan ${name}`,
    stopOtherDescription: (name) =>
      `Orang itu tidak bisa lagi mengisi atau mengumpulkan. Jawabannya tetap tersimpan, dan waktunya terus berjalan. ${name} melanjutkan dari sana dengan kode yang baru.`,
    codeReplaced: (name) => `${name} punya kode baru.`,
    entryNumbered: (number) => `Nomor ujian ${String(number)}`,
    newCode: "Kode barunya",
    newCodes: "Kode baru",
    printSlips: (count) => `Cetak ${shown(count)} kartu`,
    slipsIncomplete: "Isi kartu belum termuat semua",
    slipsWithoutPhoto: (count) =>
      `${shown(count)} kartu akan dicetak tanpa foto.`,
    slipsWithoutQrCode: (count) =>
      `${shown(count)} kartu akan dicetak tanpa kode QR. Kode dan alamatnya tetap tercantum.`,
    printAnyway: "Tetap cetak",
    codesOncePublished: "Kodenya ada setelah ujian itu diterbitkan.",
    codesWithOthers: "Kodenya ada bersama kode lain di ujian itu.",
    codeWithOthers: (names) =>
      `Kode ${names} ada bersama kode lain di ujian itu.`,
    alreadyThere: (count) => `${shown(count)} peserta sudah terdaftar di sana.`,
    openExamination: (title) => `Buka ${title}`,
    testNamed: (title) => `Tes: ${title}`,
    close: "Tutup ujian",
    closeTitle: (title) => `Tutup ${title}?`,
    closeEnds: (count) =>
      count === undefined
        ? "Ujian semua yang masih mengerjakan langsung berakhir, dengan jawaban yang sudah tersimpan."
        : count === 0
          ? "Saat ini tidak ada yang sedang mengerjakan."
          : `${shown(count)} peserta masih mengerjakan. Ujian mereka langsung berakhir, dengan jawaban yang sudah tersimpan.`,
    closeKeepsOut: (count) =>
      `${shown(count)} peserta masih bisa mulai, dan tidak bisa lagi setelah ujian ditutup.`,
    closeKeepsResults: (count) =>
      `${shown(count)} peserta masih bisa mempertahankan atau membatalkan hasilnya. Begitu ujian ditutup, hasilnya dipertahankan.`,
    endKeepsOut: (count) =>
      `${shown(count)} peserta masih bisa mengerjakannya lagi, dan tidak bisa lagi setelah waktu ini lewat.`,
    tellEarlierEnd:
      "Beri tahu mereka waktu yang baru: halaman yang masih terbuka tetap menampilkan waktu yang lama.",
    closeConsequences:
      "Ujian ini tertutup sendiri setelah tidak ada lagi yang bisa mulai dan yang mengerjakan. Bila ditutup sekarang, ujian ini tidak bisa dibuka lagi.",
    isClosed: (title) => `${title} sudah ditutup.`,
    delete: "Hapus ujian",
    deleteTitle: (title) => `Hapus ${title}?`,
    isDeleted: (title) => `${title} sudah dihapus.`,
    isDeletedOn: (day) => `Ujian ini akan dihapus pada ${day}.`,
    deleteDraftConsequences: (entries) =>
      `Rancangan ini hilang selamanya. ${
        entries === 0
          ? "Belum ada peserta di dalamnya."
          : `Ada ${shown(entries)} peserta di dalamnya. Data mereka di daftar peserta tetap ada.`
      }`,
    deleteClosedConsequences:
      "Ini hilang selamanya, beserta semua jawaban, nilai, dan hasil. Unduh dulu hasilnya bila Anda perlukan.",
    deleteReports: (count) =>
      `${shown(count)} laporan skornya ikut hilang: siapa pun yang memeriksa nomornya tidak menemukannya lagi.`,
    room: "Ruang",
    roomDescription:
      "Tempat duduknya, misalnya Lab 2. Staf yang ditugaskan ke suatu ruang melihat pesertanya.",
    roomRule: "Isi ruang 1 sampai 100 karakter, atau kosongkan.",
    noRoom: "Tanpa ruang",
    otherRoom: "Ruang lain",
    otherRoomRule: "Isi ruang 1 sampai 100 karakter, atau pilih di atas.",
    slipRoom: (room) => `Ruang ${room}`,
    group: "Grup",
    everyGroup: "Semua grup",
    inNoGroup: "Tanpa grup",
    slipGroups: (groups) => `Grup ${groups}`,
    slipTimes: (from, to) => `Datang ${from}, mulai paling lambat ${to}`,
    photoPrintedFrom: (moment) => `Foto dicetak mulai ${moment}.`,
    otherRoomsPrinted: "Kartu login ruang lain dicetak oleh staf ruang itu.",
  },
  rooms: {
    title: "Ruang",
    sameTest: "Semua ruang mendapat tes yang sama.",
    add: "Tambah ruang",
    added: (room) => `${room} sudah ditambahkan.`,
    remove: "Hapus",
    removeRoom: (room) => `Hapus ${room}`,
    removed: (room) => `${room} sudah dihapus.`,
    none: "Belum ada ruang. Tambahkan semuanya, lalu bagi pesertanya.",
    count: (rooms, candidates) =>
      `${shown(rooms)} ruang, ${shown(candidates)} peserta`,
    mayStart: "Bisa mulai",
    candidates: (count) => `${shown(count)} peserta`,
    watchedBy: (names) => `diawasi ${names}`,
    unwatched: "belum punya pengawas sendiri",
    withoutRoom: (count) => `${shown(count)} peserta belum punya ruang`,
    divide: (count) => `Bagi ${shown(count)} peserta`,
    name: "Nama ruang",
    nameRule:
      "Ketik nama 1 sampai 100 karakter yang tidak diawali tanda dan belum dipakai ruang lain.",
    opens: "Dibuka",
    closes: "Tidak ada yang mulai setelah",
    hoursRule: (window) =>
      `Pilih waktu di dalam waktu ujiannya, ${window}, yang kedua setelah yang pertama.`,
    finishes: (length, end) =>
      `Tesnya ${length}, jadi yang terakhir selesai ${end}.`,
    takes: (length) => `Tesnya ${length}.`,
    takesLonger: (end) => `Ada yang boleh lebih lama, sampai ${end}.`,
    takesAnyTime: "Ada yang waktunya tidak dibatasi.",
    asExamination: "Kosongkan keduanya bila jamnya sama dengan ujiannya.",
    untimed: "tanpa jam sendiri",
    several: "Atur jam beberapa ruang",
    severalPurpose:
      "Isi jamnya sekali, lalu pilih semua ruang yang memakainya, misalnya ruang satu sesi. Jam ruang lain tidak berubah.",
    find: "Cari ruang menurut nama",
    noneFound: "Tidak ada ruang dengan nama itu.",
    chooseAll: (count) => `Pilih semua ${shown(count)} ruang`,
    setTimes: (count) => `Atur jam ${shown(count)} ruang`,
    staff: "Pengawas",
    watchEverywhere: (names) => `${names}: ditugaskan ke seluruh ujian.`,
    printedBefore: (said) => `Kartu yang sudah dicetak masih menulis ${said}.`,
    formerTimes: "waktu yang lama",
    printedNoRoom: "Kartu yang sudah dicetak belum menulis ruangnya.",
    printAgain: (count) => `Cetak lagi ${shown(count)} kartu`,
    isGone: "Ujian ini tidak punya ruang dengan nama ini.",
    unused: "Ruang ini batal dipakai?",
    divideElsewhere: (count) =>
      `Bagi ${shown(count)} pesertanya ke ruang yang lain`,
    division: "Bagi peserta",
    divisionOf: (room) => `Bagi peserta ${room}`,
    tooFewLeft:
      "Belum ada yang mendapat ruang, karena yang masih perlu dibagi sudah tidak sebanyak itu. Angkanya untuk mereka yang tersisa.",
    inOrder: (count) =>
      `${shown(count)} peserta, menurut urutan di daftarnya: yang teratas masuk ke ruang pertama.`,
    begun: (count, room) =>
      `${shown(count)} sudah mulai, jadi tetap ${room === undefined ? "tanpa ruang" : `di ${room}`}.`,
    there: (count) =>
      count === 0 ? "belum ada peserta" : `sudah ${shown(count)} peserta`,
    shareOf: (room) => `Peserta untuk ${room}`,
    shareRule: (count) =>
      `Isi bilangan bulat yang jumlahnya paling banyak ${shown(count)}.`,
    everyonePlaced: "Semua mendapat ruang.",
    stay: (count, room) =>
      `${shown(count)} peserta tetap ${room === undefined ? "tanpa ruang" : `di ${room}`}.`,
    tooMany: (count) => `Kelebihan ${shown(count)}.`,
    divided: (count, left, room) =>
      `${shown(count)} peserta sudah dibagi.${left === 0 ? "" : ` ${shown(left)} masih ${room === undefined ? "tanpa ruang" : `di ${room}`}.`}`,
    nobodyLeft: "Tidak ada lagi yang perlu dibagi.",
    noRoomLeft: "Tidak ada ruang lain tempat mereka masih bisa mulai.",
    startWindow: (window) => `Peserta di sini bisa mulai: ${window}`,
  },
  marking: {
    title: "Penilaian",
    nothingToMark: "Tidak ada lagi yang perlu dinilai.",
    noItems:
      "Belum ada jawaban untuk dinilai di sini. Jawaban masuk setelah peserta selesai.",
    items: "Soal",
    question: (number) => `Soal ${String(number)}`,
    questions: (first, last) => `Soal ${String(first)} sampai ${String(last)}`,
    ofItem: (action, question) => `${action}: ${question}`,
    takes: { mark: "Nilai", adjudication: "Putuskan" },
    left: (count) => `Tinggal ${shown(count)}.`,
    toDecide: (count) =>
      `${shown(count)} perlu diputuskan di antara dua nilai.`,
    awaitingOthers: (count) => `${shown(count)} menunggu penilai lain.`,
    marked: (count) => `${shown(count)} sudah dinilai.`,
    allMarked: (count) => `Semua ${shown(count)} sudah dinilai.`,
    compared: {
      title: (question) => `Nilai tiap penilai: ${question}`,
      meanOfAll: (mean) => `Rata-rata semua nilai: ${mean}`,
      ofOthers:
        "Jawaban yang dinilai tiap penilai berbeda, jadi selisih di antara mereka bisa saja kebetulan.",
      given: ({ marks, decided, returned }, mean) =>
        [
          ...(marks === 0
            ? []
            : [
                `${shown(marks)} nilai, ${mean === undefined ? "terlalu sedikit untuk rata-rata" : `rata-rata ${mean}`}.`,
              ]),
          ...(decided === 0
            ? []
            : [`${shown(decided)} kali memutuskan di antara dua nilai lain.`]),
          ...(returned === 0
            ? []
            : [`${shown(returned)} diserahkan ke penilai lain.`]),
        ].join(" "),
    },
    marksGiven: {
      title: "Sudah Anda nilai",
      explanation: "Nilai Anda bisa diubah sampai hasil dirilis.",
    },
    ownMarks: {
      title: "Nilai yang Anda beri",
      explanation:
        "Yang terakhir di atas. Masing-masing bisa diubah sampai hasil dirilis.",
    },
    lastMark: (mark, question) =>
      `Terakhir Anda memberi ${mark}${question === undefined ? "" : ` untuk ${question}`}.`,
    markBefore: (mark, question) =>
      `Sebelum itu Anda memberi ${mark}${question === undefined ? "" : ` untuk ${question}`}.`,
    change: "Ubah",
    ownMark: (mark, time) =>
      `Anda memberi ${mark} (${time}). Bisa diubah sampai hasil dirilis.`,
    standsAtOnce: "Setelah dicatat, nilai ini tidak bisa Anda ubah lagi.",
    notReserved:
      "Jawaban ini tidak lagi pada Anda: nilainya tidak bisa diubah lagi, sudah Anda kembalikan, atau sudah diambil penilai lain.",
    reservedUntil: (time) => `Untuk Anda sampai ${time}.`,
    return: "Serahkan ke penilai lain",
    returnPurpose:
      "Bila Anda tahu ini milik siapa, misalnya dari tulisan tangannya.",
    returned: "Dikembalikan tanpa nilai.",
    saveFile: (number, type) => `Simpan berkas ${number} (${type})`,
    recording: (number) => `Rekaman ${number}`,
    marks: "Dua nilai yang terlalu jauh",
    adjudicationPurpose: "Nilai Anda yang menentukan skornya.",
    markNumber: (number) => `Nilai ${number}`,
    yourMark: "Nilai Anda",
    anotherMark: "Nilai lain",
    earlierMark: "Nilai Anda sebelumnya",
    earlierMarkReason:
      "Nilai ini tidak dihitung lagi karena poin soalnya berubah. Beri nilai baru.",
    ranges: {
      float: {
        any: "Bilangan.",
        atLeast: (minimum) => `${minimum} atau lebih.`,
        atMost: (maximum) => `${maximum} atau kurang.`,
        between: (minimum, maximum) => `Dari ${minimum} sampai ${maximum}.`,
      },
      integer: {
        any: "Bilangan bulat.",
        atLeast: (minimum) => `Bilangan bulat, ${minimum} atau lebih.`,
        atMost: (maximum) => `Bilangan bulat, ${maximum} atau kurang.`,
        between: (minimum, maximum) =>
          `Bilangan bulat dari ${minimum} sampai ${maximum}.`,
      },
    },
    markStands:
      "Nilai ini tidak bisa diubah lagi. Administrator bisa mengoreksi skornya.",
    valueRule: "Beri nilai di dalam rentangnya.",
    typedValueRule:
      "Isi skor di dalam rentangnya, dengan paling banyak 2 desimal, dan tulis seribu sebagai 1000.",
    comment: "Komentar",
    commentForStaff:
      "Alasan Anda memberi nilai ini. Peserta membacanya hanya bila meminta datanya.",
    commentForCandidate:
      "Alasan Anda memberi nilai ini. Peserta dapat membacanya bersama hasilnya bila skornya berasal dari nilai ini.",
    commentRule: "Isi paling banyak 2.000 karakter.",
    record: "Catat nilai",
    recordMark: (mark) => `Catat ${mark}`,
    changeMark: (before, mark) => `Ubah ${before} menjadi ${mark}`,
    keepMark: (mark) => `Tetap ${mark}`,
    saveComment: "Simpan komentar",
    recorded: (mark) => `Nilai ${mark} tercatat.`,
    keysOn: "Ketik nilainya, lalu Enter.",
    turnKeysOff: "Matikan cara ini",
    turnKeysOn: "Nilai dengan papan ketik",
  },
  markers: {
    title: "Penilai",
    everyMarker: "Semua penilai menilai ujian ini.",
    markedBy: (names) => `Penilai: ${names}.`,
    choose: "Pilih penilainya",
    explanation:
      "Selain administrator, hanya yang dicentang yang mendapat jawaban dari ujian ini. Selama tidak ada yang dicentang, semua penilai mendapatnya.",
    who: "Yang menilai ujian ini",
    marksStay:
      "Nilai yang sudah diberikan tetap berlaku, juga dari yang tidak lagi dicentang.",
    program: (name) => `${name} (program)`,
    cannot: "Tidak bisa menilai lagi.",
    nobodyCan:
      "Semua yang dicentang tidak bisa menilai lagi. Jawaban ujian ini menunggu administrator.",
    none: "Belum ada staf dengan peran Penilai.",
    toStaff: "Buka daftar staf",
  },
  absences: {
    title: "Masukkan peserta ke ujian lain",
    count: (count) => `${shown(count)} peserta tidak ikut`,
    others: (count) => `${shown(count)} lainnya`,
    enter: "Masukkan ke ujian lain",
    nobody: "Semua peserta ikut.",
    notClosed: "Siapa yang tidak ikut baru diketahui setelah ujian ditutup.",
    who: "Siapa saja",
    chosenOf: (count, all) =>
      `${shown(count)} dari ${shown(all)} peserta yang tidak ikut`,
    notAdmitted: "Sudah memasukkan kode, tetapi tidak diterima masuk.",
    whichExamination: "Ke ujian mana?",
    alreadyIn: (names) => `Sudah terdaftar di sini: ${names}.`,
    noOther: "Tidak ada ujian lain yang sedang atau akan dibuka.",
    create: "Buat ujian susulan baru",
    whichRoom: (title) => `Di ruang mana ${title}?`,
    rooms: "Ruang",
    anotherExamination: "Pilih ujian lain",
    enterCount: (count) => `Masukkan ${shown(count)} peserta`,
    entered: (count, name, title) =>
      count === 0
        ? `Tidak ada yang ditambahkan ke ${title}`
        : `${count === 1 ? name : `${shown(count)} peserta`} masuk ke ${title}`,
    stays: (title) => `Di ${title} tidak ada yang berubah.`,
  },
  leftOut: {
    title: (title) =>
      `Ini tidak ikut terbawa, karena tes di ${title} tidak memakainya:`,
    time: (unit) => `Waktu tambahan di ${unit}`,
    timeOfWhole: "Waktu tambahan di seluruh tes",
    of: (value, count) => `${value}: ${shown(count)} peserta`,
    brought: (title) =>
      `Ini ikut terbawa ke ${title}, dan berlaku di sana sebagai ganti tambahan dari kebutuhan khususnya:`,
    timeOf: (unit, time) => `${unit}, ${time}`,
    goOn: "Tekan tombolnya lagi untuk melanjutkan.",
  },
  moves: {
    title: "Pindahkan",
    candidate: "Peserta",
    heading: (name) => `Pindahkan ${name} ke ujian lain`,
    purpose:
      "Untuk peserta yang tidak bisa menyelesaikan ujian, misalnya karena sakit. Jawabannya sejauh ini tersimpan, ia keluar dari ujian ini, dan ujian lain memberinya kode baru.",
    standing: {
      notBegun: "Ia belum mulai mengerjakan tesnya.",
      open: "Tesnya sedang terbuka, dan berakhir di sini dengan jawaban yang tersimpan sejauh ini. Setelah itu ia tidak bisa melanjutkannya, baik di sini maupun di ujian lain.",
      ended:
        "Ia sudah selesai mengerjakan. Hasilnya ikut keluar dari ujian ini.",
    },
    takeBack:
      "Untuk membatalkan pemindahannya, keluarkan ia di ujian lain itu, lalu masukkan kembali di sini.",
    to: "Ujian",
    choose: "Pilih ujian susulan",
    noneToMoveTo: "Buat ujian susulan lebih dulu.",
    toBeAssigned: (title) =>
      `Anda tidak ditugaskan di ${title}. Minta administrator menugaskan Anda di ujian itu, atau di salah satu ruangnya, sebelum melanjutkan.`,
    reason: "Alasan",
    reasonDescription: "Disimpan di kedua ujian, misalnya: Sakit, 09.20.",
    headingOfSeveral: (room) =>
      room === undefined
        ? "Pindahkan peserta ke ujian lain"
        : `Pindahkan peserta ${room} ke ujian lain`,
    purposeOfSeveral:
      "Percobaan setiap orang di sini berakhir dengan jawaban yang tersimpan sejauh ini, dan tidak bisa dilanjutkan, juga oleh yang dimasukkan kembali di sini. Di ujian lain mereka mulai dari awal, masing-masing dengan kode baru.",
    who: "Yang dipindahkan",
    chosenOf: (count, all) => `${shown(count)} dari ${shown(all)} peserta`,
    chooseAll: (count) => `Pilih semua ${shown(count)} orang`,
    nobodyToMove: "Tidak ada yang tesnya sedang terbuka.",
    toAdmitFirst: (count) =>
      `${shown(count)} peserta yang tesnya sedang terbuka menunggu diterima. Terima dulu untuk memindahkannya.`,
    move: (name) => `Pindahkan ${name}`,
    moveCount: (count, to) =>
      `Pindahkan ${shown(count)} peserta${to === undefined ? "" : ` ke ${to}`}`,
    movedOf: (done, count) => `${shown(done)} dari ${shown(count)} dipindahkan`,
    movedCount: (count, title) =>
      count === 0
        ? "Tidak ada yang dipindahkan"
        : `${shown(count)} peserta dipindahkan ke ${title}`,
    notMoved: (count) => `${shown(count)} peserta tidak dipindahkan:`,
    hasEnded: "Sudah mengakhiri tesnya sebelum itu, dan hasilnya tetap ada.",
    moved: (name, title) => `${name} dipindahkan ke ${title}`,
    formerCode: "Kode yang lama tidak berlaku lagi.",
    formerCodes: "Kode-kode yang lama tidak berlaku lagi.",
    room: "Ruang",
    chooseRoom: "Pilih ruangnya",
    toAnother: "Pindahkan ke ujian lain",
    severalToAnother: "Pindahkan mereka ke ujian lain",
    insteadOfEnding:
      "Peserta yang tidak bisa melanjutkan karena sebab lain, misalnya sakit:",
    moveInstead: "pindahkan ke ujian susulan",
    rules: {
      attempt_changed:
        "Peserta ini mulai atau selesai mengerjakan sesudah halaman ini dibuka. Lihat keadaannya sekarang, lalu tekan lagi bila ia tetap dipindahkan.",
      "/examination":
        "Pilih ujian yang belum ditutup dan belum memuat peserta ini.",
      "/room": "Pilih ruang tempat peserta duduk.",
      "/reason": "Isi alasan 1 sampai 500 karakter.",
    },
  },
  withdrawals: {
    since: (time) => `Dikeluarkan sejak ${time}, oleh`,
    byMove: "Dikeluarkan karena dipindahkan ke ujian lain.",
    withdrawal: {
      title: "Keluarkan peserta",
      heading: (name) => `Keluarkan ${name}`,
      follows: [
        "Kodenya tidak lagi menampilkan hasilnya. Ia membaca bahwa ia tidak lagi terdaftar, dan diminta menanyakan alasannya kepada pemberi kode.",
        "Laporan skornya, bila ada, dinyatakan ditarik bagi siapa pun yang memeriksanya.",
        {
          where: "rank",
          says: "Ia kehilangan peringkatnya, dan yang di bawahnya naik.",
        },
        {
          where: "cohortScores",
          says: "Skor kohort tetap seperti sekarang sampai Anda minta dihitung ulang.",
        },
        "Ini bisa dibatalkan.",
      ],
      done: (name) => `${name} sudah dikeluarkan.`,
    },
    reinstatement: {
      title: "Masukkan kembali peserta",
      heading: (name) => `Masukkan kembali ${name}`,
      follows: [
        "Kodenya tidak lagi menyatakan bahwa ia tidak terdaftar.",
        {
          where: "reading",
          says: "Bila hasilnya sudah dirilis, kodenya menampilkannya lagi.",
        },
        {
          where: "report",
          says: "Bila sudah dirilis, laporan skor terbit dengan nomor baru. Yang lama tetap ditarik.",
        },
        {
          where: "rank",
          says: "Ia mendapat peringkat lagi, dan yang di bawahnya turun.",
        },
        {
          where: "cohortScores",
          says: "Skor kohort tetap seperti sekarang sampai Anda minta dihitung ulang. Bila skor kohortnya belum ada, semuanya dihitung sekarang.",
        },
      ],
      done: (name) => `${name} sudah masuk kembali, dengan hasilnya semula.`,
    },
    "termination-lifting": {
      title: "Nyatakan peserta tidak melanggar",
      heading: (name) => `Nyatakan ${name} tidak melanggar`,
      follows: [
        "Ujiannya dihitung seperti ujian yang berakhir saat penutupan, dengan jawabannya sampai saat itu. Waktunya tidak dikembalikan.",
        {
          where: "rank",
          says: "Ia mendapat peringkat, dan yang di bawahnya turun.",
        },
        {
          where: "report",
          says: "Laporan skornya terbit setelah hasilnya dirilis.",
        },
        {
          where: "cohortScores",
          says: "Selama belum ada hasil yang dirilis, skor kohort dihitung ulang bersamanya. Setelah itu, semua skor tetap.",
        },
        "Berita acara dan “Bagaimana hasil ini terjadi” tetap menyebutkan bahwa ujiannya dihentikan karena pelanggaran. Alasan Anda tercantum sesudahnya.",
        "Ini tidak bisa dibatalkan. Ia masih bisa dikeluarkan.",
      ],
      done: (name) => `${name} dinyatakan tidak melanggar.`,
    },
    hold: {
      title: "Tahan hasil",
      heading: (name) => `Tahan hasil ${name}`,
      follows: [
        "Setiap rilis melewati hasil ini sampai seseorang mencentangnya lewat “Rilis sebagian saja”.",
        "Kodenya tidak menyebutkan bahwa hasilnya ditahan, dan tidak menampilkan hasil sampai saat itu.",
        {
          where: "rank",
          says: "Peringkatnya tetap, begitu juga peringkat yang lain.",
        },
      ],
      done: (name) => `Hasil ${name} ditahan.`,
    },
    reason: "Alasan",
    reasonDescriptions: {
      withHeld:
        "Staf membacanya di samping hasil ini. Peserta membacanya hanya bila meminta datanya.",
      withResult:
        "Staf membacanya bersama hasil ini dan di berita acara ujian. Peserta membacanya hanya bila meminta datanya.",
    },
    rules: { "/reason": "Isi alasan 1 sampai 500 karakter." },
  },
  report: {
    title: "Berita acara",
    examination: "Ujian",
    heading: (title) => `Berita acara ${title}`,
    print: "Cetak",
    finishedAt: (time) => `Yang terakhir selesai pukul ${time}.`,
    missing: (count, all) =>
      count === 0
        ? `${shown(all)} dari ${shown(all)} ikut`
        : `${shown(count)} dari ${shown(all)} tidak ikut`,
    attendance: (count) => `Daftar hadir, ${shown(count)} orang`,
    numberColumn: "No.",
    number: (number) => `No. ${String(number)}`,
    name: "Nama",
    room: "Ruang",
    state: "Keadaan",
    started: "Mulai",
    completed: "Selesai",
    states: {
      absent: "Tidak hadir",
      refused: "Ditolak",
      waiting: "Menunggu",
      admitted: "Diterima",
      completed: "Selesai",
      withdrawn: "Dikeluarkan",
    },
    unstarted: "Belum mulai",
    movedTo: (title) => `Dipindahkan ke ${title}`,
    happenings: "Kejadian",
    actor: "Oleh",
    nothingHappened: "Tidak ada yang dicatat.",
    cutShort: (section, names) =>
      `Mesin CAT gagal selama ${section}, yang berakhir lebih awal bagi ${names}.`,
    happened: (kind, whom, what) => {
      const who =
        whom.length > 1 ? `${shown(whom.length)} orang` : (whom[0] ?? "");
      return (
        {
          "start_code.released": "Token dirilis.",
          "examination.closed":
            who === ""
              ? "Ujian ditutup."
              : `Ujian ditutup saat ${who} masih mengerjakan.`,
          "entry.refused": `${who} ditolak.`,
          "entry.unstarted": `${who} belum mulai sampai batas waktu mulai.`,
          "attempt.suspended": `${who} dijeda.`,
          "attempt.resumed": `${who} tidak lagi dijeda.`,
          "attempt.time_granted": `${who} diberi ${what}.`,
          "attempt.terminated": `Ujian ${who} dihentikan karena pelanggaran: ${what}`,
          "attempt.termination_lifted": `${who} dinyatakan tidak melanggar: ${what}`,
          "attempt.cut_off": `${who} tidak terhubung sampai ${what}.`,
          "incident.recorded": `${who}: ${what}`,
          "entry.moved": `${who} dipindahkan ke ${what}`,
          "entry.withdrawn": `${who} dikeluarkan${what === "" ? "." : `: ${what}`}`,
          "entry.reinstated": `${who} dimasukkan kembali${what === "" ? "." : `: ${what}`}`,
          "break.taken": `${who} beristirahat.`,
        }[kind] ?? kind
      );
    },
    cutOffUntil: (time, isHeardAgain) =>
      isHeardAgain ? `pukul ${time}` : `setidaknya pukul ${time}`,
    breakEnd: {
      byCandidate: (time) => `Ia kembali pukul ${time}.`,
      byItself: (time) => `Istirahat berakhir sendiri pukul ${time}.`,
      byStaff: (time) => `Istirahat diakhiri pukul ${time} oleh`,
    },
    signatures: "Tanda tangan",
    unsigned: "Belum ada yang menandatangani.",
    notClosed: "Berita acara dibuat setelah ujian ditutup.",
    notFinished:
      "Masih ada peserta di ruang ini yang bisa mulai atau belum selesai. Berita acaranya ada setelah semuanya selesai.",
    ofRoomAlone: "Untuk ruang ini saja. Ruang lain ditandatangani pengawasnya.",
    signed: (name, time, room) =>
      `${name}, ${time}${room === undefined ? "" : `, untuk ruang ${room}`}.`,
    holds: "Tidak berubah sejak itu.",
    changedSince: "Berita acara sudah berubah sejak itu.",
    notSigned:
      "Berita acara berubah setelah Anda membukanya, jadi belum ditandatangani. Baca lagi, lalu tandatangani.",
    sign: "Tandatangani berita acara",
    isSigned: "Anda sudah menandatangani berita acara.",
  },
  quitPassword: {
    title: "Kata sandi keluar",
    description:
      "Safe Exam Browser meminta kata sandi keluar untuk ditutup sebelum halaman terakhir, dan saat terbuka terkunci setelah terputus. Kata sandi ini sama untuk semua peserta, jadi ketik sendiri di komputer mereka. Jejak audit mencatat siapa yang membacanya.",
    show: "Tampilkan kata sandi keluar",
    hide: "Sembunyikan kata sandi keluar",
    lost: "Kata sandi keluarnya tidak bisa dibaca lagi: kunci yang menyegelnya hilang. Browser hanya bisa ditinggalkan lewat tautan di halaman terakhir.",
  },
  invigilation: {
    title: "Pengawasan",
    startCode: {
      title: "Token",
      byCoordinator:
        "Koordinator merilis token. Token tampil di sini setelahnya, untuk Anda umumkan.",
      toRelease:
        "Rilis token mulai 30 menit sebelum ujian dibuka. Token tampil di sini setelahnya, untuk diumumkan pengawas.",
      release: "Rilis token",
      releaseRule:
        "Token bisa dirilis sejak 30 menit sebelum ujian dibuka sampai ujian ditutup, setelah ujian diterbitkan.",
      changesAt: (time) => `Umumkan token ini. Token berganti pukul ${time}.`,
      awaitedBy: (count) => [`${shown(count)} orang`, "menunggu token"],
      notReleased: "Koordinator belum merilis token",
    },
    needYou: (count) => [`${shown(count)} orang`, "menunggu Anda"],
    lookAtEach: "Periksa satu per satu",
    waitingToStart: "Menunggu mulai",
    stillToCome: (count) => `${shown(count)} orang belum datang`,
    notStarted: (count) => `${shown(count)} orang belum mulai`,
    allIsWell: "Semua berjalan baik",
    notUpToDate: "Belum diperbarui",
    nobodyTakesIt: "Belum ada pesertanya",
    nobodyYours: "Belum ada peserta untuk Anda di sini",
    askForRoom:
      "Anda melihat peserta di ruang yang ditugaskan kepada Anda. Minta administrator menugaskan Anda ke ruangnya.",
    allFinished: "Semua sudah selesai",
    allHereFinished: "Semua di sini sudah selesai",
    mayClose: "Ujian sudah bisa ditutup.",
    mayStartAgain: (count, end) =>
      `${shown(count)} peserta masih bisa mengerjakannya lagi, paling lambat sampai ${end}.`,
    mayStillChoose: (count, end) =>
      `${shown(count)} peserta masih bisa mempertahankan atau membatalkan hasilnya, paling lambat sampai ${end}.`,
    roomIsOver:
      "Tidak ada lagi yang mulai di ruang ini. Berita acaranya bisa ditandatangani.",
    allPaused: (count) => `Semua ${shown(count)} orang dijeda`,
    wholePaused: "Ujian dijeda",
    nobodyStarts:
      "Seluruh ujian dijeda. Tidak ada yang bisa mulai sampai ujian dilanjutkan untuk semua.",
    resumeWhole: "Lanjutkan untuk semua",
    whoResumesWhole:
      "Administrator, atau siapa pun yang ditugaskan ke semua ruang, bisa melakukannya.",
    startUntil: (end) => `Peserta bisa mulai paling lambat ${end}.`,
    startMoves: "Waktu itu dimundurkan selama jeda berlangsung.",
    wholeResumed: (end) =>
      end === undefined
        ? "Ujian berlanjut."
        : `Ujian berlanjut, dan peserta bisa mulai paling lambat ${end}.`,
    writingCount: (count, all) =>
      `${shown(count)} dari ${shown(all)} mengerjakan.`,
    longest: (time) => `Yang terakhir punya sisa ${time}.`,
    commonEnd: (end) =>
      `Semua berhenti ${end}, juga yang dijeda atau diberi tambahan waktu.`,
    endCuts: (whom) =>
      `Itu memotong waktu ${typeof whom === "number" ? `${shown(whom)} peserta` : whom}.`,
    changeEnd: "Ubah waktu berhentinya",
    notOpen: {
      draft: "Belum terbit, jadi belum ada yang bisa datang.",
      closed: "Ujian ini sudah selesai.",
    },
    came: (name, reference) => `${name}, ${reference}, menunggu Anda.`,
    waits: (time) => `menunggu ${time}`,
    justCame: "baru datang",
    onBreak: "Istirahat",
    onBreakFor: (time) => `istirahat selama ${time}`,
    breaksLeft: (time) => `Sisa istirahat ${time}.`,
    endBreak: "Akhiri istirahat",
    breakHeld:
      "Ia sedang istirahat saat dijeda. Lanjutkan mengakhiri istirahatnya, dan waktunya langsung berjalan. Agar istirahatnya kembali, lanjutkan semua orang.",
    isPaused: "dijeda",
    pausedAt: {
      entry: (at, by) => `dijeda sendiri pukul ${at} (${by})`,
      room: (at, by) => `dijeda bersama ruangnya pukul ${at} (${by})`,
      examination: (at, by) => `dijeda bersama semua pukul ${at} (${by})`,
    },
    isCutOff: (since) => `tidak terhubung sejak pukul ${since}`,
    cutOffHelp:
      "Datangi peserta yang tidak terhubung. Bila halamannya masih terbuka, biarkan terbuka: di sana ada jawaban yang ditulisnya sejak itu, dan halaman itu menyimpannya begitu jaringannya kembali. Bila halamannya sudah tidak ada, misalnya karena komputernya mati, ia bisa melanjutkan di komputer mana pun dengan kode aksesnya. Waktunya terus berjalan.",
    unsaved: {
      ofOne: (since) =>
        `Ia tidak terhubung sejak pukul ${since}. Yang ditulisnya sejak itu akan hilang.`,
      of: (count, since) =>
        count === 1
          ? `1 di antaranya tidak terhubung sejak pukul ${since}. Yang ditulisnya sejak itu akan hilang.`
          : `${shown(count)} di antaranya tidak terhubung, yang pertama sejak pukul ${since}. Yang mereka tulis sejak itu akan hilang.`,
    },
    awaitsEngine: (time) => `menunggu mesin CAT selama ${time}`,
    engineFails:
      "Mesin CAT, yang memilih soal berikutnya, tidak menjawab. Beri tahu pengelola instalasi ini. Waktu peserta ini berhenti, dan ujiannya berlanjut sendiri begitu mesin itu menjawab. Jika gagal selama 10 menit, subbagiannya berakhir lebih awal.",
    isPausedOutsideSafeExamBrowser:
      "dijeda: ada permintaan dari luar Safe Exam Browser",
    isMoving: "Sekarang di komputer lain. Jawabannya ikut pindah.",
    admit: "Terima",
    refuse: "Tolak",
    resume: "Lanjutkan",
    forCandidate: (action, name, reference) =>
      `${action} ${name}, ${reference}`,
    served: { admitted: "Diterima", refused: "Ditolak", resumed: "Lanjut" },
    admitEveryone: (count) => `Terima semua ${shown(count)} orang`,
    admitPaused: (count) => `Terima ${shown(count)} orang yang dijeda`,
    admittedCount: (count) => `${shown(count)} orang diterima.`,
    isBehind:
      "Halaman ini sedang tidak bisa diperbarui, dan terus mencoba sendiri. Biarkan peserta melanjutkan, dengan halaman mereka tetap terbuka: yang mereka tulis tidak hilang. Bila waktu mereka sempat berhenti, nanti tertulis di Pengawasan.",
    everyone: "Semua peserta",
    filters: {
      writing: (count) => `Mengerjakan ${shown(count)}`,
      paused: (count) => `Dijeda ${shown(count)}`,
      onBreak: (count) => `Istirahat ${shown(count)}`,
      cutOff: (count) => `Tidak terhubung ${shown(count)}`,
      notStarted: (count) => `Belum mulai ${shown(count)}`,
      absent: (count) => `Belum datang ${shown(count)}`,
      refused: (count) => `Ditolak ${shown(count)}`,
      completed: (count) => `Selesai ${shown(count)}`,
    },
    standings: {
      absent: "Belum datang",
      refused: "Ditolak",
      waiting: "Menunggu",
      notStarted: "Diterima, belum mulai",
      admitted: "Mengerjakan",
      completed: "Selesai",
      withdrawn: "Dikeluarkan",
    },
    writes: "Mengerjakan",
    answered: (answered, seen) =>
      seen === 0
        ? "belum membuka soal"
        : `${shown(answered)} dijawab dari ${shown(seen)} yang dibuka`,
    noLimit: "Tanpa batas waktu.",
    hasLeft: (time) => `Sisa ${time}.`,
    wholeRoom: "Seluruh ruang",
    pauseEveryone: (count) =>
      count === 1 ? "Jeda 1 orang" : `Jeda semua ${shown(count)} orang`,
    resumeEveryone: (count) =>
      count === 1
        ? "Lanjutkan 1 orang yang dijeda"
        : `Lanjutkan semua ${shown(count)} orang yang dijeda`,
    pausedCount: (count) => `${shown(count)} orang dijeda. Waktunya berhenti.`,
    resumedCount: (count, onBreak) =>
      `${shown(count - onBreak)} orang lanjut.${
        onBreak === 0 ? "" : ` ${shown(onBreak)} orang kembali beristirahat.`
      }`,
    stillPaused: (count) =>
      `${shown(count)} orang tetap dijeda: mereka dijeda sendiri, bersama ruangnya, atau dijeda lagi setelah itu.`,
    mayStillStart: (count) =>
      `${shown(count)} orang yang sudah diterima masih bisa mulai.`,
    timeForEveryone: "Tambahan waktu untuk semua",
    timeReaches:
      "Ini untuk yang sudah mulai. Yang mulai setelahnya mendapat waktu biasa.",
    timeStays: "Tambahan waktu tidak bisa ditarik kembali.",
    gaveEveryone: (time, count) =>
      count === 0
        ? "Tidak ada yang mendapat tambahan waktu kali ini. Tambahannya sudah diberikan tadi, atau tidak ada lagi yang mengerjakan."
        : `${time} tambahan untuk ${shown(count)} orang.`,
    notDone: "Ini belum berhasil untuk:",
    pause: "Jeda",
    keepPaused: "Tetap jeda",
    keptPaused: (name) => `${name} tetap dijeda saat yang lain lanjut.`,
    end: "Akhiri ujiannya",
    endTitle: (name) => `Akhiri ujian ${name}?`,
    endConsequences:
      "Penghentian adalah sanksi pelanggaran: jawabannya sejauh ini tersimpan, tanpa laporan skor dan tanpa peringkat, dan kodenya tidak memberi kesempatan lagi. Yang berwenang merilis hasil masih bisa menyatakan ia tidak melanggar.",
    endReason:
      "Tulis apa yang dilakukannya. Staf membacanya di berita acara dan bersama hasilnya, dan peserta hanya bila meminta datanya.",
    moreTime: "Tambah waktu",
    moreTimeFor: (name) => `Tambahan waktu untuk ${name}`,
    giveMinutes: (minutes) => `Beri ${minutes}`,
    otherMinutes: "Menit lain",
    give: "Beri",
    timeRules: { "/seconds": "Isi menit bulat, dari 1 sampai 1.440." },
    unit: "Ditambahkan ke",
    admittedOne: (name) => `${name} diterima.`,
    refusedOne: (name) => `${name} ditolak, dan bisa memasukkan kodenya lagi.`,
    pausedOne: (name) => `${name} dijeda. Waktunya berhenti.`,
    resumedOne: (name) => `${name} lanjut.`,
    gaveOne: (time, name) => `${time} tambahan untuk ${name}.`,
    endedOne: (name) => `Ujian ${name} sudah diakhiri.`,
    photo: "Foto peserta",
    noPhoto: "Tidak ada foto",
    photoNotLoaded: "Foto gagal dimuat",
    loadPhotoAgain: (name, reference) =>
      `Coba lagi memuat foto ${name}, ${reference}`,
    room: "Ruang",
    everyRoom: "Semua ruang",
  },
  incidents: {
    title: "Yang dicatat",
    recordHeading: "Catat kejadian",
    purpose:
      "Catatan ini tetap ada dan tidak bisa diubah. Tulis lagi untuk membetulkannya.",
    purposeOfSeveral:
      "Catatan ini tetap ada dan tidak bisa diubah. Yang menyangkut satu peserta saja, catat pada peserta itu.",
    whom: "Siapa yang mengalaminya",
    wholeExamination: "Seluruh ujian",
    text: "Apa yang terjadi",
    more: "Bila bukan baru saja",
    occurredAt: "Kapan",
    occurredAtDescription: "Kosongkan bila sekarang.",
    rules: {
      "/room": "Pilih ruang tempat kejadiannya.",
      "/text": "Tulis yang terjadi, dalam 1 sampai 2.000 karakter.",
      "/occurred_at":
        "Isi tanggal dan jam yang sudah lewat, atau kosongkan semuanya.",
    },
    record: "Catat",
    recorded: "Sudah dicatat.",
    entryRecord: "Semua yang terjadi",
    nothing: "Belum terjadi apa-apa.",
    types: {
      "entry.waiting": "Memasukkan kode",
      "entry.admitted": "Diterima",
      "entry.refused": "Ditolak",
      "entry.additional_time_set": "Waktu tambahan diubah",
      "entry.score_given": "Skor dari luar tes diisi",
      "entry.moved": "Dipindahkan ke ujian lain",
      "entry.withdrawn": "Dikeluarkan",
      "entry.reinstated": "Dimasukkan kembali",
      "attempt.termination_lifted": "Dinyatakan tidak melanggar",
      "incident.recorded": "Dicatat",
      "examination.closed": "Ujian ditutup",
      item_viewed: "Melihat soal",
      response_saved: "Jawaban tersimpan",
      item_submitted: "Mengirim soal",
      navigated: "Pindah soal",
      suspended: "Dijeda",
      resumed: "Lanjut",
      reconnected: "Terhubung lagi",
      time_granted: "Mendapat tambahan waktu",
      time_limit_elapsed: "Waktunya habis",
      adaptive_stage_received: "Menerima soal berikutnya",
      cat_engine_failure: "Mesin CAT gagal",
      terminated: "Dihentikan karena pelanggaran",
      delivery_ended: "Ujian berakhir",
      attempt_completed: "Selesai",
    },
    pauses: {
      break: {
        suspended: "Mulai istirahat",
        givenBack: "Kembali beristirahat",
        resumed: "Istirahat berakhir",
      },
      outage: {
        suspended: "Provatia tidak dapat dihubungi",
        resumed: "Provatia dapat dihubungi lagi",
      },
    },
    insteadOf: (time) => `sebelumnya ${time}`,
    takenAlongFrom: (examination) => `terbawa dari ${examination}`,
    none: "tidak ada",
    severityOf: (severity) => `Seberapa berat: ${severity}`,
  },
  results: {
    title: "Hasil",
    noResults: "Belum ada yang mengerjakan.",
    downloadReport: "Unduh laporan skor",
    readyCount: (count) => `${shown(count)} hasil siap dirilis.`,
    finalCount: (count) =>
      `${shown(count)} hasil sudah final. Peserta yang belum memilih masih bisa membatalkan hasilnya sampai ujian ditutup.`,
    notFinalCount: (count) =>
      `${shown(count)} belum final: masih dikerjakan, atau menunggu nilai atau skor.`,
    releasedCount: (count) => `${shown(count)} sudah dirilis.`,
    heldCount: (count) => `${shown(count)} ditahan.`,
    heldSince: (time) => `Ditahan sejak ${time} oleh`,
    releasedOnceClosed: "Hasil bisa dirilis setelah ujian ditutup.",
    statuses: {
      in_progress: "Masih mengerjakan",
      awaiting_rescoring: "Menunggu dihitung ulang",
      awaiting_marking: "Menunggu nilai",
      awaiting_cohort_scores: "Menunggu skor kohort",
      awaiting_outcome: "Menunggu skor tes",
      cancelled: "Dibatalkan oleh peserta",
      final: "Final",
    },
    attemptNumber: (number) => `percobaan ${String(number)}`,
    rankOf: (rank, ranked) => `peringkat ${shown(rank)} dari ${shown(ranked)}`,
    rankSoFar: (rank, ranked) =>
      `peringkat ${shown(rank)} dari ${shown(ranked)} sejauh ini`,
    rankChanged: (time, hasCut) =>
      `${hasCut ? "peringkat atau batasnya" : "posisi"} berubah ${time}`,
    placeChanged: (time, hasCut) =>
      `${hasCut ? "Peringkatnya, atau apakah ia masuk dalam batasnya," : "Posisinya di antara yang diperingkat"} berubah ${time}.`,
    rankAwaits: (count) =>
      count === 0
        ? "Ini peringkat sejauh ini."
        : `Ini peringkat sejauh ini: ${shown(count)} hasil belum diperingkat.`,
    cutOf: (within, count) =>
      `${within ? "dalam" : "di luar"} batas peringkat, yang memuat ${shown(count)} peserta`,
    notForCut: "tidak dihitung untuk batas itu",
    cutAsks: (name) =>
      `Yang dihitung hanya hasil yang “${name}”-nya benar, dan hasil ini tidak.`,
    cutRule: (within, rule) =>
      `${within ? "Dalam" : "Di luar"} batas peringkat: ${rule}`,
    score: (score, name) => `${name ?? "Skor"}: ${score}`,
    scoreOf: (score, maximum) => `${score} dari ${maximum}`,
    scoreOnScale: (score, minimum, maximum) =>
      `${score} pada skala ${minimum} sampai ${maximum}`,
    scoreToPass: (score, least) => `${score} (batas lulus ${least})`,
    isReleased: "sudah dirilis",
    isCutShort: "terpotong gangguan",
    hasIncident: "ada yang dicatat",
    isTerminated: "dihentikan karena pelanggaran",
    wasTerminated: "Dihentikan karena pelanggaran.",
    isNotRescored: "masih dengan skor lama",
    cutShort: (sections) =>
      `Mesin CAT gagal selama ${sections}, sehingga berakhir lebih awal.`,
    reportIssued: (number, issued) =>
      `Laporan skor ${number}, terbit ${issued}`,
    reportWithdrawn: (number, issued, withdrawn) =>
      `Laporan skor ${number}, terbit ${issued}, ditarik ${withdrawn}`,
    release: (count) => `Rilis ${shown(count)} hasil`,
    releaseTitle: (count, title) => `Rilis ${shown(count)} hasil ${title}?`,
    releaseConsequences: (others, withIncidents) =>
      [
        "Peserta langsung melihat hasilnya, dan rilis tidak bisa ditarik kembali.",
        ...(others === 0 ? [] : [`${shown(others)} tidak ikut dirilis.`]),
        ...(withIncidents === 0
          ? []
          : [
              `Ada yang dicatat tentang ${shown(withIncidents)} peserta. Baca dulu.`,
            ]),
      ].join(" "),
    releasesHeld: (count) =>
      `${shown(count)} di antaranya sedang ditahan. Baca dulu alasannya.`,
    holdConsequences: (count) =>
      `${shown(count)} ditahan: setiap rilis melewatinya sampai seseorang mencentangnya lewat “Rilis sebagian saja”.`,
    releaseBeforeRanks: (count) =>
      `Peringkat belum final: ${shown(count)} hasil belum diperingkat. Sampai saat itu peserta melihat peringkat sejauh ini, dan belum melihat siapa yang masuk batas peringkat.`,
    leftOutSince: (count, names) =>
      `${shown(count)} di antaranya tidak ikut dirilis${names === "" ? "" : `: ${names}`}.`,
    notHeldSince: (count, names) =>
      `${shown(count)} hasil tidak bisa ditahan lagi${names === "" ? "" : `: ${names}`}.`,
    became: {
      held: "baru saja ditahan",
      withdrawn: "dikeluarkan",
      released: "sudah dirilis",
      notFinal: "belum final lagi",
    },
    notFinal: (isAnyReleased) =>
      `${isAnyReleased ? "Belum semuanya dirilis" : "Tidak ada yang dirilis"}: salah satu yang dipilih belum final lagi. Lihat lagi daftarnya.`,
    heldMeanwhile: (isAnyReleased) =>
      `${isAnyReleased ? "Belum semuanya dirilis" : "Tidak ada yang dirilis"}: salah satunya baru saja ditahan, atau yang Anda tahan baru saja dirilis. Periksa lagi daftarnya.`,
    releasedNow: (count) => `${shown(count)} hasil dirilis.`,
    heldNow: (count) => `${shown(count)} hasil ditahan.`,
    releaseSome: "Rilis sebagian saja",
    stopChoosing: "Batal memilih",
    chooseWhom: "Hapus centang pada hasil yang Anda tahan.",
    chooseHeld: "Centang hasil yang ditahan untuk merilisnya.",
    chooseNobody: "Hapus semua centang",
    chooseEveryone: "Centang semua",
    choose: (name) => `Pilih ${name}`,
    export: "Unduh hasil",
    exportHeadings: {
      attempt: "Percobaan",
      status: "Status",
      started_at: "Mulai",
      completed_at: "Selesai",
      released_at: "Dirilis",
      withdrawn: "Dikeluarkan",
      report_number: "Laporan skor",
      withdrawn_report_numbers: "Laporan skor yang ditarik",
      sections_cut_short: "Terpotong gangguan",
      terminated: "Dihentikan karena pelanggaran",
      rank: "Peringkat",
      rankSoFar: "Peringkat sejauh ini",
      within_cut: "Dalam batas peringkat",
    },
    yes: "Ya",
    no: "Tidak",
    exportPurpose:
      "Tiga lembar: hasil, apa kata jawaban tentang setiap soal, dan semua jawaban.",
    withoutAnswers:
      "Berkas Excel yang Anda simpan hanya berisi hasil, tanpa jawaban. Semua jawaban bisa diunduh sebagai tabel (CSV).",
    downloadAnswers: "Unduh jawaban",
    questions: {
      sheet: "Soal",
      answersSheet: "Jawaban",
      headings: {
        question: "Nomor soal",
        title: "Judul",
        doubt: "Perlu dilihat",
        doubtUnchecked: "Perlu dilihat (kunci belum diperiksa)",
        opened: "Dibuka oleh",
        right: "Dijawab benar oleh",
        shareRight: "Benar (%)",
        restOfRight: "Poin mereka yang benar, di soal lain (%)",
        restOfOthers: "Poin yang lainnya, di soal lain (%)",
        rightAnswer: "Kunci",
        answers: "Yang dijawab",
        averageScore: "Rata-rata poin",
        answer: "Jawaban",
        isRight: "Benar",
        score: "Poin",
        maximum: "Poin tertinggi",
      },
      doubts: {
        key: "Mungkin kuncinya salah",
        hard: "Mungkin terlalu sulit",
        easy: "Mungkin terlalu mudah",
      },
      annulled: "Dianulir",
      unanswered: "tidak dijawab",
      neverOpened: "Tidak dibuka",
    },
    reportsOf: "Laporan skor dari",
    downloadReports: "Unduh laporan skor",
    reportsPurpose:
      "Satu berkas untuk dicetak satu sisi, urut nomor ujian. Yang belum punya laporan tercantum paling depan, beserta alasannya.",
    reportsFile: "laporan skor",
    reportsOff: "Ujian ini tidak menerbitkan laporan skor.",
    tooManyReports:
      "Satu berkas memuat paling banyak 10.000 laporan skor. Jika ujiannya memakai ruang, unduh per ruang, satu demi satu.",
    exportFile: "hasil",
    asOf: (time) => `Keadaan per ${time}`,
    completed: (time) => `Selesai: ${time}.`,
    releasedAt: (time) => `Dirilis: ${time}.`,
    notReleased: "Belum dirilis.",
    neverReleased:
      "Hasil ini tidak dirilis. Saat membatalkannya, peserta membaca skor yang berlaku waktu itu.",
    cancellable: "Peserta masih bisa membatalkannya sampai ujian ditutup.",
    otherAttempts: "Percobaan lain:",
    isRankedBy: "peringkatnya dihitung dari sini",
    candidateReads: "Yang dibaca peserta",
    readsWithdrawal: "Bahwa ia tidak lagi terdaftar di ujian ini.",
    readsMove:
      "Bahwa kodenya tidak dipakai lagi, karena ia dipindahkan ke ujian lain.",
    scores: "Skor",
    otherScores: "Skor yang tidak dibaca peserta",
    awaited: "Menunggu skor",
    settling: "Sudah dinilai, skornya sedang disimpan",
    rank: "Peringkat",
    outcomes: "Variabel",
    history: "Bagaimana hasil ini terjadi",
    markedAs: (mark, question) =>
      question === "" ? `Dinilai ${mark}` : `${question} dinilai ${mark}`,
    correctedTo: (score, question, before) =>
      [
        question || "Skor",
        "dikoreksi",
        ...(before === undefined ? [] : ["dari", before]),
        ...["menjadi", score],
      ].join(" "),
    wasReleased: "Dirilis",
    whileWriting: "Yang terjadi selama mengerjakan",
    revisions: {
      completion: "Selesai mengerjakan",
      cohort_scores: "Skor kohort dihitung",
      rescored: "Ujiannya dihitung ulang",
      last_report: "Mesin CAT menghitung jawaban terakhir",
    },
    atOnce: "Beberapa perubahan yang sampai ke hasil ini sekaligus",
    versionInPlace: (name, version, replaced) =>
      replaced === undefined || replaced === version
        ? `${name}: versi ${String(version)}`
        : `${name}: versi ${String(version)} menggantikan versi ${String(replaced)}`,
    questionTitled: (question, title) => `${question} “${title}”`,
    passMarkOf: (name) => `Batas lulus ${name}`,
    scoreGiven: (name, before, after) =>
      after === undefined
        ? `${name} ditiadakan`
        : before === undefined
          ? `${name} masuk: ${after}`
          : `${name} diubah dari ${before} menjadi ${after}`,
    enteredBy: "Dimasukkan oleh:",
    scoreBecame: (name, before, after) =>
      after === undefined
        ? `${name} tidak ada lagi`
        : before === undefined
          ? `${name} ${after}`
          : `${name} ${before} menjadi ${after}`,
    total: "Total",
    withTest: (title, version) =>
      `Dengan tes ${title}, versi ${String(version)}`,
    items: "Soal",
    noItems: "Tidak ada soal yang dibuka.",
    rightCount: (right, count) => `${shown(right)} dari ${shown(count)} benar.`,
    neverOpenedCount: (count, points) =>
      `${shown(count)} tidak pernah dibuka${points === 0 ? "" : `, seharga ${shown(points)} poin`}.`,
    answersAfterClose: "Soal dan jawabannya bisa dibaca setelah ujian ditutup.",
    answered: (isRight, given, right) =>
      given === undefined || right === undefined
        ? isRight
          ? "Benar."
          : given === ""
            ? "Tidak dijawab."
            : "Tidak benar."
        : isRight
          ? `Jawabannya ${given}, benar.`
          : `${given === "" ? "Tidak dijawab" : `Jawabannya ${given}`}, yang benar ${right}.`,
    neverOpened: "Tidak pernah dibuka.",
    annulled: "Dianulir: semua dapat poinnya.",
    annulledQuestion: (question) => `${question}: semua dapat poinnya`,
    points: (points) => `${shown(points)} poin`,
    rightAnswer: "Jawaban yang benar",
    inItemBank: (version) => `Halaman soal ini, versi ${String(version)}`,
    trace: "Cara skornya dihitung",
    key: "Pengenal di tes",
    duration: "Lamanya",
    responses: "Jawaban",
    comment: "Catatan peserta",
    noValue: "Tidak ada",
    saveFile: (name) => `Simpan ${name}`,
    marks: "Nilai dari penilai",
    marksOf: (question) => `Nilai dari penilai untuk ${question}`,
    noMarks: "Belum ada yang menilai.",
    marker: "Penilai",
    mark: "Nilai",
    markComment: "Komentar",
    markedAt: "Kapan",
    doesNotCount: "Tidak dihitung",
    markedIn: {
      outOf: (maximum) => `dengan poin tertinggi ${maximum}`,
      between: (minimum, maximum) => `dengan ${minimum} sampai ${maximum} poin`,
      atLeast: (minimum) => `dengan poin mulai dari ${minimum}`,
      any: "tanpa poin tertinggi atau terendah",
    },
    givenInOtherRange: (given, gives) =>
      `Diberikan ${given}, sedangkan soal ini sekarang dinilai ${gives}.`,
    changedByMarker: "Diubah oleh penilainya",
    corrections: "Koreksi",
    correctionsOf: (question) => `Koreksi untuk ${question}`,
    correctedBy: "Siapa",
    correctedOutcome: "Skor",
    correctedValue: "Skor baru",
    correctedAt: "Kapan",
    reason: "Alasan",
    correct: "Koreksi skornya",
    corrected: "Skornya sudah dikoreksi.",
    correctionOf: (question) => `Koreksi skor ${question}`,
    correctionExplanation:
      "Skor baru menggantikan skor dari nilai penilai, dan nilai itu tetap tercatat. Peserta yang sudah bisa membaca hasilnya akan langsung melihat skor baru itu.",
    correctionReasonDescription:
      "Misalnya banding yang diterima. Peserta membacanya hanya bila meminta datanya.",
    correctionRules: {
      "/outcome": "Pilih skor yang diberikan penilai.",
      "/value":
        "Isi skor lain dari yang sekarang, di dalam rentangnya, dengan paling banyak 2 desimal, dan tulis seribu sebagai 1000.",
      "/reason": "Isi alasan dengan 1 sampai 2.000 karakter.",
    },
    changedFirst: (who, score, reason) =>
      `${who} ${score === undefined ? "meniadakan skor ini" : `mengubah skor ini menjadi ${score}`} setelah Anda membukanya${reason === undefined ? "" : `: “${reason}”`}. Isian Anda belum disimpan. Periksa, lalu tekan lagi untuk menggantikannya.`,
    engine: {
      heading: "Skor yang belum masuk",
      awaited: (names) =>
        `Hasil ini menunggu ${names}, dan belum final sampai semuanya diisi atau ditiadakan.`,
      rule: (isWhole, minimum, maximum) =>
        `Isi ${isWhole ? "bilangan bulat" : "angka"}${bounds(minimum, maximum)}.`,
      give: "Isi skor ini",
      giveOf: (name) => `Isi skor ini, ${name}`,
      leaveOut: "Tiadakan",
      leaveOutOf: (name) => `Tiadakan, ${name}`,
      leaveOutTitle: (name) => `Tiadakan ${name}?`,
      leaveOutConsequences:
        "Semua skor yang dihitung darinya ikut hilang, juga lulus tidaknya peserta. Tanpa skor yang menentukan peringkat, peserta tidak punya peringkat dan tidak masuk atau keluar batas peringkat. Tanpa skor apa pun, laporan skor tidak diterbitkan.",
      isGiven: (name) => `${name} sudah punya skor.`,
      isLeftOut: (name) => `Hasil ini tanpa ${name}.`,
      atCandidate: "Isi di halaman peserta",
      change: "Ubah",
      changeOf: (name) => `Ubah ${name}`,
      changeConsequence:
        "Skor baru menggantikan yang sekarang. Peserta yang sudah bisa membaca hasilnya akan langsung melihat skor baru itu.",
      outdated:
        "Skor ini masih skor sebelum hitung ulang. Mesin CAT yang menghitungnya, dari jawaban dengan skor yang lama.",
      outdatedRemedy: (name) =>
        `Minta pengelola mesin itu menghitungnya lagi dari hasil ini, lalu tekan ${name}. Isi juga bila skornya tetap sama.`,
    },
    rescore: "Hitung ulang",
    cohort: {
      explanation:
        "Skor kohort dihitung dari percobaan setiap peserta setelah ujian ditutup dan semua jawaban dinilai, lalu ditulis ke sebuah luaran tes. Hasil menunggunya sebelum dapat dirilis.",
      ofEach:
        "Kemampuan dihitung dari setiap percobaan setelah percobaan itu selesai dan dinilai, lalu ditulis ke sebuah luaran tes. Hasilnya menunggu skor ini sebelum dirilis.",
      scores: "Skor",
      none: "Ujian ini tidak menyatakan skor kohort.",
      target: "Ditulis ke",
      computed: "Cara menghitung",
      standardises: (source) => `Menstandarkan ${source}`,
      ability: (discrimination, difficulty) =>
        `Kemampuan menurut model logistik dua parameter, dari ${discrimination} dan ${difficulty} setiap soal`,
      itemsOf: "Dari",
      wholeTest: "Seluruh tes",
      mean: "Rata-rata",
      deviation: "Simpangan baku",
      file: "Tes dari templat sudah membawa skor kohortnya. Untuk tes impor, pilih berkas JSON yang datang bersama tesnya. Isinya menggantikan semua skor di sini.",
      fileRule: "Pilih berkas JSON yang berisi daftar skor kohort.",
      ofFile: "Ini skor dari berkas, belum disimpan.",
      unchanged: "Isinya sama dengan yang sekarang.",
      changes: (targets) => `Berubah: ${targets}.`,
      adds: (targets) => `Baru: ${targets}.`,
      leavesOut: (targets) => `Tidak ada lagi: ${targets}.`,
      use: "Pakai skor ini",
      refusedFile:
        "Tes ini tidak bisa memakai skor dari berkas itu. Yang perlu diperbaiki oleh pembuat berkasnya:",
      lastComputation: "Perhitungan terakhir",
      computing: "Sedang dihitung.",
      onceClosed:
        "Skor dihitung setelah ujian ditutup dan semua jawaban dinilai.",
      awaited: "Semua hasil menunggu skor kohort.",
      give: "Isi skor yang masih ditunggu hasilnya. Bila tidak ada yang ditunggu, perbaiki tesnya, lalu hitung ulang ujian ini.",
      itsResult: "Hasil percobaan itu",
      written: (time) => `Ditulis ke setiap hasil ${time}.`,
      bounded: (count) =>
        `Skor ${shown(count)} peserta berada di luar skor terendah atau tertinggi yang diizinkan tesnya, dan ditulis sebesar batas itu.`,
      compares: (least, most) =>
        least === most
          ? `Skor terstandar membandingkan ${shown(most)} peserta.`
          : `Skor terstandar membandingkan ${shown(least)} sampai ${shown(most)} peserta, yaitu yang mendapat bagian tesnya masing-masing.`,
      standardised: (formula, source, candidates, mean, deviation) =>
        `Dihitung sebagai ${formula}. Dari ${shown(candidates)} peserta, rata-rata ${source} adalah ${mean} dan simpangan bakunya ${deviation}.`,
      newScale: "Skor kohort dihitung dengan skala baru",
      countsSince:
        "Skala ini memperhitungkan setiap hasil seperti saat itu, dengan setiap nilai, skor dari luar tes, peserta yang dikeluarkan, dan hitung ulang sejak skala sebelumnya.",
      spread: (candidates, mean, deviation) =>
        mean === undefined || deviation === undefined
          ? `tanpa perbedaan di antara ${shown(candidates)} peserta`
          : `rata-rata ${mean} dan simpangan baku ${deviation} dari ${shown(candidates)} peserta`,
      withoutSpread: (source, candidates, mean) =>
        `Dari ${shown(candidates)} peserta, ${source} tidak berbeda, jadi skornya sama dengan rata-rata skalanya, ${mean}.`,
      beyond: (bound) =>
        `Itu di luar yang diizinkan tesnya, jadi skornya ${bound}.`,
      ofEarlierScale:
        "Skor kohort sudah dihitung ulang tanpa peserta ini, jadi skor ini memakai skala sebelumnya.",
      comparesFew: (few) =>
        `Di antara kurang dari ${shown(few)} peserta, skor ini tidak banyak berarti: satu jawaban benar lagi bisa mengubahnya jauh.`,
      refusedAt: (time, reason) => `${time} tidak ada yang ditulis: ${reason}`,
      refusedSince: (reason) =>
        `Setidaknya satu hasil masih menunggu skor kohortnya: ${reason} Skor yang lain tetap berlaku.`,
      refusals: {
        no_completed_attempts: "tidak ada yang menyelesaikan percobaan.",
        source_missing:
          "satu percobaan tidak punya skor pada luaran yang distandarkan, atau masih menunggu skor yang menentukannya.",
      },
      withoutWithdrawn:
        "Peserta yang dikeluarkan tidak diikutkan mulai perhitungan berikutnya.",
      computeAgain: "Hitung ulang",
      computeAgainTitle: "Hitung ulang skor kohort?",
      computeAgainConsequences: (released) =>
        `${released === undefined ? "Hasilnya" : `${shown(released)} hasil`} sudah dirilis. Skor dan peringkatnya bisa berubah, begitu pula siapa yang lulus. Laporan skor yang isinya berubah ditarik dan diganti dengan yang baru.`,
      reasonDescription:
        "Misalnya \u201cDua peserta dikeluarkan\u201d. Staf membacanya di setiap hasil.",
      asked: "Skor kohort sedang dihitung ulang.",
      awaitingMarks: (count) =>
        `${shown(count)} percobaan masih menunggu nilai. Nilai dulu.`,
    },
    rescoringProgress: (rescored, attempts, skipped) =>
      `Menghitung ulang: ${shown(rescored)} dari ${shown(attempts)} selesai.${skipped === 0 ? "" : ` ${shown(skipped)} tetap seperti semula.`}`,
    isRescored: "Ujian ini sedang dihitung ulang.",
    untilRescored:
      "Sampai selesai, hasilnya belum punya skor dan belum bisa dirilis.",
    computingCohortScores: "Skor kohort sedang dihitung.",
    keysToCheck: {
      title: "Kunci yang perlu diperiksa",
      check:
        "Sebelum hasil dirilis, periksa apakah kunci soal-soal ini memang benar.",
      checkReleased:
        "Hasil sudah dirilis. Tetap periksa apakah kunci soal-soal ini memang benar.",
      checkAtOnce:
        "Periksa apakah kunci soal-soal ini memang benar: peserta membaca hasilnya begitu selesai.",
      ifWrong: "Bila kuncinya salah, perbaiki soalnya, lalu hitung ulang.",
      askIfWrong:
        "Bila kuncinya salah, minta administrator memperbaiki soalnya dan menghitung ulang.",
      everyQuestion:
        "Lembar “Soal” dari hasil yang diunduh menunjukkan semua soal.",
      askToCheck:
        "Minta orang yang boleh membaca soal memeriksa kunci-kunci ini: peserta membaca hasilnya begitu selesai.",
      isRight: "Kuncinya benar",
      confirmTitle: (question) => `Apakah kunci “${question}” benar?`,
      confirmConsequences:
        "Ini tidak bisa dibatalkan. Soal ini hilang dari daftar, dan kuncinya tidak diragukan lagi sampai soalnya diperbaiki.",
      confirmed: (title) => `Kunci “${title}” tetap seperti semula.`,
      notInDoubt:
        "Soal ini sudah diperbaiki, atau kuncinya tidak lagi diragukan. Muat ulang hasilnya.",
      corrected: "Soal ini sudah diperbaiki.",
      ofAnother:
        "Di sebagian besar soal, sebuah jawaban salah lebih sering dipilih daripada kuncinya. Mungkin ini kunci paket soal lain.",
      untold: "Soalnya terlihat di sini oleh yang boleh membaca soal.",
      unchecked: (questions) => `Kunci yang tidak diperiksa: ${questions}.`,
      reasons: {
        few_candidates: (count) =>
          `${shown(count)} soal dengan kurang dari 30 jawaban yang sudah dinilai`,
        scored_elsewhere: (count) =>
          `${shown(count)} soal yang dinilai orang atau program lain`,
        no_greatest_score: (count) =>
          `${shown(count)} soal tanpa poin tertinggi`,
        every_option_scores: (count) =>
          `${shown(count)} soal yang setiap pilihannya memberi poin`,
        several_questions: (count) =>
          `${shown(count)} soal yang dinilai jadi satu, seperti isian dalam satu teks`,
      },
      counting: "Jawaban sedang dihitung untuk memeriksa kuncinya.",
      unknown: "Jawaban masih dihitung, jadi kuncinya belum diperiksa.",
      share: (percent) => `${percent} benar`,
      choseKey: (count, option) =>
        `${count === 0 ? "Tidak ada yang" : `${shown(count)} orang`} memilih kuncinya, ${option}.`,
      chose: (count, option) => `${shown(count)} memilih ${option}.`,
    },
    count: (count) => `${shown(count)} hasil`,
    lastRescoring: "Hitung ulang terakhir:",
    changed: {
      title: "Yang berubah karena hitung ulang terakhir",
      counts: (scores, ranks) =>
        scores + (ranks ?? 0) === 0
          ? `Tidak ada skor${ranks === undefined ? "" : " dan peringkat"} yang berubah`
          : `${shown(scores)} skor${ranks === undefined ? "" : ` dan ${shown(ranks)} peringkat`} berubah`,
      passes: (lost, gained) =>
        `Paling atas: ${[
          ...(lost === 0
            ? []
            : [`${shown(lost)} hasil yang tadinya lulus dan sekarang tidak`]),
          ...(gained === 0
            ? []
            : [
                `${shown(gained)} hasil yang tadinya tidak lulus dan sekarang lulus`,
              ]),
        ].join(", lalu ")}.`,
      by: {
        item: (title, version, reason, time, name) =>
          `Soal “${title}” dihitung ulang dengan versi ${String(version)}${name === undefined ? "" : ` oleh ${name}`}, ${time}: “${reason}”.`,
        test: (title, version, reason, time, name) =>
          `Tes “${title}” dihitung ulang dengan penskoran versi ${String(version)}${name === undefined ? "" : ` oleh ${name}`}, ${time}: “${reason}”.`,
      },
      annulled: (title, reason, time, name) =>
        `Semua yang mendapat soal “${title}” diberi poinnya${name === undefined ? "" : ` oleh ${name}`}, ${time}: “${reason}”.`,
      together:
        "Semuanya berjalan bersamaan, jadi ini perubahan dari semuanya.",
      ofBefore: "Yang di bawah ini berubah karena hitung ulang sebelumnya.",
      seen: "Peserta yang hasilnya sudah dirilis melihat skor barunya, atau, bila barisnya menyebut “Sudah berubah lagi”, skor yang berlaku sekarang.",
      unseen: "Belum ada peserta yang melihat skornya.",
      readToChoose:
        "Belum ada hasil yang dirilis, tetapi peserta mungkin sudah membaca skor lamanya saat selesai, untuk memilih apakah hasilnya dipertahankan atau dibatalkan.",
      cancelled:
        "Beri tahu peserta yang membatalkan hasilnya, bila skornya berubah, bahwa kode yang sama kini menampilkan skor barunya dan bisa dipakai mempertahankan hasil itu.",
      nothing:
        "Yang berubah karena hitung ulang tampil di sini setelah hitung ulangnya selesai dan skor kohortnya, bila ada, sudah dihitung.",
      left: "Semua yang hasilnya berubah sudah tidak ada di ujian ini.",
      noLongerListed: (count) =>
        `${shown(count)} di antara hasil ini tidak tercantum lagi: pesertanya sudah dikeluarkan atau dihapus.`,
      since: "Sudah berubah lagi",
      became: (before, after, name) =>
        `${name === undefined ? "" : `${name}: `}${
          before === after
            ? `${name === undefined ? "Tetap" : "tetap"} ${String(after)}`
            : after === undefined
              ? `${String(before)}, sekarang tidak ada`
              : before === undefined
                ? `${after}, sebelumnya tidak ada`
                : `${before} menjadi ${after}`
        }`,
      rank: (became) => `peringkat ${became}`,
      save: "Unduh yang berubah",
      file: "hitung ulang",
      before: (name) => `${name} sebelum`,
      after: (name) => `${name} sesudah`,
    },
    notRescoredCount: (count) =>
      `Hitung ulang menyisakan skor lama di ${shown(count)} hasil.`,
    showNotRescored: "Tampilkan yang ini saja",
    showEveryResult: "Tampilkan semua hasil",
    notRescored: {
      tried_more_than_once: (version) =>
        `Skor ini masih skor sebelum hitung ulang dengan versi ${String(version)}. Peserta mencoba soalnya lebih dari sekali, dan hanya jawaban terakhir yang disimpan.`,
      shown_otherwise: (version) =>
        `Skor ini masih skor sebelum hitung ulang dengan versi ${String(version)}. Versi itu akan menampilkan angka atau teks lain dari yang dijawab peserta.`,
      answer_unreadable: (version) =>
        `Jawabannya tidak dapat dibaca saat ujian berakhir, sehingga hitung ulang dengan versi ${String(version)} tidak memberinya skor.`,
    },
    notRescoredRemedies: {
      tried_more_than_once:
        "Bila skornya salah, perbaiki soalnya sampai tidak memberi petunjuk di antara percobaan, lalu hitung ulang. Semua peserta lalu dinilai dari jawaban terakhirnya.",
      shown_otherwise:
        "Bila skornya salah, kembalikan angka dan teks soalnya seperti yang dilihat peserta, perbaiki penskorannya saja, lalu hitung ulang.",
      answer_unreadable:
        "Tidak ada versi yang dapat memberi skor untuk jawaban ini. Di halaman soalnya, semua bisa mendapat poinnya.",
    },
    rescoreAgain: (question) => `Perbaiki ${question}`,
    replacements: "Dihitung ulang dengan",
    rescoreWith: (title) => `Hitung ulang dengan “${title}”`,
    asking: {
      title: (title) => `Hitung ulang dengan “${title}”?`,
      reasonDescription:
        "Misalnya \u201cKuncinya B, padahal yang benar C\u201d. Staf membacanya di setiap hasil.",
      rules: { "/reason": "Isi alasan 1 sampai 500 karakter." },
      ofPassages: (titles) =>
        `Tampilkan ${titles} kepada yang mulai dari sekarang?`,
      passageReasonDescription:
        "Misalnya \u201cTahun di bacaannya salah\u201d. Staf membacanya di setiap hasil.",
      withoutPassages: (titles) =>
        `Yang baru mulai masih membaca versi lama ${titles} di samping soal ini, sampai Anda memakai bacaan yang sudah diperbaiki juga.`,
    },
    rescoreConsequences:
      "Skor semua yang sudah mulai dihitung dengan yang Anda pilih, dan hasil yang sudah dirilis ikut berubah. Peserta yang belum mulai mendapat versi yang sudah diperbaiki. Yang lain tetap mendapat soalnya seperti semula, dan membaca pembahasan yang sudah diperbaiki setelah selesai: sebelum itu, pembahasan yang muncul setelah tiap soal masih yang lama. Nilai dari penilai tetap, tetapi jawaban yang nilainya tidak diizinkan versi itu dinilai lagi.",
    leavesEngineScore:
      "Skor yang dihitung mesin CAT, misalnya kemampuan, tidak ikut berubah. Hasil ujian lalu menampilkan skor siapa saja itu, dan apa yang perlu dilakukan.",
    changedSince: "Berubah sejak ujian ini",
    correctedQuestion: "Soal",
    correctedPassage: "Bacaan",
    correctedSet: "Kumpulan soal",
    correctedTest: "Tes",
    passageReaches:
      "Yang mulai dari sekarang membaca versi yang sudah diperbaiki. Yang sudah mulai tetap memakai versi saat mereka mulai, dan tidak ada skor yang berubah.",
    correctedPassages: (titles) =>
      `Bersama bacaan ${titles} yang sudah diperbaiki: yang mulai dari sekarang membacanya, dan yang sudah mulai tetap memakai versi saat mereka mulai.`,
    otherFiles:
      "Bersama gambar, suara, atau gaya lain di petunjuk atau umpan balik tesnya, untuk yang mulai dari sekarang.",
    partsChanged: (parts) => `Yang berubah: ${parts}.`,
    contentParts: {
      key: "jawaban benarnya",
      scoring: "penskorannya",
      text: "teks atau pilihannya",
      files: "gambar, suara, atau berkas lain",
      explanation: "pembahasannya",
      guide: "panduan untuk penilai",
    },
    nothingChanged:
      "Yang dibaca peserta dan yang menentukan skor tidak ada yang berubah.",
    isAgain: (version) => `Ini kembali menjadi versi ${String(version)}.`,
    isReplacedAgain: (version) =>
      `Ini kembali menjadi versi ${String(version)}, yang di sini sudah diganti oleh penghitungan ulang.`,
    wasReplaced:
      "Versi ini pernah dipakai di sini, sampai diganti oleh penghitungan ulang.",
    replacedFor: (reason, time, name) =>
      `Diganti${name === undefined ? "" : ` oleh ${name}`}, ${time}: “${reason}”.`,
    takesPoints:
      "Semua peserta di sini sudah diberi poinnya. Hitung ulang dengan versi ini mengambil poin itu kembali.",
    putsBack: (titles) =>
      `Dengan ini, versi lama ${titles} juga dipakai lagi. Lihat dulu baris soal itu.`,
    answeredBefore:
      "Yang sudah mulai menjawab soal ini dengan bunyinya yang lama. Bila waktu itu tidak ada jawaban yang benar, beri semua orang poinnya saja di halaman soalnya.",
    answeredBeforeOf: (titles) =>
      `Yang sudah mulai menjawab ${titles} dengan bunyi yang lama. Bila waktu itu tidak ada jawaban yang benar, beri semua orang poinnya saja di halaman soal itu.`,
    usePassage: "Pakai bacaan yang sudah diperbaiki",
    usePassageOf: (title) => `Pakai bacaan “${title}” yang sudah diperbaiki`,
    goesOnWithEarlier:
      "Ujian ini tetap memakai versi lama. Ujian lain bisa memakai perubahannya.",
    passMarkMissing: "batas lulusnya, yang tidak ada lagi",
    everyonePasses:
      "Setiap hasil di sini menyebutkan apakah peserta lulus. Agar semua lulus, beri tes batas lulus yang dicapai semua orang, misalnya 0, lalu hitung ulang dengan itu.",
    rescoredScoring: "Penskoran tes",
    correctedScoring: (changed) => `Penskoran tes: ${changed}`,
    scoringParts: {
      conversion_table: "tabel konversi",
      pass_mark: "batas lulus",
      weight: "bobot",
    },
    cannotBeUsed: (differences) =>
      `Tidak dapat dipakai, karena bukan hanya penskorannya yang berubah: ${differences}.`,
    differences: {
      questions: (place) =>
        place === undefined ? "soal-soalnya" : `soal di ${place}`,
      arrangement: (place) =>
        place === undefined ? "susunannya" : `susunan ${place}`,
      time_limit: (place) =>
        place === undefined ? "batas waktunya" : `batas waktu ${place}`,
      text: (place) => (place === undefined ? "teksnya" : `teks ${place}`),
      outcome_missing: (place) => `skor ${place ?? ""}, yang tidak ada lagi`,
      outcome_kind: (place) => `skor ${place ?? ""}, yang jenisnya lain`,
      responses: (place) =>
        place === undefined ? "bentuk jawabannya" : `bentuk jawaban ${place}`,
      marks: (place) =>
        place === undefined
          ? "poin dari penilainya"
          : `poin dari penilai ${place}`,
      passage: () => "bacaannya",
      points: (place) => (place === undefined ? "poinnya" : `poin ${place}`),
      choice_missing: (place) =>
        place === undefined
          ? "poin untuk pilihan yang tidak ada di soal peserta"
          : `poin untuk pilihan di ${place} yang tidak ada di soal peserta`,
      content: (place) =>
        place === undefined
          ? "isinya, yang tidak dapat disajikan di tes ini"
          : `isi ${place}, yang tidak dapat disajikan di tes ini`,
    },
    changedMeanwhile:
      "Tidak ada yang dihitung ulang: ini sudah berubah sejak Anda membacanya.",
    rescoredBySomebody:
      "Orang lain sedang menghitung ulang sekarang. Siapa dan alasannya tertulis di sini setelah selesai.",
    shownAsNow: "Daftar di bawah sudah yang terbaru.",
    pointsChanged:
      "Poinnya berubah, jadi soal ini ikut dengan tesnya: hitung ulang dengan tesnya, setelah tes itu memakai versi ini.",
    passageChanged:
      "Bacaannya sekarang lain, jadi soal ini ikut dengan tesnya: hitung ulang dengan tesnya, setelah tes itu memakai versi ini.",
    correctedWithIt: (count) =>
      `Bersama ${String(count)} soal di dalamnya yang sudah diperbaiki.`,
    markedAgain: (count, given, gives) =>
      `${shown(count)} jawaban dinilai ${given}, sedangkan versi ini dinilai ${gives}. Penilai harus menilainya lagi.`,
    annulledIn: (examination, reason) =>
      `Dianulir di ${examination}: “${reason}” Di halaman soal ini, semua peserta di sini juga bisa diberi poinnya.`,
    openQuestion: "Buka soalnya",
    openQuestionOf: (title) => `Buka soal ${title}`,
    annulledElsewhere: "Dianulir di ujian lain, tetapi belum di sini",
    correctedNotUsed:
      "Sudah diperbaiki sejak ujian ini, tetapi belum dipakai di sini",
    putBackNotUsed:
      "Sudah kembali ke versi lama sejak ujian ini, tetapi belum dipakai di sini",
    putBackToReplaced:
      "Sudah kembali ke versi yang di sini diganti oleh penghitungan ulang",
    passagesNotUsed: "Yang baru mulai masih membaca versi lama",
    filesNotUsed:
      "Yang baru mulai masih mendapat gambar, suara, atau gaya lama di petunjuk atau umpan balik tesnya.",
    setsNotUsed:
      "Ujian ini tetap memakai soal yang lama dari kumpulan soal yang sudah diubah ini",
    questionsCorrected: (count) =>
      `${shown(count)} soal sudah diperbaiki sejak ujian ini, tetapi belum dipakai di sini.`,
    questionsPutBack: (count) =>
      `${shown(count)} soal sudah kembali ke versi lama sejak ujian ini, tetapi belum dipakai di sini.`,
    scoringPutBack:
      "Penskoran tesnya sudah kembali ke versi lama sejak ujian ini, tetapi belum dipakai di sini.",
    scoringCorrected:
      "Penskoran tesnya sudah diperbaiki sejak ujian ini, tetapi belum dipakai di sini.",
    correctedUnchecked:
      "Belum bisa diperiksa apakah ada soal yang sudah diperbaiki atau dianulir. Buka lagi halaman ini sebelum merilis.",
    lookAtCorrected: "Lihat dulu sebelum merilis",
    askAboutCorrected:
      "Minta administrator melihatnya dulu sebelum Anda merilis.",
    useCorrection: "Lihat dan hitung ulang",
    noCorrection:
      "Sejak ujian ini, belum ada perbaikan yang masih bisa dipakainya.",
    openQuestions: "Buka soal-soal tesnya",
  },
};
