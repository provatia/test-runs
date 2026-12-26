import type { Strings } from "./locale.ts";
import { UNAVAILABLE } from "./unavailable.ts";

/** `count` with the points Indonesian writes in a number of thousands. */
export function shown(count: number): string {
  return count.toLocaleString("id");
}

/** The strings in Indonesian. Each is read aloud before it is changed. */
export const INDONESIAN: Strings = {
  product: "Provatia",
  languages: { en: "English", id: "Bahasa Indonesia" },
  ...UNAVAILABLE.id,
  cancel: "Batal",
  more: "Lainnya",
  save: "Simpan",
  saved: "Tersimpan.",
  undo: "Batalkan",
  whoChanged: "Siapa yang mengubah ini",
  unscannedFiles:
    "Berkas dari peserta tidak diperiksa dari virus. Perlindungan di komputer Anda yang harus melakukannya.",
  refresh: "Muat ulang",
  findPerson: "Cari nama atau nomor",
  nobody: "Tidak ada orang di sini.",
  nobodyFound: "Tidak ada yang bernama atau bernomor itu di sini.",
  restored: "Ini yang Anda kerjakan tadi dan belum disimpan.",
  startOver: "Buang dan mulai dari awal",
  areas: {
    examinations: "Ujian",
    itemBank: "Soal",
    candidates: "Peserta",
    settings: "Pengaturan",
  },
  shell: {
    navigation: "Bagian",
    notFoundTitle: "Halaman tidak ditemukan",
    notFound: "Tidak ada halaman Anda di alamat ini.",
    notLoadedTitle: "Halaman ini tidak dapat dimuat",
    toStart: "Ke halaman awal",
    timeZone: (zone) => `Waktu yang ditampilkan adalah waktu ${zone}.`,
  },
  signIn: {
    title: "Masuk",
    ended: "Anda sudah keluar. Masuk lagi untuk melanjutkan.",
    emailAddress: "Alamat email",
    password: "Kata sandi",
    continue: "Lanjut",
    code: "Kode",
    codeDescription: "6 angka di aplikasi autentikator Anda.",
    submit: "Masuk",
    back: "Kembali",
    notAccepted:
      "Tidak diterima. Periksa alamat email, kata sandi, dan kodenya. Setelah beberapa kali gagal, Anda harus menunggu 15 menit.",
    missingEmailAddress: "Isi alamat email Anda.",
    missingPassword: "Isi kata sandi Anda.",
    missingCode: "Isi kode dari aplikasi autentikator Anda.",
  },
  signInLink: {
    title: "Siapkan akun Anda",
    linkMissing: "Buka tautan yang Anda terima untuk menyiapkan akun.",
    linkNotValid:
      "Tautan ini sudah dipakai atau sudah lewat waktunya. Minta yang baru kepada administrator.",
    passwordHeading: "Pilih kata sandi",
    password: "Kata sandi",
    passwordDescription: "15 sampai 128 karakter, bebas.",
    passwordLength: "Isi kata sandi dengan 15 sampai 128 karakter.",
    continue: "Lanjut",
    signsInTo: (organization, address, roles) =>
      `${organization}, di ${address}. Peran Anda: ${roles.join(", ")}`,
    verificationHeading: "Tambahkan aplikasi autentikator",
    verificationInstructions:
      "Pindai ini dengan aplikasi autentikator, atau ketik kuncinya di sana. Lalu isi 6 angka yang muncul.",
    eachSignIn: "Setiap kali masuk, Anda mengetik 6 angka dari aplikasi itu.",
    openApp: "Buka aplikasinya",
    copyKey: "Salin kuncinya",
    keyCopied: "Kuncinya sudah disalin.",
    keyNotCopied:
      "Browser tidak mengizinkan kuncinya disalin. Kuncinya ada di “Pindai dengan ponsel lain”.",
    scanWithAnother: "Pindai dengan ponsel lain",
    qrCode: "Kode QR kunci Anda",
    key: "Kunci",
    keyShownOnce: "Kunci ini hanya ditampilkan di sini.",
    codeNotAccepted:
      "Kode ini tidak diterima. Isi kode yang tampil sekarang di aplikasi.",
  },
  time: {
    parts: {
      day: "Tanggal",
      month: "Bulan",
      year: "Tahun",
      hour: "Jam",
      minute: "Menit",
    },
  },
  refused: "Ini ditolak.",
  tooManyRequests:
    "Terlalu banyak permintaan dari jaringan ini. Coba lagi setelah satu menit.",
  fileChanged: "Berkas ini berubah setelah dipilih. Pilih lagi.",
  changedMeanwhile: (now) =>
    `Ini ${now === undefined ? "diubah" : now === "" ? "dikosongkan" : `diubah menjadi “${now}”`} setelah Anda membukanya. Menyimpan akan menggantinya dengan isian Anda.`,
  problems: {
    administrator_required:
      "Hanya administrator yang boleh. Mungkin peran Anda berubah: muat ulang halaman ini.",
    admission_closed:
      "Waktunya sudah lewat, jadi tidak ada yang bisa mulai. Pilih waktu yang lebih akhir dulu.",
    attempt_changed:
      "Peserta ini mulai atau selesai mengerjakan sesudah halaman ini dibuka. Lihat keadaannya sekarang, lalu tekan lagi bila ia tetap dipindahkan.",
    attempt_not_suspended: "Mereka tidak sedang dijeda.",
    attempt_open: "Mereka sedang mengerjakan, atau pindah dari komputer lain.",
    attempt_started: "Sudah ada yang mulai, jadi ini tetap seperti semula.",
    attempt_suspended: "Mereka sudah dijeda.",
    body_too_large: "Ini terlalu besar.",
    cat_engine_failed:
      "Mesin CAT tidak menjawab atau menolak. Periksa alamat dan kredensialnya, lalu coba lagi.",
    cat_engine_refused:
      "Mesin CAT di alamat ini tidak boleh dihubungi. Tanyakan kepada pengelola instalasi ini.",
    cohort_scoring_in_progress:
      "Skor kohort sedang dihitung. Lihat lagi sebentar lagi.",
    content_in_use: "Ini sedang dipakai, jadi tidak dihapus.",
    content_not_deliverable: "Tes ini tidak bisa ditampilkan kepada peserta:",
    email_address_in_use: "Alamat email ini milik orang lain.",
    entry_exists: "Peserta ini sudah ada di ujian itu. Pilih ujian lain.",
    entry_moved: "Peserta ini sudah dipindahkan ke ujian lain.",
    entry_not_waiting: "Mereka tidak menunggu lagi.",
    entry_waiting: "Mereka sedang menunggu diterima.",
    examination_changed:
      "Ujian ini berubah pada saat yang sama. Lihat lagi, lalu ulangi.",
    examination_closed: "Ujian sudah ditutup, jadi ini tidak bisa dilakukan.",
    examination_not_closed: "Ujian masih dibuka. Tutup dulu.",
    room_not_finished:
      "Masih ada peserta di ruang ini yang bisa mulai atau belum selesai. Berita acaranya ada setelah semuanya selesai.",
    examination_not_published:
      "Ujian belum diterbitkan, jadi ini tidak bisa dilakukan.",
    examination_published:
      "Ujian sudah diterbitkan, jadi ini tidak bisa dilakukan.",
    group_name_in_use: "Nama ini sudah dipakai grup lain.",
    photo_not_shown:
      "Foto ditampilkan sejak sehari sebelum ujian sampai ujian ditutup.",
    photos_off:
      "Foto peserta tidak disimpan di sini. Administrator menyalakannya di pengaturan.",
    internal_error: "Ada yang gagal di pihak kami. Coba lagi.",
    invalid_content: "Ini tidak diterima, dan tidak ada yang disimpan.",
    invalid_request: "Ada yang perlu diperbaiki.",
    item_pool_mismatch:
      "Soal di mesin CAT berbeda dengan soal subbagiannya di tes ini:",
    kernel_unavailable:
      "Layanan yang menyimpan tes dan jawaban tidak menjawab. Coba lagi.",
    last_administrator:
      "Ini administrator terakhir. Jadikan orang lain administrator dulu.",
    missing_scope:
      "Peran Anda tidak mengizinkan ini. Mungkin peran Anda berubah: muat ulang halaman ini.",
    no_open_attempt: "Mereka tidak mengerjakan lagi.",
    no_quit_password:
      "Kata sandi keluarnya tidak bisa dibaca lagi: kunci yang menyegelnya hilang. Browser hanya bisa ditinggalkan lewat tautan di halaman terakhir.",
    no_response_to_mark:
      "Tidak ada lagi bagian Anda di sini: sisanya ada pada penilai lain, atau sudah Anda nilai.",
    no_time_limit: "Bagian ini tanpa batas waktu, jadi tidak perlu tambahan.",
    not_found: "Ini sudah tidak ada, atau memang tidak pernah ada.",
    organization_suspended:
      "Layanan organisasi Anda sedang dihentikan sementara, jadi ini belum bisa dilakukan. Tanyakan kepada pengelola instalasi ini.",
    password_too_common:
      "Kata sandi ini mudah ditebak: dipakai banyak orang, atau tersusun dari nama Anda, alamat email Anda, nama organisasi Anda, atau Provatia. Pilih yang lain.",
    precondition_failed:
      "Ini sudah berubah setelah Anda membukanya, jadi perubahan Anda belum disimpan. Layar ini menampilkannya seperti adanya sekarang, dan isian Anda tetap ada: periksa, lalu simpan lagi.",
    precondition_required:
      "Perubahan ini dikirim tanpa data yang Anda lihat. Muat ulang halaman, lalu ulangi.",
    qti_identifier_in_use:
      "Pengenal QTI ini sudah dipakai tes lain. Isi yang lain, atau kosongkan.",
    reauthentication_failed:
      "Kata sandi sekarang atau kodenya tidak diterima. Isi keduanya lagi.",
    result_cancelled:
      "Peserta membatalkan hasil ini, jadi hasil ini tidak dapat diunduh sebagai QTI.",
    not_a_question_set:
      "Subbagian ini diimpor. Ubah di tempat paketnya dibuat.",
    not_assigned:
      "Anda tidak ditugaskan untuk ini. Administrator menugaskan staf ke ujian dan ruang.",
    reference_in_use: "Nomor ini milik peserta lain.",
    response_not_reserved:
      "Jawaban ini tidak lagi pada Anda, jadi nilainya tidak dicatat.",
    response_not_settled:
      "Jawaban ini belum dinilai, atau skornya masih disimpan, jadi skornya belum bisa dikoreksi.",
    result_not_final:
      "Salah satu yang dipilih belum final lagi, jadi tidak ada yang dirilis. Lihat lagi daftarnya.",
    results_released:
      "Hasil sudah dirilis, jadi yang dilihat peserta tetap seperti sekarang.",
    temporarily_unavailable: "Sedang terlalu sibuk. Coba lagi.",
    test_not_assembled:
      "Tes ini tidak disusun di sini. Hanya soalnya yang bisa ditukar.",
    timed_unit_ended:
      "Waktu mereka di bagian ini sudah habis, jadi tidak bisa ditambah.",
    too_many_entries:
      "Satu ujian menampung paling banyak 999.999 peserta. Buat ujian lain untuk sisanya.",
    too_many_rows:
      "Daftar ini lebih dari 10.000 baris. Bagi dulu, lalu masukkan tiap bagiannya.",
    unauthenticated: "Anda sudah keluar, jadi ini belum dilakukan. Ulangi.",
  },
  actors: {
    operator: "Operator",
    candidate: "Peserta",
    colleague: "Seorang rekan",
    assessment_platform: "Provatia",
    kernel: "Provatia",
  },
  formerStaffMember: (end) => `Mantan staf ${end}`,
  pages: {
    label: (list) => `Halaman ${list}`,
    number: (page) => `Halaman ${String(page)}`,
    previous: "Sebelumnya",
    next: "Berikutnya",
  },
  handover: {
    copyLink: "Salin tautan",
    copySecret: "Salin rahasia",
    copyKey: "Salin kunci",
    copied: "Tersalin.",
    notCopied:
      "Browser Anda tidak menyalinnya. Teksnya sudah terpilih: salin dari sini.",
    shownOnce: "Tidak ditampilkan lagi setelah Anda meninggalkan halaman ini.",
  },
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
  identity: {
    title: "Pastikan ini Anda",
    purpose:
      "Untuk melakukannya, isi kata sandi dan kode baru. Selama 10 menit berikutnya Anda tidak ditanya lagi.",
    confirm: "Pastikan",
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
  roleNames: {
    administrator: "Administrator",
    author: "Penyusun soal",
    invigilator: "Pengawas",
    coordinator: "Koordinator",
    marker: "Penilai",
    results: "Hasil",
  },
  markingGuide: "Pedoman penilaian",
  recording: {
    play: "Putar",
    pause: "Jeda",
    back: "Mundur 10 detik",
    forward: "Maju 10 detik",
    place: (reached, length) => `${reached} dari ${length}`,
    unplayable:
      "Browser ini tidak dapat memutar rekaman ini. Putar di browser lain.",
  },
  context: {
    environment: "Pengenal tempat",
    environmentDescription: "Yang dibaca soal sebagai tempat tes dikerjakan.",
    environmentRule: "Isi pengenal yang diterima.",
    variables: "Variabel konteks",
    variablesDescription:
      "Isian yang ditampilkan atau dipakai soal, misalnya nama kelas. Hanya yang dinyatakan di kontennya.",
    variableName: "Variabel",
    variableType: "Jenis",
    baseTypes: {
      string: "Teks",
      integer: "Bilangan bulat",
      float: "Bilangan",
      boolean: "true atau false",
      identifier: "Pengenal",
      identifiers: "Pengenal, dipisah spasi",
    },
    variableValue: "Isian",
    variableRule:
      "Isi tiap variabel satu kali, dengan nama yang dinyatakan di kontennya dan isian yang diterimanya.",
    variablesRule:
      "Kurangi atau pendekkan isiannya: seluruhnya terlalu panjang.",
    addVariable: "Tambah variabel",
    removeVariable: (name) => `Hapus: variabel ${name}`,
    remove: "Hapus",
  },
  catEngines: {
    title: "Mesin CAT",
    description:
      "Soal tes ini dipilih oleh layanan lain. Isi yang Anda terima dari layanan itu: diteruskan, dan tidak disimpan di sini.",
    rule: "Isi tiap mesin CAT yang disebut tes ini, dan tidak ada yang lain.",
    engine: "Alamat mesin",
    tokenEndpoint: "Alamat titik akhir tokennya",
    clientId: "Pengenal klien",
    clientSecret: "Rahasia klien",
    engineRule: "Isi seperti yang diberikan penyedia mesinnya.",
    addEngine: "Tambah mesin CAT",
    removeEngine: (engine) => `Hapus: mesin ${engine}`,
    remove: "Hapus",
  },
  content: {
    titleContains: "Cari judul",
    empty: "Belum ada isinya.",
    choose: "Pilih",
    chooseItem: (title) => `Pilih ${title}`,
    latestVersion: (version) => `${String(version)} (terbaru)`,
    versionNumber: (version) => `versi ${String(version)}`,
    found: "Soal yang ditemukan",
    noneFound: "Tidak ada soal yang cocok.",
    topic: "Topik",
    everyTopic: "Semua topik",
    questionKind: "Jenis",
    everyKind: "Semua jenis",
    questionKinds: {
      choice: "Pilihan ganda",
      statements: "Pernyataan atau menjodohkan",
      typed: "Isian singkat",
      essay: "Esai",
      spoken: "Jawaban lisan",
      gaps: "Rumpang dalam teks",
      words: "Menandai kata",
      picture: "Pada gambar",
      other: "Jenis lain",
    },
  },
  files: {
    choose: "Pilih berkas",
    none: "Belum ada berkas",
    import: "Impor",
  },
  diagnostics: {
    heading: "Yang perlu diperbaiki di paketnya",
    file: "Berkas",
    line: "Baris",
    column: "Kolom",
    fault: "Yang salah",
    place: (line, column) =>
      `di baris ${String(line)}, kolom ${String(column)}`,
  },
  unequalPapers: {
    worth: (least, most) =>
      `Nilai penuh tiap peserta berbeda, dari ${shown(least)} sampai ${shown(most)} poin.`,
    drawn: (section, select, items) =>
      `Bagian ${section} mengundi ${shown(select)} dari ${shown(items)} soal, dan poinnya tidak sama.`,
    evened: "Dengan skor dari 100, nilai penuh semua orang sama.",
    even: "Hitung skor dari 100",
  },
  order: {
    moveUp: (name) => `Naikkan ${name}`,
    moveDown: (name) => `Turunkan ${name}`,
    movedTo: (name, place) => `${name} sekarang nomor ${String(place)}.`,
  },
};
