// Stands in for the candidate where a red window of Safe Exam Browser covers
// the page: types the access code, starts, answers, and loads the page again
// and again in the middle of the attempt; and tells, at each step, what the page shows
// and what the browser's interface gives. With `walk` in what it is told, it
// goes through every question once instead, lets the sound and the recording
// that begin by themselves go on, ends, and presses the link that leaves the
// browser. The proxy adds it to the page.
(() => {
  const at = () => Math.round(performance.now());
  const tell = (what, value) => fetch("/places/log", { method: "POST", keepalive: true, body: JSON.stringify({ at: at(), what, value: typeof value === "string" ? value.slice(0, 900) : value }) }).catch(() => {});
  const sleep = (milliseconds) => new Promise((resolve) => setTimeout(resolve, milliseconds));
  const keys = () => {
    const security = globalThis.SafeExamBrowser?.security;
    const of = (key) => (typeof key === "string" ? (key === "" ? "empty" : key.slice(0, 12)) : typeof key);
    return security === undefined ? "no interface" : `Config Key ${of(security.configKey)}, Browser Exam Key ${of(security.browserExamKey)}`;
  };
  let last = keys();
  tell("the script runs", last);
  setInterval(() => {
    if (keys() !== last) tell("the interface gives", (last = keys()));
  }, 5);
  addEventListener("DOMContentLoaded", () => tell("the content is loaded", keys()));
  addEventListener("load", () => tell("the page is loaded", keys()));
  function* deep(root) {
    for (const element of root.querySelectorAll("*")) {
      yield element;
      if (element.shadowRoot) yield* deep(element.shadowRoot);
    }
  }
  const shown = () => [...deep(document)].filter((element) => !["STYLE", "SCRIPT", "TITLE", "OPTION"].includes(element.tagName) && element.checkVisibility());
  const words = () =>
    shown()
      .map((element) => [...element.childNodes].filter((node) => node.nodeType === 3).map((node) => node.data.trim()).join(" ").trim())
      .filter(Boolean)
      .join(" | ");
  const until = async (name, find) => {
    for (let waited = 0; waited < 12_000; waited += 40) {
      const found = find();
      if (found) return found;
      await sleep(40);
    }
    tell(`not there: ${name}`, words());
    throw new Error(name);
  };
  const button = (name) => shown().find((element) => element.localName === "button" && !element.disabled && element.textContent.trim() === name);
  const press = async (name) => (await until(name, () => button(name))).click();
  const followed = async () => {
    let before = "";
    for (;;) {
      const now = words();
      if (now !== before) tell("it shows", (before = now));
      await sleep(250);
    }
  };
  /** How often the page is loaded again, and after how many milliseconds. */
  const told = JSON.parse(sessionStorage.getItem("places-told") ?? '{"loads":6,"after":700}');
  const isQuestion = () => shown().find((element) => element.localName === "input" && element.type === "radio");
  const answerAndLoadAgain = async (loads) => {
    const option = await until("an option", isQuestion);
    tell(`a question is there, the page loaded ${loads} times again`, words());
    option.click();
    await sleep(told.after);
    if (loads === told.loads) return followed();
    sessionStorage.setItem("places", String(loads + 1));
    location.reload();
  };
  const walk = async () => {
    for (let number = 1; ; number += 1) {
      await until(`question ${number}`, () => words().includes(`| ${number} of `));
      await sleep(700);
      tell(`question ${number}`, words());
      const sounds = [...deep(document)].filter(({ localName }) => localName === "audio");
      if (sounds.length > 0) {
        await sleep(900);
        tell("its sound", sounds.map((sound) => `${sound.currentTime.toFixed(2)} of ${sound.duration.toFixed(2)} s, ${sound.paused ? "paused" : "playing"}`).join("; "));
      }
      if (/Recording|recorded|microphone/.test(words())) {
        for (let waited = 0; waited < 45_000 && !/is recorded|cannot be recorded|not recorded|No microphone/.test(words()); waited += 100) await sleep(100);
        await sleep(1500);
        tell("its recording", words());
      }
      isQuestion()?.click();
      await sleep(300);
      const next = button("Next");
      if (next === undefined) break;
      next.click();
    }
    await press("Review");
    await sleep(600);
    tell("what is not answered", words());
    await press("End the examination");
    await sleep(900);
    button("End the examination")?.click();
    await until("the end", () => /^.*Done\./.test(words()));
    const link = await until("the link", () => shown().find((element) => element.localName === "a" && element.textContent.includes("Leave Safe Exam Browser")));
    tell(`the end, with a link to ${link.href}`, words());
    await sleep(1000);
    link.click();
  };
  addEventListener("DOMContentLoaded", async () => {
    const loads = Number(sessionStorage.getItem("places") ?? 0);
    if (loads > 0) {
      tell("the entry token is kept", Boolean(sessionStorage.getItem("provatia-entry-token")));
      return answerAndLoadAgain(loads).catch(followed);
    }
    const { code, ...rest } = await (await fetch("/places/told")).json();
    sessionStorage.setItem("places-told", JSON.stringify(Object.assign(told, rest)));
    const field = await until("the field", () => shown().find((element) => element.localName === "input"));
    await until("the keys", () => globalThis.SafeExamBrowser?.security?.configKey);
    tell("the code is typed", words());
    field.value = code;
    field.dispatchEvent(new InputEvent("input", { bubbles: true, composed: true }));
    await press("Start");
    if (told.walk) return walk().catch(followed);
    await answerAndLoadAgain(0);
  });
})();
