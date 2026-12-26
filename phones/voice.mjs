// Writes a tone, which the microphone of a phone in the emulator hears:
//   voice.mjs <file> <seconds>
import { writeFileSync } from "node:fs";

import { tone } from "./staff.mjs";

writeFileSync(process.argv[2], tone(Number(process.argv[3])));
