/** `baseline.md`, the last measurement of each budget. */
import type { Measurement } from "./check.ts";

/** A measurement as a row of the table, made on `condition`. */
function row({ of, measured, met }: Measurement, condition: string): string {
  return `| ${of} | ${measured.replaceAll("|", "\\|")} | ${met ? "Yes" : "**No**"} | ${condition} |`;
}

/**
 * `document` with the row of each of `measurements` in the place of the one
 * that names the same, or after the last row where none does.
 */
export function recorded(
  document: string,
  measurements: readonly Measurement[],
  condition: string,
): string {
  const lines = document.trimEnd().split("\n");
  for (const measurement of measurements) {
    const index = lines.findIndex((line) =>
      line.startsWith(`| ${measurement.of} |`),
    );
    lines.splice(
      index === -1 ? lines.length : index,
      index === -1 ? 0 : 1,
      row(measurement, condition),
    );
  }
  return `${lines.join("\n")}\n`;
}
