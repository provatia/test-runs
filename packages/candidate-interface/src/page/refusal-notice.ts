/** Why a control was refused, as every page of a candidate says it. */
import { html, nothing, type TemplateResult } from "lit";

/**
 * Why what was pressed was refused, or `undefined` while nothing
 * was, directly above the control: a status region that is there before, so
 * that what it is given is said.
 */
export function refusalNotice(
  told: string | TemplateResult | undefined,
): TemplateResult {
  return html`<p
    class=${told === undefined ? "unseen" : "provatia-notice"}
    data-tone="error"
    role="status"
  >
    ${told ?? nothing}
  </p>`;
}
