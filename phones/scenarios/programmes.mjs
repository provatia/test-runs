// Parts of the simulations of programmes/, and one small examination from its
// slip to its results.
import { cpSync, existsSync, mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";

import { AROUND, begin, ENTRY, heldAt, itemKey, next, NEXT, notices, PLACE, saves, scan, times, usual, waitSaved } from "../steps.mjs";
import { asStaff, publish, saveFiles, sleep, WORK, zip } from "../staff.mjs";

const flat = (words) => words.replace(/\n/g, " / ");
const CHECK = "provatia-answer-check [part=check], provatia-answer-check >> [part=check]";
const button = (part) => `provatia-answer-check [part=${part}], provatia-answer-check >> [part=${part}]`;
const OPTION = "provatia-choice-interaction >> label, provatia-choice-interaction >> [role=radio]";

/** The simulation of `programme` with the test parts `first` before all others. */
function simulation(programme, first = []) {
  const from = `${WORK}/kept/simulations/${programme}/package`;
  if (!existsSync(from)) throw new Error(`no simulation at ${from}`);
  const directory = mkdtempSync(join(WORK, `${programme}-`));
  cpSync(from, directory, { recursive: true });
  const path = join(directory, "test.xml");
  const test = readFileSync(path, "utf8");
  const parts = [...test.matchAll(/<qti-test-part identifier="([^"]+)"[\s\S]*?<\/qti-test-part>/g)];
  const chosen = first.map((name) => parts.find(([, identifier]) => identifier === name));
  const order = [...chosen, ...parts.filter((part) => !chosen.includes(part))].map(([xml]) => xml);
  let index = 0;
  writeFileSync(path, test.replace(/<qti-test-part identifier="[^"]+"[\s\S]*?<\/qti-test-part>/g, () => order[index++]));
  return zip(directory);
}
const sounds = (phone) => phone.js(() => P.every(document).filter((e) => /^(AUDIO|VIDEO)$/.test(e.tagName)).map((e) => (e.error ? `error ${e.error.code}` : e.ended ? "ended" : e.paused ? `still at ${e.currentTime.toFixed(1)}` : `plays at ${e.currentTime.toFixed(1)}`)).join(", "));

/** UTBK SNBT: a long English passage, its question under it, and the page before the end of a part. */
export async function utbk(phone) {
  const examination = await publish(simulation("utbk-snbt", ["literasi-bahasa-inggris"]));
  await begin(phone, examination.entries[0].code);
  await phone.shot("1-passage");
  phone.note(await itemKey(phone), await phone.sight({ passage: "provatia-item h3", question: OPTION, ...AROUND }), await phone.view());
  const [first] = await phone.boxes(OPTION);
  const view = await phone.view();
  phone.note(`the first option stands ${Math.round(first.y + view.scrollY)} below the top of the page, ${((first.y + view.scrollY) / view.innerHeight).toFixed(1)} screens down`);
  let swipes = 0;
  while (swipes < 12 && (await phone.box(OPTION)).sight === "none") {
    await phone.swipe([0.5, 0.7], [0.5, 0.25], 350);
    swipes += 1;
  }
  phone.note(`${swipes} swipes to the first option`, await phone.sight({ question: OPTION, ...AROUND }));
  await phone.shot("2-options");
  await phone.tap(OPTION);
  phone.note(await waitSaved(phone));
  await next(phone);
  phone.note("Next leads to", await itemKey(phone), "scrolled", (await phone.view()).scrollY);
  await phone.shot("3-second");
  await phone.tap(PLACE);
  await sleep(1200);
  await phone.shot("4-list");
  phone.note("the list", flat(await phone.words(900)));
  const list = await phone.boxes("dialog button, [role=dialog] button, provatia-question-list >> button", 80);
  phone.note("buttons of the list", list.length, list.slice(-3).map(({ what, sight }) => `${what} ${sight}`));
  const last = list.filter(({ what }) => /20\b/.test(what)).at(-1);
  if (last) {
    await phone.js(() => P.find("dialog button, [role=dialog] button, provatia-question-list >> button").filter((e) => /20\b/.test(P.name(e))).at(-1).scrollIntoView({ block: "center" }));
    await sleep(300);
    const box = (await phone.boxes("dialog button, [role=dialog] button, provatia-question-list >> button", 80)).filter(({ what }) => /20\b/.test(what)).at(-1);
    await phone.tapAt(box.cx, box.cy);
    await sleep(2500);
    phone.note("the last question", await itemKey(phone), flat(await phone.words(200)));
    await phone.tap(NEXT);
    await phone.wait(CHECK, 20, { optional: true });
    await sleep(800);
    await phone.shot("5-before-the-end");
    phone.note("the page before the end", flat(await phone.words(900)));
  }
}

/** TOEIC: recordings that start by themselves, one question after another. */
export async function toeicListening(phone) {
  const examination = await publish(simulation("toeic", ["listening"]), { context_values: { CHOSEN_PARTS: { list: { identifier: ["listening"] } } } });
  await begin(phone, examination.entries[0].code);
  for (let index = 0; index < 4; index += 1) {
    await sleep(1500);
    const said = await phone.js(() => P.find("provatia-media-interaction").map((e) => P.text(e).replace(/\n/g, " / ")).join(" ; "));
    phone.note(await itemKey(phone), await sounds(phone), said);
    await phone.shot(`${index + 1}`);
    if (/still at 0/.test(await sounds(phone))) {
      await phone.tap("provatia-media-interaction >> button[data-play]").catch((error) => phone.note(String(error).slice(0, 200)));
      await sleep(1500);
      phone.note("after a touch of Play", await sounds(phone));
    }
    if (index === 1) {
      await sleep(9000);
      phone.note("once it has ended", await sounds(phone), await phone.js(() => P.find("provatia-media-interaction").map((e) => P.text(e).replace(/\n/g, " / ")).join(" ; ")));
      await phone.shot("2-ended");
    }
    await phone.tap(OPTION);
    await sleep(400);
    if (index < 3) await next(phone);
  }
  phone.note(await waitSaved(phone), JSON.stringify(heldAt(0)), JSON.stringify(heldAt(1)));
}

/** EPS-TOPIK's listening left to its clock: each question has 27 s, starts its recording of 10 s, and plays it twice. */
export async function epsTopikListening(phone) {
  const examination = await publish(simulation("eps-topik", ["listening"]));
  await begin(phone, examination.entries[0].code);
  const begun = Date.now();
  let shown = "";
  while (Date.now() - begun < 88_000) {
    const now = `${await itemKey(phone).catch(() => "")}: ${(await sounds(phone).catch(() => "")).replace(/ at [\d.]+/, "")}, ${flat(await phone.js(() => P.find("provatia-media-interaction").map((e) => P.text(e)).join()).catch(() => ""))}`;
    if (now !== shown) {
      phone.note(now, await times(phone).catch(() => ""));
      if (now.split(":")[0] !== shown.split(":")[0]) {
        await sleep(1500);
        await phone.shot(now.split(":")[0]);
      }
      shown = now;
    }
    await sleep(700);
  }
}

/** TOEIC for a candidate whose entry names none of the parts it lets them choose among. */
export async function noPartChosen(phone) {
  const examination = await publish(simulation("toeic", ["listening"]));
  const [{ entry, code }] = examination.entries;
  phone.note("the examination says", (await asStaff("GET", `/v1/examinations/${examination.id}`)).candidate_needs?.parts_taken);
  await scan(phone, code);
  await phone.wait("button[data-variant=primary]", 40);
  await sleep(500);
  await phone.shot("1-start");
  phone.note(flat(await phone.words()));
  await phone.tap("button[data-variant=primary]");
  await sleep(20_000);
  await phone.shot("2-started");
  phone.note("20 s after Start", flat(await phone.words()));
  await phone.reload();
  await sleep(6000);
  phone.note("loaded again", flat(await phone.words()));
  const { state, standing, attempt } = await asStaff("GET", `/v1/examinations/${examination.id}/entries/${entry}/observation`);
  phone.note("the invigilator reads", { state, standing, attempt: attempt && { state: attempt.state, left: attempt.seconds_left } });
}

/** TOEFL iBT: a sentence heard and said again, one after another. */
export async function toeflSpeaking(phone) {
  const examination = await publish(simulation("toefl-ibt", ["speaking"]));
  await phone.forgetPermission?.();
  await begin(phone, examination.entries[0].code);
  await sleep(2500);
  phone.note("the phone asks", await phone.permission("read"), await sounds(phone));
  await phone.shot("1-asked");
  // As long as a candidate takes to read a question of the phone, and to answer it.
  for (let turn = 0; turn < 4; turn += 1) {
    await sleep(1500);
    phone.note("not answered yet", await sounds(phone));
  }
  await phone.permission("grant").catch((error) => phone.note(String(error).slice(0, 200)));
  let shown = "";
  const begun = Date.now();
  while (Date.now() - begun < 75_000) {
    const now = await phone.js(() => `${P.find("provatia-item")[0]?.itemKey} ${P.find("provatia-recording-interaction >> [data-phase]").map((e) => e.dataset.phase).join()}`).catch((e) => String(e).slice(0, 80));
    if (now !== shown) {
      phone.note(now, await sounds(phone));
      await phone.shot(`2-${now.replace(/[^a-z0-9]+/gi, "-")}`);
      shown = now;
      if (/recorded/.test(now)) {
        await sleep(600);
        if (/REPEAT-03/.test(now)) break;
        await next(phone);
      }
    }
    await sleep(350);
  }
  phone.note(await waitSaved(phone), JSON.stringify(heldAt(0)));
  saveFiles(phone);
}

/** IELTS Writing: a picture, a prompt, and an essay whose words are counted. */
export async function ieltsWriting(phone) {
  const ESSAY = "provatia-extended-text-interaction >> textarea";
  const COUNTER = "provatia-extended-text-interaction >> #count, provatia-extended-text-interaction >> [part=counter], provatia-extended-text-interaction >> .counter";
  const examination = await publish(simulation("ielts-academic", ["writing"]));
  await begin(phone, examination.entries[0].code);
  await phone.shot("1-page");
  phone.note(await phone.sight({ field: ESSAY, counter: COUNTER, ...AROUND }));
  phone.keyboard.reset();
  await phone.tap(ESSAY);
  await sleep(1500);
  await phone.type("the chart shows four squares that grow from left to right and each of them is bigger than the one before it ");
  await sleep(1200);
  await phone.shot("2-typed");
  phone.note("while typing", await phone.sight({ field: ESSAY, counter: COUNTER, ...AROUND }), await phone.js((s) => P.find(s)[0].value, ESSAY));
  await phone.hideKeyboard();
  await phone.shot("3-down");
  phone.note(await waitSaved(phone), flat(await phone.words(600)));
}

/** A small examination from its slip to its results. */
export async function wholeWay(phone) {
  const examination = await publish(usual(), { candidates_read: "score_responses_and_solutions", results_released: "at_completion" });
  const { code } = examination.entries[0];
  await scan(phone, code);
  await phone.wait("button[data-variant=primary]", 40);
  await sleep(500);
  await phone.shot("1-start");
  phone.note(flat(await phone.words()));
  await phone.tap("button[data-variant=primary]");
  await phone.wait("provatia-item", 60);
  await phone.tap(OPTION);
  phone.note(await waitSaved(phone));
  for (let turn = 0; turn < 3; turn += 1) await next(phone);
  // At the last question the way on has another name.
  await phone.tap("provatia-navigation >> button[data-variant=primary]");
  await phone.wait(CHECK, 20);
  await sleep(800);
  await phone.shot("2-before-the-end");
  phone.note(flat(await phone.words(900)), await phone.sight({ end: button("end-test"), back: button("go-on"), ...AROUND }), await times(phone));
  await phone.tap(button("end-test"));
  await sleep(1500);
  await phone.shot("3-asked");
  const confirm = await phone.boxes("dialog button, [role=dialog] button");
  phone.note("asked", confirm.map(({ what }) => what), flat(await phone.words(500)));
  await sleep(4000);
  await phone.shot("4-done");
  phone.note("done", flat(await phone.words(900)), await saves(phone).catch(() => ""));
  await sleep(6000);
  await phone.shot("5-results");
  phone.note("then", flat(await phone.words(1200)));
  const offers = await phone.boxes("a[href], button");
  phone.note("offers", offers.map(({ what }) => what));
  const read = offers.find(({ what }) => /jawaban|answers/i.test(what));
  if (read) {
    await phone.tapAt(read.cx, read.cy);
    await sleep(3500);
    await phone.shot("6-opened");
    phone.note("opened", flat(await phone.words(1200)), await phone.view());
    await phone.swipe([0.5, 0.8], [0.5, 0.2], 300);
    await sleep(800);
    await phone.shot("6-opened-below");
  }
  // The slip once more, as at home in the evening.
  await phone.open(`${ENTRY}?again#${code}`);
  await sleep(4000);
  await phone.shot("7-again");
  phone.note("the slip once more", flat(await phone.words(900)), flat(await notices(phone)));
}
