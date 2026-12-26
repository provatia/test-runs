// The first look: whether the page is read, the glass is touched where it is
// meant, and how the keyboard lies.
import { entryOf, PLAIN } from "../steps.mjs";
import { sleep } from "../staff.mjs";

export async function plain(phone) {
  await phone.open(PLAIN);
  phone.note(await phone.js(() => [navigator.userAgent, navigator.languages, screen.width, screen.height, devicePixelRatio]));
  phone.note(await phone.view());
  await phone.shot("page");
  await phone.calibrate();
  phone.note(await phone.tap("#plain"));
  await sleep(1500);
  phone.note("keyboard shown", await phone.keyboardShown());
  phone.note(await phone.view());
  await phone.shot("keyboard");
  if (phone.kind === "iphone") {
    const keys = await phone.readKeys("letters");
    phone.note(Object.fromEntries(keys));
    phone.note((await phone.native(/.*/, /Button|TextField|Other/)).filter(({ width }) => width > 0).map(({ type, name, label, x, y, width, height }) => `${type} ${name}|${label} ${x},${y} ${width}x${height}`).slice(0, 80));
  }
  await phone.type("bulan 12 itu, ya");
  await sleep(500);
  phone.note("typed", await phone.js(() => P.find("#plain")[0].value));
  await phone.shot("typed");
  await phone.hideKeyboard();
  await phone.shot("hidden");
  phone.note("keyboard shown", await phone.keyboardShown());
}

export async function entry(phone) {
  await phone.open(entryOf(phone));
  await phone.wait("#code");
  await sleep(800);
  phone.note(await phone.words());
  phone.note("keyboard shown at once", await phone.keyboardShown(), await phone.view());
  await phone.shot("page");
  const loaded = () => phone.js(() => {
    const [{ domContentLoadedEventEnd, loadEventEnd }] = performance.getEntriesByType("navigation");
    return `read ${Math.round(performance.now())} ms after it began: built after ${Math.round(domContentLoadedEventEnd)}, loaded after ${Math.round(loadEventEnd)}, ${document.readyState}`;
  });
  phone.note(await loaded());
  await sleep(9000);
  await phone.shot("page-9-s-later");
  phone.note(await loaded());
  await phone.tap("#code");
  await sleep(1500);
  phone.note(await phone.sight({ field: "#code", description: "#description" }));
  await phone.shot("keyboard");
}
