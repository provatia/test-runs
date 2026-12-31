/**
 * The strings of what an attempt allows, on the pages before it, and of what
 * follows it, on the end page, in each language.
 */
import type { Language } from "./locale.ts";

const ENGLISH = {
  /** Before the name of the room. */
  room: "Room",
  time: "Time",
  questions: "Questions",
  /** Before each score that asks for a least value, with it. */
  toPass: "To pass, at least",
  /** A test part whose title is not known, by its place in the test. */
  part: (number: number) => `Part ${String(number)}`,
  /** Before Start while the test is not described. */
  markingAwaited:
    "How this test is marked is still being read. This page shows it as soon as it is known.",
  wrongAnswers: "Wrong answers",
  /** Before what they cost where a wrong answer costs nothing. */
  unanswered: "Unanswered questions",
  /** What these cost, in the parts `where` if not in each. */
  takePoints: (where?: string) =>
    `Can take points away${where === undefined ? "" : ` in ${where}`}.`,
  /** What a question left unanswered costs beside a wrong answer. */
  unansweredToo: {
    nothing: "A question left unanswered takes none.",
    points: "A question left unanswered can take points away too.",
  },
  /** The time `limited` of the parts that have a limit, where others have none. */
  besideUnlimited: (limited: string) =>
    `${limited}, and parts without a time limit`,
  startBy: "Start by",
  attempt: "Attempt",
  attemptOf: (number: number, limit: number) =>
    `${String(number)} of ${String(limit)}`,
  fromStart: "Your time begins when you press Start.",
  /** Said instead where no time is known to run. */
  begins: "The test begins when you press Start.",
  /** Said instead where the test's parts have times of their own. */
  byTheClock:
    "Each part opens and closes by the clock, whenever you press Start.",
  everyoneStops: (time: string) =>
    `Everyone stops at ${time}, whenever they started.`,
  ranked: {
    first: "Your rank counts the first attempt you complete.",
    last: "Your rank counts the last attempt you complete.",
  },
  /** `closes` is when the examination is due to close, which staff may do before. */
  readLater: (withSolutions: boolean, closes: string | undefined) =>
    `${withSolutions ? "Your result and the solutions are" : "Your result is"} here once released${closes === undefined ? "" : `, after the examination has closed, which is due on ${closes}`}. Enter the same code.`,
  solutionsLater: (closes: string) =>
    `The solutions are here once the examination has closed, which is due on ${closes}. Enter the same code.`,
  toldLater:
    "Your result is not shown here: whoever gave you the code will tell you.",
  attemptsLeft: (count: number, until: string) =>
    `You have ${String(count)} more ${count === 1 ? "attempt" : "attempts"}, to start by ${until}. Enter the same code.`,
  mayClose: "You may close this page.",
};

export const ATTEMPT_STRINGS: Readonly<Record<Language, typeof ENGLISH>> = {
  en: ENGLISH,
  id: {
    room: "Ruang",
    time: "Waktu",
    questions: "Soal",
    toPass: "Batas lulus",
    part: (number) => `Bagian ${String(number)}`,
    markingAwaited:
      "Cara penilaian tes ini masih dibaca. Halaman ini menampilkannya segera setelah diketahui.",
    wrongAnswers: "Jawaban salah",
    unanswered: "Soal tidak dijawab",
    takePoints: (where) =>
      `Bisa mengurangi poin${where === undefined ? "" : ` di ${where}`}.`,
    unansweredToo: {
      nothing: "Soal yang tidak dijawab tidak mengurangi poin.",
      points: "Soal yang tidak dijawab juga bisa mengurangi poin.",
    },
    besideUnlimited: (limited) =>
      `${limited}, ditambah bagian tanpa batas waktu`,
    startBy: "Mulai paling lambat",
    attempt: "Kesempatan",
    attemptOf: (number, limit) => `${String(number)} dari ${String(limit)}`,
    fromStart: "Waktu Anda berjalan saat Anda menekan Mulai ujian.",
    begins: "Tes dimulai saat Anda menekan Mulai ujian.",
    byTheClock:
      "Setiap bagian dibuka dan ditutup menurut jam, kapan pun Anda menekan Mulai ujian.",
    everyoneStops: (time) => `Semua berhenti pada ${time}, kapan pun mulainya.`,
    ranked: {
      first: "Peringkat Anda memakai kesempatan pertama yang Anda selesaikan.",
      last: "Peringkat Anda memakai kesempatan terakhir yang Anda selesaikan.",
    },
    readLater: (withSolutions, closes) =>
      `${withSolutions ? "Hasil dan pembahasannya" : "Hasil Anda"} ada di sini setelah dirilis${closes === undefined ? "" : `, sesudah ujian ditutup. Penutupannya dijadwalkan ${closes}`}. Masukkan kode yang sama.`,
    solutionsLater: (closes) =>
      `Pembahasan ada di sini setelah ujian ditutup. Penutupannya dijadwalkan ${closes}. Masukkan kode yang sama.`,
    toldLater:
      "Hasil Anda tidak ditampilkan di sini: pemberi kode Anda akan memberitahukannya.",
    attemptsLeft: (count, until) =>
      `Anda masih punya ${String(count)} kesempatan, mulai paling lambat ${until}. Masukkan kode yang sama.`,
    mayClose: "Anda boleh menutup halaman ini.",
  },
};
