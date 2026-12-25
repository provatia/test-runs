import type { Language } from "./locale.ts";

/**
 * What the interface says in each language while the assessment platform has
 * not answered, and when it does not: the strings it needs before a locale
 * has loaded, or when one does not.
 */
export const UNAVAILABLE: Readonly<
  Record<
    Language,
    {
      readonly fetching: string;
      readonly unavailable: string;
      readonly retry: string;
    }
  >
> = {
  en: {
    fetching: "Still loading.",
    unavailable: "There is no connection. Try again.",
    retry: "Try again",
  },
  id: {
    fetching: "Masih dimuat.",
    unavailable: "Tidak ada sambungan. Coba lagi.",
    retry: "Coba lagi",
  },
};
