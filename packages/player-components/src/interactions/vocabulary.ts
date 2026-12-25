/**
 * The number n of the class `<prefix><n>` that `interaction`, a QTI
 * element, carries, where n is one of `values`, the numbers the QTI 3
 * shared vocabulary defines for `prefix`; `undefined` when it carries none.
 */
export function numberedClass(
  interaction: Element,
  prefix: string,
  values: readonly number[],
): number | undefined {
  return values.find((value) =>
    interaction.classList.contains(`${prefix}${String(value)}`),
  );
}
