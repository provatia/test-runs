/**
 * The codes an authenticator app shows for a two-step verification key, as
 * the assessment platform accepts them (`specs/platform/sign-in` "Two-step
 * verification"): the time-based one-time passwords of RFC 6238, of 6 digits,
 * a time step of 30 seconds, and HMAC-SHA-1, the dynamic truncation of
 * RFC 4226 giving each code from its step.
 */
import { createHmac } from "node:crypto";
import { setTimeout as sleep } from "node:timers/promises";

/** The length of a time step. */
const STEP_MILLISECONDS = 30_000;

/** The digits of a code the assessment platform accepts. */
const DIGITS = 6;

/** The alphabet of Base32, RFC 4648, section 6. */
const BASE32 = "ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";

/** The bytes of `key`, Base32 without padding, ignoring spaces. */
function decodeBase32(key: string): Buffer {
  let bits = "";
  for (const character of key.replace(/\s/g, "").toUpperCase()) {
    const value = BASE32.indexOf(character);
    if (value === -1) {
      throw new Error(`${character} is not a character of Base32`);
    }
    bits += value.toString(2).padStart(5, "0");
  }
  const bytes = bits.match(/.{8}/g) ?? [];
  return Buffer.from(bytes.map((byte) => Number.parseInt(byte, 2)));
}

/** The time step of `time`, in milliseconds since 1970. */
export function stepAt(time: number): number {
  return Math.floor(time / STEP_MILLISECONDS);
}

/** The code of `digits` digits that `key`, in Base32, gives for `step`. */
export function codeAt(key: string, step: number, digits = DIGITS): string {
  const counter = Buffer.alloc(8);
  counter.writeBigUInt64BE(BigInt(step));
  const digest = createHmac("sha1", decodeBase32(key)).update(counter).digest();
  const offset = (digest.at(-1) ?? 0) & 0x0f;
  const truncated = digest.readUInt32BE(offset) & 0x7fffffff;
  return String(truncated % 10 ** digits).padStart(digits, "0");
}

/** A code with the time step it is of. */
export interface StepCode {
  readonly code: string;
  readonly step: number;
}

/**
 * The least that is left of a time step for the code of the one before it
 * to reach the assessment platform in.
 */
const LEAST_LEFT_MILLISECONDS = 10_000;

/**
 * The code of `key` that confirms an enrolment: that of the time step
 * before the current one, which the assessment platform accepts too, so
 * that a sign-in takes the current one's without a wait for the next. Near
 * the end of a step, after which the one before is refused, it is the code
 * of the current step.
 */
export function enrollmentCode(key: string): StepCode {
  const now = Date.now();
  const current = stepAt(now);
  const left = (current + 1) * STEP_MILLISECONDS - now;
  const step = left < LEAST_LEFT_MILLISECONDS ? current : current - 1;
  return { code: codeAt(key, step), step };
}

/**
 * The code `key` gives for the first time step after `step`, once that
 * step begins: the assessment platform accepts a code only of a step later
 * than the last it accepted for the staff member.
 */
export async function codeAfter(key: string, step: number): Promise<StepCode> {
  let now = Date.now();
  // A timer can end a millisecond early, while `step` still runs.
  while (stepAt(now) <= step) {
    await sleep((step + 1) * STEP_MILLISECONDS - now);
    now = Date.now();
  }
  const begun = stepAt(now);
  return { code: codeAt(key, begun), step: begun };
}
