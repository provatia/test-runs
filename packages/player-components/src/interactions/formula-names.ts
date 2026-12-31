import { declaredLanguage, languageOf } from "../accessibility/languages.js";
import { withNamedLetters } from "../accessibility/spoken-formula.js";
import { ON_ONE_LINE } from "../content/formula-on-one-line.js";
import type { InteractionElement } from "./interaction-element.js";
import { textAlternativeOf } from "./text-alternative.js";

/** What content keeps from a screen reader. */
const UNSAID =
  '[aria-hidden="true"], [data-qti-suppress-tts="screen-reader"], [data-qti-suppress-tts="all"]';

/** Whether a browser would name something by `content` wrongly. */
function isMisnamed(content: Element): boolean {
  return (
    !content.matches("[aria-label], [aria-labelledby]") &&
    content.querySelector("math, sup, sub") !== null
  );
}

/** The language of `content` in the item, or else that of `host`. */
function languageIn(
  content: Element | null,
  host: Element,
): string | undefined {
  return content === null
    ? languageOf(host)
    : (declaredLanguage(content) ?? languageIn(content.parentElement, host));
}

/**
 * What a screen reader is to say of `content`, which `host` shows, in the
 * author's own words where a part of it or a formula has some, and with the name
 * of a letter such as 𝐯, which few voices know.
 */
export function saidOf(content: Element, host: Element): string {
  const said = content.cloneNode(true) as Element;
  for (const part of said.querySelectorAll(UNSAID)) {
    part.remove();
  }
  for (const words of ["aria-label", "alttext"]) {
    for (const part of said.querySelectorAll(`[${words}]:not([${words}=""])`)) {
      part.replaceWith(part.getAttribute(words) ?? "");
    }
  }
  return withNamedLetters(
    textAlternativeOf(said, ON_ONE_LINE),
    languageIn(content, host),
  );
}

/**
 * What names something of `host` by `parts`, its words and the content it
 * shows, where a browser would name it wrongly: a browser leaves a formula out
 * of a name, and runs a script into what it follows, 10² into 102. None where
 * the content holds neither, or names itself.
 *
 * The formula takes no label itself, which would keep a screen reader from
 * walking through it and from giving it in braille (MathML 4, section C.3.1.1).
 */
function nameOf(
  host: Element,
  ...parts: readonly (Element | string)[]
): string | undefined {
  return parts.some((part) => part instanceof Element && isMisnamed(part))
    ? parts
        .map((part) => (part instanceof Element ? saidOf(part, host) : part))
        .join(" ")
    : undefined;
}

/**
 * Has `host`, whose semantics are `internals`, name its controls, and what its
 * prompt names, by {@link nameOf}.
 */
export function nameFormulas(
  host: InteractionElement,
  internals: ElementInternals,
): void {
  const prompt = host.interaction.querySelector(":scope > qti-prompt");
  host.promptName = prompt === null ? undefined : nameOf(host, prompt);
  if (
    host.promptName !== undefined &&
    internals.ariaLabelledByElements !== null
  ) {
    internals.ariaLabel = host.promptName;
    internals.ariaLabelledByElements = null;
  }
  host.writing = ON_ONE_LINE;
  host.nameOf = (...parts) => nameOf(host, ...parts);
}
