/**
 * The screen rules of `specs/player/design-system`, as a function that
 * runs in the page: it is passed to `page.evaluate`, so it uses nothing
 * from outside its own body.
 */

/** The sizes the screen rules hold a component to, in CSS pixels. */
export interface MinSizes {
  /**
   * The viewport width every component is usable in without scrolling in
   * two directions: that of WCAG 2.2 success criterion 1.4.10 Reflow.
   */
  readonly width: number;
  /**
   * The least width and height of a control's target: that of WCAG 2.2
   * success criterion 2.5.5 Target Size (Enhanced).
   */
  readonly target: number;
}

/** The sizes of `specs/player/design-system`. */
export const MIN_SIZES: MinSizes = { width: 320, target: 44 };

/**
 * What in the page, and in every shadow root under it, breaks the screen
 * rules for `least`, but for those of every page (`layoutFindings`):
 *
 * - an element scrolls its own content horizontally, its `overflow-x` being
 *   `auto` or `scroll`, but for a region that the keyboard reaches, as of a
 *   table wider than its column;
 * - a control's target measures less than `least.target` in either
 *   dimension;
 * - a text of the interface stands out of its order, as an English sentence
 *   does without a `<bdi>` where the page is laid out right to left, or one
 *   that begins with an Arabic name.
 *
 * A control is a native one, an element in the order of sequential focus
 * navigation, or an element with a role of WAI-ARIA 1.2, section 5.3.2,
 * that the candidate operates: the inactive options of a group with a
 * roving tab index are controls too. A control's target is the label that
 * holds it, if one does, as clicking the label activates the control, and
 * otherwise the control. A target that the text flow lays out as part of a
 * line, an inline box beside text of its own parent or of the inline
 * elements around it, as a highlight's words in a mark, is accepted at any
 * size, as success criterion 2.5.5's Inline exception admits a target "in
 * a sentence or block of text"; an inline-block box, such as a button, is
 * laid out whole and is held to the size.
 */
export function screenFindings(least: MinSizes): string[] {
  const roles = [
    "button",
    "checkbox",
    "combobox",
    "gridcell",
    "link",
    "menuitem",
    "menuitemcheckbox",
    "menuitemradio",
    "option",
    "radio",
    "scrollbar",
    "searchbox",
    "slider",
    "spinbutton",
    "switch",
    "tab",
    "textbox",
    "treeitem",
  ];
  const control = [
    "a[href]",
    "button",
    'input:not([type="hidden"])',
    "select",
    "textarea",
    "summary",
    '[tabindex]:not([tabindex="-1"])',
    ...roles.map((role) => `[role~="${role}"]`),
  ].join(", ");
  const found: string[] = [];
  /**
   * Whether a character of `text` stands left of the one before it, but for
   * those of a script written from right to left.
   */
  const isOutOfOrder = (text: Text): boolean => {
    const range = document.createRange();
    const boxes = Array.from(
      text.data.matchAll(/[^\s\p{Script=Arabic}\p{Script=Hebrew}]/gu),
      ({ 0: character, index }) => {
        range.setStart(text, index);
        range.setEnd(text, index + character.length);
        return range.getBoundingClientRect();
      },
    );
    return boxes.some(({ left, top }, index) => {
      const before = boxes[index - 1];
      return (
        before !== undefined &&
        left < before.left &&
        // Not on the next line.
        top < before.top + before.height / 2
      );
    });
  };
  const visit = (scope: ParentNode) => {
    // The content of an item, whose direction is its author's, stands in the
    // roots of plain elements, and so do the controls of its cards.
    const isContent =
      scope instanceof ShadowRoot &&
      !scope.host.localName.startsWith("provatia-") &&
      !scope.host.matches("[data-download], [data-support]");
    for (const element of scope.querySelectorAll("*")) {
      const style = getComputedStyle(element);
      for (const text of isContent ? [] : element.childNodes) {
        if (
          text instanceof Text &&
          // One in such a script without a Latin word is content too, such as
          // the name of a file with its ending.
          /(?:^|\s)\p{Script=Latin}|^[^\p{Script=Arabic}\p{Script=Hebrew}]*$/u.test(
            text.data,
          ) &&
          isOutOfOrder(text)
        ) {
          found.push(`"${text.data.trim()}" stands out of its order`);
        }
      }
      if (
        ["auto", "scroll"].includes(style.overflowX) &&
        !element.matches('[role="region"][tabindex="0"]') &&
        element.scrollWidth > element.clientWidth
      ) {
        found.push(
          `${element.localName} scrolls ${element.scrollWidth} CSS pixels of content in ${element.clientWidth}`,
        );
      }
      if (element.matches(control)) {
        const target = element.closest("label") ?? element;
        // The line it stands in: its parent, and the inline elements
        // around it up to the first that is no inline box.
        let isInText = false;
        for (
          let around = target.parentNode;
          getComputedStyle(target).display === "inline" &&
          around !== null &&
          !isInText;
          around =
            around instanceof Element &&
            getComputedStyle(around).display === "inline"
              ? around.parentNode
              : null
        ) {
          isInText = [...around.childNodes].some(
            (node) => node instanceof Text && node.textContent.trim() !== "",
          );
        }
        const { width, height } = target.getBoundingClientRect();
        if (
          target.checkVisibility() &&
          !isInText &&
          (width < least.target || height < least.target)
        ) {
          found.push(
            `the target of ${element.localName} measures ${Math.round(width)} by ${Math.round(height)} CSS pixels`,
          );
        }
      }
      if (element.shadowRoot !== null) {
        visit(element.shadowRoot);
      }
    }
  };
  visit(document.body);
  return found;
}
