/**
 * A list of labels and values, as a result, a score report, and the lookup
 * page show them: each label beside its value, and above it where both do
 * not fit on a line.
 */
import { css, html, type TemplateResult } from "lit";

/** The styles of the list. */
export const VALUE_LIST_STYLES = css`
  .values {
    display: grid;
    width: 100%;
    margin: 0;
  }
  .values > div {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    gap: var(--provatia-semantic-space-gap-small)
      var(--provatia-semantic-space-gap-medium);
    padding-block: var(--provatia-semantic-space-gap-small);
    border-block-start: var(--provatia-semantic-size-border-default) solid
      var(--provatia-semantic-color-border-subtle);
  }
  .values dt {
    color: var(--provatia-semantic-color-text-muted);
  }
  .values dd {
    margin: 0;
    margin-inline-start: auto;
    font-weight: var(--provatia-semantic-font-weight-strong);
    text-align: end;
  }
`;

/** The list of `rows`, each a label and its value. */
export function valueList(
  rows: readonly (readonly [
    string | TemplateResult,
    string | TemplateResult,
  ])[],
): TemplateResult {
  return html`<dl class="values">
    ${rows.map(
      ([label, value]) =>
        html`<div>
          <dt>${label}</dt>
          <dd>${value}</dd>
        </div>`,
    )}
  </dl>`;
}
