/**
 * The locale every screen takes its strings from, and the title of the page
 * each screen gives.
 */
import { createContext, use, useEffect } from "react";

import type { Language, Locale, Strings } from "./locale.ts";

/** The locale of the screens beneath it, which the application gives. */
export const LocaleContext = createContext<Locale | undefined>(undefined);

/** The locale of the screen. */
function useLocale(): Locale {
  const locale = use(LocaleContext);
  if (locale === undefined) {
    throw new Error("the screen is shown without a locale");
  }
  return locale;
}

/** The strings of the screen's locale. */
export function useStrings(): Strings {
  return useLocale().strings;
}

/** The language of the screen's locale. */
export function useLanguage(): Language {
  return useLocale().language;
}

/** Titles the page with `title`, then the product's name. */
export function usePageTitle(title: string): void {
  const { product } = useStrings();
  useEffect(() => {
    document.title = `${title} – ${product}`;
  }, [title, product]);
}
