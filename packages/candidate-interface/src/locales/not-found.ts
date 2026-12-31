/**
 * What the lookup page says of a number that names no report, and of the
 * signed statement in its address, in each language, apart from its other
 * strings, since few who open the page read them.
 */
import type { Language } from "./locale.ts";

const ENGLISH = {
  unknown:
    "No report has this number. Check it, and type it again. If it is right, the report may be genuine and no longer kept: ask the organisation that issued it.",
  /** Above what the statement holds, the organisation's name first. */
  signed: () =>
    "No report has this number any more, but the organisation below signed one with it, which states the following. It no longer keeps the examination or the candidate's record, so nobody can see here whether the report was withdrawn or replaced before that: ask the organisation.",
  notSigned: (organization: string) =>
    `No report has this number, and ${organization} did not sign what its QR code states: do not rely on it, and ask ${organization}.`,
  /** Of a key that the organisation revoked, or never had. */
  otherKey: (organization: string) =>
    `No report has this number. Its QR code names a key that ${organization} does not publish, or no longer does, so it shows neither that the report is genuine nor that it is false: ask ${organization}.`,
};

export const NOT_FOUND_STRINGS: Readonly<Record<Language, typeof ENGLISH>> = {
  en: ENGLISH,
  id: {
    unknown:
      "Tidak ada laporan dengan nomor ini. Periksa nomornya, lalu ketik lagi. Bila sudah benar, laporannya mungkin asli dan tidak disimpan lagi: tanyakan kepada organisasi penerbitnya.",
    signed: () =>
      "Laporan dengan nomor ini tidak ada lagi, tetapi organisasi di bawah ini pernah menandatanganinya, dengan isi berikut. Organisasi itu tidak lagi menyimpan ujian atau data pesertanya, jadi di sini tidak terlihat apakah laporannya sudah ditarik atau diganti sebelum itu: tanyakan kepada organisasi itu.",
    notSigned: (organization) =>
      `Tidak ada laporan dengan nomor ini, dan isi kode QR-nya tidak ditandatangani oleh ${organization}: jangan dipercaya, dan tanyakan kepada ${organization}.`,
    otherKey: (organization) =>
      `Tidak ada laporan dengan nomor ini. Kode QR-nya menyebut kunci yang tidak, atau tidak lagi, diterbitkan ${organization}, jadi kode itu tidak menunjukkan bahwa laporannya asli ataupun palsu: tanyakan kepada ${organization}.`,
  },
};
