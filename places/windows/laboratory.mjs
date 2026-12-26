// A page that tells what a browser gives a page, and a server that prints it
// with the headers of each request. node laboratory.mjs <port>
import { createServer } from "node:http";

const PAGE = `<!doctype html>
<html lang="en"><head><meta charset="utf-8"><title>Laboratory</title>
<script>
  const tell = (what, value) => fetch("/log", { method: "POST", body: JSON.stringify({ what, value, at: Math.round(performance.now()) }) }).catch(() => {});
  const seb = () => typeof SafeExamBrowser === "undefined" ? "none" : JSON.stringify({ version: SafeExamBrowser.version, security: SafeExamBrowser.security && { configKey: SafeExamBrowser.security.configKey, browserExamKey: SafeExamBrowser.security.browserExamKey, updateKeys: typeof SafeExamBrowser.security.updateKeys } });
  tell("in the head", seb());
  document.addEventListener("DOMContentLoaded", () => tell("content loaded", seb()));
  addEventListener("load", () => tell("loaded", seb()));
  setTimeout(() => tell("after 1 s", seb()), 1000);
</script>
<style>body { font: 20px sans-serif; margin: 20px } textarea, input { font: inherit; display: block; margin: 8px 0 }</style>
</head><body>
<h1>Laboratory</h1>
<label>Light field <textarea id="light" rows="2" cols="40">one two three</textarea></label>
<div id="host"></div>
<label>File field <input type="file" id="file"></label>
<button id="microphone">Ask for the microphone</button>
<button id="camera">Ask for the camera</button>
<button id="picker">Choose by a picker</button>
<button id="play">Play a sound</button>
<a href="/quit">Quit</a> <a href="https://www.example.org/">Elsewhere</a> <a href="/file" download="file.txt">Download</a>
<a href="/other" target="_blank">New window</a>
<script>
  const root = document.getElementById("host").attachShadow({ mode: "open" });
  root.innerHTML = '<label>Shadow field <textarea id="shadow" rows="2" cols="40">one two three</textarea></label>';
  for (const field of [document.getElementById("light"), root.getElementById("shadow")])
    for (const kind of ["beforeinput", "input", "change", "copy", "cut", "paste"])
      field.addEventListener(kind, (event) => tell(kind + " in " + field.id, { value: field.value, kind: event.inputType, prevented: event.defaultPrevented }));
  document.getElementById("file").addEventListener("change", (event) => tell("file", [...event.target.files].map(({ name, size }) => name + " " + size)));
  document.getElementById("file").addEventListener("cancel", () => tell("file", "cancelled"));
  const media = (constraints, name) => navigator.mediaDevices.getUserMedia(constraints).then((stream) => tell(name, stream.getTracks().map((track) => track.label + " " + track.readyState)), (error) => tell(name, String(error)));
  document.getElementById("microphone").addEventListener("click", () => media({ audio: true }, "microphone"));
  document.getElementById("camera").addEventListener("click", () => media({ video: true }, "camera"));
  document.getElementById("picker").addEventListener("click", () => window.showOpenFilePicker ? showOpenFilePicker().then((files) => tell("picker", files.length), (error) => tell("picker", String(error))) : tell("picker", "none"));
  const samples = 8000, bytes = new Uint8Array(44 + samples), view = new DataView(bytes.buffer);
  const write = (at, text) => [...text].forEach((letter, index) => bytes[at + index] = letter.charCodeAt(0));
  write(0, "RIFF"); view.setUint32(4, 36 + samples, true); write(8, "WAVEfmt "); view.setUint32(16, 16, true); view.setUint16(20, 1, true); view.setUint16(22, 1, true);
  view.setUint32(24, 8000, true); view.setUint32(28, 8000, true); view.setUint16(32, 1, true); view.setUint16(34, 8, true); write(36, "data"); view.setUint32(40, samples, true);
  for (let index = 0; index < samples; index++) bytes[44 + index] = 128 + 60 * Math.sin(index / 3);
  const sound = new Audio(URL.createObjectURL(new Blob([bytes], { type: "audio/wav" })));
  const play = (name) => sound.play().then(() => tell(name, "played"), (error) => tell(name, String(error)));
  play("sound by itself");
  document.getElementById("play").addEventListener("click", () => play("sound at a press"));
  const context = new AudioContext();
  setTimeout(() => tell("sound engine", context.state), 1500);
  (async () => {
    const answers = { agent: navigator.userAgent, brands: navigator.userAgentData?.brands, languages: navigator.languages, secure: isSecureContext,
      size: innerWidth + "x" + innerHeight + " of " + screen.width + "x" + screen.height, ratio: devicePixelRatio, voices: speechSynthesis.getVoices().length,
      storage: (() => { try { localStorage.setItem("a", "b"); return localStorage.getItem("a"); } catch (error) { return String(error); } })(),
      channel: typeof BroadcastChannel, locks: typeof navigator.locks, clipboard: typeof navigator.clipboard, picker: typeof showOpenFilePicker,
      full: document.fullscreenEnabled, wake: typeof navigator.wakeLock, focus: document.hasFocus() };
    for (const name of ["microphone", "camera", "clipboard-read", "persistent-storage", "screen-wake-lock"])
      answers["may " + name] = await navigator.permissions.query({ name }).then(({ state }) => state, (error) => String(error));
    answers.devices = await navigator.mediaDevices?.enumerateDevices().then((devices) => devices.map(({ kind, label }) => kind + " " + label), (error) => String(error));
    answers.estimate = await navigator.storage?.estimate().then(({ quota }) => quota);
    answers.kept = await new Promise((done) => { const opened = indexedDB.open("laboratory"); opened.onsuccess = () => done("opened"); opened.onerror = () => done(String(opened.error)); });
    tell("the browser", answers);
  })();
  addEventListener("beforeunload", () => tell("leaving", ""));
</script>
</body></html>`;

/** What a browser speaks and marks as misspelled: read-aloud and the checking of spelling need it. */
const VOICES = `<!doctype html>
<html lang="en"><head><meta charset="utf-8"><title>Laboratory</title>
<style>body { font: 20px sans-serif; margin: 20px } textarea { font: inherit; display: block; margin: 8px 0 }</style></head><body>
<h1>Voices</h1><button>Speak</button>
<label>Checked field <textarea spellcheck="true" rows="2" cols="60">The rivver carries more watter in Januarry.</textarea></label>
<label lang="id">Kolom <textarea lang="id" spellcheck="true" rows="2" cols="60">Sungai membawa lebih banyakk airr.</textarea></label>
<script>
  const tell = (what, value) => fetch("/log", { method: "POST", body: JSON.stringify({ what, value }) });
  const voices = () => speechSynthesis.getVoices().map(({ name, lang, localService, default: first }) => name + " (" + lang + (localService ? "" : ", of the network") + (first ? ", first" : "") + ")");
  tell("the voices at once", voices().length);
  setTimeout(() => tell("the voices after 4 s", voices()), 4000);
  const speak = (lang, text) => new Promise((done) => {
    const utterance = new SpeechSynthesisUtterance(text), begun = performance.now(), events = [];
    utterance.lang = lang;
    for (const type of ["start", "end", "error"])
      utterance.addEventListener(type, ({ error }) => {
        events.push(type + (error ? " " + error : "") + " after " + Math.round(performance.now() - begun) + " ms");
        if (type !== "start") done(events);
      });
    setTimeout(() => done([...events, "nothing more in 15 s"]), 15000);
    speechSynthesis.speak(utterance);
  });
  document.querySelector("button").addEventListener("click", async () => {
    for (const [lang, text] of [["en", "Which planet is red?"], ["id", "Planet mana yang merah?"], ["en", "How much water flows at the mouth in August?"]])
      await tell("spoken, " + lang, await speak(lang, text));
    await tell("spoken, all", "");
  });
</script></body></html>`;

createServer((request, response) => {
  const known = Object.entries(request.headers).filter(([name]) => /exam|user-agent|host|origin|sec-fetch-dest/i.test(name));
  let body = "";
  request.on("data", (part) => (body += part));
  request.on("end", () => {
    console.log(new Date().toISOString().slice(11, 23), request.method, request.url, body || JSON.stringify(Object.fromEntries(known)));
    if (request.url === "/log") return response.writeHead(204).end();
    if (request.url === "/file") return response.writeHead(200, { "content-disposition": "attachment" }).end("a file");
    response.writeHead(200, { "content-type": "text/html" }).end(request.url === "/quit" ? "<h1>Quit page</h1>" : request.url === "/other" ? "<h1>Another window</h1>" : request.url === "/voices" ? VOICES : PAGE);
  });
}).listen(Number(process.argv[2]), "127.0.0.1", () => console.log("listening"));
