/**
 * The choice of the language of a page
 * (`specs/platform/candidate-interface` "Language chosen by the candidate"),
 * which the tab keeps for every page it opens: the pages of a candidate, the
 * score board, and the lookup page of score reports.
 */
import { css, html, type TemplateResult } from "lit";

import {
  CHOICE_LABELS,
  LANGUAGE_NAMES,
  languageOf,
  LANGUAGES,
} from "../locales/languages.ts";
import type { Language } from "../locales/locale.ts";
import type { TabStorage } from "./tab-storage.ts";

/** The key under which the tab keeps the language chosen. */
const CHOSEN_LANGUAGE_KEY = "provatia-language";

/**
 * The language chosen in the tab of `storage`, otherwise the first of
 * `preferred` that has a locale, otherwise English.
 */
export function chosenLanguage(
  storage: TabStorage,
  preferred: readonly string[],
): Language {
  // No language has an empty tag.
  return languageOf([storage.getItem(CHOSEN_LANGUAGE_KEY) ?? "", ...preferred]);
}

/** Keeps `chosen` as the language of the tab of `storage`. */
export function keepLanguage(storage: TabStorage, chosen: Language): void {
  storage.setItem(CHOSEN_LANGUAGE_KEY, chosen);
}

/** The styles of the choice, which a page wears with those of a dropdown. */
export const LANGUAGE_STYLES = css`
  .language {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: end;
    gap: var(--provatia-semantic-space-gap-medium);
    padding-block-start: var(--provatia-semantic-space-gap-medium);
  }
  @media print {
    .language {
      display: none;
    }
  }
`;

/**
 * The choice of the language of a page in `language`; `onChoose` is
 * given the language chosen. It stands above the page, before what is read
 * in it.
 */
export function languageChoice(
  language: Language,
  onChoose: (chosen: Language) => void,
): TemplateResult {
  return html`<div class="language">
    <label class="provatia-field-label" for="language"
      >${CHOICE_LABELS[language]}</label
    >
    <span class="provatia-select">
      <select
        id="language"
        class="provatia-field-control"
        @change=${({ target }: Event) => {
          onChoose((target as HTMLSelectElement).value as Language);
        }}
      >
        ${LANGUAGES.map(
          (each) =>
            html`<option
              value=${each}
              lang=${each}
              ?selected=${each === language}
            >
              ${LANGUAGE_NAMES[each]}
            </option>`,
        )}
      </select>
    </span>
  </div>`;
}
