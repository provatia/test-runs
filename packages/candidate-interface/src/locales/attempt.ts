/**
 * The strings of what an attempt allows, on the pages before it, and of what
 * follows it, on the end page and that of the result, in each language, apart
 * from those of the candidate pages, which the score board and the lookup
 * page of score reports load too.
 */
import type { Language } from "./locale.ts";

/** The English strings of an attempt. */
const ENGLISH = {
  /** Before the name of the room. */
  room: "Room",
  time: "Time",
  questions: "Questions",
  startBy: "Start by",
  attempt: "Attempt",
  attemptOf: (number: number, limit: number) =>
    `${String(number)} of ${String(limit)}`,
  fromStart: "Your time begins when you press Start.",
  /** Said instead where the test's parts have times of their own. */
  byTheClock:
    "Each part opens and closes by the clock, whenever you press Start.",
  everyoneStops: (time: string) =>
    `Everyone stops at ${time}, whenever they started.`,
  ranked: {
    first: "Your rank counts the first attempt you complete.",
    last: "Your rank counts the last attempt you complete.",
  },
  /** Beside a rank, where each may make several attempts. */
  rankedBy: {
    first: "By each person's first attempt.",
    last: "By each person's last attempt.",
  },
  readLater: (withSolutions: boolean, closes: string | undefined) =>
    `${withSolutions ? "Your result and the solutions are" : "Your result is"} here once released${closes === undefined ? "" : `, ${closes} at the earliest`}. Enter the same code.`,
  solutionsLater: (closes: string) =>
    `The solutions are here once the examination has closed, ${closes}. Enter the same code.`,
  toldLater:
    "Your result is not shown here: whoever gave you the code will tell you.",
  attemptsLeft: (count: number, until: string) =>
    `You have ${String(count)} more ${count === 1 ? "attempt" : "attempts"}, to start by ${until}. Enter the same code.`,
  /** Beside a result, which does not say until when. */
  mayTakeAgain: (count: number) =>
    count === 1
      ? "You can take it once more, with the same code."
      : `You can take it ${String(count)} more times, with the same code.`,
  mayClose: "You may close this page.",
};

/** The strings of an attempt, by language. */
export const ATTEMPT_STRINGS: Readonly<Record<Language, typeof ENGLISH>> = {
  en: ENGLISH,
  id: {
    room: "Ruang",
    time: "Waktu",
    questions: "Soal",
    startBy: "Mulai paling lambat",
    attempt: "Kesempatan",
    attemptOf: (number, limit) => `${String(number)} dari ${String(limit)}`,
    fromStart: "Waktu Anda berjalan saat Anda menekan Mulai ujian.",
    byTheClock:
      "Setiap bagian dibuka dan ditutup menurut jam, kapan pun Anda menekan Mulai ujian.",
    everyoneStops: (time) => `Semua berhenti pada ${time}, kapan pun mulainya.`,
    ranked: {
      first: "Peringkat Anda memakai kesempatan pertama yang Anda selesaikan.",
      last: "Peringkat Anda memakai kesempatan terakhir yang Anda selesaikan.",
    },
    rankedBy: {
      first: "Dari percobaan pertama tiap orang.",
      last: "Dari percobaan terakhir tiap orang.",
    },
    readLater: (withSolutions, closes) =>
      `${withSolutions ? "Hasil dan pembahasannya" : "Hasil Anda"} ada di sini setelah dirilis${closes === undefined ? "" : `, paling cepat ${closes}`}. Masukkan kode yang sama.`,
    solutionsLater: (closes) =>
      `Pembahasan ada di sini setelah ujian ditutup, ${closes}. Masukkan kode yang sama.`,
    toldLater:
      "Hasil Anda tidak ditampilkan di sini: pemberi kode Anda akan memberitahukannya.",
    attemptsLeft: (count, until) =>
      `Anda masih punya ${String(count)} kesempatan, mulai paling lambat ${until}. Masukkan kode yang sama.`,
    mayTakeAgain: (count) =>
      `Masih bisa Anda kerjakan ${String(count)} kali lagi, dengan kode yang sama.`,
    mayClose: "Anda boleh menutup halaman ini.",
  },
};
