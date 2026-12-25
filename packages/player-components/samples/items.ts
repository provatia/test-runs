/** The QTI markup of the items the tests and the gallery show. */

/** A choice interaction bound to `RESPONSE`, with one choice. */
export const CHOICE_INTERACTION =
  '<qti-choice-interaction response-identifier="RESPONSE"><qti-simple-choice identifier="A">A</qti-simple-choice></qti-choice-interaction>';

/** The declaration of `RESPONSE` as a single identifier. */
export const RESPONSE_DECLARATION =
  '<qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="identifier"/>';

/**
 * An item whose body is `body`, whose head holds `head`, and which holds
 * the modal feedback `modalFeedback` after its body.
 */
export function itemMarkup(
  body: string,
  head = "",
  modalFeedback = "",
): string {
  return `<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="item" title="Item" adaptive="false" time-dependent="false">${head}<qti-item-body>${body}</qti-item-body>${modalFeedback}</qti-assessment-item>`;
}
