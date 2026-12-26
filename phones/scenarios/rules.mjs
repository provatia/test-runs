// What a phone's browser allows and does of itself, on plain pages beside ours:
// where it asks for the microphone again, which sound it starts without a
// touch, and what its translation makes of a page.
import { begin, itemKey, PLAIN, saves, times, waitSaved } from "../steps.mjs";
import { item, pack, publish, sleep } from "../staff.mjs";

const plain = (name) => PLAIN.replace("fields", name);
const flat = (words) => words.replace(/\n/g, " / ");
/** Waits until the plain page has told `last`, and gives all that it told. */
async function told(phone, last, seconds) {
  const deadline = Date.now() + seconds * 1000;
  while (Date.now() < deadline && !(await phone.js(() => window.__told)).includes(last)) await sleep(1000);
  return phone.js(() => window.__told.splice(0));
}

/** The microphone asked for in the page, in a frame made anew each time, and in one that is kept. */
export async function microphoneByFrame(phone) {
  await phone.forgetPermission?.();
  await phone.open(plain("microphone"));
  await sleep(800);
  for (const [turn, way] of ["page", "page", "anew", "anew", "anew", "kept", "kept", "kept", "page"].entries()) {
    const before = await phone.js(() => window.__told.length);
    await phone.tap(`#${way}`);
    await sleep(2500);
    const asked = await phone.permission("read");
    const isAsked = asked !== null && asked.length !== 0;
    if (isAsked) {
      await phone.shot(`${turn + 1}-${way}`);
      await phone.permission("grant").catch((error) => phone.note(String(error).slice(0, 200)));
    }
    await sleep(2200);
    phone.note(`${turn + 1} ${way}:`, isAsked ? "asked" : "not asked", await phone.js((before) => window.__told.slice(before), before));
  }
  await phone.shot("told");
}

/** Sounds started without a touch: by the element of the page's first press, by others, and by a new one after a touch. */
export async function soundWithoutTouch(phone) {
  await phone.open(plain("sound"));
  await sleep(800);
  await phone.tap("#start");
  phone.note(await told(phone, "done", 60));
  await phone.tap("#touch");
  phone.note(await told(phone, "touched", 40));
  await phone.shot("told");
}

/** The screen of a page that nobody touches, and of one that asks for it to stay on. */
export async function screenKeptOn(phone) {
  if (phone.kind === "browser") return phone.note("no screen here goes dark");
  await phone.open(plain("awake"));
  await sleep(500);
  if (!phone.dimAfter) {
    await phone.tap("#hold");
    await sleep(600);
    return phone.note("this phone never goes dark by itself; asked to stay on, it says", await phone.js(() => window.__told));
  }
  const watch = async (name) => {
    phone.detach();
    const begun = Date.now();
    const states = [];
    while (Date.now() - begun < 40_000) {
      states.push(`${Math.round((Date.now() - begun) / 1000)} s ${phone.awake()}`);
      await sleep(4000);
    }
    phone.note(name, states);
    await phone.unlock();
  };
  phone.dimAfter(15);
  try {
    await phone.tapAt(phone.width / 2 / (await phone.view()).dpr, 300);
    await watch("a plain page");
    await phone.tap("#hold");
    await sleep(400);
    phone.note("asked to stay on:", await phone.js(() => window.__told));
    await watch("a page that holds the screen");
    phone.note("then", await phone.js(() => window.__told));
  } finally {
    phone.dimAfter(1800);
  }
}

/** Numbers, dates, and addresses that a phone makes links of: on a plain page, and in a question. */
export async function numbersAsLinks(phone) {
  const links = () => phone.js(() => P.every(document).filter((e) => e.matches("a[href^='tel:'], a[x-apple-data-detectors], a[href^='x-apple']")).map((e) => `${e.getRootNode() === document ? "light" : "shadow"}: ${e.textContent}`));
  await phone.open(plain("numbers"));
  await sleep(5000);
  phone.note("a plain page makes links of", await links());
  await phone.shot("1-plain");
  const words = await phone.js(() => document.getElementById("light").innerHTML);
  const examination = await publish(pack({ parts: [{ items: { A: item.choice("Berapa nomornya?", ["0812-3456-7890", "(021) 765-4321", "1234567890"], 0, { before: words }) } }] }));
  await begin(phone, examination.entries[0].code);
  await sleep(5000);
  phone.note("a question makes links of", await links());
  await phone.shot("2-question");
}

/** The words that the keyboard proposes after three letters, by what a field asks of it, and whether a word can still be swiped where it proposes none. */
export async function proposed(phone) {
  if (phone.kind === "browser") return phone.note("no keyboard on this glass");
  for (const id of ["nothing", "answer", "off", "essay", "essay-off", "email", "url", "code"]) {
    await phone.open(plain("proposals"));
    await sleep(600);
    phone.keyboard.reset();
    await phone.tap(`#${id}`);
    await sleep(1500);
    await phone.type("bes");
    await sleep(1200);
    await phone.shot(id);
    if (phone.kind === "android") phone.note(id, "Chrome tells the keyboard", [...new Set(phone.shell("dumpsys input_method | grep -oE 'inputType=0x[0-9a-f]+|imeOptions=0x[0-9a-f]+|inputTypeString=[^ ]+' | head -4").trim().split("\n"))]);
    const strip = phone.kind === "iphone" ? (await phone.native(/./, /./)).filter(({ y, height, name, label }) => y > phone.height * 0.4 && height > 20 && height < 60 && /^.?bes/i.test(label || name)).map(({ type, name, label }) => `${type} ${label || name}`) : "see the picture";
    await phone.glide("mars").catch((error) => phone.note(String(error).slice(0, 160)));
    await sleep(600);
    phone.note(id, "proposes", strip, "holds after a swiped word", JSON.stringify(await phone.js((id) => document.getElementById(id).value, id)));
    await phone.hideKeyboard();
  }
}

/** The keys that a field shows which asks for a number: is a minus sign among them? */
export async function keypads(phone) {
  if (phone.kind === "browser") return phone.note("no keyboard on this glass");
  await phone.open(plain("keypads"));
  await sleep(600);
  for (const id of ["decimal", "numeric", "none"]) {
    await phone.tap(`#${id}`);
    await sleep(1800);
    await phone.shot(id);
    const keys = phone.kind === "iphone" ? (await phone.native(/./, /Key/)).map(({ name, label }) => label || name) : "see the picture";
    phone.note(id, keys);
    await phone.hideKeyboard().catch(() => {});
    await sleep(500);
  }
}

/** The translation that the browser offers, or that its menu holds, of pages that ask for none in three ways. */
export async function translatedByHand(phone) {
  if (!phone.translate) return phone.note("nothing translates here");
  const clock = () => phone.js(() => P.find("#clock").map((e) => P.text(e)).join());
  for (const kind of ["meta", "none", "attribute", "inner"]) {
    await phone.open(plain(`words-${kind}`));
    await sleep(5000);
    const before = await phone.words().then(flat);
    await phone.shot(`${kind}-1`);
    phone.note(kind, await phone.translate(`${kind}-2`).catch((error) => String(error).slice(0, 200)));
    for (const at of [2, 6, 12, 20]) {
      await sleep((at === 2 ? 2 : at === 6 ? 4 : at === 12 ? 6 : 8) * 1000 - 700);
      await phone.shot(`${kind}-2-after-${at}-s`);
    }
    const after = await phone.words().then(flat);
    const at = await clock();
    await sleep(3000);
    phone.note(kind, after.replace(/\d+[.:]\d+/, "") === before.replace(/\d+[.:]\d+/, "") ? "the words are the same" : `the words are now ${after}`, `the clock went from ${at} to ${await clock()}`);
    await phone.shot(`${kind}-3`);
  }
}

const english = () => pack({ limits: `<qti-time-limits max-time="1800"/>`, parts: [{ items: Object.fromEntries(["A", "B"].map((key) => [key, item.choice(`Why does the sky of Mars look red? (${key})`, ["The wind carries red dust into it", "The planet is hot", "Its moons are red"], 0, { lang: "en" })])) }] });

/** What the time, the answer, and the way on do once each text of the page stands in elements of their own, as a translation leaves it. */
export async function replacedText(phone) {
  const examination = await publish(english());
  await begin(phone, examination.entries[0].code);
  await sleep(1000);
  phone.note("before", await times(phone));
  const count = await phone.js(() => {
    let count = 0;
    const replace = (root) => {
      for (const node of [...root.childNodes]) {
        if (node.nodeType !== 3 || node.data.trim() === "") continue;
        const made = document.createElement("font");
        made.append(document.createElement("font"));
        made.firstChild.textContent = node.data;
        node.replaceWith(made);
        count += 1;
      }
    };
    for (const e of P.every(document)) {
      if (/^(STYLE|SCRIPT|TEMPLATE|TITLE|TEXTAREA|OPTION)$/.test(e.tagName)) continue;
      replace(e);
      if (e.shadowRoot) replace(e.shadowRoot);
    }
    return count;
  });
  const at = await times(phone);
  await sleep(4000);
  phone.note(`${count} texts replaced; the time went from`, at, "to", await times(phone), "in 4 s");
  await phone.tap("provatia-choice-interaction >> label, provatia-choice-interaction >> [role=radio]");
  phone.note("answered", await waitSaved(phone, 6), await saves(phone));
  await phone.tap("provatia-navigation >> [part=next]");
  await sleep(2500);
  phone.note("after Next", await itemKey(phone), await phone.words(500).then(flat));
  await phone.shot("1-next");
}
