// The life of a phone during an examination: away and back, locked, turned,
// loaded again, entered twice, ended by the system, and without a network.
import { AROUND, begin, ENTRY, heldAt, itemKey, next, NEXT, notices, PLAIN, saves, scan, times, usual, waitSaved } from "../steps.mjs";
import { asStaff, held, line, publish, sleep } from "../staff.mjs";

const TEXT = "provatia-text-entry-interaction >> input";
const ESSAY = "provatia-extended-text-interaction >> textarea";
const CHOICE = "provatia-choice-interaction >> label, provatia-choice-interaction >> [role=radio]";
const flat = (words) => words.replace(/\n/g, " / ");
const given = (index) => JSON.stringify(heldAt(index)?.RESPONSE ?? null);
const minutes = Number(process.env.PHONES_MINUTES ?? 1);

/** What the invigilator reads of the only entry. */
async function observed(examination, index = 0) {
  const { state, standing, attempt } = await asStaff("GET", `/v1/examinations/${examination.id}/entries/${examination.entries[index].entry}/observation`);
  return { state, standing, attempt: attempt && { state: attempt.state, responded: attempt.items_responded, left: Math.round(attempt.seconds_left ?? -1) } };
}
/** The seconds the page shows as left, and those the kernel has. */
async function clocks(phone, examination) {
  const [shown, { attempt }] = await Promise.all([times(phone), observed(examination)]);
  return `the page shows ${shown}; the kernel has ${attempt ? `${Math.floor(attempt.left / 60)}:${String(attempt.left % 60).padStart(2, "0")}` : "no attempt"}`;
}

/** Another app and back, with what was typed less than a second before. */
export async function away(phone) {
  const examination = await publish(usual({ minutes: 45 }));
  await begin(phone, examination.entries[0].code);
  await phone.tap(CHOICE);
  phone.note("chosen", await waitSaved(phone), given(0));
  await next(phone);
  await phone.tap(TEXT);
  await sleep(1200);
  phone.keyboard.reset();
  await phone.type("besi");
  const left = Date.now();
  await phone.home();
  await sleep(4000);
  phone.note(`gone ${Date.now() - left} ms ago, the kernel holds`, given(1));
  await sleep(20000);
  await phone.back();
  await sleep(1500);
  await phone.shot("1-back");
  phone.note("back", flat(await phone.words(300)), await saves(phone), await clocks(phone, examination), await phone.keyboardShown());
  await phone.hideKeyboard();
  await next(phone);
  await phone.tap(ESSAY);
  await sleep(1000);
  phone.keyboard.reset();
  await phone.type("mars merah karena besi");
  await phone.home();
  await sleep(2500);
  phone.note("the essay, gone at once", given(2));
  await phone.back();
  await sleep(2500);
  phone.note("and once back", given(2), await saves(phone));
}

/** A battery almost empty: the phone saves it, and is locked and left for a minute each. */
export async function saver(phone) {
  if (!phone.saver) return phone.note("nothing to turn on from here");
  const examination = await publish(usual({ minutes: 45 }));
  await begin(phone, examination.entries[0].code);
  phone.saver(true);
  try {
    await sleep(2000);
    await phone.tap(CHOICE);
    phone.note("answered", await waitSaved(phone), given(0), await clocks(phone, examination));
    await phone.shot("1-saves");
    await phone.lock();
    await sleep(minutes * 60_000);
    await phone.unlock();
    phone.note("at once after the lock", await clocks(phone, examination));
    await phone.home();
    await sleep(minutes * 60_000);
    await phone.back();
    phone.note("at once after another app", await clocks(phone, examination));
    await sleep(3000);
    phone.note("3 s later", await clocks(phone, examination), await saves(phone));
    await next(phone);
    await phone.tap(TEXT);
    await sleep(2500);
    phone.keyboard.reset();
    await phone.shot("2-keyboard");
    await phone.type("besi");
    await sleep(800);
    await phone.shot("3-typed");
    await phone.hideKeyboard();
    phone.note(await waitSaved(phone), given(1));
  } finally {
    phone.saver(false);
  }
}

/** The phone locked for a while: is the time right, and is the page awake. */
export async function locked(phone) {
  const examination = await publish(usual({ minutes: 45 }));
  await begin(phone, examination.entries[0].code);
  await phone.tap(CHOICE);
  await waitSaved(phone);
  phone.note("before", await clocks(phone, examination));
  const gone = Date.now();
  await phone.lock();
  await sleep(minutes * 60_000);
  await phone.shot("0-dark");
  await phone.unlock();
  const back = Date.now();
  phone.note(`locked for ${Math.round((back - gone) / 1000)} s; at once`, await clocks(phone, examination));
  await phone.shot("1-unlocked");
  await sleep(3000);
  phone.note("3 s later", await clocks(phone, examination), await saves(phone), flat(await notices(phone)));
  await next(phone);
  phone.note("Next leads to", await itemKey(phone));
}

/** The phone turned on its side in the middle of an answer, and back. */
export async function turned(phone) {
  const examination = await publish(usual());
  await begin(phone, examination.entries[0].code);
  await phone.rotate(true);
  await phone.shot("1-choice-on-its-side");
  phone.note("a choice on its side", await phone.sight(AROUND), await phone.view());
  await phone.rotate(false);
  await next(phone);
  await next(phone);
  await phone.tap(ESSAY);
  await sleep(1000);
  phone.keyboard.reset();
  await phone.type("mars merah karena debu besi yang berkarat ");
  await phone.rotate(true);
  await sleep(1000);
  await phone.shot("2-essay-on-its-side");
  phone.note("an essay on its side", await phone.sight({ field: ESSAY, ...AROUND }), await phone.view(), "keyboard", await phone.keyboardShown(), "text", await phone.js((s) => P.find(s)[0].value, ESSAY));
  await phone.rotate(false);
  await sleep(1000);
  await phone.shot("3-essay-back");
  phone.note("back", await phone.sight({ field: ESSAY, ...AROUND }), await phone.view(), "text", await phone.js((s) => P.find(s)[0].value, ESSAY));
  phone.note(await waitSaved(phone), given(2));
}

/** The page loaded again in the middle of typing, and the same code in a second tab. */
export async function again(phone) {
  const examination = await publish(usual({ minutes: 45 }));
  const { code } = examination.entries[0];
  await begin(phone, code);
  await next(phone);
  await phone.tap(TEXT);
  await sleep(1000);
  phone.keyboard.reset();
  await phone.type("besi");
  await phone.reload();
  await sleep(1500);
  await phone.shot("1-loaded-again");
  phone.note("loaded again", flat(await phone.words(300)).slice(0, 300), "the kernel holds", given(1), (await phone.alert?.()) ?? "");
  await phone.wait("provatia-item", 40, { optional: true });
  phone.note("then", await itemKey(phone), await phone.js((s) => P.find(s)[0]?.value ?? null, TEXT), await saves(phone));
  // The slip scanned once more.
  await scan(phone, code);
  await sleep(5000);
  await phone.shot("2-second-tab");
  phone.note("the same code in a second tab", flat(await phone.words(400)));
  phone.note("the invigilator reads", await observed(examination));
  const [button] = await phone.boxes("button[data-variant=primary]");
  if (button) {
    await phone.tap("button[data-variant=primary]");
    await sleep(2500);
    phone.note("after its button", flat(await phone.words(300)));
  }
  await phone.shot("3-second-tab-goes-on");
}

/** No network for a while, in each of the ways a network goes. */
export async function without(phone) {
  const examination = await publish(usual({ minutes: 45 }));
  await begin(phone, examination.entries[0].code);
  await phone.tap(CHOICE);
  await waitSaved(phone);
  for (const mode of ["cut", "hang"]) {
    await phone.js(() => scrollTo(0, 0));
    await line({ mode });
    phone.note(`-- the line is ${mode === "cut" ? "cut" : "silent"}`);
    const begun = Date.now();
    const choices = await phone.boxes(CHOICE);
    const other = choices[mode === "cut" ? 1 : 2];
    await phone.tapAt(other.cx, other.cy);
    let said = "";
    while (Date.now() - begun < minutes * 60_000) {
      const now = `${flat(await saves(phone))} | ${flat(await notices(phone))} | ${await times(phone)}`.replace(/\d+[.:]\d\d([.:]\d\d)?/, "…");
      if (now !== said) {
        phone.note(`${Math.round((Date.now() - begun) / 1000)} s:`, now);
        said = now;
      }
      await sleep(500);
    }
    await phone.shot(`1-${mode}`);
    phone.note("the kernel holds", given(0), "the invigilator reads", await observed(examination), await clocks(phone, examination));
    await line({ mode: "pass" });
    const restored = Date.now();
    const words = await waitSaved(phone, 150);
    phone.note(`the line is back; "${words}" came after ${((Date.now() - restored) / 1000).toFixed(1)} s, and the kernel holds`, given(0), flat(await notices(phone)));
    await phone.shot(`2-${mode}-restored`);
  }
}

/** No network while the candidate goes on: Next, an answer, and back. */
export async function goingOnWithout(phone) {
  const examination = await publish(usual({ minutes: 45 }));
  await begin(phone, examination.entries[0].code);
  await phone.tap(CHOICE);
  await waitSaved(phone);
  await line({ mode: "cut" });
  try {
    await phone.tap(NEXT);
    await sleep(3000);
    await phone.shot("1-next");
    phone.note("Next without a network", await itemKey(phone), flat(await phone.words(300)), flat(await notices(phone)));
  } finally {
    await line({ mode: "pass" });
  }
  await sleep(12000);
  phone.note("12 s after the line is back", await itemKey(phone), flat(await notices(phone)));
  await phone.shot("2-back");
}

/** The whole way on the network of 2G, as EDGE gives it: 30 kB a second, 300 ms each way. */
export async function slowLine(phone) {
  const examination = await publish(usual({ minutes: 45 }));
  const { code } = examination.entries[0];
  await line({ mode: "pass", delay: 300, rate: 30_000 });
  try {
    const opened = Date.now();
    await phone.open(`${ENTRY}?${Date.now()}#${code}`);
    await phone.wait("button[data-variant=primary]|Mulai", 180);
    phone.note(`Start is there ${((Date.now() - opened) / 1000).toFixed(1)} s after the slip was scanned`);
    await phone.shot("1-start");
    const started = Date.now();
    await phone.tap("button[data-variant=primary]");
    await sleep(3000);
    await phone.shot("2-starting");
    phone.note("3 s after Start", flat(await phone.words(300)));
    await phone.wait("provatia-item >> provatia-choice-interaction", 180);
    phone.note(`the first question is there ${((Date.now() - started) / 1000).toFixed(1)} s after Start`, await clocks(phone, examination));
    await phone.tap(CHOICE);
    const chosen = Date.now();
    phone.note(await waitSaved(phone, 60), `after ${((Date.now() - chosen) / 1000).toFixed(1)} s`);
    const moved = Date.now();
    await next(phone);
    phone.note(`Next took ${((Date.now() - moved) / 1000).toFixed(1)} s`);
  } finally {
    await line({ mode: "pass" });
  }
}

/** The browser ended by the phone for want of memory, and opened again. */
export async function killed(phone) {
  const examination = await publish(usual({ minutes: 45 }));
  const { code } = examination.entries[0];
  await begin(phone, code);
  await phone.tap(CHOICE);
  await waitSaved(phone);
  await next(phone);
  await phone.tap(TEXT);
  await sleep(1200);
  phone.keyboard.reset();
  await phone.type("besi");
  if (phone.kind === "iphone") {
    phone.note("processes of pages ended:", phone.killPage());
    await sleep(6000);
    await phone.attach().catch((error) => phone.note(String(error).slice(0, 200)));
  } else {
    phone.note("its pages:", await phone.killForMemory("pages"));
    phone.note("the kernel holds", given(1));
    await phone.back();
    await sleep(4000);
    await phone.shot("0-pages-killed");
    phone.note("the pages killed and opened again", flat(await phone.words(400)), await itemKey(phone).catch(() => null), await saves(phone).catch(() => null));
    phone.note("the whole browser:", await phone.killForMemory());
    await phone.back();
  }
  await sleep(6000);
  await phone.shot("1-opened-again");
  phone.note("opened again", flat(await phone.words(400)), await itemKey(phone), await saves(phone));
  phone.note("the kernel holds", given(0), given(1), await clocks(phone, examination).catch((error) => String(error)));
  // The browser swept away by the candidate, then opened again.
  if (phone.kind === "iphone") {
    await phone.home();
    await phone.terminate();
    await phone.back();
  } else {
    await phone.home();
    phone.close();
    phone.shell("am force-stop com.android.chrome");
    await phone.back();
  }
  await sleep(6000);
  await phone.shot("2-swept-away");
  phone.note("swept away and opened again", flat(await phone.words(400)), await itemKey(phone).catch(() => null));
  // What the candidate can still do: the slip.
  await scan(phone, code);
  await sleep(6000);
  await phone.shot("3-slip-again");
  phone.note("the slip scanned once more", flat(await phone.words(400)), await itemKey(phone).catch(() => null));
  phone.note("the invigilator reads", await observed(examination));
}

/** The page left by the swipe from the edge, and come back to. */
export async function edgeBack(phone) {
  const examination = await publish(usual({ minutes: 45 }));
  await phone.open(PLAIN);
  await sleep(500);
  // As from the page of a school that links to the examination.
  await phone.js((address) => { setTimeout(() => { location.href = address; }, 50); }, `${ENTRY}#${examination.entries[0].code}`);
  await sleep(2500);
  await phone.attach();
  await phone.wait("button[data-variant=primary]", 40);
  await phone.tap("button[data-variant=primary]");
  await phone.wait("provatia-item", 60);
  await sleep(600);
  await phone.tap(CHOICE);
  phone.note(await waitSaved(phone), await clocks(phone, examination), "history", await phone.js(() => history.length));
  await next(phone);
  await phone.tap(TEXT);
  await sleep(1000);
  phone.keyboard.reset();
  await phone.type("besi");
  if (phone.kind === "iphone") {
    await phone.hideKeyboard();
    await phone.swipe([0.003, 0.5], [0.85, 0.5], 250);
  } else {
    await phone.hideKeyboard();
    await phone.swipe([0.002, 0.5], [0.7, 0.5], 200);
  }
  await sleep(2500);
  await phone.shot("1-left");
  if (phone.kind === "iphone" && (await phone.js(() => location.pathname).catch(() => "")) === "/candidate/") {
    phone.note("the swipe left nothing; the button does", await phone.tapNative(/^(BackButton|Kembali|Back)$/, /Button/).then(({ name }) => name, String));
    await sleep(2500);
    await phone.shot("1-left-by-the-button");
  }
  if (phone.kind === "android" && !/com\.android\.chrome/.test(phone.shell("dumpsys activity activities | grep -m1 ResumedActivity"))) {
    phone.note("the swipe left Chrome for", phone.shell("dumpsys activity activities | grep -m1 ResumedActivity"));
    await sleep(8000);
    await phone.back();
    await sleep(2500);
    await phone.shot("1-opened-again");
    phone.note("Chrome opened again", await phone.js(() => location.href), flat(await phone.words(200)), "the kernel holds", given(1), await clocks(phone, examination).catch(String), await saves(phone).catch(String));
    return;
  }
  await phone.attach().catch(() => {});
  phone.note("after the swipe", await phone.js(() => location.href).catch(String), flat(await phone.words(200).catch(String)), "the kernel holds", given(1));
  await sleep(15_000);
  if (phone.kind === "iphone") await phone.swipe([0.997, 0.5], [0.15, 0.5], 250);
  else await phone.js(() => { setTimeout(() => history.forward(), 50); });
  await sleep(3000);
  await phone.attach().catch(() => {});
  await phone.shot("2-come-back");
  phone.note("come back", await phone.js(() => location.href).catch(String), flat(await phone.words(300).catch(String)));
  phone.note(await clocks(phone, examination).catch(String), await saves(phone).catch(String), await itemKey(phone).catch(String));
  if (await itemKey(phone).catch(() => null)) {
    await next(phone).catch((error) => phone.note(String(error).slice(0, 300)));
    await sleep(500);
    phone.note("Next leads to", await itemKey(phone), flat(await notices(phone)));
    await phone.shot("3-goes-on");
  }
}
