import type { Locale } from "../locales/locale.js";
import { shippedWords } from "../locales/selection.js";

/**
 * Loads the list that `<provatia-progress>` opens, defines
 * `<provatia-answer-check>`, `<provatia-comment>`,
 * `<provatia-modal-feedback>`, `<provatia-review>`, `<provatia-submission>`,
 * and `<provatia-test-feedback>`, and gives their classes, once their code and
 * their words in `locale` have loaded. The entry of the package leaves it
 * out, so that a page shows its first question without it; a host loads it
 * then, while there is a connection, as the page before the end is to be
 * there without one. What the host has given an element until then is kept.
 *
 * @example
 * ```ts
 * import { loadLaterComponents, loadLocale } from "@provatia/player-components";
 *
 * const locale = await loadLocale(["en"]);
 * await loadLaterComponents(locale);
 * const comment = document.createElement("provatia-comment");
 * comment.locale = locale;
 * document.body.append(comment);
 * ```
 */
export async function loadLaterComponents(
  locale: Locale,
): Promise<typeof import("./later-components.js")> {
  const [components] = await Promise.all([
    import("./later-components.js"),
    import("./question-list.js"),
  ]);
  await shippedWords(locale, "later", components.LATER_WORDS);
  return components;
}
