// From the slip to the first question: the code typed on the glass, scanned,
// and scanned again; the check of sound and microphone; the wait; the start.
import { AROUND, begin, ENTRY, entryOf, itemKey, next, PLAIN, scan, times, usual, waitSaved } from "../steps.mjs";
import { item, onEntry, pack, publish, sleep } from "../staff.mjs";

const PRIMARY = "button[data-variant=primary]";
const field = (phone) => phone.js(() => { const f = P.find("#code")[0]; return f ? [f.value, f.selectionStart, f.selectionEnd] : null; });

/** The code typed on the keyboard: a wrong one, then the right one. */
export async function typedCode(phone) {
  const examination = await publish(usual());
  const { code } = examination.entries[0];
  await phone.open(entryOf(phone));
  await phone.wait("#code");
  await sleep(1000);
  phone.keyboard.reset();
  phone.note("at first", await phone.words(), await phone.view(), "keyboard", await phone.keyboardShown());
  await phone.shot("1-page");
  await phone.tap("#code");
  await sleep(1500);
  phone.note("after a tap", await phone.sight({ field: "#code", description: "#description" }), "keyboard", await phone.keyboardShown());
  await phone.shot("2-keyboard");
  await phone.js(() => {
    window.__events = [];
    const f = P.find("#code")[0];
    for (const kind of ["keydown", "beforeinput", "input", "compositionstart", "compositionupdate", "compositionend"]) {
      f.addEventListener(kind, (e) => window.__events.push([kind, e.inputType ?? e.key ?? "", e.data ?? "", f.value, e.isComposing ?? ""].join("|")), true);
    }
  });
  const wrong = "QWRT2345MNPX";
  await phone.type(wrong.slice(0, 5));
  phone.note("five symbols", await field(phone));
  await phone.type(wrong.slice(5));
  await sleep(2500);
  phone.note("the field after a wrong code", await field(phone), await phone.sight({ field: "#code", description: "#description" }));
  phone.note((await phone.js(() => window.__events ?? [])).slice(0, 30));
  await phone.shot("3-wrong");
  phone.note(await phone.words(300));
  // Typed anew over the selected one.
  phone.keyboard.reset();
  await phone.shot("3b-before-second");
  await phone.type(code.replace(/[^0-9A-Z]/gi, ""));
  await sleep(500);
  phone.note("the field after the right code", await field(phone));
  await phone.wait(`${PRIMARY}`, 20);
  await sleep(1200);
  await phone.shot("4-start");
  phone.note(await phone.words(), "keyboard", await phone.keyboardShown(), await phone.view());
  await phone.tap(PRIMARY);
  await phone.wait("provatia-item", 60);
  await sleep(1000);
  await phone.shot("5-question");
  phone.note(await itemKey(phone), await phone.sight(AROUND), await phone.view());
}

/** The code of the slip scanned: with the browser closed, and with the page open already. */
export async function scannedCode(phone) {
  const examination = await publish(usual(), {}, { count: 3 });
  const [first, second, third] = examination.entries;
  const page = async () => (await phone.words(260)).replace(/\n/g, " / ");
  await scan(phone, first.code, { real: true });
  await phone.wait(PRIMARY, 60);
  await sleep(800);
  phone.note("scanned", await page(), await phone.js(() => [location.href, history.length]));
  await phone.shot("1-scanned");
  // Another candidate's slip on the same phone, the page of the first still open.
  await scan(phone, second.code, { real: true });
  await sleep(4000);
  phone.note("the slip of Sari 2, while Sari 1 may start", await page());
  await phone.shot("2-another");
  await phone.reload();
  await sleep(3000);
  phone.note("the page loaded again", await page());
  await phone.open(ENTRY);
  await sleep(3000);
  phone.note("the address of the slip opened without a code", await page());
  await phone.shot("3-address");
  // The slip of a third, while one of them answers.
  if (await phone.box(PRIMARY)) {
    await phone.tap(PRIMARY);
    await phone.wait("provatia-item", 60);
    await sleep(800);
    await scan(phone, third.code, { real: true });
    await sleep(4000);
    phone.note("the slip of Sari 3, while another answers", await page());
    await phone.shot("4-third");
  }
}

/** The code given at once, as by another keyboard or a scanner, and pasted from a chat. */
export async function pastedCode(phone) {
  const examination = await publish(usual(), {}, { count: 5 });
  const watch = () => phone.js(() => {
    window.__events = [];
    const f = P.find("#code")[0];
    for (const kind of ["beforeinput", "input"]) f.addEventListener(kind, (e) => window.__events.push([kind, e.inputType, e.data ?? "", f.value, f.selectionStart].join("|")), true);
  });
  for (const [index, [name, way]] of Object.entries({
    "typed at once, in small letters": (code) => phone.typeKeys(code.toLowerCase()),
    "typed at once, in capitals": (code) => phone.typeKeys(code),
    "typed 30 ms apart": (code) => phone.type(code.toLowerCase(), { apart: 0.03 }),
    "pasted with a space before and after": async (code) => { await phone.paste(` ${code.match(/.{4}/g).join(" ")} `, "#code"); },
  }).entries()) {
    const { code } = examination.entries[index];
    await phone.open(phone.kind === "iphone" ? entryOf(phone) : `${ENTRY}?${index}`);
    await phone.wait("#code");
    await sleep(500);
    await phone.tap("#code");
    await sleep(900);
    phone.keyboard.reset();
    await watch();
    try {
      await way(code);
    } catch (error) {
      phone.note(name, String(error).slice(0, 300));
    }
    await sleep(2500);
    phone.note(`${name}: the code is ${code.match(/.{4}/g).join(" ")}, the field holds`, await field(phone), (await phone.words(120)).replace(/\n/g, " / "));
    phone.note((await phone.js(() => window.__events ?? []).catch(() => [])).slice(0, 26));
    await phone.shot(`${index + 1}`);
  }
}

/** The check of sound and microphone: refused, then granted. */
export async function deviceCheck(phone) {
  const examination = await publish(usual(), { device_check: "sound_and_microphone" });
  await scan(phone, examination.entries[0].code);
  await phone.wait("provatia-device-check", 40);
  await sleep(800);
  await phone.shot("1-check");
  phone.note(await phone.words());
  await phone.js(() => {
    window.__audio = [];
    const play = HTMLMediaElement.prototype.play;
    HTMLMediaElement.prototype.play = function () {
      const audio = this;
      for (const kind of ["playing", "ended", "pause", "error", "stalled"]) audio.addEventListener(kind, () => window.__audio.push([kind, Math.round(performance.now()), audio.currentTime, audio.duration, audio.volume, audio.muted, audio.error?.code ?? null]), { once: true });
      const asked = play.call(this);
      asked.then(() => window.__audio.push(["play kept", Math.round(performance.now())]), (error) => window.__audio.push(["play refused", String(error)]));
      return asked;
    };
  });
  await phone.tap(`provatia-device-check >> ${PRIMARY}`);
  await phone.wait("provatia-device-check >> #question", 20);
  phone.note("the sound", await phone.js(() => window.__audio.splice(0)));
  await phone.shot("2-played");
  await phone.tap(`provatia-device-check >> [role=group] >> ${PRIMARY}`);
  await sleep(700);
  phone.note((await phone.words()).replace(/\n/g, " / "));
  await phone.shot("3-voice");
  await phone.tap(`provatia-device-check >> .actions >> ${PRIMARY}`);
  await sleep(2500);
  await phone.shot("4-asked");
  phone.note("the phone asks", await phone.permission("read"));
  await phone.permission("refuse");
  await sleep(1500);
  await phone.shot("5-refused");
  phone.note("after a refusal", (await phone.words()).replace(/\n/g, " / "));
  // Again, as the page says.
  await phone.tap(`provatia-device-check >> .actions >> ${PRIMARY}`);
  await sleep(700);
  await phone.tap(`provatia-device-check >> .actions >> ${PRIMARY}`);
  await phone.wait("provatia-device-check >> #question", 20);
  await phone.tap(`provatia-device-check >> [role=group] >> ${PRIMARY}`);
  await sleep(700);
  await phone.tap(`provatia-device-check >> .actions >> ${PRIMARY}`);
  await sleep(2500);
  await phone.shot("6-asked-again");
  phone.note("the phone asks a second time", await phone.permission("read"), (await phone.words()).replace(/\n/g, " / "));
  await phone.permission("grant");
  await sleep(1500);
  await phone.shot("7-granted");
  phone.note("after it was granted", (await phone.words()).replace(/\n/g, " / "));
  if ((await phone.box("provatia-device-check >> [role=timer]")) !== null) {
    await phone.wait("provatia-device-check >> #question", 20, { optional: true });
    phone.note("the voice", await phone.js(() => window.__audio.splice(0)), (await phone.words()).replace(/\n/g, " / "));
    await phone.shot("8-voice");
  }
}

/** Waits for the invigilator with the phone locked, and with another app in front. */
export async function waitForAdmission(phone) {
  const examination = await publish(usual(), { admitted_by: "invigilator" });
  await scan(phone, examination.entries[0].code);
  await phone.wait("h1|Anda sudah masuk", 40, { optional: true });
  await sleep(800);
  await phone.shot("1-waiting");
  phone.note((await phone.words()).replace(/\n/g, " / "));
  // The page notes by itself when it is shown, and when Start is there.
  await phone.js(() => {
    window.__noted = [];
    const note = (what) => window.__noted.push([what, Date.now()]);
    document.addEventListener("visibilitychange", () => note(document.visibilityState));
    let there = false;
    setInterval(() => {
      const now = P.find("button[data-variant=primary]").length > 0;
      if (now !== there) note(now ? "Start is there" : "Start went");
      there = now;
    }, 100);
    const { fetch } = window;
    window.fetch = async (...rest) => {
      const { pathname } = new URL(rest[0]?.url ?? rest[0], location.href);
      note(`asks ${pathname}`);
      try {
        const answer = await fetch(...rest);
        note(`${answer.status} from ${pathname}`);
        return answer;
      } catch (error) {
        note(`${error.name} from ${pathname}`);
        throw error;
      }
    };
  });
  const noted = async () => {
    const all = await phone.js(() => window.__noted.splice(0));
    return all.map(([what, at], index) => `${what}${index > 0 ? ` +${at - all[index - 1][1]} ms` : ""}`);
  };
  await phone.lock();
  await sleep(20000);
  await onEntry(examination, "admission");
  await sleep(10000);
  await phone.unlock();
  await phone.wait(PRIMARY, 70);
  phone.note("admitted while the phone was locked:", await noted());
  // How the request that waited as the phone was locked came to its end, by the clock of the notes.
  phone.note("each request for the entry, in seconds before now", await phone.js(() => {
    const now = performance.now();
    return performance.getEntriesByType("resource").filter(({ name }) => name.includes("/v1/entry")).map(({ name, startTime, responseStart, responseEnd, responseStatus, nextHopProtocol }) => `${new URL(name).search || "at once"}: from ${((now - startTime) / 1000).toFixed(1)} to ${((now - responseEnd) / 1000).toFixed(1)}, ${responseStatus ?? "?"} ${nextHopProtocol || "no protocol"}${responseStart === 0 ? ", never answered" : ""}`);
  }));
  await phone.shot("2-start");
}

/**
 * How long Start takes once the phone is unlocked, by the seconds it was locked
 * before and after the invigilator admitted; then the same with a new request
 * of the page at the moment it is shown, as a page that asks at once would make.
 */
export async function admittedWhileLocked(phone) {
  const uid = phone.kind === "android" ? /uid:(\d+)/.exec(phone.shell("cmd package list packages -U com.android.chrome"))?.[1] : undefined;
  for (const [before, after, asks] of [[20, 10, false], [20, 2, false], [5, 40, false], [20, 10, true], [5, 40, true]]) {
    const name = `locked ${before} s, admitted, ${after} s later unlocked${asks ? ", with a request as it is shown" : ""}`;
    const examination = await publish(usual(), { admitted_by: "invigilator" });
    await scan(phone, examination.entries[0].code);
    await phone.wait("h1|Anda sudah masuk", 40, { optional: true });
    await sleep(1200);
    await phone.js((asks) => {
      window.__noted = [];
      const note = (what) => window.__noted.push([what, performance.now()]);
      note("waits");
      document.addEventListener("visibilitychange", () => {
        note(document.visibilityState);
        if (asks && document.visibilityState === "visible") {
          fetch("/candidate/", { cache: "no-store" }).then((answer) => note(`a request of now has ${answer.status}`), (error) => note(`a request of now: ${error.name}`));
        }
      });
      let there = false;
      setInterval(() => {
        const now = P.find("button[data-variant=primary]").length > 0;
        if (now && !there) note("Start is there");
        there = now;
      }, 50);
    }, asks);
    if (uid) phone.shell("logcat -c");
    phone.detach?.();
    await phone.lock();
    await sleep(before * 1000);
    await onEntry(examination, "admission");
    if (uid) phone.note(name, "the phone's rules for the network of the browser", phone.shell(`dumpsys netpolicy | grep -E "UID=${uid}|${uid}:|Restrict power|Background" | head -12`).trim().split("\n").map((line) => line.trim()));
    await sleep(after * 1000);
    await phone.unlock();
    await phone.wait(PRIMARY, 90);
    await sleep(300);
    const told = await phone.js(() => {
      const shown = window.__noted.findLast(([what]) => what === "visible")?.[1] ?? 0;
      const from = (at) => (at === 0 ? "-" : ((at - shown) / 1000).toFixed(2));
      return {
        noted: window.__noted.map(([what, at]) => `${what} ${from(at)}`),
        requests: performance.getEntriesByType("resource").filter(({ name, startTime }) => /\/v1\/entry|\/candidate\/$/.test(name) && startTime > performance.now() - 90000).map((entry) => `${new URL(entry.name).pathname}${new URL(entry.name).search}: begun ${from(entry.startTime)}, name ${from(entry.domainLookupStart)}, connected from ${from(entry.connectStart)} to ${from(entry.connectEnd)}, sent ${from(entry.requestStart)}, answered ${from(entry.responseStart)}, ${entry.responseStatus} ${entry.nextHopProtocol}`),
      };
    });
    phone.note(name, "in seconds from the moment the page was shown", told.noted, told.requests);
    if (uid) phone.note(name, "the phone's log", phone.shell("logcat -d -v time | grep -iE 'netd|NetworkPolicy|ConnectivityService|Destroyed|freez|blocked|WakefulnessChange' | cut -c1-190 | tail -40").trim().split("\n"));
  }
}

/** What has Chrome offer to translate a page, and what its translation does to a question. */
export async function translated(phone) {
  for (const name of ["en-late", "en-late-notranslate", "en-late-attribute", "en-light", "en-shadow", "id-shadow"]) {
    await phone.open(PLAIN.replace("fields", `language-${name}`));
    await sleep(5000);
    await phone.shot(`0-${name}`);
    phone.note(name, "offered:", (await phone.native(/terjemah|translat/i)).map(({ name }) => name));
  }
  const passage = `<div xml:lang="en"><p>Mars looks red from Earth because the dust on its surface holds iron that has rusted. The wind carries this dust high into the air, so that the sky of the planet is red as well.</p></div>`;
  const examination = await publish(pack({ limits: `<qti-time-limits max-time="1800"/>`, parts: [{ items: {
    A: item.choice("Why does the sky of Mars look red?", ["The wind carries red dust into it", "The planet is hot", "Its moons are red"], 0, { lang: "en", before: passage }),
    B: item.choice("What has rusted?", ["The iron in the dust", "The moons", "The wind"], 0, { lang: "en", before: passage }),
  } }] }));
  await begin(phone, examination.entries[0].code);
  await phone.shot("1-question");
  phone.note("offered:", (await phone.native(/terjemah|translat/i)).map(({ name }) => name));
  const before = await phone.words(500);
  await phone.tapNative(/^(Terjemahkan|Translate)$/).catch((error) => phone.note(String(error)));
  await sleep(9000);
  await phone.shot("2-translated");
  const after = await phone.words(500);
  phone.note(after === before ? "the words are the same" : `the words are now ${after.replace(/\n/g, " / ")}`);
  phone.note("the document", await phone.js(() => [document.documentElement.lang, document.documentElement.className, document.querySelectorAll("font").length, P.every(document).filter((e) => e.tagName === "FONT").length]));
  const clock = await times(phone);
  await sleep(3000);
  phone.note("the time went on", clock, await times(phone));
  await phone.tap("provatia-choice-interaction >> label, provatia-choice-interaction >> [role=radio]");
  phone.note(await waitSaved(phone));
  await phone.tap("provatia-navigation >> [part=next]");
  await sleep(3000);
  await phone.shot("3-next");
  phone.note("after Next", await itemKey(phone), (await phone.words(500)).replace(/\n/g, " / "));
}

/** A phone that goes from hand to hand: the slip of the next candidate, scanned where the page of the one before still stands, done. */
export async function secondSlip(phone) {
  const examination = await publish(usual(), { candidates_read: "score_responses_and_solutions", results_released: "at_completion" }, { count: 2 });
  const [first, second] = examination.entries;
  const page = async () => (await phone.words(420)).replace(/\n/g, " / ");
  await begin(phone, first.code);
  await phone.tap("provatia-choice-interaction >> label, provatia-choice-interaction >> [role=radio]");
  await waitSaved(phone);
  for (let turn = 0; turn < 3; turn += 1) await next(phone);
  await phone.tap("provatia-navigation >> button[data-variant=primary]");
  await phone.wait("provatia-answer-check >> [part=end-test], [part=end-test]", 20);
  await phone.tap("provatia-answer-check >> [part=end-test], [part=end-test]");
  await sleep(4000);
  phone.note("the first is done", await page());
  await phone.shot("1-first-done");
  // A browser of Playwright is told to do what Safari does of itself: the address goes to the tab that has the page open.
  if (phone.kind === "browser") await phone.js((address) => { location.href = address; }, `${ENTRY}#${second.code}`);
  else await phone.open(`${ENTRY}#${second.code}`);
  await sleep(4000);
  phone.note("the slip of the second", await page());
  await phone.shot("2-second-slip");
  await phone.reload();
  await sleep(4000);
  phone.note("loaded again", await page());
  await phone.shot("3-loaded-again");
}
