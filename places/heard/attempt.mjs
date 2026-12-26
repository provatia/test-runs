// A whole attempt of a person who hears the screen, in the browser that is
// open at the entry page: what is said on arrival, what the reader says item
// by item, and what is said by itself after each act.
// STATE=<file of provatia.mjs> node attempt.mjs <voiceover|nvda> <en|id> <examination> <candidate> <file of the phrases> [<drive.exe>]
import { execFileSync } from "node:child_process";
import { mkdirSync } from "node:fs";
import { setTimeout as sleep } from "node:timers/promises";
import { fileURLToPath } from "node:url";
import { Nvda, VoiceOver } from "./readers.mjs";

const [kind, language, examination, candidate, file, driver] = process.argv.slice(2);
const reader = kind === "nvda" ? new Nvda(file, driver) : new VoiceOver(file);
const { KEPT: kept, FILE_TO_UPLOAD: upload, OFFLINE: offline, ONLINE: online, WAIT_FOR_END: waitForEnd } = process.env;
const label = process.env.LABEL ?? `${kind}-${language}`;
mkdirSync(`${kept}/shots`, { recursive: true });
const staff = (...given) => execFileSync(process.execPath, [fileURLToPath(new URL("../provatia.mjs", import.meta.url)), ...given], { encoding: "utf8" }).trim();
const is = language === "id";

const clock = () => new Date().toISOString().slice(11, 19);
let pictures = 0;
function picture(name) {
  pictures += 1;
  const path = `${kept}/shots/${label}-${String(pictures).padStart(2, "0")}-${name}.png`;
  try {
    reader.picture(path);
  } catch (error) {
    console.log(`  no picture: ${error.message.split("\n")[0]}`);
  }
}
const say = (text) => console.log(`\n=== ${clock()} ${label}: ${text}`);
const tell = (phrases, sign = "  «") => {
  for (const phrase of phrases) console.log(`${sign} ${phrase}`);
  if (phrases.length === 0) console.log(`${sign} (nothing)`);
};

/** Does `act`, and tells what is said after it until it is quiet. */
async function after(name, act, { quiet = 2500, most = 25_000 } = {}) {
  say(name);
  const mark = reader.mark();
  await act();
  const phrases = await reader.heard(mark, { quiet, most });
  tell(phrases);
  picture(name.toLowerCase().replace(/[^a-z0-9]+/g, "-").slice(0, 40));
  return phrases;
}

/** Goes on item by item until `stop` is said, or `most` items, and tells each. */
async function walk(stop, most = 70, on = () => reader.next()) {
  let silent = 0;
  let last = "";
  for (let count = 1; count <= most; count++) {
    const mark = reader.mark();
    await on();
    const phrases = await reader.heard(mark, { quiet: kind === "nvda" ? 250 : 450, most: 6000 });
    const text = phrases.map((phrase) => phrase.replace(/^\S+ /, "")).join(" // ");
    console.log(`  ${String(count).padStart(2)} ${text || "(nothing)"}`);
    silent = text === "" || text === last ? silent + 1 : 0;
    last = text;
    if (stop?.test(text)) return text;
    if (silent >= 4) return undefined;
  }
  return undefined;
}

/** Goes to the control that says `what`, by the keys that skip to controls of its kind. */
async function reach(what, control = "button") {
  const found = await walk(what, 60, () => reader.jump(control));
  if (found === undefined) console.log(`  NOT REACHED: ${what}`);
  return found !== undefined;
}

const NEXT = is ? /\bLanjut\b/ : /\bNext\b/;
const words = is
  ? { code: /Kode/, start: /Mulai ujian/, choice: { READING: /12 meter kubik/, PICTURE: /Desember/, HEARD: /Satu/, LISTEN: /tinggi/ }, play: /Putar/, record: /Rekam|Mulai|mikrofon/, move: /Naik.*(Hujan|gunung)|Hujan.*Naik/, words: [/berhulu/, /kosong/i], pairs: [/Januari/, /Musim hujan/], file: /Pilih berkas/, end: /Akhiri ujian|Akhiri tes/, review: /Daftar soal|Soal \d+/ }
  : { code: /Code|code/, start: /^Start|Start button|\bStart\b/, choice: { READING: /12 cubic/, PICTURE: /December/, HEARD: /One/, LISTEN: /high/ }, play: /Play/, record: /Record|Start|microphone/, move: /Up.*Rain|Rain.*Up/, words: [/rises/, /gap/i], pairs: [/January/, /Wet season/], file: /Choose a file/, end: /End the (examination|test)/, review: /List|Question \d+/ };

await reader.start();
try {
  await after("the entry page", () => reader.top());
  await walk(undefined, 25);
  say("back to the field, and the code");
  await reader.top();
  await reach(words.code, "edit");
  if (kind === "nvda") await reader.act();
  await after("the code is typed", () => reader.type(staff("code", examination, candidate)), { quiet: 4000 });
  await walk(undefined, 15);
  await after("an invigilator admits", async () => staff("admit", examination), { quiet: 5000 });
  await reader.top();
  if (await reach(is ? /Lanjutkan tanpa uji/ : /Go on without/).catch(() => false)) await after("on without the device check", () => reader.act());
  await reader.top();
  await reach(words.start);
  await after("Start", () => reader.act(), { quiet: 4000 });

  for (const [index, key] of ["READING", "FORMULA", "PICTURE", "HEARD", "LISTEN", "SPOKEN", "ESSAY", "ARRANGE", "GAPS", "PAIRS", "FILE"].entries()) {
    say(`question ${index + 1}, ${key}, item by item`);
    await walk(NEXT);
    say(`question ${index + 1}, ${key}, the answer`);
    await reader.top();
    if (key in words.choice && key !== "LISTEN") {
      if (await reach(words.choice[key], "radio")) await after(`${key} chosen`, () => reader.act());
    } else if (key === "FORMULA") {
      if (await reach(is ? /Jawaban|edit/i : /Answer|edit/i, "edit")) {
        if (kind === "nvda") await reader.act();
        await after("a letter typed", () => reader.type("x"));
        await after("the answer typed", async () => {
          await reader.press("Backspace");
          await reader.type("3");
        });
        if (kind === "nvda") await reader.press("Escape");
      }
    } else if (key === "LISTEN") {
      if (await reach(words.play)) await after("Play pressed", () => reader.act(), { quiet: 6000 });
      if (await reach(is ? /Pilih jawaban/ : /Choose an answer/, "list")) {
        await after("the list opened", () => reader.act());
        await after("the first choice", () => reader.press("ArrowDown"));
        await after("chosen", () => reader.press("Enter"));
      }
    } else if (key === "SPOKEN") {
      await after("the recording, left to itself", async () => {}, { quiet: 9000, most: 30_000 });
      await reader.top();
      await walk(NEXT);
    } else if (key === "ESSAY") {
      if (await reach(is ? /Mengapa.*(edit|text)|text entry|edit/i : /Why.*(edit|text)|text entry|edit/i, "edit")) {
        if (kind === "nvda") await reader.act();
        await after("an essay typed", () => reader.type("Rain falls. The river rises."), { quiet: 3500 });
        if (kind === "nvda") await reader.press("Escape");
      }
    } else if (key === "ARRANGE") {
      if (await reach(words.move)) {
        await after("moved up once", () => reader.act());
        await after("read again", async () => {}, { quiet: 500 });
      }
    } else if (key === "GAPS" || key === "PAIRS") {
      const [from, to] = key === "GAPS" ? words.words : words.pairs;
      if (await reach(from)) await after("the word taken", () => reader.act());
      if (await reach(to)) await after("the word put", () => reader.act());
      await reader.top();
      await walk(NEXT);
    } else if (key === "FILE") {
      if ((await reach(words.file)) && upload) {
        await after("the choice of a file opened", () => reader.act(), { quiet: 3000 });
        await after("the file chosen", async () => {
          if (kind === "nvda") {
            await reader.type(upload);
            await reader.press("Enter");
          } else {
            await reader.press("Command+Shift+G");
            await sleep(1000);
            await reader.type(upload);
            await sleep(500);
            await reader.press("Enter");
            await sleep(1000);
            await reader.press("Enter");
          }
        }, { quiet: 4000 });
      }
    }
    if (index === 1 && offline) {
      await after("the connection is lost", async () => execFileSync("bash", ["-c", offline], { stdio: "inherit" }), { quiet: 12_000, most: 40_000 });
      await after("the connection is back", async () => execFileSync("bash", ["-c", online], { stdio: "inherit" }), { quiet: 12_000, most: 60_000 });
    }
    if (index === 2) {
      await after("an invigilator pauses the attempt", async () => console.log(`  ${staff("suspend", examination, candidate).slice(0, 160)}`), { quiet: 8000, most: 30_000 });
      await reader.top();
      await walk(undefined, 12);
      await after("the invigilator lets it go on", async () => console.log(`  ${staff("resume", examination, candidate).slice(0, 160)}`), { quiet: 8000, most: 30_000 });
    }
    if (index < 10) {
      await reader.top();
      if (await reach(NEXT)) await after(`on to question ${index + 2}`, () => reader.act(), { quiet: key === "PICTURE" ? 6000 : 3500 });
    }
  }

  if (waitForEnd) {
    await after("the time runs out", async () => {}, { quiet: Number(waitForEnd) * 1000, most: Number(waitForEnd) * 1000 });
  } else {
    say("the end");
    await reader.top();
    await reach(words.end);
    await after("End pressed", () => reader.act(), { quiet: 4000 });
    await walk(undefined, 40);
    await reader.top();
    await reach(words.end);
    await after("End pressed again", () => reader.act(), { quiet: 5000 });
  }
  await reader.top();
  await walk(undefined, 20);
} catch (error) {
  console.log(`BROKE OFF: ${error.stack}`);
  process.exitCode = 1;
} finally {
  await reader.stop();
}
