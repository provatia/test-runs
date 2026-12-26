// The keyboard on the glass while a candidate answers: what stays in sight,
// what it writes, and what the kernel holds of it.
import { AROUND, begin, heldAt, itemKey, next, notices, PLAIN, saves, times, usual, waitSaved } from "../steps.mjs";
import { held, item, line, pack, publish, sleep } from "../staff.mjs";

const TEXT = "provatia-text-entry-interaction >> input";
const ESSAY = "provatia-extended-text-interaction >> textarea";

/** Has the page note what the keyboard sends to the field with the focus. */
const watch = (phone) => phone.js(() => {
  window.__events = [];
  if (window.__watching) return;
  window.__watching = true;
  for (const kind of ["beforeinput", "input", "compositionstart", "compositionend", "keydown"]) {
    addEventListener(kind, (e) => { const f = e.composedPath()[0]; window.__events.push([kind, e.inputType ?? e.key ?? "", e.data ?? "", (f.value ?? "").slice(-24)].join("|")); }, true);
  }
});
const events = (phone, limit = 24) => phone.js((limit) => (window.__events ?? []).splice(0).slice(0, limit), limit);
const value = (phone, selector) => phone.js((selector) => P.find(selector)[0]?.value ?? null, selector);

export async function shortAnswer(phone) {
  const examination = await publish(usual());
  await begin(phone, examination.entries[0].code);
  await next(phone);
  await phone.wait(TEXT);
  await phone.shot("1-question");
  await watch(phone);
  phone.keyboard.reset();
  await phone.tap(TEXT, { scroll: false });
  await sleep(1500);
  phone.note("the keyboard is up", await phone.sight({ field: TEXT, ...AROUND }));
  await phone.shot("2-keyboard");
  await phone.type("besi ");
  await sleep(500);
  phone.note("typed", JSON.stringify(await value(phone, TEXT)), await events(phone));
  await phone.shot("3-typed");
  phone.note("saved", await waitSaved(phone), heldAt(1));
  // What a candidate has to do to go on.
  phone.note("Next while the keyboard is up", await phone.box("provatia-navigation >> [part=next]"));
  await phone.swipe([0.5, 0.45], [0.5, 0.15], 250);
  await sleep(600);
  phone.note("after a swipe up", await phone.sight({ field: TEXT, ...AROUND }));
  await phone.shot("4-swiped");
  await phone.swipe([0.5, 0.45], [0.5, 0.1], 250);
  await phone.swipe([0.5, 0.45], [0.5, 0.1], 250);
  await sleep(600);
  phone.note("after two more", await phone.sight({ field: TEXT, ...AROUND }));
  await phone.shot("5-swiped-again");
  await phone.hideKeyboard();
  await sleep(600);
  phone.note("the keyboard is down", await phone.sight({ field: TEXT, ...AROUND }), await phone.view());
  await phone.shot("6-down");
}

export async function essay(phone) {
  const examination = await publish(usual());
  await begin(phone, examination.entries[0].code);
  await next(phone);
  await next(phone);
  await phone.wait(ESSAY);
  await phone.shot("1-question");
  await watch(phone);
  phone.keyboard.reset();
  await phone.tap(ESSAY, { scroll: false });
  await sleep(1500);
  phone.note("the keyboard is up", await phone.sight({ field: ESSAY, ...AROUND }), await phone.view());
  await phone.shot("2-keyboard");
  await phone.type("planet mars tampak merah karena debunya mengandung besi yang berkarat ");
  await sleep(500);
  phone.note("typed", await value(phone, ESSAY), await events(phone, 12));
  await phone.shot("3-typed");
  // A long text, whose last line the candidate is to see as they type.
  const line = "itu sebabnya warna merah terlihat dari bumi dan sangat jelas ";
  for (let turn = 0; turn < 5; turn += 1) await phone.type(line);
  await sleep(800);
  const caret = await phone.js((selector) => {
    const f = P.find(selector)[0];
    const b = f.getBoundingClientRect();
    const v = visualViewport;
    return { text: f.value.length, field: [b.top - v.offsetTop, b.bottom - v.offsetTop], seen: v.height, scrollTop: f.scrollTop, scrollHeight: f.scrollHeight, clientHeight: f.clientHeight };
  }, ESSAY);
  phone.note("after a long text", caret, await phone.sight(AROUND));
  await phone.shot("4-long");
  phone.note("saved", await waitSaved(phone));
  phone.note("held", JSON.stringify(heldAt(2)).slice(0, 700));
  await phone.hideKeyboard();
  await sleep(600);
  await phone.shot("5-down");
  phone.note("the keyboard is down", await phone.sight({ field: ESSAY, ...AROUND }), await phone.view());
}

/** Has the page note each letter that comes to `selector`, and each time a script writes the field. */
const follow = (phone, selector) => phone.js((selector) => {
  const field = P.find(selector)[0];
  const letters = (window.__letters = { came: [], set: [], other: [] });
  const own = Object.getOwnPropertyDescriptor(Object.getPrototypeOf(field), "value");
  const now = () => Math.round(performance.now());
  Object.defineProperty(field, "value", {
    configurable: true,
    get() { return own.get.call(this); },
    set(text) {
      const before = own.get.call(this);
      if (before !== text) letters.set.push([now(), before.slice(-12), String(text).slice(-12)]);
      own.set.call(this, text);
    },
  });
  field.addEventListener("input", (e) => letters.came.push([now(), e.inputType, e.data, own.get.call(field).length]));
  for (const kind of ["blur", "focus"]) field.addEventListener(kind, () => letters.other.push([now(), kind]));
  addEventListener("resize", () => letters.other.push([now(), `resize ${innerHeight}`]));
}, selector);

/** A long text typed without a pause: does each letter come, and does anything but the keyboard write the field. */
export async function everyLetter(phone) {
  const LINE = "the chart shows four squares that grow from left to right and each of them is bigger than the one before it ";
  const text = LINE.repeat(phone.kind === "iphone" ? 2 : 5);
  const type = async (name, selector) => {
    await follow(phone, selector);
    phone.keyboard.reset();
    await phone.tap(selector);
    await sleep(1500);
    const begun = Date.now();
    for (let at = 0; at < text.length; at += LINE.length) await phone.type(text.slice(at, at + LINE.length));
    const seconds = (Date.now() - begun) / 1000;
    await sleep(1000);
    const { typed, letters } = await phone.js((selector) => ({ typed: P.find(selector)[0].value, letters: window.__letters }), selector);
    // The letters missing or beside themselves, each place with what came around it.
    const wrong = [];
    let [a, b] = [0, 0];
    const [meant, came] = [text.toLowerCase(), typed.toLowerCase()];
    while (a < meant.length && wrong.length < 6) {
      if (meant[a] === came[b]) { a += 1; b += 1; continue; }
      let [skip, more] = [0, 0];
      search: for (let far = 1; far < 40; far += 1) {
        for (let left = 0; left <= far; left += 1) {
          if (meant.slice(a + far - left, a + far - left + 8) === came.slice(b + left, b + left + 8)) { [skip, more] = [far - left, left]; break search; }
        }
        if (far === 39) [skip, more] = [meant.length - a, 0];
      }
      wrong.push({ at: a, meant: meant.slice(a, a + skip), came: came.slice(b, b + more), around: letters.came.filter(([, , , length]) => Math.abs(length - b) < 5).map(([at, kind, data, length]) => `${at} ${kind} ${data} ${length}`) });
      a += skip;
      b += more;
    }
    const gaps = letters.came.map(([at], index) => (index === 0 ? 0 : at - letters.came[index - 1][0])).sort((x, y) => y - x);
    phone.note(name, `${typed.length} of ${text.length} letters in ${seconds.toFixed(0)} s;`, wrong.length === 0 ? "each is right" : wrong, "written by a script:", letters.set.slice(0, 12), "beside:", letters.other.slice(0, 12), "the longest gaps", gaps.slice(0, 4));
    return typed;
  };
  await phone.open(PLAIN);
  await sleep(500);
  await type("the plain page", "#essay");
  await phone.hideKeyboard();
  const examination = await publish(usual());
  await begin(phone, examination.entries[0].code);
  await next(phone);
  await next(phone);
  const typed = await type("the essay", ESSAY);
  await phone.shot("1-typed");
  phone.note(await waitSaved(phone), "the kernel holds the same", heldAt(2)?.RESPONSE?.single?.string === typed);
}

/** What the keyboard makes of quotes, dashes, dots, and spaces, in an answer that a machine scores. */
export async function punctuation(phone) {
  const examination = await publish(pack({
    parts: [{ items: {
      A: item.text("Tulis: don't", "don't"),
      B: item.text('Tulis: "ya"', '"ya"'),
      C: item.text("Tulis: a--b", "a--b"),
      D: item.text("Tulis: 1...3", "1...3"),
      E: item.text("Tulis: jum'at", "jum'at"),
      F: item.text("Tulis: besi dua", "besi dua"),
    } }],
  }));
  await phone.open(PLAIN);
  await sleep(500);
  const words = ["don't", '"ya"', "a--b", "1...3", "jum'at", "besi  dua "];
  for (const id of ["plain", "entry"]) {
    for (const word of words) {
      await phone.js((id) => { P.find(`#${id}`)[0].value = ""; }, id);
      phone.keyboard.reset();
      await phone.hideKeyboard();
      await phone.tap(`#${id}`);
      await sleep(900);
      await phone.type(word);
      await sleep(500);
      phone.note(`plain page, ${id}: ${word} gave`, JSON.stringify(await phone.js((id) => P.find(`#${id}`)[0].value, id)));
    }
  }
  await phone.hideKeyboard();
  await begin(phone, examination.entries[0].code);
  for (const [index, word] of words.entries()) {
    await phone.wait(TEXT);
    phone.keyboard.reset();
    await phone.tap(TEXT);
    await sleep(900);
    await phone.type(word);
    await sleep(500);
    const typed = await value(phone, TEXT);
    if (index === 0) await phone.shot("1-apostrophe");
    await phone.hideKeyboard();
    const saved = await waitSaved(phone);
    phone.note(`${word} gave`, JSON.stringify(typed), saved, "the kernel holds", JSON.stringify(heldAt(index)));
    if (index < words.length - 1) await next(phone);
  }
  const { attempt } = held();
  phone.note("attempt", attempt);
}

/** An emoji, and a word the keyboard proposes. */
export async function emojiAndProposal(phone) {
  const examination = await publish(usual());
  await begin(phone, examination.entries[0].code);
  await next(phone);
  await phone.wait(TEXT);
  await watch(phone);
  phone.keyboard.reset();
  await phone.tap(TEXT);
  await sleep(1200);
  await phone.type("bes");
  await sleep(900);
  await phone.shot("1-proposals");
  phone.note(await events(phone));
  await phone.key("emoji");
  await sleep(1500);
  await phone.shot("2-emoji");
}

/** An answer that takes no text from outside its box and lets none out: by the menu over it, by the clipboard of the keyboard, and what another page gets of it. */
export async function keptInItsBox(phone) {
  const outside = "Surat dari luar";
  if (phone.kind === "android") {
    await phone.open(PLAIN);
    await phone.tap("#entry");
    phone.note("copied in another page", await phone.js((text) => navigator.clipboard.writeText(text).then(() => "yes", String), outside));
    await phone.hideKeyboard();
  }
  const examination = await publish(pack({ parts: [{ items: { LETTER: item.essay("Tulislah surat balasan untuk teman Anda.", { attributes: 'data-clipboard="interaction"' }) } }] }));
  await begin(phone, examination.entries[0].code);
  await phone.wait(ESSAY);
  await watch(phone);
  phone.keyboard.reset();
  await phone.tap(ESSAY);
  await sleep(1500);
  await phone.type("halo ");
  const told = async (what) => phone.note(what, JSON.stringify(await value(phone, ESSAY)), await events(phone, 8), (await phone.words(500)).split("\n").filter((line) => /tempel|paste|jawaban ini/i.test(line)));
  await told("typed");
  await phone.shot("1-typed");
  const offers = async (pattern) => (phone.kind === "iphone" ? await phone.native(pattern, /MenuItem|Button|StaticText/) : await phone.native(pattern)).map(({ name, label }) => label || name);
  if (phone.kind === "browser") return;
  if (phone.kind === "iphone") {
    await phone.paste(outside, ESSAY).catch((error) => phone.note(String(error).slice(0, 200)));
  } else {
    const box = await phone.box(ESSAY);
    await phone.holdAt(box.cx, box.top + 40, 900);
    await sleep(1200);
    await phone.shot("2-menu");
    phone.note("over the box the phone offers", (await offers(/./)).slice(0, 24));
    phone.note("pressed", await phone.tapNative(/^(Tempel|Tempelkan|Paste)$/).catch(String));
  }
  await sleep(900);
  await phone.shot("3-refused");
  await told("after the menu's paste");
  if (phone.kind === "android") {
    // The key of the clipboard in the strip over the letters, and the text it holds.
    if (!(await phone.keyboardShown())) await phone.tap(ESSAY);
    await sleep(1200);
    phone.note("the keyboard has", (await phone.everywhere(/./)).filter(({ package: owner }) => /inputmethod/.test(owner)).map(({ name }) => name).slice(0, 60));
    phone.note("pressed", await phone.tapNative(/papan klip|clipboard/i, /./, "--windows").catch(String));
    await sleep(1200);
    await phone.shot("4-clipboard");
    phone.note("its clipboard has", (await phone.everywhere(/./)).filter(({ package: owner }) => /inputmethod/.test(owner)).map(({ name }) => name).slice(0, 30));
    phone.note("pressed", await phone.tapNative(new RegExp(outside), /./, "--windows").catch(String));
    await sleep(1200);
    await phone.shot("5-from-the-keyboard");
    await told("after the keyboard's own paste");
    phone.note(await waitSaved(phone), JSON.stringify(heldAt(0)));
    phone.press("BACK");
    await sleep(700);
  }
  // Out of the box: all of it chosen and copied, and pasted elsewhere.
  const box = await phone.box(ESSAY);
  await phone.holdAt(box.left + 40, box.top + 24, 900);
  await sleep(1200);
  phone.note("pressed", await phone.tapNative(/^(Pilih semua|Select all)$/i, /./).then((found) => found.name ?? found, String));
  await sleep(900);
  await phone.shot("6-chosen");
  phone.note("over the words the phone offers", (await offers(/./)).slice(0, 30));
  phone.note("pressed", await phone.tapNative(/^(Salin|Copy)$/i, /./).then((found) => found.name ?? found, String));
  await sleep(900);
  await phone.open(PLAIN);
  await phone.tap("#essay");
  await sleep(900);
  if (phone.kind === "android") phone.press("PASTE");
  else await phone.pasteHeld("#essay").catch((error) => phone.note(String(error).slice(0, 200)));
  await sleep(900);
  phone.note("another page gets", JSON.stringify(await value(phone, "#essay")), "of what was copied before:", JSON.stringify(outside));
  await phone.shot("7-elsewhere");
}

/** Words written in one stroke each, on a plain page and in the answers. */
export async function glided(phone) {
  const words = ["mars", "merah", "karena", "besi"];
  const glide = async (name, selector) => {
    await watch(phone);
    phone.keyboard.reset();
    await phone.tap(selector);
    await sleep(1500);
    for (const word of words) await phone.glide(word);
    await sleep(800);
    phone.note(name, JSON.stringify(await value(phone, selector)), await events(phone, 14));
    await phone.shot(name.replace(/ /g, "-"));
  };
  await phone.open(PLAIN);
  await sleep(500);
  await glide("the plain page", "#essay");
  await phone.hideKeyboard();
  const examination = await publish(usual());
  await begin(phone, examination.entries[0].code);
  await next(phone);
  await glide("the short answer", TEXT);
  await phone.hideKeyboard();
  phone.note(await waitSaved(phone), JSON.stringify(heldAt(1)));
  await next(phone);
  await glide("the essay", ESSAY);
  await phone.hideKeyboard();
  phone.note(await waitSaved(phone), JSON.stringify(heldAt(2)));
}

/** Words written by a keyboard that composes them, as the Japanese one of iOS: the letters first, then the word chosen for them. */
export async function composed(phone) {
  const write = async (name, selector) => {
    await watch(phone);
    phone.keyboard.reset();
    await phone.tap(selector);
    await sleep(1800);
    await phone.shot(`${name}-1-keyboard`);
    for (const [letters, word] of [["kasei", "火星"], ["akai", "赤い"]]) {
      await phone.type(letters);
      await sleep(1600);
      phone.note(name, "while composed", JSON.stringify(await value(phone, selector)));
      await phone.shot(`${name}-2-${letters}`);
      await phone.tapNative(new RegExp(`^${word}$`), /./);
      await sleep(900);
    }
    phone.note(name, "written", JSON.stringify(await value(phone, selector)), await events(phone, 40));
    await phone.shot(`${name}-3-written`);
    await phone.hideKeyboard();
  };
  await phone.open(PLAIN);
  await sleep(500);
  await write("plain", "#essay");
  const examination = await publish(usual());
  await begin(phone, examination.entries[0].code);
  await next(phone);
  await write("short", TEXT);
  phone.note(await waitSaved(phone), JSON.stringify(heldAt(1)));
  await next(phone);
  await write("essay", ESSAY);
  phone.note(await waitSaved(phone), JSON.stringify(heldAt(2)));
  // The code is asked for in Latin letters, which this keyboard writes too.
  await phone.open(`${PLAIN.replace("plain/fields.html", "candidate/")}`);
  await phone.wait("#code");
  await phone.tap("#code");
  await sleep(1500);
  phone.keyboard.reset();
  await phone.type("kasei");
  await sleep(1200);
  phone.note("the field of the code", JSON.stringify(await value(phone, "#code")));
  await phone.shot("code-1-typed");
}

/** The same played by the protocol of Chromium, with a rest in the middle of a word, long enough to be saved, and Next pressed on a word not yet written. */
export async function composedByProtocol(phone) {
  if (phone.engine !== "chromium") return phone.note("in Chromium alone");
  const examination = await publish(usual());
  await begin(phone, examination.entries[0].code);
  await next(phone);
  for (const [name, selector, index] of [["short", TEXT, 1], ["essay", ESSAY, 2]]) {
    await phone.tap(selector);
    await watch(phone);
    await phone.compose(["k", "か", "かs", "かせ", 1800, "かせい", "火星"], "火星");
    await phone.compose(["ㅎ", "하", "한", 1800], "한");
    await phone.compose(["ㄱ", "구", "국"], "국");
    phone.note(name, "written", JSON.stringify(await value(phone, selector)), await waitSaved(phone), JSON.stringify(heldAt(index)));
    await phone.compose(["b", "be", "bes", "besi"]);
    phone.note(name, "while composed", JSON.stringify(await value(phone, selector)));
    await next(phone);
    await sleep(1500);
    phone.note(name, "Next pressed on it", JSON.stringify(heldAt(index)));
  }
}

/** The warning of the last minute at a short answer, whose field stands low on a small phone: as the page is, and with bars that stay over the keyboard. */
export async function warnedAtAWord(phone) {
  const NOTICE = "provatia-notices >> [data-notice], provatia-notices >> p, provatia-notices >> [role=status]";
  const examination = await publish(usual({ minutes: 1.6 }), { time_warning_minutes: 1 }, { count: 2 });
  for (const [turn, way] of ["as it is", "mended"].entries()) {
    await begin(phone, examination.entries[turn].code);
    if (way === "mended") await mendBars(phone, true);
    await next(phone);
    phone.keyboard.reset();
    await phone.tap(TEXT);
    await sleep(1200);
    await phone.shrink?.(357);
    await phone.type("be");
    const look = async (name) => {
      phone.note(way, name, await times(phone), (await notices(phone)).replace(/\n/g, " / "), await phone.sight({ field: TEXT, notice: NOTICE, ...AROUND }));
      await phone.shot(`${turn + 1}-${name}`);
    };
    await look("1-typing");
    for (let tries = 0; tries < 200; tries += 1) {
      if (!/^(nothing)?$/.test(await notices(phone))) break;
      await sleep(500);
    }
    await phone.type("si");
    await sleep(700);
    await look("2-warned");
    await phone.hideKeyboard();
    await phone.shrink?.();
  }
}

/** What the player has to say while the keyboard is up: little time left, no connection, and the end of the time. */
export async function warned(phone) {
  const NOTICE = "provatia-notices >> [data-notice], provatia-notices >> p, provatia-notices >> [role=status]";
  const examination = await publish(usual({ minutes: 2.5 }), { time_warning_minutes: 1 });
  await begin(phone, examination.entries[0].code);
  await next(phone);
  await next(phone);
  phone.keyboard.reset();
  await phone.tap(ESSAY);
  await sleep(1200);
  await phone.type("planet mars tampak merah karena debunya ");
  // Three lines more, as an essay has, so that the field has moved up.
  await phone.type("mengandung besi yang berkarat dan debu itu terbang ke mana mana ");
  const look = async (name) => {
    phone.note(name, await times(phone), (await notices(phone)).replace(/\n/g, " / "), await phone.sight({ notice: NOTICE, ...AROUND }));
    await phone.shot(name);
  };
  await look("1-typing");
  for (let turn = 0; turn < 300; turn += 1) {
    const said = await notices(phone);
    if (said !== "nothing" && said !== "") break;
    await sleep(500);
  }
  await phone.type("a");
  await sleep(700);
  await look("2-warned");
  await line({ mode: "cut" });
  try {
    await phone.type(" dan angin");
    await sleep(9000);
    await look("3-without-a-connection");
  } finally {
    await line({ mode: "pass" });
  }
  await sleep(4000);
  await phone.type(" yang kuat");
  phone.note("back", await saves(phone), await times(phone));
  for (let turn = 0; turn < 200 && (await itemKey(phone).catch(() => null)); turn += 1) {
    await phone.type("k").catch(() => {});
    await sleep(500);
  }
  await sleep(1200);
  await phone.shot("4-the-time-is-up");
  phone.note("the time is up", (await phone.words(600)).replace(/\n/g, " / "), "keyboard", await phone.keyboardShown(), await phone.view());
  await sleep(3000);
  phone.note("held", JSON.stringify(heldAt(2)));
}

/** Has the window shrink as the keyboard comes, and, where `isWhole`, both bars stay in a window that is low because of it: a phone on its side is wider than 30 rem, and an upright one is not. */
const mendBars = (phone, isWhole) =>
  phone.js((isWhole) => {
    document.querySelector("meta[name=viewport]").content = "width=device-width, initial-scale=1, interactive-widget=resizes-content";
    if (!isWhole) return;
    const sheet = new CSSStyleSheet();
    sheet.replaceSync("@media (height < 30rem) and (width < 30rem) { .top:not([data-scrolls]), .bottom:not([data-scrolls]) { position: sticky; } }");
    const root = P.find("provatia-player")[0].shadowRoot;
    root.adoptedStyleSheets = [...root.adoptedStyleSheets, sheet];
  }, isWhole);

/** Our own page with a window that shrinks as the keyboard comes: as it is written, and with bars that stay in it. */
export async function barsMended(phone) {
  const examination = await publish(usual(), {}, { count: 2 });
  for (const [turn, way] of ["the window alone", "the window and the bars"].entries()) {
    await begin(phone, examination.entries[turn].code);
    await mendBars(phone, turn === 1);
    await sleep(500);
    await next(phone);
    for (const [name, field] of [["short", TEXT], ["essay", ESSAY]]) {
      await phone.wait(field);
      phone.keyboard.reset();
      await phone.tap(field);
      await sleep(1800);
      await phone.shrink?.(name === "short" ? 357 : 421);
      phone.note(way, name, "the keyboard is up", await phone.sight({ field, ...AROUND }));
      await phone.shot(`${turn + 1}-${name}-1-up`);
      if (name === "essay" && phone.kind !== "browser") {
        for (let line = 0; line < 4; line += 1) await phone.type("itu sebabnya warna merah terlihat dari bumi dan sangat jelas ");
        await sleep(800);
        phone.note(way, name, "after a long text", await phone.sight({ field, ...AROUND }));
        await phone.shot(`${turn + 1}-${name}-2-long`);
      }
      await phone.hideKeyboard();
      await phone.shrink?.();
      await sleep(500);
      if (name === "short") await next(phone);
    }
  }
}

/** Two bars that stick to the edges of a plain page, with the keyboard up. */
export async function plainBars(phone) {
  for (const name of ["bars", "bars-resizes"]) {
    await phone.open(PLAIN.replace("fields", name));
    await sleep(800);
    phone.keyboard.reset();
    await phone.tap("#field");
    await sleep(1800);
    phone.note(name, await phone.view(), await phone.sight({ time: "#top", field: "#field", notice: "#foot" }));
    await phone.shot(`${name}-1`);
    await phone.type("satu dua tiga empat lima enam tujuh delapan sembilan sepuluh satu dua tiga empat lima enam tujuh delapan sembilan sepuluh satu dua tiga empat lima enam tujuh delapan sembilan sepuluh satu dua tiga empat lima enam tujuh ");
    await sleep(800);
    phone.note(name, "after a long text", await phone.view(), await phone.sight({ time: "#top", field: "#field", notice: "#foot" }));
    await phone.shot(`${name}-2`);
    await phone.hideKeyboard();
  }
}

/** What was copied elsewhere, offered over the keys by the keyboard itself: into a plain field, and into a box that takes no text from outside. */
export async function pastedByTheKeyboard(phone) {
  if (phone.kind !== "android") return phone.note("Android's keyboard alone offers it over its keys");
  const copy = async () => {
    await phone.open(PLAIN);
    await phone.tap("#entry");
    phone.note("copied in another page", await phone.js((text) => navigator.clipboard.writeText(text).then(() => "yes", String), "Surat dari luar"));
    await phone.hideKeyboard();
  };
  const offered = async (name, selector) => {
    await watch(phone);
    phone.keyboard.reset();
    await phone.tap(selector);
    await sleep(2200);
    await phone.shot(`${name}-1-offered`);
    phone.note(name, "over the keys", (await phone.native(/surat|papan klip|clipboard|tempel/i)).map(({ name, x, y }) => `${name} at ${x},${y}`));
    const chip = (await phone.native(/^surat/i)).at(0);
    if (chip) await phone.tapNative(/^surat/i);
    // Its place, where the keyboard tells no name for it.
    else phone.shell(`input tap ${Math.round(phone.width * 0.5)} ${Math.round(phone.height * 0.6535)}`);
    await sleep(1200);
    await phone.shot(`${name}-2-pressed`);
    phone.note(name, "holds", JSON.stringify(await value(phone, selector)), await events(phone, 12));
  };
  await copy();
  await offered("plain", "#essay");
  const examination = await publish(pack({ parts: [{ items: { A: item.essay("Tulislah surat balasan untuk teman Anda.", { attributes: 'data-clipboard="interaction"' }) } }] }));
  await copy();
  await begin(phone, examination.entries[0].code);
  await offered("box", ESSAY);
  phone.note(await waitSaved(phone), JSON.stringify(heldAt(0)));
}
