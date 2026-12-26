// What NVDA says of a question that has just taken the focus, by how the page
// names its region, when its words are there, and when the focus moves. Each
// page shows its questions as the player does, in a region that names itself
// by a hidden element of its own and an item with a shadow root, and differs
// from the first in what its name says; each is gone through question by
// question, by the reader's own key to the next button.
// node arrivals.mjs <file of the phrases> <drive.exe> <browser> [<argument>...]
import { spawn } from "node:child_process";
import { createServer } from "node:http";
import { setTimeout as sleep } from "node:timers/promises";
import { Nvda } from "./readers.mjs";

const QUESTIONS = 13;
const [file, driver, browser, ...given] = process.argv.slice(2);
const pages = {
  "as the player does it": "label.textContent = name(); fill(); await undefined; focus();",
  "as the player does it, the words of the question 60 ms later": "label.textContent = name(); empty(); await undefined; focus(); await later(60); fill();",
  "the focus moves once the words are there, 60 ms later": "label.textContent = name(); empty(); await later(60); fill(); await undefined; focus();",
  "the same, named by aria-label": "region.setAttribute('aria-label', name()); empty(); await later(60); fill(); await undefined; focus();",
  "named by aria-label, the words there at once": "region.setAttribute('aria-label', name()); fill(); await undefined; focus();",
  "as the player does it, the focus after a painted frame": "label.textContent = name(); fill(); await painted(); focus();",
};
const page = (acts) => `<!doctype html><html lang="en"><head><meta charset="utf-8"><title>Questions</title></head><body><x-page></x-page><script type="module">
  customElements.define("x-item", class extends HTMLElement {});
  const root = document.querySelector("x-page").attachShadow({ mode: "open" });
  root.innerHTML = '<main><h1>Your test</h1><section part="item" tabindex="-1"><span id="item-label" hidden></span><p role="status"></p><x-item></x-item></section><nav aria-label="Move between questions"><button>Next</button></nav></main>';
  const label = root.querySelector("#item-label");
  const region = root.querySelector("section");
  const item = root.querySelector("x-item").attachShadow({ mode: "open" });
  ${acts.includes("aria-label'") ? "" : "region.setAttribute('aria-labelledby', 'item-label');"}
  let number = 1;
  const name = () => "Question " + number + " of ${QUESTIONS}";
  const painted = () => new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(resolve)));
  const later = (milliseconds) => new Promise((resolve) => setTimeout(resolve, milliseconds));
  const focus = () => region.focus({ preventScroll: true });
  const empty = () => { item.innerHTML = ""; };
  const fill = () => {
    item.innerHTML = "<p>River " + number + " is long.</p><fieldset><legend>Which?</legend>" + ["One", "Two", "Three"].map((word) => "<label><input type=radio name=a>" + word + "</label>").join("") + "</fieldset>";
  };
  const show = async () => { ${acts} };
  // As a move does that asks the kernel first.
  root.querySelector("button").addEventListener("click", async () => { await later(40); number += 1; await show(); });
  await show();
</script></body></html>`;
const server = createServer((request, response) => {
  response.setHeader("content-type", "text/html; charset=utf-8");
  response.end(page(Object.values(pages)[Number(request.url.slice(1))] ?? ""));
}).listen(8089, "127.0.0.1");

const reader = new Nvda(file, driver);
const open = (path) => spawn(browser, [...given, `http://127.0.0.1:8089/${path}`], { detached: true, stdio: "ignore" }).unref();
for (const [index, name] of Object.keys(pages).entries()) {
  console.log(`\n=== ${name}`);
  if (index > 0) {
    // Firefox lets NVDA into every second tab alone that is opened so.
    open("empty");
    await sleep(3000);
  }
  open(index);
  await sleep(index === 0 ? 9000 : 4000);
  if (index === 0) await reader.press("Escape");
  const count = { right: 0, wrong: 0, none: 0, words: 0 };
  for (let number = 2; number <= QUESTIONS; number++) {
    await reader.press("b");
    await sleep(500);
    const mark = reader.mark();
    await reader.act();
    await reader.heard(mark, { quiet: 700, most: 3500 });
    const said = reader.phrases().slice(mark).map((phrase) => phrase.replace(/^\S+ /, "")).join(" // ");
    const heard = /Question (\d+) of/.exec(said)?.[1];
    count[heard === undefined ? "none" : heard === String(number) ? "right" : "wrong"] += 1;
    if (said.includes(`River ${number} is`)) count.words += 1;
    console.log(`  ${String(number).padStart(2)}: ${said.slice(0, 170)}`);
  }
  console.log(`  of ${QUESTIONS - 1} arrivals, ${count.right} said the number of the question, ${count.wrong} another, ${count.none} none; ${count.words} read its words`);
}
server.close();
process.exit(0);
