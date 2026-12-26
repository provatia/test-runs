// Which language NVDA speaks a page in, by when the page names it. Each page
// holds the same Indonesian words, drawn by a script into a shadow root as the
// interfaces of Provatia do it, and differs in when, and where, it says that
// they are Indonesian. Each is heard as it opens, and once more after NVDA was
// told to read the page anew (NVDA+F5).
// node languages.mjs <file of the phrases> <drive.exe> <browser> [<argument>...]
import { spawn } from "node:child_process";
import { createServer } from "node:http";
import { setTimeout as sleep } from "node:timers/promises";
import { Nvda } from "./readers.mjs";

const [file, driver, browser, ...given] = process.argv.slice(2);
const words = "<h1>Masuk ke ujian</h1><p>Begitu kodenya lengkap, Anda langsung masuk.</p>";
const script = (acts) => `<x-page></x-page><script type="module">
  const host = document.querySelector("x-page");
  const draw = (language) => { host.attachShadow({ mode: "open" }).innerHTML = '<main' + (language ? ' lang="' + language + '"' : '') + '>${words}</main>'; };
  const name = () => { document.documentElement.lang = "id"; };
  const later = () => new Promise((resolve) => { setTimeout(resolve, 1000); });
  ${acts}
</script>`;
const pages = {
  "named in the document": ['<html lang="id">', `<main>${words}</main>`],
  "drawn, then named, as the candidate interface does": ['<html lang="en">', script("draw(); name();")],
  "named, then drawn": ['<html lang="en">', script("name(); draw();")],
  "drawn, then named a second later": ['<html lang="en">', script("draw(); await later(); name();")],
  "named, then drawn a second later": ['<html lang="en">', script("name(); await later(); draw();")],
  "no language in the document, drawn, then named": ["<html>", script("draw(); name();")],
  "named on the element drawn, too": ['<html lang="en">', script('draw("id"); name();')],
};
const server = createServer((request, response) => {
  const [root, body] = Object.values(pages)[Number(request.url.slice(1))] ?? ["<html>", ""];
  response.setHeader("content-type", "text/html; charset=utf-8");
  response.end(`<!doctype html>${root}<head><meta charset="utf-8"><title>Halaman</title></head><body>${body}</body></html>`);
}).listen(8088, "127.0.0.1");

const reader = new Nvda(file, driver);
const tell = (name, phrases) => {
  console.log(`  ${name}`);
  for (const phrase of phrases) console.log(`    « ${phrase}`);
};
const open = (path) => spawn(browser, [...given, `http://127.0.0.1:8088/${path}`], { detached: true, stdio: "ignore" }).unref();
for (const [index, name] of Object.keys(pages).entries()) {
  console.log(`\n=== ${name}`);
  if (index > 0) {
    // Firefox lets NVDA into every second tab alone that is opened so.
    open("empty");
    await sleep(3000);
  }
  let mark = reader.mark();
  open(index);
  await sleep(index === 0 ? 9000 : 3000);
  tell("as it opens", await reader.heard(mark, { quiet: 2500, most: 20_000 }));
  if (index === 0) {
    // As a click on the page, so that the browser is in front.
    await reader.press("Escape");
  }
  for (const [told, key] of [["from its start", undefined], ["read anew by NVDA+F5, from its start", "Insert+F5"]]) {
    if (key) {
      await reader.press(key);
      await sleep(1500);
    }
    await reader.press("Ctrl+Home");
    await sleep(700);
    mark = reader.mark();
    await reader.press("Insert+Down");
    tell(told, await reader.heard(mark, { quiet: 2500, most: 20_000 }));
  }
}
server.close();
process.exit(0);
