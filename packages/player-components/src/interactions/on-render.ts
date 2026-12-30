import {
  Directive,
  directive,
  type ElementPart,
  type PartInfo,
} from "lit/directive.js";

/** An element of a template: HTML's or SVG's. */
type Rendered = Element & ElementCSSInlineStyle;

class OnRender extends Directive {
  readonly #element: Rendered;

  constructor(part: PartInfo) {
    super(part);
    this.#element = (part as ElementPart).element as Rendered;
  }

  override render(act: (element: Rendered) => void): void {
    act(this.#element);
  }
}

/**
 * Calls the function given with the element it stands on in a template, each
 * time the template renders. Lit's `ref` does so too, and brings what it takes
 * to tell when the element leaves.
 */
export const onRender = directive(OnRender);
