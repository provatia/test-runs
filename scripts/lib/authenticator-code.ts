/**
 * The code an authenticator app shows for a two-step verification key,
 * which the pages of the assessment platform's API guide compute in its
 * place: the code of the current time step or, with `--next`, of the next
 * one once it begins, since the assessment platform accepts a code only of
 * a step later than the last it accepted for the staff member.
 *
 * Usage: `node scripts/lib/authenticator-code.ts <key in Base32> [--next]`
 */
import {
  codeAfter,
  codeAt,
  stepAt,
} from "../../tools/platform-testing/src/authenticator.ts";

const [key = "", option] = process.argv.slice(2);
if (key === "") {
  console.error(
    "Usage: node scripts/lib/authenticator-code.ts <key in Base32> [--next]",
  );
  process.exit(2);
}
const step = stepAt(Date.now());
const code =
  option === "--next" ? (await codeAfter(key, step)).code : codeAt(key, step);
process.stdout.write(`${code}\n`);
