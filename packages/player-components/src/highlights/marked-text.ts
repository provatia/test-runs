/** The text of a region, and the marks the highlights lay around it. */
import type { HighlightId } from "@provatia/attempt-controller";

/**
 * The elements whose text is no text to highlight: a control and what it
 * holds, as a field; what an interaction shows in a slot, as a choice in its
 * control or what an answer lacks, but for its prompt and its passage; what
 * shows no text, as the source of a formula, the brackets of ruby, and the
 * reading of ruby that a screen reader alone is given; what is hidden from a
 * screen reader, as the annotation of ruby and content whose speech is
 * suppressed, where the control of a highlight would have no name (WCAG 2.2,
 * 4.1.2); and the card of a support, which comes and goes with the support, and
 * would move the text after it.
 */
const NOT_TEXT =
  'button, input, select, textarea, label, script, style, annotation, annotation-xml, rp, .qti-visually-hidden, [aria-hidden=true], [data-response-identifier] > [slot]:not([slot="prompt"], [slot="passage"]), [data-provatia-card], [contenteditable], [role=button]:not([data-provatia-highlight]), [role=checkbox], [role=radio], [role=option], [role=slider], [role=textbox], [role=listbox], [role=combobox]';

/** What marks the elements the highlights add to the content. */
export const ADDED = "data-provatia-highlight";

/** A run of text of a region, and where it starts in the region's text. */
interface Run {
  readonly node: Text;
  readonly start: number;
}

/** The text of a region, from its runs. */
export interface RegionText {
  /** Its runs in order, one more for each that {@link wrap} splits. */
  readonly runs: Run[];
  readonly text: string;
}

/**
 * The text of `root` that is no control, in the order of the tree: its
 * offsets do not change as highlights are drawn, since a mark holds the
 * text it marks and its control holds none of it.
 */
export function regionText(root: ShadowRoot): RegionText {
  const runs: Run[] = [];
  let text = "";
  const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT);
  for (let node = walker.nextNode(); node !== null; node = walker.nextNode()) {
    if (!(node.parentElement?.closest(NOT_TEXT) ?? false)) {
      runs.push({ node: node as Text, start: text.length });
      text += (node as Text).data;
    }
  }
  return { runs, text };
}

/** The closest element around `node` that is no part of a line of text. */
function blockAround(node: Text): Element | null {
  let element = node.parentElement;
  while (
    element !== null &&
    /^(inline|contents)$/.test(getComputedStyle(element).display)
  ) {
    element = element.parentElement;
  }
  return element;
}

/**
 * The texts of `runs` that neither a block, as a paragraph or a cell, nor a
 * line break parts, each with where it starts: a word ends with the text it is
 * in, though no white space follows.
 */
export function unbrokenTexts(
  runs: readonly Run[],
): { readonly start: number; readonly text: string }[] {
  const texts: { start: number; text: string }[] = [];
  let last: Element | null | undefined;
  for (const { node, start } of runs) {
    const block = blockAround(node);
    const current = texts.at(-1);
    if (
      current === undefined ||
      block !== last ||
      node.previousSibling instanceof HTMLBRElement
    ) {
      texts.push({ start, text: node.data });
    } else {
      current.text += node.data;
    }
    last = block;
  }
  return texts;
}

/**
 * The box of the first line of the word from `start` to `end` in `runs`, or
 * `undefined` where the word is not rendered, as in hidden feedback. `range` is
 * put around the word: one serves for every word, as each that is left makes
 * every later change of the content slower.
 */
export function boxOf(
  runs: readonly Run[],
  { start, end }: { readonly start: number; readonly end: number },
  range: Range,
): DOMRect | undefined {
  const run = runs.findLast((candidate) => candidate.start <= start);
  if (run === undefined) {
    return undefined;
  }
  range.setStart(run.node, start - run.start);
  range.setEnd(run.node, Math.min(end - run.start, run.node.length));
  return range.getClientRects()[0];
}

/** Splits the run at `index` of `runs` in two at `offset` of its text. */
function split(runs: Run[], index: number, offset: number): void {
  const run = runs[index];
  if (run !== undefined && offset > 0 && offset < run.node.length) {
    runs.splice(index + 1, 0, {
      node: run.node.splitText(offset),
      start: run.start + offset,
    });
  }
}

/**
 * Wraps the text of `runs`, those of a region, from `start` to `end` in
 * elements `make` makes, one for each run it spans that shows more than white
 * space, and gives them in order. A run it wraps a part of is split, so that
 * `runs` serve for the next passage.
 */
export function wrap(
  runs: Run[],
  start: number,
  end: number,
  make: () => HTMLElement,
): HTMLElement[] {
  const wrapped: HTMLElement[] = [];
  const first = runs.findLastIndex((run) => run.start <= start);
  split(runs, first, start - (runs[first]?.start ?? 0));
  for (let index = first; index < runs.length; index += 1) {
    const run = runs[index];
    if (run === undefined || run.start >= end) {
      break;
    }
    split(runs, index, end - run.start);
    const { node } = run;
    if (run.start < start || !/\S/.test(node.data)) {
      continue;
    }
    // Text split before, as by the words the keyboard chose, joins the
    // element that holds the text before it.
    const last = wrapped.at(-1);
    if (last !== undefined && node.previousSibling === last) {
      last.append(node);
      continue;
    }
    const element = make();
    node.replaceWith(element);
    element.append(node);
    wrapped.push(element);
  }
  return wrapped;
}

/**
 * Removes from `root` the elements the highlights added, those of `kind`
 * alone where it is given, leaving their text.
 */
export function unwrap(root: ShadowRoot, kind?: "pending"): void {
  const added = kind === undefined ? `[${ADDED}]` : `[${ADDED}="${kind}"]`;
  for (const element of root.querySelectorAll(added)) {
    if (element instanceof SVGElement) {
      element.remove();
    } else {
      element.replaceWith(...element.childNodes);
    }
  }
}

/** A `mark` of the highlight `id`, or of the words the keyboard chooses. */
export function markOf(id: HighlightId | "pending"): HTMLElement {
  const mark = document.createElement("mark");
  mark.className = "provatia-highlight";
  mark.setAttribute(ADDED, id);
  return mark;
}

/**
 * The passages of `start` to `end` that `covered`, passages sorted by
 * their start, leave out, each without the white space at its ends.
 */
export function uncovered(
  text: string,
  start: number,
  end: number,
  covered: readonly { readonly start: number; readonly end: number }[],
): { start: number; end: number }[] {
  const passages: { start: number; end: number }[] = [];
  let from = start;
  for (const passage of [...covered, { start: end, end }]) {
    const to = Math.min(passage.start, end);
    if (to > from) {
      const slice = text.slice(from, to);
      const lead = slice.length - slice.trimStart().length;
      const trimmed = slice.trim();
      if (trimmed.length > 0) {
        passages.push({
          start: from + lead,
          end: from + lead + trimmed.length,
        });
      }
    }
    from = Math.max(from, passage.end);
  }
  return passages;
}
