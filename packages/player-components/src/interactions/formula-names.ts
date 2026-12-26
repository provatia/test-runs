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

/**
 * What a screen reader is to say of `content`, in the author's own words where
 * a part of it or a formula has some.
 */
function saidOf(content: Element): string {
  const said = content.cloneNode(true) as Element;
  for (const part of said.querySelectorAll(UNSAID)) {
    part.remove();
  }
  for (const words of ["aria-label", "alttext"]) {
    for (const part of said.querySelectorAll(`[${words}]:not([${words}=""])`)) {
      part.replaceWith(part.getAttribute(words) ?? "");
    }
  }
  return textAlternativeOf(said);
}

/**
 * What names something by `parts`, its words and the content it shows, where a
 * browser would name it wrongly: a browser leaves a formula out of a name, and
 * runs a script into what it follows, 10² into 102. None where the content
 * holds neither, or names itself.
 *
 * The formula takes no label itself, which would keep a screen reader from
 * walking through it and from giving it in braille (MathML 4, section C.3.1.1).
 */
function nameOf(...parts: readonly (Element | string)[]): string | undefined {
  return parts.some((part) => part instanceof Element && isMisnamed(part))
    ? parts
        .map((part) => (part instanceof Element ? saidOf(part) : part))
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
  host.promptName = prompt === null ? undefined : nameOf(prompt);
  if (
    host.promptName !== undefined &&
    internals.ariaLabelledByElements !== null
  ) {
    internals.ariaLabel = host.promptName;
    internals.ariaLabelledByElements = null;
  }
  host.nameOf = nameOf;
}
