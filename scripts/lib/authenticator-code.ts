/**
 * The code an authenticator app shows for a two-step verification key,
 * which the pages of the assessment platform's API guide compute in its
 * place.
 *
 * Usage: `node scripts/lib/authenticator-code.ts <key in Base32>`
 */
import {
  codeAt,
  stepAt,
} from "../../tools/platform-testing/src/authenticator.ts";

const [key = ""] = process.argv.slice(2);
if (key === "") {
  console.error(
    "Usage: node scripts/lib/authenticator-code.ts <key in Base32>",
  );
  process.exit(2);
}
process.stdout.write(`${codeAt(key, stepAt(Date.now()))}\n`);
