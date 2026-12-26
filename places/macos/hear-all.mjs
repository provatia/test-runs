// Changes, on the machine of a run alone, the player's heard test: each
// interaction is judged by itself, so that one that says something else does
// not hide those after it, and every phrase is printed as it is heard.
import { readFileSync, writeFileSync } from "node:fs";

const file = "packages/player/test/screen-reader/screen-reader.spec.ts";
let text = readFileSync(file, "utf8");
const changes = [
  ["    expect(spoken, key).toEqual(", "    for (const [step, phrase] of spoken.entries()) {\n      console.log(`HEARD ${key} ${presses[step]?.key} | ${phrase}`);\n    }\n    expect.soft(spoken, key).toEqual("],
  ["  const spoken: string[] = [];\n  for (let step = 0; step < 6; step += 1) {", "  console.log(`HEARD picture, on arrival | ${await voiceOver.itemText()} | ${(await voiceOver.spokenPhraseLog()).join(\" / \")}`);\n  const spoken: string[] = [];\n  for (let step = 0; step < 6; step += 1) {"],
  ["  // VoiceOver says an image's name, then, where it describes the image", "  for (const phrase of spoken) {\n    console.log(`HEARD picture | ${phrase}`);\n  }\n  // VoiceOver says an image's name, then, where it describes the image"],
];
for (const [before, after] of changes) {
  if (text.split(before).length !== 2) {
    throw new Error(`the test does not hold once: ${before}`);
  }
  text = text.replace(before, () => after);
}
writeFileSync(file, text);
