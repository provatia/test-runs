/** The strings in Indonesian that only the settings show. */
import { shown } from "../indonesian.ts";
import type { ENGLISH } from "./english.ts";

export const INDONESIAN: typeof ENGLISH = {
  staffMembers: {
    title: "Staf",
    purpose: "Siapa yang bekerja di sini, dan apa tugasnya.",
    startsWith: "Cari awal nama atau alamat",
    noMatch: "Tidak ada nama atau alamat yang diawali ini.",
    add: "Tambah orang",
    addTitle: (name) => `Tambah ${name}?`,
    changeTitle: (name) => `Ubah ${name}?`,
    name: "Nama",
    emailAddress: "Alamat email",
    roles: "Tugasnya",
    roleDescriptions: {
      administrator:
        "Semua yang dikerjakan orang lain, mengoreksi skor, dan pengaturan ini.",
      author: "Menulis, mengimpor, dan mencoba soal, dan menyusun tes.",
      invigilator: "Mendaftarkan peserta, menyiapkan ujian, dan mengawasinya.",
      coordinator:
        "Melakukan yang dilakukan pengawas, dan merilis token yang diumumkan pengawas.",
      marker: "Menilai jawaban, tanpa tahu milik siapa.",
      results:
        "Membaca hasil dan nilainya, merilisnya, mengeluarkan peserta setelah ujian ditutup, dan menyatakan peserta tidak melanggar, tanpa mengubah skor.",
    },
    signInReady: "Siap",
    signInInvited: (until) => `Diundang. Tautannya berlaku sampai ${until}`,
    signInReset: (until) => `Diatur ulang. Tautannya berlaku sampai ${until}`,
    signInExpired: "Belum disiapkan, dan tautannya sudah lewat waktu",
    signInDeactivated: "Nonaktif",
    signInFormer: "Nama dan alamat dihapus",
    submit: "Tambahkan",
    rules: {
      "/email_address": "Isi alamat email, misalnya ani@example.org.",
      "/display_name": "Isi nama dengan 1 sampai 200 karakter.",
      "/roles": "Pilih setidaknya satu.",
      former_staff_member:
        "Nama dan alamatnya sudah dihapus, jadi tidak ada lagi yang bisa diubah. Muat ulang halaman ini.",
      staff_member_active:
        "Orang ini sudah diaktifkan lagi, jadi nama dan alamatnya tetap ada. Muat ulang halaman ini.",
    },
    addedTitle: (name) => `${name} sudah ditambahkan`,
    invitationLink: "Tautan undangan",
    invitationInstructions: (until) =>
      `Kirimkan tautan ini. Dengan tautan ini ia memilih kata sandi, satu kali, sampai ${until}.`,
    invitationLost:
      "Tautannya tidak sampai di sini. Buka halaman orangnya, lalu atur ulang akunnya untuk mendapat yang baru.",
    addAnother: "Tambah orang lain",
    detailsHeading: "Nama, alamat, dan tugas",
    addressConsequence:
      "Dipakai untuk masuk. Bila diubah, orang ini keluar di semua tempat, dan tautan yang belum dipakai tidak berlaku lagi.",
    signInHeading: "Akun",
    resetExplanation:
      "Untuk yang lupa kata sandi, kehilangan ponsel, atau tautannya sudah lewat waktu.",
    reset: "Atur ulang akun",
    resetTitle: (name) => `Atur ulang akun ${name}?`,
    resetConsequences:
      "Ia keluar di semua tempat, dan kata sandi serta aplikasinya tidak berlaku lagi. Ia masuk lagi dengan tautan baru yang Anda kirimkan.",
    resetLink: "Tautan baru",
    resetInstructions: (until) =>
      `Kirimkan tautan ini. Dengan tautan ini ia menyiapkan akunnya lagi, satu kali, sampai ${until}.`,
    resetLost:
      "Akunnya sudah diatur ulang, tetapi tautannya tidak sampai di sini. Atur ulang lagi untuk mendapat yang baru.",
    accessHeading: "Akses",
    deactivateExplanation:
      "Untuk yang berhenti bekerja. Yang pernah dikerjakan tetap atas namanya.",
    deactivate: "Nonaktifkan",
    deactivateTitle: (name) => `Nonaktifkan ${name}?`,
    deactivateConsequences:
      "Ia keluar di semua tempat, dan tidak bisa masuk sampai administrator mengaktifkannya lagi.",
    deactivated: (name) => `${name} tidak bisa masuk lagi.`,
    activateExplanation: "Ia tidak bisa masuk.",
    activate: "Aktifkan",
    activateTitle: (name) => `Aktifkan ${name}?`,
    activated: (name) => `${name} bisa masuk lagi.`,
    removeNameExplanation:
      "Nama dan alamat emailnya bisa dihapus untuk selamanya, bila tidak ada lagi yang perlu tahu siapa orang ini.",
    removeName: "Hapus nama dan alamat",
    removeNameTitle: (name) => `Hapus nama dan alamat ${name}?`,
    removeNameConsequences: (former) =>
      `Tidak bisa dikembalikan, dan orang ini tidak bisa diaktifkan lagi. Yang pernah dikerjakannya tetap ada, atas nama \u201c${former}\u201d. Berita acara yang ditandatanganinya tetap memuat namanya sampai ujiannya dihapus. Alamatnya bisa dipakai orang lain.`,
    nameRemoved: "Nama dan alamatnya dihapus.",
    assignmentsHeading: "Ujian dan ruang",
    assignmentsPurpose:
      "Dalam ujian yang pesertanya punya ruang, ia hanya melihat dan menangani peserta dari tugasnya. Pembuat ujian otomatis ditugaskan ke seluruh ujiannya. Administrator tidak dibatasi.",
    noAssignments: "Belum ditugaskan di mana pun.",
    everyRoom: "semua ruang",
    assignment: (title, room) => `${title}, ${room}`,
    unassign: "Hapus",
    unassignOf: (assignment) => `Hapus ${assignment}`,
    examination: "Ujian",
    chooseExamination: "Pilih ujian",
    room: "Ruang",
    roomDescription: "Kosongkan untuk semua ruang ujian ini.",
    wholeExamination: "Semua ruang",
    otherRoom: "Ruang lain",
    otherRoomRule:
      "Isi ruang 1 sampai 100 karakter, atau pilih semua ruang di atas.",
    assign: "Tugaskan",
    examinationRule: "Pilih ujian organisasi ini.",
    roomRule: "Isi ruang 1 sampai 100 karakter, atau kosongkan.",
  },
  staffImport: {
    title: "Masukkan daftar staf",
    fileName: "staf",
    notes: (roles) => [
      `Tugasnya ${roles}. Beri ; di antara dua tugas.`,
      "Orang yang mengawasi beberapa ruang punya satu baris untuk setiap ruang.",
      "Ruang yang kosong berarti semua ruang, dan ujian yang kosong berarti tidak ditugaskan ke ujian mana pun.",
    ],
    rules: {
      name: "1 sampai 200 karakter, atau nama yang sudah dipakai bila orangnya sudah ada di sini",
      email_address:
        "Alamat orang yang boleh masuk, dan tidak dipakai organisasi lain di sini",
      roles: (roles) =>
        `${roles}, dengan ; di antara dua tugas, atau tugas yang sudah dipegang bila orangnya sudah ada di sini`,
      examination:
        "Judul ujian yang belum ditutup, atau kosong. Bila ada beberapa ujian yang berjudul sama, bagian terakhir alamat halamannya",
      room: "Ruang dari ujian di baris ini, atau kosong",
    },
    toImport: (count) => `${shown(count)} baris akan dimasukkan`,
    import: (count) => `Masukkan ${shown(count)} baris`,
    notYet: (file) => `Belum ada yang dimasukkan dari ${file}.`,
    confirmTitle: "Masukkan daftar staf ini?",
    links: (count, until) =>
      `Tautan untuk ${shown(count)} orang disimpan ke berkas. Setiap tautan berlaku satu kali, sampai ${until}.`,
    handOut:
      "Kirimkan kepada setiap orang tautannya sendiri saja, karena siapa pun yang memegangnya bisa masuk sebagai orang itu. Berkas ini tidak bisa diambil lagi setelah Anda meninggalkan halaman ini.",
    entered: "Daftar sudah dimasukkan.",
    noLinks:
      "Daftar sudah dimasukkan. Semua orang di dalamnya sudah menyiapkan akunnya.",
    waiting: (count) =>
      `${shown(count)} orang di daftar ini sudah pernah diberi tautan, tetapi belum menyiapkan akunnya. Bila Anda tidak punya tautannya, atau tautannya sudah lewat waktu, beri tautan baru. Setelah itu tautan lamanya tidak berlaku lagi.`,
    newLinks: () => "Beri tautan baru",
    linksFile: "tautan-undangan",
    linkColumns: ["Tautan undangan", "Berlaku sampai"],
    saveAgain: "Simpan tautannya lagi",
    toList: "Lihat staf",
  },
  platformCredentials: {
    title: "Kredensial platform",
    purpose:
      "Sistem lain yang bekerja di sini, misalnya layanan pengawasan, dan apa yang boleh dilakukannya.",
    issue: "Terbitkan kredensial",
    issueTitle: (name) => `Terbitkan kredensial \u201c${name}\u201d?`,
    none: "Tidak ada sistem lain yang bekerja di sini.",
    name: "Nama",
    nameDescription: "Sistem yang memakainya, misalnya Pengawasan.",
    scopes: "Yang boleh dilakukan",
    scopeDescriptions: {
      "content:read": "Membaca, mencoba, dan mengekspor soal dan tes.",
      "content:write":
        "Menulis, mengubah, mengimpor, dan menghapus konten, dan menyusun tes.",
      "candidates:read": "Membaca peserta dan grup.",
      "candidates:write": "Mendaftarkan dan mengubah peserta dan grup.",
      "examinations:read": "Membaca ujian dan pesertanya.",
      "examinations:write":
        "Membuat, mengubah, menerbitkan, dan menutup ujian.",
      "entries:write":
        "Menambah, memindahkan, dan mengeluarkan peserta sebuah ujian, dan membaca kode aksesnya.",
      "admission:write":
        "Menerima dan menolak yang menunggu, dan melihat fotonya.",
      "invigilation:read":
        "Mengikuti yang mengerjakan, dan membaca token, semua yang terjadi, termasuk skor dari luar tes, dan berita acara.",
      "invigilation:write":
        "Menjeda, melanjutkan, dan mengakhiri pengerjaan, menambah waktu, mencatat kejadian, membaca kata sandi keluar Safe Exam Browser, dan menandatangani berita acara.",
      "coordination:write": "Merilis token sebuah ujian.",
      "marks:read": "Membaca nilai dan siapa yang memberinya.",
      "marks:write": "Menilai jawaban.",
      "results:read": "Membaca dan mengunduh hasil.",
      "results:release":
        "Merilis hasil, menahannya, atau membuatnya dirilis begitu peserta selesai, dan mengeluarkan serta memasukkan kembali peserta setelah ujian ditutup.",
      "results:write":
        "Mengoreksi skor, dan menghitung ulang skor jawaban serta skor kohort.",
      "records:delete": "Menghapus data peserta dan ujian yang sudah ditutup.",
      "events:read": "Membaca catatan peristiwa.",
      "audit:read": "Membaca jejak audit.",
    },
    valid: "Berlaku",
    validUntil: (time) => `Berlaku sampai ${time}`,
    expired: (time) => `Habis: ${time}`,
    revoked: (time) => `Dicabut: ${time}`,
    issued: (time) => `Diterbitkan: ${time}`,
    expiresAt: "Sampai kapan",
    expiresAtDescription: "Kosongkan untuk yang tidak pernah habis.",
    submit: "Terbitkan",
    rules: {
      "/name": "Isi nama dengan 1 sampai 200 karakter.",
      "/scopes": "Pilih setidaknya satu.",
      "/expires_at":
        "Isi tanggal dan jam yang akan datang, atau kosongkan semuanya.",
    },
    issuedTitle: (name) => `${name} sudah diterbitkan`,
    secret: "Rahasia",
    secretInstructions:
      "Masukkan ini di sistem yang memakainya, dan jaga seperti kata sandi.",
    secretLost:
      "Rahasianya tidak sampai di sini. Cabut kredensial ini, lalu terbitkan yang lain.",
    toList: "Kembali ke daftar kredensial",
    revoke: "Cabut",
    revokeExplanation:
      "Bila sistemnya tidak memerlukannya lagi, atau rahasianya mungkin diketahui orang lain.",
    revokeTitle: (name) => `Cabut ${name}?`,
    revokeConsequences:
      "Sistem yang memakainya langsung ditolak. Kredensial ini tidak bisa berlaku lagi.",
    revokedNow: (name) => `${name} sudah dicabut.`,
  },
  auditTrail: {
    title: "Jejak audit",
    purpose:
      "Siapa melakukan apa, dan kapan. Tidak ada yang diubah atau dihapus di sini.",
    actor: "Siapa",
    anyone: "Siapa saja",
    action: "Yang dilakukan",
    anything: "Apa saja",
    from: "Dari",
    until: "Sampai",
    filter: "Tampilkan sebagian saja",
    none: "Tidak ada catatan. Coba waktu yang lebih panjang, atau pilihan yang lebih luas.",
    ofActor: "Yang dilakukannya",
    changesTo: (name) => `Siapa yang mengubah ${name}`,
    ofTheirResults:
      "Yang dilakukan pada hasilnya tidak tercantum di sini, tetapi di halaman hasil itu, di bawah “Bagaimana hasil ini terjadi”.",
    theirResults: "Lihat hasil-hasilnya",
    everything: "Lihat seluruh jejak audit",
    unchanged: "Tidak ada catatan tentangnya untuk pilihan ini.",
    changed: (name, after, before) => `${name}: ${after}, sebelumnya ${before}`,
    noValue: "tidak ada",
    added: (name, hours) => `${name}: baru, ${hours}`,
    removed: (name, hours) => `${name}: dihapus, ${hours}`,
    ofRoom: (name, place) => `${name}, ruang ke-${place}`,
    ofPart: (name, place) => `${name}, bagian ke-${place}`,
    contextValues: "Yang dibaca soal",
    moreFields: (count) => `Dan ${shown(count)} lagi`,
    qtiIdentifier: "Pengenal QTI",
    actions: {
      "staff.sign_in": "Masuk",
      "staff.sign_in_failed": "Gagal masuk",
      "staff.sign_in_refused": "Ditolak masuk setelah beberapa kali gagal",
      "staff.sign_out": "Keluar",
      "staff.set_password": "Memilih kata sandi lewat tautan",
      "staff.change_password": "Mengganti kata sandinya",
      "staff.confirm": "Memastikan jati dirinya",
      "staff.end_session": "Mengakhiri salah satu sesinya",
      "staff.start_enrollment": "Mulai menambahkan aplikasi autentikator",
      "staff.enroll": "Menambahkan aplikasi autentikator",
      "staff.set_locale": "Memilih bahasa",
      "staff.create": "Menambahkan anggota staf",
      "staff.update": "Mengubah nama, tugas, atau ujian anggota staf",
      "staff.change_email_address": "Mengubah alamat email anggota staf",
      "staff.reset": "Mengatur ulang akun anggota staf",
      "staff.deactivate": "Menonaktifkan anggota staf",
      "staff.activate": "Mengaktifkan anggota staf",
      "staff.remove_name": "Menghapus nama dan alamat mantan staf",
      "access.refused": "Ditolak karena bukan tugasnya",
      "platform_credential.issue": "Menerbitkan kredensial platform",
      "platform_credential.revoke": "Mencabut kredensial platform",
      "content.import": "Mengimpor paket",
      "content.import_unconfirmed":
        "Meminta impor paket, hasilnya tidak diketahui",
      "content.assemble": "Menyusun tes",
      "content.assemble_unconfirmed":
        "Meminta penyusunan tes, hasilnya tidak diketahui",
      "content.write": "Menulis soal atau bacaan",
      "content.write_unconfirmed":
        "Meminta penyimpanan soal atau bacaan, hasilnya tidak diketahui",
      "content.classify": "Mengubah topik soal",
      "content.classify_unconfirmed":
        "Meminta perubahan topik soal, hasilnya tidak diketahui",
      "content.export": "Mengekspor konten",
      "content.read": "Membaca soal atau bacaan",
      "content.delete": "Menghapus konten",
      "preview.start": "Memulai pratinjau",
      "preview.end": "Mengakhiri pratinjau",
      "candidate.create": "Mendaftarkan peserta",
      "candidate.update": "Mengubah data peserta",
      "candidate.store_photo": "Menyimpan foto peserta",
      "candidate.remove_photo": "Menghapus foto peserta",
      "candidate.export": "Mengunduh salinan data peserta",
      "candidate.erase": "Menghapus data peserta",
      "candidate.expire":
        "Menghapus data peserta, sesuai pengaturan ujian yang sudah ditutup",
      "group.create": "Membuat grup",
      "group.update": "Mengganti nama grup",
      "group.delete": "Menghapus grup",
      "group.add_members": "Menambahkan peserta ke grup",
      "group.remove_members": "Mengeluarkan peserta dari grup",
      "examination.create": "Membuat ujian",
      "examination.update": "Mengubah ujian",
      "examination.choose_markers": "Memilih penilai ujian",
      "examination.publish": "Menerbitkan ujian",
      "examination.disclose_access_codes": "Melihat kode akses",
      "examination.disclose_quit_password": "Melihat kata sandi keluar",
      "examination.release_start_code": "Merilis token",
      "examination.sign_report": "Menandatangani berita acara ujian",
      "entry.move": "Memindahkan peserta ke ujian lain",
      "examination.suspend": "Menjeda ujian",
      "examination.resume": "Melanjutkan ujian",
      "examination.close": "Menutup ujian",
      "examination.delete": "Menghapus ujian",
      "examination.expire":
        "Menghapus ujian, sesuai pengaturan ujian yang sudah ditutup",
      "entry.add": "Memasukkan peserta ke ujian",
      "entry.replace_access_code": "Mengganti kode akses",
      "entry.delete": "Menghapus peserta dari ujian yang belum terbit",
      "entry.set_context": "Mengubah yang dibaca soal seorang peserta",
      "entry.set_additional_time": "Mengubah waktu tambahan seorang peserta",
      "entry.set_room": "Mengubah ruang seorang peserta",
      "entry.withdraw": "Mengeluarkan peserta dari ujian",
      "entry.reinstate": "Memasukkan kembali peserta",
      "entry.admit": "Menerima peserta",
      "entry.refuse": "Menolak peserta",
      "entry.view_photo": "Melihat foto peserta",
      "attempt.suspend": "Menjeda peserta",
      "attempt.resume": "Melanjutkan peserta",
      "attempt.grant_time": "Menambah waktu peserta",
      "attempt.terminate": "Mengakhiri ujian seorang peserta",
      "attempt.lift_termination": "Menyatakan seorang peserta tidak melanggar",
      "incident.record": "Mencatat kejadian",
      "response.take": "Mengambil jawaban untuk dinilai",
      "response.return": "Mengembalikan jawaban",
      "mark.record": "Mencatat nilai",
      "mark.change": "Mengubah nilai yang sudah diberikan",
      "score.correct": "Mengoreksi skor",
      "outcome.supply": "Mengisi skor dari luar tes",
      "outcome.supply_unconfirmed":
        "Meminta pengisian skor dari luar tes, hasilnya tidak diketahui",
      "outcome.remove": "Menghapus skor dari luar tes",
      "results.release": "Merilis hasil",
      "results.hold": "Menahan hasil",
      "examination.export_results": "Mengunduh hasil",
      "examination.rescore": "Menghitung ulang ujian",
      "examination.annul_item": "Memberi semua orang poin sebuah soal",
      "examination.confirm_key": "Menyatakan kunci sebuah soal benar",
      "examination.compute_cohort_scores": "Meminta skor kohort dihitung ulang",
      "organization.create": "Membuat organisasi",
      "organization.rename": "Mengganti nama organisasi",
      "organization.replace_credential": "Mengganti kredensial API organisasi",
      "organization.revoke_report_key": "Mencabut kunci laporan",
      "organization.rotate_report_key": "Membuat kunci laporan baru",
      "organization.set_examination_retention":
        "Mengubah kapan ujian yang sudah ditutup dihapus",
      "organization.set_photo_retention": "Mengubah penyimpanan foto peserta",
    },
  },
  closedExaminations: {
    title: "Ujian yang sudah ditutup",
    purpose:
      "Apakah ujian yang sudah ditutup terhapus sendiri, dan setelah berapa hari.",
    kept: "Ujian yang sudah ditutup disimpan sampai ada yang menghapusnya.",
    deleted: (days) =>
      `Setiap ujian dihapus ${shown(days)} hari setelah ditutup.`,
    next: (title, day, more) =>
      more === 0
        ? `${title} akan dihapus pada ${day}.`
        : `${title} akan dihapus pada ${day}, dan ${shown(more)} ujian lain dalam sehari setelahnya.`,
    whatGoes:
      "Setelah harinya lewat, ujian terhapus selamanya bersama semua jawaban, nilai, hasil, dan laporan skornya, juga setiap peserta yang tidak ada di ujian lain dan tidak ada di grup. Unduh hasil yang Anda perlukan sebelum itu. Siapa pun yang memeriksa laporan skornya lewat nomor atau kode QR tidak menemukannya lagi, jadi simpan ujian selama laporannya masih akan diperiksa.",
    retention: "Lama ujian disimpan setelah ditutup, dalam hari",
    retentionDescription:
      "Dari 30 sampai 3.650. Tidak ada yang dihapus sebelum 7 hari sejak Anda menyimpan.",
    retentionRule: "Isi jumlah hari, dari 30 sampai 3.650.",
    turnOn: "Hapus setelah sekian hari",
    turnOff: "Simpan semua ujian",
    turnedOff: "Ujian yang sudah ditutup tetap disimpan.",
  },
  photos: {
    title: "Foto peserta",
    purpose:
      "Apakah foto peserta disimpan, agar yang menerima peserta mencocokkannya dengan yang datang, dan berapa lama.",
    notHeld: "Foto peserta tidak disimpan.",
    held: (days) =>
      `Setiap foto disimpan ${shown(days)} hari sejak ujian terakhir pesertanya ditutup, atau sejak fotonya disimpan bila itu lebih akhir.`,
    whoSees:
      "Foto ditampilkan kepada yang menerima pesertanya, sejak sehari sebelum setiap ujian sampai ujian ditutup, dan setiap kali dilihat dicatat.",
    choose: "Pilih foto peserta",
    retention: "Lama setiap foto disimpan, dalam hari",
    retentionDescription:
      "Dari 1 sampai 1.095, dihitung sejak ujian terakhir pesertanya ditutup, atau sejak fotonya disimpan bila itu lebih akhir.",
    retentionRule: "Isi jumlah hari, dari 1 sampai 1.095.",
    turnOn: "Simpan foto",
    turnOff: "Berhenti menyimpan foto",
    turnOffTitle: "Berhenti menyimpan foto peserta?",
    turnOffConsequences:
      "Semua foto semua peserta langsung dihapus. Tidak ada yang bisa mengembalikannya.",
    turnedOff: "Foto tidak disimpan lagi, dan semuanya sudah dihapus.",
  },
};
