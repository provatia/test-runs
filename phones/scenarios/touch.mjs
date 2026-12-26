// Every interaction of content/sample answered by fingers, and what fingers do
// to a page beside answering.
import { readFileSync } from "node:fs";

import { AROUND, begin, heldAt, itemKey, next, NEXT, PLACE, saves, usual, waitSaved } from "../steps.mjs";
import { held, item, pack, publish, ROOT, saveFiles, sleep, sql, zip } from "../staff.mjs";

const inside = (tag, rest) => `provatia-${tag}-interaction >> ${rest}`;
const middle = (box) => [box.cx, box.cy];

/** A drag from the middle of `from` to that of `to`, both in sight. */
async function dragTo(phone, from, to, options = {}) {
  await phone.js((from) => P.find(from)[0].scrollIntoView({ block: "center", behavior: "instant" }), from);
  await sleep(300);
  const [a, b] = [await phone.box(from), await phone.box(to)];
  const before = await phone.view();
  await phone.drag(middle(a), middle(b), { milliseconds: 900, ...options });
  await sleep(700);
  const after = await phone.view();
  return { from: a.what, to: b.what, toSight: b.sight, moved: Math.round(after.scrollY - before.scrollY) };
}

const WAYS = {
  choice: (phone) => phone.tap(inside("choice", "label, [role=radio], input")).then(({ felt }) => felt.at(-1)),
  order: (phone) => dragTo(phone, inside("order", ".handle"), inside("order", "li + li + li .handle, li:nth-child(3) .handle")),
  associate: async (phone) => {
    const choices = await phone.boxes(inside("associate", "button.provatia-pick"));
    await phone.tapAt(...middle(choices[0]));
    await sleep(400);
    await phone.tapAt(...middle(choices[1]));
    return choices.map(({ what, sight }) => `${what} ${sight}`);
  },
  match: async (phone) => (await phone.tap(inside("match", "button[data-pair]"))).box.what,
  "gap-match": async (phone) => dragTo(phone, inside("gap-match", ".handle"), inside("gap-match", "[data-choice-identifier]:not(button.provatia-pick), [part=passage] button")).catch((error) => String(error)),
  "inline-choice": async (phone) => {
    await phone.tap(inside("inline-choice", "select"));
    await sleep(1500);
    await phone.shot("picker");
    return phone.tapNative(/^two moons/);
  },
  "text-entry": async (phone) => {
    await phone.tap(inside("text-entry", "input"));
    await sleep(900);
    phone.keyboard.reset();
    await phone.type("besi");
    await phone.hideKeyboard();
  },
  "extended-text": async (phone) => {
    await phone.tap(inside("extended-text", "textarea"));
    await sleep(900);
    phone.keyboard.reset();
    await phone.type("dua bulan");
    await phone.hideKeyboard();
  },
  hottext: async (phone) => (await phone.tap(inside("hottext", "button, input, [role=radio]"))).box,
  hotspot: async (phone) => {
    const spots = await phone.boxes(inside("hotspot", "[role=radio], [role=checkbox], button, [data-choice-identifier]"));
    await phone.tapAt(...middle(spots[0]));
    return spots.map(({ what, width, height, sight }) => `${what} ${width}x${height} ${sight}`);
  },
  "select-point": async (phone) => (await phone.tap(inside("select-point", "[tabindex], svg, img"), { dx: 20, dy: 10 })).box,
  "graphic-order": async (phone) => {
    const spots = await phone.boxes(inside("graphic-order", "[role=button], button, [data-choice-identifier]"));
    for (const spot of spots.slice(0, 3)) {
      await phone.tapAt(...middle(spot));
      await sleep(400);
    }
    return spots.map(({ what, width, height, sight }) => `${what} ${width}x${height} ${sight}`);
  },
  "graphic-associate": async (phone) => {
    const spots = await phone.boxes(inside("graphic-associate", "[role=button], button, [data-choice-identifier]"));
    for (const spot of spots.slice(0, 2)) {
      await phone.tapAt(...middle(spot));
      await sleep(400);
    }
    return spots.map(({ what, width, height, sight }) => `${what} ${width}x${height} ${sight}`);
  },
  "graphic-gap-match": async (phone) => {
    const HOTSPOT = inside("graphic-gap-match", ".hotspot");
    if (await phone.box(inside("graphic-gap-match", ".handle"))) return dragTo(phone, inside("graphic-gap-match", ".handle"), HOTSPOT);
    await phone.tap(inside("graphic-gap-match", "button.provatia-pick"));
    await sleep(400);
    return (await phone.tap(HOTSPOT)).box.what;
  },
  "position-object": async (phone) => {
    return dragTo(phone, inside("position-object", ".object"), inside("position-object", "#surface"));
  },
  slider: async (phone) => {
    const range = await phone.box(inside("slider", "input"));
    await phone.drag([range.x + 14, range.cy], [range.x + range.width * 0.6, range.cy], { milliseconds: 800 });
    return range;
  },
  drawing: async (phone) => {
    await phone.js((s) => P.find(s)[0].scrollIntoView({ block: "center", behavior: "instant" }), inside("drawing", "canvas"));
    const canvas = await phone.box(inside("drawing", "canvas"));
    const before = await phone.view();
    await phone.drag([canvas.x + 30, canvas.y + 30], [canvas.x + canvas.width - 30, canvas.y + canvas.height - 30], { milliseconds: 900 });
    await phone.drag([canvas.x + canvas.width / 2, canvas.y + 20], [canvas.x + canvas.width / 2, canvas.y + canvas.height - 20], { milliseconds: 500 });
    return { canvas, moved: (await phone.view()).scrollY - before.scrollY };
  },
  upload: async (phone) => {
    await phone.tap(inside("upload", "#choose"));
    await sleep(2500);
    await phone.shot("upload-picker");
    phone.note("the phone offers", (await phone.native()).map(({ name, label }) => name || label).filter(Boolean).slice(0, 30));
    await phone.dismiss();
  },
  media: async (phone) => {
    await phone.tap(inside("media", "button[data-play]"));
    await sleep(1800);
    return phone.js(() => P.find("audio, video, provatia-media-interaction").map((e) => (e.tagName + " " + (e.paused ?? "") + " " + (e.currentTime ?? "") + " " + P.text(e).replace(/\n/g, " ")).slice(0, 200)));
  },
  "end-attempt": async (phone) => (await phone.tap(inside("end-attempt", "button"))).box.what,
  "portable-custom": async (phone) => {
    const frame = await phone.box("provatia-portable-custom-interaction >> iframe");
    if (frame) await phone.tapAt(frame.x + 40, frame.y + 20);
    return frame;
  },
};

/** The whole sample, each question answered by a finger. */
export async function sample(phone) {
  const examination = await publish(zip(`${ROOT}/content/sample`), {}, { name: "sample" }).catch(() => publish(zip(`${ROOT}/content/sample`)));
  await begin(phone, examination.entries[0].code);
  for (let index = 0; index < 21; index += 1) {
    const key = await itemKey(phone);
    const kinds = await phone.js(() => [...new Set(P.every(document).filter((e) => /^PROVATIA-.+-INTERACTION$/.test(e.tagName) && P.shown(e)).map((e) => e.tagName.toLowerCase().replace(/^provatia-|-interaction$/g, "")))]);
    const name = `${String(index + 1).padStart(2, "0")}-${kinds[0] ?? key}`;
    await phone.shot(name);
    const view = await phone.view();
    if (view.wide > view.innerWidth) phone.note(`${name} is ${view.wide} wide on a screen of ${view.innerWidth}`);
    for (const kind of kinds) {
      try {
        phone.note(name, (await WAYS[kind]?.(phone)) ?? "");
      } catch (error) {
        phone.note(`${name} FAILED ${String(error).slice(0, 400)}`);
      }
    }
    await sleep(700);
    await phone.shot(`${name}-after`);
    phone.note(name, "said", await waitSaved(phone, 8), "held", JSON.stringify(heldAt(index) ?? null).slice(0, 260));
    try {
      await next(phone);
    } catch (error) {
      phone.note(`${name}: ${String(error).slice(0, 600)}`);
      break;
    }
  }
  await phone.shot("22-end");
  phone.note((await phone.words()).replace(/\n/g, " / "));
}

/** Swipes up that begin on each kind of question of the sample, at four places of it: do they scroll the page, and does one leave an answer? */
export async function swipedOver(phone) {
  const examination = await publish(zip(`${ROOT}/content/sample`), {}, { name: "sample" }).catch(() => publish(zip(`${ROOT}/content/sample`)));
  await begin(phone, examination.entries[0].code);
  const places = [[0.5, 0.5], [0.15, 0.7], [0.85, 0.35], [0.95, 0.8]].slice(0, phone.kind === "iphone" ? 2 : 4);
  for (let index = 0; index < 21; index += 1) {
    await sleep(700);
    const kinds = await phone.js(() => [...new Set(P.every(document).filter((e) => /^PROVATIA-.+-INTERACTION$/.test(e.tagName) && P.shown(e)).map((e) => e.tagName.toLowerCase()))]);
    // Room to scroll below and above, whatever the question's own length.
    await phone.js(() => { const room = P.find("provatia-player >> [part=item]")[0]; room.style.paddingBlock = "500px"; });
    for (const kind of kinds) {
      const told = [];
      for (const [across, down] of places) {
        await phone.js((kind) => P.find(kind)[0].scrollIntoView({ block: "center", behavior: "instant" }), kind);
        await sleep(250);
        const box = await phone.box(kind);
        const view = await phone.view();
        const [low, high] = [Math.max(box.top, 80), Math.min(box.bottom, view.innerHeight - 90)];
        const from = [box.left + box.width * across, low + (high - low) * down];
        const on = await phone.js((x, y) => P.describe(P.at(x, y)), ...from).catch(() => "?");
        await phone.drag(from, [from[0] + 5, Math.max(from[1] - 170, 12)], { milliseconds: 260 });
        await sleep(900);
        const answered = JSON.stringify(heldAt(index) ?? null);
        told.push(`${Math.round((await phone.view()).scrollY - view.scrollY)} px from ${on}: ${answered.slice(0, 120)}`);
      }
      phone.note(`${String(index + 1).padStart(2, "0")} ${kind.replace(/^provatia-|-interaction$/g, "")}`, told);
    }
    await phone.shot(String(index + 1).padStart(2, "0"));
    try {
      await next(phone);
    } catch (error) {
      phone.note(String(error).slice(0, 300));
      break;
    }
  }
}

/** What a finger does beside answering: a double tap, a hold on words, a pinch, a pull, a swipe from the edge. */
export async function gestures(phone) {
  const examination = await publish(usual());
  await begin(phone, examination.entries[0].code);
  await phone.tap("provatia-choice-interaction >> label, provatia-choice-interaction >> [role=radio]");
  phone.note("answered", await waitSaved(phone));
  const prompt = await phone.box("provatia-choice-interaction >> [slot=prompt], provatia-choice-interaction >> #prompt, provatia-item >> [part=body]");
  await phone.tapTwice(prompt.x + 60, prompt.y + 14);
  await sleep(1000);
  phone.note("after a double tap on the words", await phone.view());
  await phone.shot("1-double-tap");
  await phone.holdAt(prompt.x + 60, prompt.y + 14, 1200);
  await sleep(1500);
  await phone.shot("2-held");
  phone.note("after a hold on the words", await phone.js(() => String(getSelection())), (await phone.native()).map(({ name, label }) => [name, label].filter(Boolean).join("|")).filter(Boolean).slice(0, 60));
  await phone.dismiss();
  await phone.tapAt(10, 300).catch(() => {});
  await sleep(500);
  // A pull from the top of the page.
  await phone.js(() => scrollTo(0, 0));
  const loaded = await phone.js(() => performance.timeOrigin);
  await phone.swipe([0.5, 0.3], [0.5, 0.85], 400);
  await sleep(3500);
  await phone.shot("3-pulled");
  phone.note("a pull from the top loaded the page again", (await phone.js(() => performance.timeOrigin)) !== loaded);
  await phone.wait("provatia-item", 40);
  phone.note((await phone.words(200)).replace(/\n/g, " / "), "held", heldAt(0));
  // A swipe from the edge.
  await phone.swipe([0.002, 0.5], [0.8, 0.5], 250);
  await sleep(2500);
  await phone.shot("4-edge");
  phone.note("after a swipe from the edge", (await phone.words(200).catch((e) => String(e))).replace(/\n/g, " / "), await phone.js(() => location.href).catch((e) => String(e)));
}

/** Words selected by a finger and highlighted by the player's own control. */
export async function highlighted(phone) {
  const examination = await publish(pack({ parts: [{ items: {
    A: item.choice("Mengapa Mars tampak kemerahan?", ["Karena besi oksida", "Karena suhunya"], 0, { before: "<div><p>Mars adalah planet keempat dari Matahari dan planet terkecil kedua di Tata Surya. Permukaannya tampak kemerahan karena besi oksida di dalam debunya.</p><p>Dua bulannya yang kecil bergerak sangat dekat dengan planet itu.</p></div>" }),
    B: item.choice("Lanjut?", ["Ya", "Tidak"]),
  } }] }));
  await begin(phone, examination.entries[0].code);
  const word = (sought) => phone.js((sought) => {
    for (const e of P.find("provatia-item >> p")) {
      const walker = document.createTreeWalker(e, NodeFilter.SHOW_TEXT);
      while (walker.nextNode()) {
        const at = walker.currentNode.data.indexOf(sought);
        if (at < 0) continue;
        const range = document.createRange();
        range.setStart(walker.currentNode, at);
        range.setEnd(walker.currentNode, at + sought.length);
        const box = range.getBoundingClientRect();
        return [box.left + box.width / 2, box.top + box.height / 2];
      }
    }
    return null;
  }, sought);
  const marks = () => phone.js(() => P.every(document).filter((e) => e.matches("mark[data-provatia-highlight]")).map((e) => `${e.dataset.provatiaHighlight || "made"}: ${e.textContent}`));
  const told = () => phone.js(() => P.find("[part=highlight-told]").map((e) => P.text(e)));
  const control = async () => (await phone.box("button|Sorot")) ?? phone.box("button|Highlight");
  for (const [turn, sought] of ["keempat", "besi oksida"].entries()) {
    const place = await word(sought);
    await phone.holdAt(place[0], place[1], 900);
    await sleep(1500);
    await phone.shot(`${turn + 1}-1-selected`);
    phone.note(`held on "${sought}"`, "selected", await phone.js(() => String(getSelection())), await told(), "the phone offers", (await phone.native()).map(({ name, label }) => label || name).filter(Boolean).slice(0, 40));
    const button = await control();
    await phone.tapAt(button.cx, button.cy);
    await sleep(1200);
    phone.note("after its control", await marks(), await told(), "selected", await phone.js(() => String(getSelection())));
    await phone.shot(`${turn + 1}-2-pressed`);
    if ((await marks()).filter((mark) => !mark.startsWith("pending")).length <= turn) {
      // Once more, as whoever sees nothing come of a press.
      const again = await word(sought);
      await phone.holdAt(again[0], again[1], 900);
      await sleep(1200);
      const second = await control();
      await phone.tapAt(second.cx, second.cy);
      await sleep(1200);
      phone.note("tried again", await marks(), await told());
      await phone.shot(`${turn + 1}-3-again`);
    }
  }
  const mark = await phone.js(() => { const [m] = P.every(document).filter((e) => e.matches("mark[data-provatia-highlight]") && e.dataset.provatiaHighlight !== "pending"); if (!m) return null; const box = m.getBoundingClientRect(); return [box.left + box.width / 2, box.top + box.height / 2]; });
  if (!mark) return;
  await phone.tapAt(...mark);
  await sleep(1000);
  phone.note("a press on the first", (await phone.boxes("[part=highlight] button, [part=highlight] >> button")).map(({ what, sight }) => `${what} ${sight}`), (await phone.words(500)).replace(/\n/g, " / "));
  await phone.shot("3-opened");
  await phone.reload();
  await phone.wait("provatia-item", 40);
  await sleep(1200);
  phone.note("loaded again", await marks());
}

/** A page scrolled by a finger that begins on what takes an answer. */
export async function scrollOverAnswers(phone) {
  const slider = readFileSync(`${ROOT}/content/sample/items/slider/step/item.xml`, "utf8");
  const body = /<qti-response-declaration[\s\S]*<\/qti-assessment-item>/.exec(slider)[0].replace(/<\/qti-assessment-item>/, "").replace("<qti-item-body>", `<qti-item-body><div>${"<p>Bacalah petunjuk ini sebelum menjawab pertanyaan di bawah.</p>".repeat(4)}</div>`).replace("</qti-item-body>", `<div>${"<p>Teks sesudah pertanyaan ini cukup panjang untuk digulir.</p>".repeat(14)}</div></qti-item-body>`);
  const long = Array.from({ length: 14 }, (_, index) => `Pilihan jawaban nomor ${index + 1} dengan beberapa kata`);
  const examination = await publish(pack({ parts: [{ items: { S: item.raw(body), C: item.choice("Pilih satu.", long) } }] }));
  await begin(phone, examination.entries[0].code);
  const range = await phone.wait("provatia-slider-interaction >> input");
  await phone.js(() => P.find("provatia-slider-interaction >> input")[0].scrollIntoView({ block: "center", behavior: "instant" }));
  await sleep(400);
  for (const part of [0.3, 0.7]) {
    const box = await phone.box("provatia-slider-interaction >> input");
    const before = await phone.view();
    await phone.drag([box.x + box.width * part, box.cy], [box.x + box.width * part + 6, box.cy - 160], { milliseconds: 260 });
    await sleep(1200);
    phone.note(`a swipe up over the slider at ${part}`, "scrolled", Math.round((await phone.view()).scrollY - before.scrollY), "value", await phone.js(() => P.find("provatia-slider-interaction >> output").map((e) => P.text(e))), "held", heldAt(0));
    await phone.js(() => P.find("provatia-slider-interaction >> input")[0].scrollIntoView({ block: "center", behavior: "instant" }));
    await sleep(400);
  }
  phone.note("the slider", range);
  await phone.shot("1-slider");
  await next(phone);
  for (const milliseconds of [120, 260, 500]) {
    const before = await phone.view();
    const [, , third] = await phone.boxes("provatia-choice-interaction >> label");
    const choice = third ?? (await phone.box("provatia-choice-interaction >> [role=radio], provatia-choice-interaction >> input"));
    await phone.drag([choice.cx, 420], [choice.cx + 4, 240], { milliseconds });
    await sleep(900);
    phone.note(`a swipe of ${milliseconds} ms over the choices`, "scrolled", Math.round((await phone.view()).scrollY - before.scrollY), "chosen", await phone.js(() => P.find("provatia-choice-interaction >> input").filter((e) => e.checked).length));
  }
  await phone.shot("2-choices");
}

/** A slider drawn from its lowest value, which stands near the edge from which a swipe goes back. */
export async function sliderFromTheEdge(phone) {
  const slider = readFileSync(`${ROOT}/content/sample/items/slider/step/item.xml`, "utf8");
  const body = /<qti-response-declaration[\s\S]*<\/qti-assessment-item>/.exec(slider)[0].replace(/<\/qti-assessment-item>/, "");
  const examination = await publish(pack({ parts: [{ items: { S: item.raw(body), C: item.choice("Pilih satu.", ["Satu", "Dua"]) } }] }));
  await begin(phone, examination.entries[0].code);
  const box = await phone.wait("provatia-slider-interaction >> input");
  phone.note("the slider", box);
  for (const [name, from, milliseconds] of [["its thumb", 12, 700], ["its thumb, quickly", 12, 220], ["the very edge of the glass", 2 - box.x, 400]]) {
    const at = await phone.box("provatia-slider-interaction >> input");
    await phone.drag([at.x + from, at.cy], [at.x + at.width * 0.6, at.cy], { milliseconds });
    await sleep(1500);
    await phone.shot(name.replace(/[^a-z]+/g, "-"));
    const state = await phone.js(() => P.find("provatia-slider-interaction >> output").map((e) => P.text(e))).catch((error) => String(error).slice(0, 80));
    phone.note(`drawn from ${name}:`, state, "held", heldAt(0));
    if (typeof state === "string") await phone.back();
  }
}

/** Two presses at one place, and quick presses of Next. */
export async function quickPresses(phone) {
  const examination = await publish(pack({ parts: [{ items: Object.fromEntries(["A", "B", "C", "D", "E", "F"].map((key) => [key, item.choice(`Soal ${key}?`, ["Satu", "Dua", "Tiga"])])) }] }));
  await begin(phone, examination.entries[0].code);
  const box = await phone.box(NEXT);
  await phone.tapTwice(...middle(box), 0.09);
  await sleep(2500);
  phone.note("a double tap on Next led to", await itemKey(phone), await phone.view());
  await phone.shot("1");
  const at = await phone.box(NEXT);
  for (let turn = 0; turn < 2; turn += 1) {
    await phone.tapAt(...middle(at));
    await sleep(700);
  }
  await sleep(1500);
  phone.note("two taps 0.7 s from each other then led to", await itemKey(phone));
  phone.note(sql("kernel", "select count(*) from attempts"), PLACE.length, AROUND.time.length, await saves(phone), held().change);
}

/** A photograph handed in from the phone's own pictures: where a question asks for a picture, where it asks for any file, and, on Android, by the camera while the system ends Chrome behind it. */
export async function handedIn(phone) {
  if (phone.kind === "browser") return phone.note("no pictures of a phone here");
  const page = new URL("../files/page.jpg", import.meta.url).pathname;
  if (phone.kind === "android") {
    phone.shell("mkdir -p /sdcard/DCIM/Camera");
    phone.adb("push", page, "/sdcard/DCIM/Camera/page.jpg");
    phone.shell("content call --uri content://media --method scan_volume --arg external_primary; am broadcast -a android.intent.action.MEDIA_SCANNER_SCAN_FILE -d file:///sdcard/DCIM/Camera/page.jpg");
  } else {
    phone.simctl("addmedia", phone.udid, page);
  }
  const asks = (type) => item.raw(`
  <qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="file"/>
  <qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float" external-scored="human" normal-minimum="0" normal-maximum="5"/>
  <qti-item-body><qti-upload-interaction response-identifier="RESPONSE" ${type}><qti-prompt>Unggah foto pekerjaan Anda.</qti-prompt></qti-upload-interaction></qti-item-body>`);
  const examination = await publish(pack({ parts: [{ items: { A: asks('type="image/jpeg image/png application/pdf"'), B: asks(""), C: asks(""), D: item.choice("Selesai?", ["Ya", "Tidak"]) } }] }));
  await begin(phone, examination.entries[0].code);
  const words = () => phone.js(() => P.find("provatia-upload-interaction").map((e) => P.text(e).replace(/\n/g, " / ")).join(" ; "));
  const press = async (name, ways) => {
    await phone.tap(inside("upload", "#choose"));
    await sleep(3000);
    for (const [turn, way] of ways.entries()) {
      await phone.shot(`${name}-${turn + 1}`);
      const shown = await (phone.kind === "iphone" ? phone.native(/./, /Button|Cell|Image|MenuItem|StaticText/) : phone.native(/./));
      phone.note(name, "offered", shown.map(({ name: each, label }) => label || each).filter(Boolean).slice(0, 40));
      const found = shown.find(({ name: each, label, width, right, left }) => (width ?? right - left) > 0 && way.test(label || each));
      if (!found) continue;
      if (phone.kind === "iphone") await phone.tapGlass(found.x + found.width / 2, found.y + found.height / 2);
      else phone.shell(`input tap ${Math.round((found.left + found.right) / 2)} ${Math.round((found.top + found.bottom) / 2)}`);
      phone.note(name, "pressed", found.label || found.name);
      await sleep(3500);
    }
  };
  const told = async (name, index) => {
    await phone.attach().catch((error) => phone.note(String(error).slice(0, 200)));
    await phone.shot(`${name}-then`);
    phone.note(name, "the page says", await words().catch(String), await waitSaved(phone, 25).catch(String), JSON.stringify(heldAt(index)));
  };
  const picture = /^(Foto|Photo|Gambar|Image|Media)\b.*\d/;
  const done = /^(Selesai|Tambah|Tambahkan|Pilih|Gunakan|Done|Add|Choose|Use)( \(\d\))?$/;
  const ways = phone.kind === "iphone" ? [/Perpustakaan Foto|Photo Library|Pustaka Foto/, picture, done] : [picture, done, done];
  for (const [index, name] of ["A-picture", "B-any-file"].entries()) {
    const first = index === 1 && phone.kind === "android" ? [/^(Media|File|Files|Foto|Photos|Galeri|Media picker|Pemilih media)/] : [];
    await press(name, [...first, ...ways]).catch((error) => phone.note(name, String(error).slice(0, 300)));
    await told(name, index);
    if (!(await words().catch(() => ""))) await phone.dismiss?.();
    await next(phone);
    await sleep(800);
  }
  saveFiles(phone);
  if (phone.kind !== "android") return;
  await press("C-camera", [/^(Kamera|Camera)/, /^(Saat|Izinkan|While|Allow|Lanjutkan|Next|OK)/]).catch((error) => phone.note(String(error).slice(0, 300)));
  phone.note("in front", phone.shell("dumpsys activity activities | grep -m1 ResumedActivity").trim());
  phone.shell("am kill com.android.chrome");
  phone.note("Chrome behind it", phone.shell("pidof com.android.chrome") || "ended");
  phone.shell("input keyevent KEYCODE_CAMERA");
  await sleep(4000);
  await phone.shot("C-camera-taken");
  const [yes] = await phone.native(/^(Selesai|Done|OK|Oke|Gunakan|Konfirmasi)/);
  if (yes) phone.shell(`input tap ${Math.round((yes.left + yes.right) / 2)} ${Math.round((yes.top + yes.bottom) / 2)}`);
  else phone.note("the camera offers", (await phone.native(/./)).map(({ name }) => name).slice(0, 20));
  await sleep(6000);
  phone.note("in front", phone.shell("dumpsys activity activities | grep -m1 ResumedActivity").trim());
  await told("C-camera", 2);
}

/** Each question with a picture answered, and the phone turned on its side and back: does the answer stand where it was given, on the glass and at the kernel? */
export async function turnedAnswers(phone) {
  const examination = await publish(zip(`${ROOT}/content/sample`), {}, { name: "sample" }).catch(() => publish(zip(`${ROOT}/content/sample`)));
  await begin(phone, examination.entries[0].code);
  const pictured = /^(hotspot|graphic-.*|select-point|position-object|drawing|slider|order|gap-match|associate|match)$/;
  for (let index = 0; index < 21; index += 1) {
    await sleep(700);
    const kinds = await phone.js(() => [...new Set(P.every(document).filter((e) => /^PROVATIA-.+-INTERACTION$/.test(e.tagName) && P.shown(e)).map((e) => e.tagName.toLowerCase().replace(/^provatia-|-interaction$/g, "")))]);
    const kind = kinds.find((each) => pictured.test(each));
    if (kind) {
      const name = `${String(index + 1).padStart(2, "0")}-${kind}`;
      // Where each mark of an answer stands, as shares of the picture beneath it.
      const marks = () => phone.js((kind) => {
        const [host] = P.find(`provatia-${kind}-interaction`);
        const all = P.every(host.shadowRoot).concat(P.every(host));
        const picture = all.find((e) => /^(IMG|CANVAS|PICTURE)$/.test(e.tagName) && P.shown(e)) ?? host;
        const under = picture.getBoundingClientRect();
        const share = (e) => { const b = e.getBoundingClientRect(); return [(b.x + b.width / 2 - under.x) / under.width, (b.y + b.height / 2 - under.y) / under.height].map((n) => Math.round(n * 1000) / 1000).join(","); };
        return { picture: `${Math.round(under.width)}x${Math.round(under.height)}`, marks: all.filter((e) => P.shown(e) && e !== picture && e.getBoundingClientRect().width < under.width * 0.7 && /^(BUTTON|circle|path|line|text|SPAN|DIV)$/i.test(e.tagName) && getComputedStyle(e).position === "absolute").map((e) => `${e.localName}${e.className?.baseVal ?? (typeof e.className === "string" && e.className ? `.${e.className.split(" ")[0]}` : "")} ${share(e)}`).slice(0, 14) };
      }, kind);
      await WAYS[kind]?.(phone).catch((error) => phone.note(name, String(error).slice(0, 200)));
      await sleep(900);
      await waitSaved(phone, 8);
      const before = [JSON.stringify(heldAt(index) ?? null), await marks()];
      await phone.shot(`${name}-1`);
      await phone.rotate(true);
      await sleep(900);
      await phone.js((kind) => P.find(`provatia-${kind}-interaction`)[0].scrollIntoView({ block: "center", behavior: "instant" }), kind);
      await sleep(300);
      const during = await marks();
      await phone.shot(`${name}-2-on-its-side`);
      if (kind === "drawing") {
        const canvas = await phone.box(inside("drawing", "canvas"));
        const top = Math.max(canvas.top, 10);
        await phone.drag([canvas.x + 30, top + 20], [canvas.x + canvas.width - 30, top + 20], { milliseconds: 700 });
        await sleep(700);
        await phone.shot(`${name}-2b-another-line`);
      }
      await phone.rotate(false);
      await sleep(900);
      await phone.js((kind) => P.find(`provatia-${kind}-interaction`)[0].scrollIntoView({ block: "center", behavior: "instant" }), kind);
      await sleep(300);
      await waitSaved(phone, 8);
      const after = [JSON.stringify(heldAt(index) ?? null), await marks()];
      await phone.shot(`${name}-3-back`);
      phone.note(name, before[0] === after[0] ? "the kernel holds the same" : `the kernel held ${before[0].slice(0, 200)} and holds ${after[0].slice(0, 200)}`);
      phone.note(name, "marks", JSON.stringify(before[1]), "on its side", JSON.stringify(during), "back", JSON.stringify(after[1]) === JSON.stringify(before[1]) ? "the same" : JSON.stringify(after[1]));
    }
    try {
      await next(phone);
    } catch (error) {
      phone.note(String(error).slice(0, 300));
      break;
    }
  }
}
