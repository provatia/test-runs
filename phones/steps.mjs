// The steps that several scenarios take alike, on either phone.
import { setTimeout as sleep } from "node:timers/promises";

import { held, installation, item, pack } from "./staff.mjs";

export const NEXT = "provatia-navigation >> [part=next]";
export const PREVIOUS = "provatia-navigation >> [part=previous]";
export const PLACE = "provatia-navigation >> [part=place]";
export const PLAIN = `${installation.platform}plain/fields.html`;
export const ENTRY = `${installation.platform}candidate/`;

let slips = 0;
/** The address of the entry page alone, which on an iPhone no tab of an earlier scenario has. */
export const entryOf = (phone) => (phone.kind === "iphone" ? `${ENTRY}?${(slips += 1)}` : ENTRY);
/**
 * Opens the entry page with `code`, as a candidate who scans the code of the
 * slip. Safari on an iPhone gives the code to the tab that has the page open,
 * where Chrome opens another; so that one scenario meets no candidate of the
 * one before it, the address differs, unless it is to be the `real` one.
 */
export async function scan(phone, code, { real = false } = {}) {
  await phone.open(phone.kind === "iphone" && !real ? `${ENTRY}?${(slips += 1)}#${code}` : `${ENTRY}#${code}`);
}

/** Goes from the code to the first question, past what no scenario of this asks. */
export async function begin(phone, code) {
  await scan(phone, code);
  await phone.wait("button[data-variant=primary]|Mulai", 40, { optional: true }) ?? (await phone.wait("button[data-variant=primary]|Start", 5));
  await phone.tap("button[data-variant=primary]");
  await phone.wait("provatia-item", 60);
  await sleep(600);
}

/** The words beside the time that tell whether the answers are saved. */
export function saves(phone) {
  return phone.js(() => P.find("provatia-save-indicator").map((e) => P.text(e)).join(" ") || "nothing");
}
export function times(phone) {
  return phone.js(() => P.find("provatia-timers").map((e) => P.text(e).replace(/\n/g, " ")).join(" ") || "nothing");
}
export function notices(phone) {
  return phone.js(() => P.find("provatia-notices").map((e) => P.text(e)).join(" ") || "nothing");
}
export async function waitSaved(phone, seconds = 20) {
  const deadline = Date.now() + seconds * 1000;
  let said;
  while (Date.now() < deadline) {
    said = await saves(phone);
    if (/^(Saved|Tersimpan)/.test(said)) return said;
    await sleep(300);
  }
  return `after ${seconds} s: ${said}`;
}

/** What stands in sight while a candidate types. */
export const AROUND = {
  time: "provatia-timers",
  saved: "provatia-save-indicator",
  next: NEXT,
  previous: PREVIOUS,
  place: PLACE,
};

/** Swipes over the page until `selector` is whole in sight, as a candidate does; says how often. */
export async function reach(phone, selector, most = 14) {
  for (let swipes = 0; ; swipes += 1) {
    const box = await phone.wait(selector);
    if (box.sight === "whole" && !box.over) return swipes;
    if (swipes === most) throw new Error(`${selector} is out of sight after ${most} swipes: ${JSON.stringify(box)}`);
    const view = await phone.view();
    if (box.right > view.width + 1) await phone.swipe([0.8, 0.6], [0.25, 0.6], 300);
    else if (box.left < -1) await phone.swipe([0.25, 0.6], [0.8, 0.6], 300);
    else if (box.top > 0) await phone.swipe([0.5, 0.7], [0.5, 0.35], 300);
    else await phone.swipe([0.5, 0.4], [0.5, 0.75], 300);
  }
}

/** Presses Next, once it is in sight, and waits for another question. */
export async function next(phone) {
  const key = () => phone.js(() => P.find("provatia-item")[0]?.itemKey ?? P.text(document.body).slice(0, 80));
  const before = await key();
  const swipes = await reach(phone, NEXT);
  if (swipes > 0) phone.note(`Next came into sight after ${swipes} swipes`);
  const felt = await phone.tap(NEXT, { scroll: false });
  const deadline = Date.now() + 15000;
  while ((await key()) === before) {
    if (Date.now() > deadline) throw new Error(`Next led nowhere from ${before}: ${(await phone.words(300)).replace(/\n/g, " / ")}; the page felt ${JSON.stringify(felt.felt)}`);
    await sleep(200);
  }
  await sleep(500);
  return key();
}
export const itemKey = (phone) => phone.js(() => P.find("provatia-item")[0]?.itemKey ?? null);

/** The value the kernel holds of the response at `index`. */
export function heldAt(index, attempt) {
  const { responses } = held(attempt);
  return responses[index]?.given;
}

const LIMIT = (minutes) => `<qti-time-limits max-time="${minutes * 60}"/>`;
/** A choice, a short answer, an essay, and a choice, in Indonesian, with a time limit. */
export const usual = ({ minutes = 90, ...more } = {}) =>
  pack({
    limits: LIMIT(minutes),
    parts: [
      {
        items: {
          A: item.choice("Berapa banyak bulan yang dimiliki planet Mars?", ["Satu", "Dua", "Tiga", "Empat"], 1),
          B: item.text("Debu merah di permukaan Mars mengandung", "besi"),
          C: item.essay("Jelaskan mengapa planet Mars tampak merah dari Bumi."),
          D: item.choice("Bulan Mars yang lebih besar adalah …", ["Phobos", "Deimos"], 0),
        },
      },
    ],
    ...more,
  });
