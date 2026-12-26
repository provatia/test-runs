// How the pages look on the glass: tables, formulas, wide pictures, a passage
// beside its question, in the largest text, in the dark, sideways, and small.
import { AROUND, begin, ENTRY, itemKey, next, PLAIN, scan, usual } from "../steps.mjs";
import { item, pack, publish, sleep } from "../staff.mjs";

const rows = (count, cells) => Array.from({ length: count }, (_, row) => `<tr>${Array.from({ length: cells }, (_, cell) => (cell === 0 ? `<th scope="row">Provinsi ${row + 1}</th>` : `<td>${(1234567 * (row + 1) * cell) % 9999999}</td>`)).join("")}</tr>`).join("");
const TABLE = `<table><caption>Jumlah penduduk menurut provinsi dan tahun</caption><thead><tr><th>Provinsi</th>${[2019, 2020, 2021, 2022, 2023, 2024, 2025].map((year) => `<th scope="col">Tahun ${year}</th>`).join("")}</tr></thead><tbody>${rows(8, 8)}</tbody></table>`;
const math = (body, block = false) => `<math xmlns="http://www.w3.org/1998/Math/MathML"${block ? ' display="block"' : ""}>${body}</math>`;
const FORMULA = math(`<mrow><mi>x</mi><mo>=</mo><mfrac><mrow><mo>−</mo><mi>b</mi><mo>±</mo><msqrt><mrow><msup><mi>b</mi><mn>2</mn></msup><mo>−</mo><mn>4</mn><mi>a</mi><mi>c</mi></mrow></msqrt></mrow><mrow><mn>2</mn><mi>a</mi></mrow></mfrac></mrow>`, true);
const LONG = math(`<mrow><mi>f</mi><mo>(</mo><mi>x</mi><mo>)</mo><mo>=</mo>${Array.from({ length: 9 }, (_, power) => `<mrow><mn>${power + 11}</mn><msup><mi>x</mi><mn>${9 - power}</mn></msup></mrow>`).join("<mo>+</mo>")}<mo>+</mo><munderover><mo>∑</mo><mrow><mi>k</mi><mo>=</mo><mn>1</mn></mrow><mi>n</mi></munderover><msub><mi>a</mi><mi>k</mi></msub></mrow>`, true);
const PICTURE = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1600 500" width="1600" height="500"><rect width="1600" height="500" fill="#eef"/>${Array.from({ length: 16 }, (_, index) => `<rect x="${40 + index * 96}" y="${420 - ((index * 53) % 340)}" width="60" height="${(index * 53) % 340}" fill="#357"/><text x="${40 + index * 96}" y="450" font-size="22">${2005 + index}</text>`).join("")}<text x="40" y="40" font-size="28">Produksi beras (juta ton)</text></svg>`;
const PASSAGE = Array.from({ length: 6 }, (_, index) => `<p>Paragraf ${index + 1}. Mars adalah planet keempat dari Matahari dan planet terkecil kedua di Tata Surya. Permukaannya tampak kemerahan karena besi oksida di dalam debunya, dan dua bulannya yang kecil bergerak sangat dekat dengan planet itu.</p>`).join("");

const papers = () => pack({
  limits: `<qti-time-limits max-time="5400"/>`,
  files: { "images/beras.svg": Buffer.from(PICTURE) },
  parts: [{ items: {
    TABLE: item.choice("Provinsi mana yang penduduknya paling banyak pada tahun 2024?", ["Provinsi 1", "Provinsi 2", "Provinsi 3", "Provinsi 4"], 1, { before: TABLE }),
    FORMULA: item.choice(`Akar persamaan ${math("<mrow><msup><mi>x</mi><mn>2</mn></msup><mo>−</mo><mn>5</mn><mi>x</mi><mo>+</mo><mn>6</mn><mo>=</mo><mn>0</mn></mrow>")} adalah …`, [math("<mrow><mi>x</mi><mo>=</mo><mn>2</mn></mrow>"), math("<mfrac><mn>3</mn><mn>4</mn></mfrac>"), math("<msqrt><mn>18</mn></msqrt>"), "Tidak ada"], 1, { before: `<div>${FORMULA}</div><div>${LONG}</div>` }),
    PICTURE: item.choice("Pada tahun berapa produksi beras paling tinggi?", ["2010", "2012", "2015", "2020"], 1, { before: `<p><img src="../images/beras.svg" alt="Produksi beras menurut tahun"/></p>`, files: ["images/beras.svg"] }),
    PASSAGE: item.raw(`
  <qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="identifier"><qti-correct-response><qti-value>A</qti-value></qti-correct-response></qti-response-declaration>
  <qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float"/>
  <qti-item-body><div class="qti-layout-row"><div class="qti-layout-col6"><h3>Planet Merah</h3>${PASSAGE}</div><div class="qti-layout-col6"><qti-choice-interaction response-identifier="RESPONSE" max-choices="1"><qti-prompt>Mengapa Mars tampak kemerahan?</qti-prompt><qti-simple-choice identifier="A">Karena besi oksida di dalam debunya</qti-simple-choice><qti-simple-choice identifier="B">Karena suhunya yang tinggi</qti-simple-choice><qti-simple-choice identifier="C">Karena cahaya bulannya</qti-simple-choice></qti-choice-interaction></div></div></qti-item-body>
  <qti-response-processing template="https://purl.imsglobal.org/spec/qti/v3p0/rptemplates/match_correct.xml"/>`),
  } }],
});

/** Pictures of the page from its top to its foot, at most `limit`, and whether it is wider than the glass. */
async function whole(phone, name, limit = 3) {
  await phone.js(() => scrollTo(0, 0));
  await sleep(400);
  const view = await phone.view();
  const high = await phone.js(() => document.documentElement.scrollHeight);
  phone.note(`${name}: ${view.wide} wide on ${view.innerWidth}, ${high} high on ${view.innerHeight}`, await phone.sight(AROUND));
  const wider = await phone.js(() => P.every(document).filter((e) => P.shown(e) && e.getBoundingClientRect().right > innerWidth + 1).slice(0, 8).map((e) => `${P.describe(e)} to ${Math.round(e.getBoundingClientRect().right)}`));
  if (wider.length > 0) phone.note("reaches past the side:", wider);
  const cut = await phone.js(() => P.every(document).filter((e) => P.shown(e) && e.scrollWidth > e.clientWidth + 2 && e.clientWidth > 0 && getComputedStyle(e).overflowX !== "visible").slice(0, 8).map((e) => `${P.describe(e)} ${e.scrollWidth} in ${e.clientWidth} ${getComputedStyle(e).overflowX}`));
  if (cut.length > 0) phone.note("holds more than it shows:", cut);
  for (let part = 0; part < limit; part += 1) {
    await phone.shot(`${name}-${part + 1}`);
    const at = await phone.js(() => { const before = scrollY; scrollBy(0, innerHeight * 0.8); return [before, scrollY]; });
    await sleep(400);
    if (Math.abs(at[1] - at[0]) < 4) break;
  }
  await phone.js(() => scrollTo(0, 0));
}

async function walk(phone, name, limit) {
  const examination = await publish(papers());
  await begin(phone, examination.entries[0].code);
  for (let index = 0; index < 4; index += 1) {
    await whole(phone, `${name}-${(await itemKey(phone)).toLowerCase()}`, limit);
    if (index < 3) await next(phone);
  }
}

export async function upright(phone) {
  await walk(phone, "upright", 3);
}

/** The same table and formula, each in a region of its own that scrolls sideways: is the page as wide as the glass then? */
export async function wideInARegion(phone) {
  const examination = await publish(papers());
  await begin(phone, examination.entries[0].code);
  for (const [name, selector] of [["table", "table"], ["formula", "math[display=block]"]]) {
    const before = await phone.view();
    await phone.js((selector) => {
      for (const e of P.every(document).filter((e) => e.matches(selector))) {
        const region = document.createElement("div");
        region.style.cssText = "overflow-x:auto;max-inline-size:100%";
        region.tabIndex = 0;
        e.before(region);
        region.append(e);
      }
    }, selector);
    await sleep(700);
    const after = await phone.view();
    phone.note(`${name}: the page was ${before.wide} wide on ${before.width} and is ${after.wide} wide now, its window ${before.innerHeight} and then ${after.innerHeight} high`, await phone.sight(AROUND));
    await phone.shot(name);
    if (name === "table") {
      await phone.js(() => { P.find("provatia-navigation >> [part=next]")[0].click(); });
      await sleep(2000);
    }
  }
}

/** The largest text of the phone's settings: a plain page, the entry page, and a question. */
export async function largestText(phone) {
  await phone.open(PLAIN);
  phone.note("a plain page before", await phone.js(() => [getComputedStyle(document.body).fontSize, P.box(P.find("p")[0]).height]));
  await phone.largeText(true);
  try {
    await phone.open(`${PLAIN}?large`);
    phone.note("a plain page after", await phone.js(() => [getComputedStyle(document.body).fontSize, P.box(P.find("p")[0]).height]), await phone.view());
    await phone.shot("0-plain");
    phone.forgetPlace();
    await phone.open(`${ENTRY}?large`);
    await phone.wait("#code");
    await sleep(800);
    await phone.shot("1-entry");
    phone.note(await phone.sight({ field: "#code", description: "#description" }), await phone.js(() => getComputedStyle(document.documentElement).fontSize));
    await walk(phone, "2-large", 2);
  } finally {
    await phone.largeText(false);
    phone.forgetPlace();
  }
}

/** The phone in the dark. */
export async function dark(phone) {
  await phone.dark(true);
  try {
    const examination = await publish(papers());
    await phone.open(PLAIN);
    await sleep(500);
    await phone.shot("0-plain");
    await scan(phone, examination.entries[0].code);
    await phone.wait("button[data-variant=primary]", 40);
    await sleep(500);
    phone.note("the page is asked for dark colours:", await phone.js(() => [matchMedia("(prefers-color-scheme: dark)").matches, getComputedStyle(document.body).backgroundColor, getComputedStyle(document.documentElement).colorScheme]));
    await phone.shot("1-start");
    await phone.tap("button[data-variant=primary]");
    await phone.wait("provatia-item", 60);
    await sleep(800);
    await phone.shot("2-question");
  } finally {
    await phone.dark(false);
  }
}

/** The phone on its side, with its notch and the bar at its foot. */
export async function sideways(phone) {
  const examination = await publish(papers());
  await begin(phone, examination.entries[0].code);
  await phone.rotate(true);
  try {
    for (let index = 0; index < 4; index += 1) {
      await whole(phone, `${(await itemKey(phone)).toLowerCase()}`, 2);
      if (index < 3) await next(phone);
    }
  } finally {
    await phone.rotate(false);
  }
}

/** The page's own support for large text, and Safari's or Chrome's zoom of the page by two fingers. */
export async function pinched(phone) {
  const examination = await publish(usual());
  await begin(phone, examination.entries[0].code);
  await phone.pinch(1.8);
  await sleep(900);
  phone.note("pinched", await phone.view(), await phone.sight(AROUND));
  await phone.shot("1-pinched");
  await phone.swipe([0.8, 0.5], [0.3, 0.4], 300);
  phone.note("moved", await phone.view(), await phone.sight(AROUND));
  await phone.shot("2-moved");
}

/** The size of the letters as the glass shows them, upright and on its side: a browser may make those of a passage larger than its heading. */
export async function lettersOnItsSide(phone) {
  const passage = "<div><h2>Planet Merah</h2>" + Array.from({ length: 6 }, (_, at) => `<p>Paragraf ${at + 1}. Mars adalah planet keempat dari Matahari dan planet terkecil kedua di Tata Surya, dan debunya mengandung besi.</p>`).join("") + "</div>";
  const examination = await publish(pack({ parts: [{ items: { A: item.choice("Mengapa Mars tampak merah?", ["Karena besi di dalam debunya yang sudah berkarat", "Karena suhunya"], 0, { before: passage }), B: item.choice("Lanjut?", ["Ya", "Tidak"]) } }] }));
  await begin(phone, examination.entries[0].code);
  // The width of a word tells the size of its letters, whatever the style says.
  const widths = () => phone.js(() => {
    const told = {};
    for (const [name, word] of [["heading", "Planet Merah"], ["passage", "Paragraf"], ["question", "Mengapa"], ["choice", "Karena"], ["tool", "Sorot"], ["count", "dijawab"], ["next", "Lanjut"]]) {
      for (const root of [document, ...P.every(document).map((e) => e.shadowRoot).filter(Boolean)]) {
        const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT);
        for (let node = walker.nextNode(); node && told[name] === undefined; node = walker.nextNode()) {
          const at = node.data.indexOf(word);
          if (at < 0 || /^(STYLE|SCRIPT)$/.test(node.parentElement?.tagName)) continue;
          const range = document.createRange();
          range.setStart(node, at);
          range.setEnd(node, at + word.length);
          const { width, height } = range.getBoundingClientRect();
          if (width > 1) told[name] = `${width.toFixed(1)} wide, ${height.toFixed(1)} high, style ${getComputedStyle(node.parentElement).fontSize}`;
        }
      }
    }
    return told;
  });
  phone.note("upright", await widths());
  await phone.rotate(true);
  try {
    await sleep(1200);
    phone.note("on its side", await widths(), await phone.view());
    await phone.shot("1-on-its-side");
    await phone.js(() => document.documentElement.style.setProperty("-webkit-text-size-adjust", "100%"));
    await sleep(700);
    phone.note("on its side, with text-size-adjust 100%", await widths());
    await phone.shot("2-with-the-mend");
  } finally {
    await phone.rotate(false);
  }
}
