// Sound and microphone: what starts by itself, what waits for a touch, what a
// recording made on the phone is, and what a call or another app does to both.
import { writeFileSync } from "node:fs";

import { begin, ENTRY, heldAt, itemKey, next, NEXT, notices, scan, times, waitSaved } from "../steps.mjs";
import { asStaff, installation, item, line, onEntry, pack, publish, saveFiles, sleep, spokenFiles, tone } from "../staff.mjs";

const media = (attributes) => `<qti-media-interaction response-identifier="PLAYS" ${attributes}><audio src="../media/tone.wav" controls="controls"/></qti-media-interaction>`;
const listening = (prompt, attributes, limits) => {
  const each = item.choice(prompt, ["Satu", "Dua", "Tiga", "Empat"], 1, { before: media(attributes), files: ["media/tone.wav"] });
  each.xml = each.xml.replace("<qti-outcome-declaration", `<qti-response-declaration identifier="PLAYS" cardinality="single" base-type="integer"/><qti-outcome-declaration`);
  each.limits = limits;
  return each;
};

/** What every sound of the page does now. */
const sounds = (phone) => phone.js(() => P.find("provatia-item").concat([document]).flatMap((r) => P.every(r.shadowRoot ?? r)).filter((e, i, all) => /^(AUDIO|VIDEO)$/.test(e.tagName) && all.indexOf(e) === i).map((e) => ({ paused: e.paused, at: Math.round(e.currentTime * 10) / 10, ended: e.ended, error: e.error?.code ?? null, ready: e.readyState, volume: e.volume })));
const said = (phone) => phone.js(() => P.find("provatia-media-interaction").map((e) => P.text(e).replace(/\n/g, " / ")).join(" ; "));

/** A part of a listening test as TOEIC and EPS-TOPIK have it: each question starts its recording and moves on by itself. */
export async function listeningByItself(phone) {
  const limits = `<qti-time-limits max-time="13"/>`;
  const examination = await publish(pack({
    parts: [{ navigation: "linear", items: Object.fromEntries(["A", "B", "C", "D"].map((key) => [key, listening(`Dengarkan, lalu pilih satu jawaban (${key}).`, 'autostart="true" max-plays="1"', limits)])) }],
    files: { "media/tone.wav": tone(4) },
  }));
  await begin(phone, examination.entries[0].code);
  const begun = Date.now();
  let shown = "";
  let shots = 0;
  while (Date.now() - begun < 60_000) {
    const key = await itemKey(phone).catch(() => null);
    const now = JSON.stringify([key, (await sounds(phone).catch(() => [])).map(({ paused, ended, error }) => (error ? `error ${error}` : ended ? "ended" : paused ? "still" : "plays")), await said(phone).catch(() => "")]);
    if (now !== shown) {
      phone.note(now);
      if (key && !shown.includes(`"${key}"`)) {
        await sleep(900);
        await phone.shot(`${(shots += 1)}-${key}`);
        phone.note(key, await sounds(phone));
      }
      shown = now;
    }
    if (key === null) break;
    await sleep(300);
  }
}

/** The same recording where the candidate goes on by Next, and after the page is loaded again. */
export async function listeningByNext(phone) {
  const examination = await publish(pack({
    parts: [{ items: Object.fromEntries(["A", "B", "C"].map((key) => [key, listening(`Dengarkan (${key}).`, 'autostart="true" max-plays="2"')])) }],
    files: { "media/tone.wav": tone(6) },
  }));
  await begin(phone, examination.entries[0].code);
  await sleep(1500);
  phone.note("after Start", await sounds(phone), await said(phone));
  await next(phone);
  await sleep(1200);
  phone.note("after Next", await sounds(phone), await said(phone));
  await phone.shot("1-after-next");
  await phone.reload();
  await phone.wait("provatia-media-interaction", 40);
  await sleep(1500);
  phone.note("after the page was loaded again", await itemKey(phone), await sounds(phone), await said(phone));
  await phone.shot("2-loaded-again");
  await phone.tap("provatia-media-interaction >> button[data-play]").catch((error) => phone.note(String(error).slice(0, 300)));
  await sleep(1500);
  phone.note("after a touch of Play", await sounds(phone), await said(phone));
}

/** The same by Next on a line on which each answer takes three seconds. */
export async function listeningByNextSlowly(phone) {
  const examination = await publish(pack({
    parts: [{ items: Object.fromEntries(["A", "B", "C"].map((key) => [key, listening(`Dengarkan (${key}).`, 'autostart="true" max-plays="2"')])) }],
    files: { "media/tone.wav": tone(6) },
  }));
  await begin(phone, examination.entries[0].code);
  await sleep(1500);
  await line({ mode: "pass", delay: 1500 });
  try {
    for (const key of ["B", "C"]) {
      await next(phone);
      const come = Date.now();
      let states = await sounds(phone);
      while (Date.now() - come < 12_000 && (states.length === 0 || states[0].ready < 3)) {
        await sleep(400);
        states = await sounds(phone);
      }
      await sleep(1000);
      phone.note(`${key}: loaded ${((Date.now() - come) / 1000 - 1).toFixed(1)} s after the question came`, await sounds(phone), await said(phone));
      await phone.shot(key);
      await sleep(3000);
    }
  } finally {
    await line({ mode: "pass" });
  }
}

/**
 * What the phone itself offers over a recording of the page, in Android's shade
 * and on the locked glass of an iPhone: takes it back to its start there, where
 * there is a bar to pull. `share` says how much of it has been heard.
 */
async function takeBack(phone, name, share) {
  const told = (found) => found.map(({ type, name: words, label, value, id }) => [type, words || label, value, id?.split("/").at(-1)].filter(Boolean).join(":")).slice(0, 40).join(" ; ");
  const pull = async (left, right, middle) => {
    const from = Math.round(left + (right - left) * share());
    phone.note(name, `pulls the bar from ${from} to ${Math.round(left)} at ${Math.round(middle)}`);
    await phone.swipe([from / phone.width, middle / phone.height], [(left + 2) / phone.width, middle / phone.height], 700);
    await sleep(1500);
  };
  if (phone.kind === "android") {
    phone.shell("cmd statusbar expand-notifications");
    await sleep(2500);
    await phone.shot(`${name}-shade`);
    const shown = await phone.native(/./);
    phone.note(name, "the shade", told(shown));
    const bar = shown.find(({ type }) => type === "SeekBar");
    if (bar) {
      // The place of the knob: the bar keeps a margin for it on either side.
      const margin = (bar.bottom - bar.top) / 2;
      await pull(bar.left + margin, bar.right - margin, (bar.top + bar.bottom) / 2);
      await phone.shot(`${name}-shade-pulled`);
    }
    phone.shell("cmd statusbar collapse");
    await sleep(1200);
    return Boolean(bar);
  }
  await phone.lock();
  try {
    await sleep(1500);
    await phone.mobile("pressButton", { name: "home" }).catch((error) => phone.note(String(error).slice(0, 200)));
    await sleep(2500);
    await phone.shot(`${name}-locked`);
    const shown = await phone.native(/./, /Slider|Button|StaticText|ProgressIndicator/).catch((error) => (phone.note(String(error).slice(0, 200)), []));
    phone.note(name, "the locked glass", told(shown));
    const bar = shown.find(({ type }) => type === "Slider");
    if (bar) {
      await pull(bar.x, bar.x + bar.width, bar.y + bar.height / 2);
      await phone.shot(`${name}-locked-pulled`);
    }
    return Boolean(bar);
  } finally {
    await phone.unlock();
  }
}

/** A recording that is heard once and has no control that pauses it, taken back by the phone's own controls; then on a plain page, kept from it in three ways. */
export async function takenBackOutside(phone) {
  const seconds = 90;
  const examination = await publish(pack({
    parts: [{ items: { A: listening("Dengarkan.", 'autostart="true" max-plays="1" data-qti-media-player-controls="none"'), B: item.choice("Lanjut?", ["Ya", "Tidak"]) } }],
    files: { "media/tone.wav": tone(seconds) },
  }));
  await begin(phone, examination.entries[0].code);
  await sleep(1500);
  if ((await sounds(phone))[0]?.paused) await phone.tap("provatia-media-interaction >> button[data-play]");
  await sleep(18_000);
  const from = (at) => {
    const read = Date.now();
    return () => Math.min(1, (at + (Date.now() - read) / 1000) / seconds);
  };
  if (phone.kind === "browser") {
    // As the browser itself does it for its own controls and the system's.
    for (const turn of [1, 2]) {
      const before = await sounds(phone);
      phone.note(turn, await phone.js(() => P.find("provatia-item").flatMap((r) => P.every(r.shadowRoot)).filter((e) => e.tagName === "AUDIO").map((e) => {
        const reach = [...Array(e.seekable.length).keys()].map((at) => [e.seekable.start(at), e.seekable.end(at)]);
        e.currentTime = 0;
        return { reach, seeking: e.seeking, at: e.currentTime };
      })));
      await sleep(3000);
      phone.note(turn, before, "taken back, and 3 s later", await sounds(phone), await said(phone));
    }
    return;
  }
  for (const turn of ["1-ours", "2-ours-again"]) {
    const [now] = await sounds(phone);
    phone.note(turn, "before", now, await said(phone));
    const isThere = await takeBack(phone, turn, from(now?.at ?? 0));
    phone.note(turn, isThere ? "taken back" : "no bar to pull", await sounds(phone), await said(phone), await waitSaved(phone, 10));
    if (!isThere) break;
    await sleep(14_000);
  }
  for (const kept of ["none", "handlers", "back"]) {
    await phone.open(`${installation.platform}plain/session.html?${kept}`);
    await sleep(1000);
    await phone.tap("#start");
    await sleep(18_000);
    const heard = () => phone.js(() => [Math.round(document.querySelector("audio").currentTime * 10) / 10, document.querySelector("audio").paused, window.__asked]);
    const [at] = await heard();
    const isThere = await takeBack(phone, `plain-${kept}`, from(at));
    phone.note("a plain page", kept, isThere ? "pulled" : "no bar to pull", await heard());
  }
}

/** A video that is played once, as the player shows it and then with `playsinline`, and one of a question's text: where does each play, and what does the phone offer over it? */
export async function filmed(phone) {
  const film = (attributes) => `<video src="../media/film.mp4" width="320" height="180" ${attributes}/>`;
  const once = (prompt) => {
    const each = item.choice(prompt, ["Satu", "Dua"], 1, { before: `<qti-media-interaction response-identifier="PLAYS" autostart="false" max-plays="1">${film("")}</qti-media-interaction>`, files: ["media/film.mp4"] });
    each.xml = each.xml.replace("<qti-outcome-declaration", `<qti-response-declaration identifier="PLAYS" cardinality="single" base-type="integer"/><qti-outcome-declaration`);
    return each;
  };
  const examination = await publish(pack({
    parts: [{ items: { A: once("Tonton, lalu jawab."), B: once("Tonton, lalu jawab lagi."), C: item.choice("Tonton.", ["Satu", "Dua"], 1, { before: `<div>${film('controls="controls"')}</div>`, files: ["media/film.mp4"] }) } }],
    files: { "media/film.mp4": new URL("../files/film.mp4", import.meta.url).pathname },
  }));
  const offered = async () => (await phone.native(/./, /Slider|Button|SeekBar/).catch((error) => [{ name: String(error).slice(0, 100) }])).map(({ type, name, label, value, x, y }) => [type, label || name, value, x === undefined ? "" : `${Math.round(x)},${Math.round(y)}`].filter(Boolean).join(":")).slice(0, 30);
  const full = () => phone.js(() => P.find("video").map((e) => ({ full: e.webkitDisplayingFullscreen ?? null, inline: e.hasAttribute("playsinline"), wide: Math.round(e.getBoundingClientRect().width) })));
  await begin(phone, examination.entries[0].code);
  for (const name of ["1-as-shown", "2-playsinline"]) {
    await phone.wait("provatia-media-interaction >> button[data-play]", 30);
    await sleep(1500);
    if (name === "2-playsinline") await phone.js(() => P.find("video").forEach((e) => e.setAttribute("playsinline", "")));
    await phone.tap("provatia-media-interaction >> button[data-play]");
    await sleep(5000);
    await phone.shot(`${name}-plays`);
    phone.note(name, await sounds(phone), await full(), await said(phone));
    if (phone.kind !== "browser") {
      if (phone.kind === "iphone") await phone.tapGlass(phone.width / 2, phone.height * 0.4);
      await sleep(600);
      await phone.shot(`${name}-touched`);
      phone.note(name, "the phone offers", await offered());
    }
    if (phone.kind === "iphone") {
      const [close] = await phone.native(/^(Tutup|Selesai|Close|Done|Keluar)/i, /Button/).catch(() => []);
      if (close) {
        await phone.tapGlass(close.x + close.width / 2, close.y + close.height / 2);
        await sleep(2000);
        await phone.shot(`${name}-closed`);
        phone.note(name, "closed", await sounds(phone), await full(), await said(phone));
      }
    } else if (phone.kind === "android") {
      const shown = await phone.box("video");
      if (shown) {
        await phone.drag([shown.cx, shown.cy], [shown.cx, shown.cy], { milliseconds: 1200 }).catch((error) => phone.note(String(error).slice(0, 200)));
        await sleep(1200);
        await phone.shot(`${name}-held`);
        phone.note(name, "held, the phone offers", (await phone.native(/./)).filter(({ package: owner }) => /chrome/.test(owner)).map(({ name: words }) => words).slice(0, 30));
        await phone.dismiss();
      }
    }
    await next(phone);
  }
  await phone.wait("video", 30);
  await sleep(1500);
  await phone.shot("3-of-the-text");
  const ofText = await phone.box("video");
  phone.note("the video of the text", ofText && [Math.round(ofText.width), Math.round(ofText.height)], await full());
  if (ofText) await phone.tapAt(ofText.cx, ofText.cy);
  await sleep(4000);
  await phone.shot("3-of-the-text-plays");
  phone.note(await sounds(phone), await full());
}

/**
 * Android's Back, a swipe from the edge of the glass, in an examination that a
 * scanned slip opened, a link of a page, and a link inside another app, where
 * an invigilator admits: what is left of the page, of the entry, and of a
 * recording that is heard once?
 */
export async function leftByBack(phone) {
  if (phone.kind === "iphone") return phone.note("the scenario edgeBack has what an iPhone does");
  const inFront = () => phone.shell?.("dumpsys activity activities | grep -m1 ResumedActivity").trim().replace(/.* u0 /, "") ?? "a browser";
  const tabs = async () => ((await phone.targets?.().catch(() => [])) ?? []).filter(({ url }) => url.includes("/candidate/")).length;
  const words = async (count) => (await phone.words(count).catch(String)).replace(/\n/g, " / ");
  for (const way of ["slip", "guarded", "link", "inside"]) {
    const examination = await publish(pack({
      parts: [{ items: { A: listening("Dengarkan.", 'autostart="true" max-plays="1"'), B: item.choice("Lanjut?", ["Ya", "Tidak"]) } }],
      files: { "media/tone.wav": tone(60) },
    }), ["slip", "inside"].includes(way) ? { admitted_by: "invigilator" } : {});
    const [{ code }] = examination.entries;
    const address = `${ENTRY}#${code}`;
    const observed = async () => {
      const { state, standing, attempt } = await asStaff("GET", `/v1/examinations/${examination.id}/entries/${examination.entries[0].entry}/observation`);
      return { state, standing, attempt: attempt?.state };
    };
    const list = `${installation.platform}plain/link.html?${encodeURIComponent(address)}`;
    const enter = async () => {
      if (way === "slip" || way === "guarded") return phone.open(address);
      if (way === "inside") return (phone.openInside ?? phone.open).call(phone, address);
      if (!(await phone.js(() => location.href).catch(() => "")).includes("link.html")) await phone.open(list);
      await phone.tap("#link");
      await sleep(2500);
      return phone.attach();
    };
    const before = await tabs();
    await enter();
    await sleep(1500);
    phone.note(way, "entered:", await words(160));
    if (["slip", "inside"].includes(way)) await onEntry(examination, "admission");
    await phone.wait("button[data-variant=primary]|Mulai", 40);
    await phone.tap("button[data-variant=primary]");
    await phone.wait("provatia-media-interaction", 60);
    await sleep(5000);
    phone.note(way, "started:", await sounds(phone), await said(phone), await observed(), `tabs with the examination: ${(await tabs()) - before}`);
    await phone.shot(`${way}-0-plays`);
    if (way === "guarded") {
      // An entry of the page's own in the tab's history, put back each time that Back takes it.
      await phone.js(() => {
        window.__backs = 0;
        history.pushState({ stays: true }, "");
        addEventListener("popstate", () => {
          window.__backs += 1;
          history.pushState({ stays: true }, "");
        });
      });
      for (const time of ["first", "second", "third"]) {
        await phone.swipe([0.002, 0.5], [0.6, 0.5], 200);
        await sleep(2500);
        phone.note(way, `after the ${time} swipe`, inFront(), `tabs with the examination: ${(await tabs()) - before}`, await phone.js(() => window.__backs).catch((error) => String(error).slice(0, 60)), await sounds(phone).catch(() => "no page"));
      }
      await phone.shot(`${way}-0b-three-times`);
      // A touch between two swipes, as a candidate who answers.
      await phone.back().catch(() => {});
      await phone.tap("provatia-choice-interaction >> label, provatia-choice-interaction >> [role=radio]").catch((error) => phone.note(String(error).slice(0, 120)));
      await sleep(600);
    }
    await phone.swipe([0.002, 0.5], [0.6, 0.5], 200);
    const left = Date.now();
    await sleep(2500);
    await phone.shot(`${way}-1-left`);
    phone.note(way, "after the swipe", inFront(), `tabs with the examination: ${(await tabs()) - before}`);
    await phone.back().catch((error) => phone.note(String(error).slice(0, 120)));
    await phone.shot(`${way}-2-chrome-again`);
    const shown = await phone.js(() => location.href).catch((error) => String(error).slice(0, 80));
    phone.note(way, "Chrome opened again shows", shown.replace(/#.*/, ""), await words(200));
    if (!(await itemKey(phone).catch(() => null))) {
      await enter().catch((error) => phone.note(String(error).slice(0, 200)));
      await sleep(3000);
      phone.note(way, "opened again:", await words(300), await observed());
      await phone.shot(`${way}-3-again`);
      if ((await observed()).state === "waiting") {
        await onEntry(examination, "admission");
        await sleep(4000);
      }
      const start = await phone.wait("button[data-variant=primary]|Mulai", 4, { optional: true });
      if (start) await phone.tap("button[data-variant=primary]");
      await phone.wait("provatia-media-interaction", 30, { optional: true });
      await sleep(1500);
    }
    phone.note(way, `${Math.round((Date.now() - left) / 1000)} s after the swipe`, await itemKey(phone).catch(String), await sounds(phone), await said(phone));
    await phone.shot(`${way}-4-then`);
  }
}

/** Swipes that scroll the page and begin on the control of the volume: what becomes of the volume, here and at the next recording? */
export async function scrollOverVolume(phone) {
  const long = Array.from({ length: 14 }, (_, index) => `Pilihan jawaban nomor ${index + 1} dengan beberapa kata`);
  const asked = (prompt) => {
    const each = listening(prompt, 'autostart="true" max-plays="1"');
    const { xml } = item.choice(prompt, long, 1);
    each.xml = each.xml.replace(/<qti-simple-choice[\s\S]*<\/qti-simple-choice>/, /<qti-simple-choice[\s\S]*<\/qti-simple-choice>/.exec(xml)[0]);
    return each;
  };
  const examination = await publish(pack({ parts: [{ items: { A: asked("Dengarkan (A)."), B: asked("Dengarkan (B).") } }], files: { "media/tone.wav": tone(40) } }));
  await begin(phone, examination.entries[0].code);
  await sleep(1500);
  phone.note("before", await sounds(phone), await said(phone));
  const range = "provatia-volume-control >> input";
  if ((await phone.box(range)) === null) return phone.note("no control of the volume");
  for (const part of [0.7, 0.35, 0.08]) {
    await phone.js((range) => P.find(range)[0].scrollIntoView({ block: "center", behavior: "instant" }), range);
    await sleep(400);
    const box = await phone.box(range);
    const before = await phone.view();
    await phone.drag([box.left + box.width * part, box.cy], [box.left + box.width * part + 4, Math.max(box.cy - 170, 90)], { milliseconds: 260 });
    await sleep(900);
    phone.note(`a swipe up that begins at ${part} of the volume`, `scrolled ${Math.round((await phone.view()).scrollY - before.scrollY)}`, await sounds(phone), await said(phone));
    await phone.shot(`1-at-${part}`);
  }
  await next(phone);
  await sleep(2500);
  phone.note("the next recording", await sounds(phone), await said(phone));
  await phone.shot("2-next");
}

/** A thumb that scrolls back to the top and pulls on: does the page load again, and what is left of a recording that is heard once? */
export async function pulledDown(phone) {
  const pull = async () => {
    await phone.js(() => scrollTo(0, 0));
    await sleep(400);
    const loaded = await phone.js(() => performance.timeOrigin);
    await phone.swipe([0.5, 0.35], [0.5, 0.9], 800);
    await sleep(4000);
    return (await phone.js(() => performance.timeOrigin)) !== loaded;
  };
  const examination = await publish(pack({
    parts: [{ items: { A: listening("Dengarkan.", 'autostart="true" max-plays="1"'), B: item.spoken("Perkenalkan diri Anda.", 3, 40), C: item.choice("Lanjut?", ["Ya", "Tidak"]) } }],
    files: { "media/tone.wav": tone(40), ...spokenFiles },
  }));
  await begin(phone, examination.entries[0].code);
  await sleep(4000);
  phone.note("before the pull", await sounds(phone), await said(phone));
  const isLoadedAgain = await pull();
  phone.note("our page loaded again", isLoadedAgain);
  if (!isLoadedAgain) {
    await phone.reload();
    phone.note("so it is loaded again by the browser's own way");
  }
  await phone.wait("provatia-media-interaction", 40);
  await sleep(1500);
  phone.note("after it", await sounds(phone), await said(phone));
  await phone.shot("1-pulled");
  for (const rule of ["contain", "none"]) {
    await phone.js((rule) => { document.documentElement.style.overscrollBehaviorY = rule; }, rule);
    phone.note(`our page with overscroll-behavior-y: ${rule} loaded again`, await pull());
    await phone.wait("provatia-media-interaction", 40);
  }
  for (const rule of ["auto", "contain", "none"]) {
    for (const length of ["short", "long"]) {
      await phone.open(`${installation.platform}plain/pull.html?${rule}-${length}`);
      await sleep(1500);
      phone.note(`a plain page, ${rule}, ${length}, loaded again`, await pull());
    }
  }
}

/** Has the page write down twice a second what `read` gives, with the time and whether it is shown, since nothing may ask it meanwhile. */
const keepNotes = (phone, read) =>
  phone.js((source) => {
    const read = new Function("P", `return (${source})()`);
    window.__kept = [];
    const keep = () => window.__kept.push([Date.now(), document.visibilityState, read(P)]);
    document.addEventListener("visibilitychange", keep);
    setInterval(keep, 500);
  }, String(read));
/** Those notes, one where something changed: seconds since `begun`, shown or hidden, and what was read. */
const readNotes = async (phone, begun) => {
  const kept = await phone.js(() => window.__kept.splice(0));
  return kept.filter(([, shown, what], index) => index === 0 || index === kept.length - 1 || shown !== kept[index - 1][1] || what.split("|")[0] !== kept[index - 1][2].split("|")[0]).map(([at, shown, what]) => `${((at - begun) / 1000).toFixed(1)} s ${shown} ${what}`);
};
/** Leaves the phone alone for `seconds`, and tells when its screen went dark. */
async function leaveAlone(phone, name, seconds) {
  phone.detach();
  const begun = Date.now();
  let dark;
  while (Date.now() - begun < seconds * 1000) {
    const state = phone.awake();
    if (state !== "Awake" && dark === undefined) dark = `${state} after ${Math.round((Date.now() - begun) / 1000)} s`;
    await sleep(1000);
  }
  phone.note(name, "the screen", dark ?? "stayed on", `for ${seconds} s without a touch`);
  await phone.unlock();
  return begun;
}

/** A phone left lying, as whoever listens or reads leaves it: its screen goes dark after 15 s, and what becomes of the recording, of the question, and of the time? */
export async function dimmed(phone) {
  if (!phone.dimAfter) return phone.note("nothing to set from here");
  const examination = await publish(pack({
    limits: `<qti-time-limits max-time="900"/>`,
    parts: [{ items: { A: listening("Dengarkan.", 'autostart="true" max-plays="1"'), B: item.choice("Lanjut?", ["Ya", "Tidak"]) } }],
    files: { "media/tone.wav": tone(50) },
  }));
  phone.dimAfter(15);
  try {
    await begin(phone, examination.entries[0].code);
    await phone.tapAt(phone.width / 2 / (await phone.view()).dpr, 400);
    await keepNotes(phone, () => P.find("provatia-item").flatMap((r) => P.every(r.shadowRoot)).filter((e) => e.tagName === "AUDIO").map((e) => `${e.paused ? "still" : "plays"}|${e.currentTime.toFixed(1)}`).join());
    const begun = await leaveAlone(phone, "listening", 40);
    phone.note("listening", await readNotes(phone, begun), await sounds(phone), await said(phone), await times(phone));
    await phone.shot("1-listening-unlocked");
    await next(phone);
    await leaveAlone(phone, "a question", 30);
    phone.note("a question", await itemKey(phone), await times(phone));
  } finally {
    phone.dimAfter(1800);
  }
}

/** The same of a candidate who speaks for longer than the screen stays on. */
export async function dimmedWhileSpeaking(phone) {
  if (!phone.dimAfter) return phone.note("nothing to set from here");
  const examination = await publish(pack({
    parts: [{ items: { A: item.spoken("Perkenalkan diri Anda.", 5, 40), B: item.choice("Selesai?", ["Ya", "Tidak"]) } }],
    files: spokenFiles,
  }));
  await begin(phone, examination.entries[0].code);
  await phone.wait("provatia-recording-interaction", 30);
  await sleep(1500);
  if ((await phase(phone)).startsWith("asking")) await phone.permission("grant").catch((error) => phone.note(String(error).slice(0, 200)));
  await watchMicrophone(phone);
  phone.dimAfter(15);
  try {
    await phone.tapAt(phone.width / 2 / (await phone.view()).dpr, 200);
    const begun = await leaveAlone(phone, "speaking", 55);
    phone.note("unlocked", await phase(phone), await waitSaved(phone, 20), JSON.stringify(heldAt(0)), (await microphone(phone)).slice(0, 60), `begun ${begun}`);
    await phone.shot("unlocked");
  } finally {
    phone.dimAfter(1800);
  }
  saveFiles(phone);
}

/** A recording that plays as the phone goes to another app, is locked, and comes back. */
export async function listeningAway(phone) {
  const examination = await publish(pack({
    parts: [{ items: { A: listening("Dengarkan.", 'autostart="true" max-plays="1"'), B: item.choice("Lanjut?", ["Ya", "Tidak"]) } }],
    files: { "media/tone.wav": tone(30) },
  }));
  await begin(phone, examination.entries[0].code);
  await sleep(1500);
  const before = await sounds(phone);
  if (before[0]?.paused) await phone.tap("provatia-media-interaction >> button[data-play]");
  await sleep(1500);
  phone.note("playing", await sounds(phone));
  await phone.home();
  await sleep(6000);
  await phone.back();
  await sleep(800);
  phone.note("back from another app after 6 s", await sounds(phone), await said(phone));
  await phone.shot("1-back");
  await sleep(2000);
  phone.note("2 s later", await sounds(phone));
  const [now] = await sounds(phone);
  if (now?.paused && !now.ended) {
    await phone.tap("provatia-media-interaction >> button[data-play]").catch((error) => phone.note(String(error).slice(0, 300)));
    await sleep(1200);
    phone.note("after a touch of Play", await sounds(phone), await said(phone));
  }
  await phone.lock();
  await sleep(6000);
  await phone.unlock();
  phone.note("after 6 s locked", await sounds(phone), await said(phone));
  await phone.shot("2-unlocked");
}

/** A recording that starts by itself and plays once, in a question answered by speaking, while the phone still asks for the microphone. */
export async function askedWhilePlaying(phone) {
  const each = item.spoken("Dengarkan, lalu ulangi.", 3, 6);
  each.xml = each.xml.replace("<qti-item-body>", `<qti-item-body>${media('autostart="true" max-plays="1"')}`).replace("<qti-outcome-declaration", `<qti-response-declaration identifier="PLAYS" cardinality="single" base-type="integer"/><qti-outcome-declaration`);
  each.files = [...(each.files ?? []), "media/tone.wav"];
  const examination = await publish(pack({ parts: [{ items: { A: each, B: item.choice("Selesai?", ["Ya", "Tidak"]) } }], files: { ...spokenFiles, "media/tone.wav": tone(8) } }));
  await phone.forgetPermission?.();
  await begin(phone, examination.entries[0].code);
  for (let turn = 0; turn < 5; turn += 1) {
    phone.note(await sounds(phone), await said(phone), await phase(phone));
    if (turn === 1) {
      await phone.shot("1-asked");
      phone.note("the phone asks", await phone.permission("read"));
    }
    await sleep(1500);
  }
  await phone.permission("grant").catch((error) => phone.note(String(error).slice(0, 300)));
  await sleep(1000);
  phone.note("once it is granted", await sounds(phone), await said(phone), await phase(phone));
  await phone.shot("2-granted");
}

/** A call that comes while a recording plays, and while an answer is spoken. */
/** Has the page note what becomes of the microphone that it records from next. */
const watchMicrophone = (phone) => phone.js(() => {
  if (window.__microphone) return;
  window.__microphone = [];
  const now = () => Math.round(performance.now());
  const note = (...words) => window.__microphone.push([now(), ...words].join(" "));
  const Own = window.MediaRecorder;
  window.MediaRecorder = class extends Own {
    constructor(stream, options) {
      super(stream, options);
      const [track] = stream.getAudioTracks();
      note("a recorder of", track.label, track.readyState, track.muted ? "muted" : "not muted");
      for (const kind of ["mute", "unmute", "ended"]) track.addEventListener(kind, () => note("the microphone:", kind));
      for (const kind of ["start", "pause", "resume", "stop", "error"]) this.addEventListener(kind, () => note("the recorder:", kind));
      this.addEventListener("dataavailable", ({ data }) => note(data.size));
    }
  };
});
const microphone = (phone) => phone.js(() => window.__microphone ?? null);

export async function called(phone) {
  if (!phone.call) return phone.note("nobody can call this phone");
  const examination = await publish(pack({
    parts: [{ items: { A: listening("Dengarkan.", 'autostart="true" max-plays="1"'), B: item.spoken("Perkenalkan diri Anda.", 3, 25), C: item.choice("Selesai?", ["Ya", "Tidak"]) } }],
    files: { ...spokenFiles, "media/tone.wav": tone(40) },
  }));
  await begin(phone, examination.entries[0].code);
  await sleep(1500);
  const during = async (name, state) => {
    phone.note("before the call", await state());
    await phone.call("call");
    await sleep(3500);
    phone.note("while it rings", await state());
    await phone.shot(`${name}-1-rings`);
    await phone.call("accept");
    await sleep(3000);
    phone.note("while they talk", await state());
    await phone.shot(`${name}-2-talks`);
    await phone.call("cancel");
    await sleep(3000);
    await phone.back();
    phone.note("once it is over", await state());
    await phone.shot(`${name}-3-over`);
  };
  await during("listening", async () => [await sounds(phone), await said(phone)]);
  await watchMicrophone(phone);
  await next(phone);
  await phone.wait("provatia-recording-interaction", 30);
  await sleep(1500);
  if ((await phase(phone)).startsWith("asking")) await phone.permission("grant").catch((error) => phone.note(String(error).slice(0, 200)));
  for (let turn = 0; turn < 40 && !(await phase(phone)).startsWith("recording"); turn += 1) await sleep(300);
  await during("speaking", () => phase(phone));
  await sleep(18_000);
  phone.note("the microphone", await microphone(phone));
  phone.note("then", await phase(phone), await waitSaved(phone, 20), JSON.stringify(heldAt(1)), (await notices(phone)).replace(/\n/g, " "));
  saveFiles(phone);
}

const phase = (phone) => phone.js(() => P.find("provatia-recording-interaction >> [data-phase]").map((e) => `${e.dataset.phase}: ${P.text(e).replace(/\n/g, " / ")}`).join(" ; ") || P.find("provatia-recording-interaction").map((e) => P.text(e).replace(/\n/g, " / ")).join(";"));

/** A spoken answer: the question for the microphone, the recording, and the file a marker is given. */
export async function spoken(phone) {
  const examination = await publish(pack({
    parts: [{ items: { A: item.spoken("Perkenalkan diri Anda.", 4, 8), B: item.spoken("Ceritakan keluarga Anda.", 4, 8), C: item.choice("Selesai?", ["Ya", "Tidak"]) } }],
    files: spokenFiles,
  }));
  await begin(phone, examination.entries[0].code);
  await phone.wait("provatia-recording-interaction", 30);
  await sleep(2000);
  await phone.shot("1-asked");
  phone.note("the page", await phase(phone), "the phone", await phone.permission("read"));
  await phone.permission("grant").catch((error) => phone.note(String(error).slice(0, 300)));
  let shown = "";
  const begun = Date.now();
  while (Date.now() - begun < 40_000) {
    const now = await phase(phone);
    const kind = now.split(":")[0];
    if (kind !== shown) {
      phone.note(now);
      await phone.shot(`2-${kind.slice(0, 14).replace(/[^a-z]/gi, "")}`);
      shown = kind;
    }
    if (/^(recorded|empty|refused|failed)/.test(kind)) break;
    await sleep(400);
  }
  phone.note("saved", await waitSaved(phone, 30), JSON.stringify(heldAt(0)));
  await phone.js(() => scrollTo(0, document.documentElement.scrollHeight));
  await sleep(500);
  await phone.shot("3-recorded");
  phone.note((await phone.words()).replace(/\n/g, " / "));
  await next(phone);
  await sleep(2500);
  const askedAgain = await phone.permission("read");
  phone.note("the second spoken question", await phase(phone), "asked again", askedAgain);
  await phone.shot("4-second");
  if (phone.kind === "iphone" && askedAgain) await phone.permission("grant");
  await sleep(14_000);
  phone.note("then", await phase(phone));
  await next(phone);
  await sleep(1500);
  phone.note("held", JSON.stringify(heldAt(0)), JSON.stringify(heldAt(1)));
  saveFiles(phone);
}

/** A spoken answer while another app comes in front, and while the phone is locked. */
export async function spokenAway(phone) {
  const examination = await publish(pack({
    parts: [{ items: { A: item.spoken("Perkenalkan diri Anda.", 3, 20), B: item.spoken("Ceritakan keluarga Anda.", 3, 20), C: item.choice("Selesai?", ["Ya", "Tidak"]) } }],
    files: spokenFiles,
  }));
  await begin(phone, examination.entries[0].code);
  await phone.wait("provatia-recording-interaction", 30);
  await sleep(1500);
  if ((await phase(phone)).startsWith("asking")) await phone.permission("grant").catch(() => {});
  for (let turn = 0; turn < 40 && !(await phase(phone)).startsWith("recording"); turn += 1) await sleep(300);
  await sleep(3000);
  phone.note("recording", await phase(phone));
  await phone.home();
  await sleep(6000);
  await phone.back();
  await sleep(700);
  phone.note("back after 6 s", await phase(phone), (await notices(phone)).replace(/\n/g, " "));
  await phone.shot("1-back");
  await sleep(12_000);
  phone.note("then", await phase(phone), await waitSaved(phone, 20), JSON.stringify(heldAt(0)));
  await phone.shot("2-then");
  await phone.tap(NEXT);
  await sleep(2500);
  if (phone.kind === "iphone" && (await phone.permission("read"))) await phone.permission("grant");
  for (let turn = 0; turn < 40 && !(await phase(phone)).startsWith("recording"); turn += 1) await sleep(300);
  await sleep(2500);
  await phone.lock();
  await sleep(6000);
  await phone.unlock();
  await sleep(700);
  phone.note("after 6 s locked", await phase(phone));
  await phone.shot("3-unlocked");
  await sleep(14_000);
  phone.note("then", await phase(phone), await waitSaved(phone, 20), JSON.stringify(heldAt(1)));
  saveFiles(phone);
}

/** The question for the microphone refused, after no other was left open, with each request of the page and what became of it. */
export async function spokenRefused(phone) {
  const examination = await publish(pack({ parts: [{ items: { A: item.spoken("Perkenalkan diri Anda.", 3, 6), B: item.choice("Selesai?", ["Ya", "Tidak"]) } }], files: spokenFiles }));
  await phone.forgetPermission?.();
  if (phone.kind === "iphone") phone.note("left open by a question before", await phone.permission("read"));
  await scan(phone, examination.entries[0].code);
  await phone.wait("button[data-variant=primary]", 40);
  await phone.js(() => {
    window.__requests = [];
    // A spoken question asks through a frame of its own, whose window it
    // reads just before.
    const { get } = Object.getOwnPropertyDescriptor(HTMLIFrameElement.prototype, "contentWindow");
    Object.defineProperty(HTMLIFrameElement.prototype, "contentWindow", {
      configurable: true,
      get() {
        const frame = get.call(this);
        const devices = frame?.navigator?.mediaDevices;
        if (devices && !devices.isWatched) {
          devices.isWatched = true;
          const own = devices.getUserMedia;
          devices.getUserMedia = async (wanted) => {
            const at = Date.now();
            const note = (what) => window.__requests.push(`asked ${new Date(at).toISOString().slice(17, 23)}, ${new Date().toISOString().slice(17, 23)} ${what}`);
            try {
              const stream = await own.call(devices, wanted);
              note(`granted ${stream.getTracks().map((track) => track.label)}`);
              return stream;
            } catch (error) {
              note(error.name);
              throw error;
            }
          };
        }
        return frame;
      },
    });
  });
  const requests = () => phone.js(() => [new Date().toISOString().slice(17, 23), window.__requests]);
  await phone.tap("button[data-variant=primary]");
  await phone.wait("provatia-recording-interaction", 60);
  await sleep(2000);
  phone.note("the phone asks", await phone.permission("read"), await requests());
  await phone.shot("0-asked");
  if (phone.kind === "iphone") {
    // A touch of the glass, since the driver's own way of answering is in doubt.
    const pressed = await phone.tapNative(/^(Batalkan|Jangan|Cancel|Don)/, /Button/).catch((error) => String(error).slice(0, 200));
    phone.note("touched", pressed.label ?? pressed);
  } else {
    await phone.permission("refuse").catch((error) => phone.note(String(error).slice(0, 300)));
  }
  await sleep(1500);
  phone.note(await phase(phone), await requests());
  await phone.shot("1-refused");
  const [again] = await phone.boxes("provatia-recording-interaction >> button");
  if (again) {
    await phone.tapAt(again.cx, again.cy);
    await sleep(2000);
    phone.note("after its button", again.what, await phase(phone), "the phone asks", await phone.permission("read"), await requests());
    await phone.shot("2-again");
  }
  if (phone.kind === "iphone" && (await phone.permission("read"))) await phone.permission("refuse").catch(() => {});
  await asStaff("GET", "/v1/me");
  writeFileSync(`${phone.pictures}/.spoken-refused`, "");
}
