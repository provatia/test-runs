/**
 * What schools call the columns of their lists, in either language, by the
 * identifier of the column, the first to be read first. "Nomor", "Number",
 * and "No." are the same in any of them.
 */
export const OTHER_HEADINGS = {
  reference: [
    // The number that a school gives its students,
    "NIS",
    "No. Induk",
    "No. Induk Siswa",
    "NIPD",
    "NIM",
    "NPM",
    "Student ID",
    "Student No.",
    "Admission No.",
    // the national one,
    "NISN",
    // that of one examination, which is another at the next,
    "No. Peserta",
    "No. Ujian",
    "Candidate No.",
    "Candidate ID",
    // and one that may only count the lines.
    "No",
  ],
  name: [
    "Nama Siswa",
    "Nama Lengkap",
    "Nama Peserta",
    "Nama Peserta Didik",
    "Nama Murid",
    "Nama Mahasiswa",
    "Full name",
    "Student name",
    "Candidate name",
  ],
  groups: [
    "Rombel",
    "Rombel Saat Ini",
    "Rombongan Belajar",
    "Kelas",
    "Class",
    "Group",
  ],
  room: ["Ruangan", "Ruang Ujian"],
  email_address: ["Email", "E-mail", "Surel"],
};
