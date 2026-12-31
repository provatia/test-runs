/** Numbers as they are entered in a text field. */

import { MINUTE_SECONDS } from "../time/units.ts";

/**
 * The number `text` holds, or `text` itself when it holds none, which the
 * API refuses at its field.
 */
export function enteredNumber(text: string): number | string {
  const trimmed = text.trim();
  return /^\d+$/.test(trimmed) ? Number(trimmed) : trimmed;
}

/**
 * The decimal number `text` holds, below zero after a hyphen, with a point
 * or a comma before its decimals, as English and Indonesian write one, and
 * with the exponent JavaScript writes a very small or large number with, or
 * `text` itself when it holds none, which the API refuses at its field.
 */
export function enteredDecimal(text: string): number | string {
  const trimmed = text.trim();
  return /^-?\d+([.,]\d+)?(e[+-]\d+)?$/.test(trimmed)
    ? Number(trimmed.replace(",", "."))
    : trimmed;
}

/**
 * `held`, a number or the text of one, or nothing, as a field shows it: with
 * the mark before its decimals that the language of the page writes, a comma in
 * Indonesian, and none between its thousands. `enteredDecimal` reads it back.
 */
export function writtenDecimal(held: number | string | undefined): string {
  const text = String(held ?? "");
  return document.documentElement.lang === "id" ? text.replace(".", ",") : text;
}

/**
 * The points or the score `text` holds, a number of at most 2 decimals, or
 * `text` itself for the API to refuse. A score of 1,600 has three, and so is
 * not read as 1.6.
 */
export function enteredPoints(text: string): number | string {
  return /[.,]\d{3}/.test(text) ? text.trim() : enteredDecimal(text);
}

/**
 * The seconds of a time `text` holds as whole minutes, `100`, or as minutes
 * and seconds, `42:30`, or `text` itself when it holds none, which the API
 * refuses at its field.
 */
export function enteredSeconds(text: string): number | string {
  const trimmed = text.trim();
  const written = /^(\d+)(?::([0-5]\d))?$/.exec(trimmed);
  return written === null
    ? trimmed
    : Number(written[1]) * MINUTE_SECONDS + Number(written[2] ?? 0);
}

/**
 * `seconds`, a whole number, as `enteredSeconds` reads them: whole minutes,
 * `100`, or minutes and seconds, `42:30`.
 */
export function writtenSeconds(seconds: number): string {
  const minutes = Math.floor(seconds / MINUTE_SECONDS);
  const rest = seconds % MINUTE_SECONDS;
  return rest === 0
    ? String(minutes)
    : `${String(minutes)}:${String(rest).padStart(2, "0")}`;
}
