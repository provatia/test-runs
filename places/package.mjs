// Writes a content package with the sample's items and, in English and in
// Indonesian, one item of each thing a candidate meets who does not see: a
// passage with a table, a formula, a picture, sounds, a spoken answer, and
// things to order, to match, and to place.
// node package.mjs <package.zip> [<seconds of the short tests>]
import { readdirSync, readFileSync, writeFileSync } from "node:fs";
import { crc32 } from "node:zlib";
import { fileURLToPath } from "node:url";

const [target, seconds = "3600"] = process.argv.slice(2);
const sample = fileURLToPath(new URL("../content/sample/", import.meta.url));
const NAMESPACE = 'xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0"';
const files = new Map();
for (const entry of readdirSync(sample, { recursive: true, withFileTypes: true })) {
  if (entry.isFile()) {
    const path = `${entry.parentPath}/${entry.name}`.replaceAll("\\", "/");
    files.set(path.slice(sample.replaceAll("\\", "/").length).replace(/^\//, ""), readFileSync(path));
  }
}

/** A sound of `length` seconds, a tone that wavers. */
function sound(length) {
  const rate = 8000;
  const samples = rate * length;
  const bytes = Buffer.alloc(44 + samples);
  bytes.write("RIFF", 0);
  bytes.writeUInt32LE(36 + samples, 4);
  bytes.write("WAVEfmt ", 8);
  bytes.writeUInt32LE(16, 16);
  bytes.writeUInt16LE(1, 20);
  bytes.writeUInt16LE(1, 22);
  bytes.writeUInt32LE(rate, 24);
  bytes.writeUInt32LE(rate, 28);
  bytes.writeUInt16LE(1, 32);
  bytes.writeUInt16LE(8, 34);
  bytes.write("data", 36);
  bytes.writeUInt32LE(samples, 40);
  for (let index = 0; index < samples; index++) bytes[44 + index] = 128 + 50 * Math.sin(index / (3 + Math.sin(index / 4000)));
  return bytes;
}
files.set("own/tone.wav", sound(4));
files.set("own/modules/recording.js", Buffer.from("define(['qtiCustomInteractionContext'], () => {});\n"));
files.set(
  "own/rain.svg",
  Buffer.from(
    '<svg xmlns="http://www.w3.org/2000/svg" width="320" height="200" viewBox="0 0 320 200"><rect width="320" height="200" fill="#fff"/><rect x="40" y="120" width="50" height="60" fill="#27c"/><rect x="130" y="60" width="50" height="120" fill="#27c"/><rect x="220" y="20" width="50" height="160" fill="#27c"/></svg>',
  ),
);

const words = {
  en: {
    test: "Rain and rivers",
    reading: "The river",
    passage:
      "<h2>The river Kali Putih</h2><p>The river rises on the western slope of the mountain and reaches the sea after 42 km. In the wet season it carries ten times as much water as in the dry one.</p><table><caption>Water in the river, in cubic metres a second</caption><thead><tr><th scope=\"col\">Month</th><th scope=\"col\">Upper course</th><th scope=\"col\">Mouth</th></tr></thead><tbody><tr><th scope=\"row\">January</th><td>31</td><td>120</td></tr><tr><th scope=\"row\">August</th><td>4</td><td>12</td></tr></tbody></table>",
    readingAsked: "How much water flows at the mouth in August?",
    readingOptions: ["4 cubic metres a second", "12 cubic metres a second", "31 cubic metres a second"],
    formula: "A speed",
    formulaAsked: ["The speed is", "Write the speed in metres a second for a way of 12 m in 4 s:"],
    picture: "Rain in three months",
    pictureAlt: "A bar chart of the rain in October, November, and December: 60, 120, and 160 millimetres",
    pictureAsked: "In which month did the most rain fall?",
    pictureOptions: ["October", "November", "December"],
    heard: "A signal",
    heardAsked: "How many tones did you hear?",
    heardOptions: ["One", "Two", "None"],
    listen: "A signal you may play",
    listenText: ["The signal is", "."],
    listenAsked: "Listen to the signal. You may play it twice.",
    listenOptions: ["high", "low"],
    spoken: "A spoken answer",
    spokenAsked: "Describe a river near your home.",
    essay: "A written answer",
    essayAsked: "Why does the river carry more water in January? Write two sentences.",
    arrange: "The way of the water",
    arrangeAsked: "Put the way of the water in order.",
    arrangeOptions: ["It reaches the sea", "Rain falls on the mountain", "It gathers in a stream"],
    gaps: "Fill the gaps",
    gapsAsked: "Drag the words into the gaps.",
    gapsWords: ["rises", "falls", "reaches"],
    gapsText: ["The river ", " on the mountain and ", " the sea."],
    pairs: "Months and seasons",
    pairsAsked: "Match each month with its season.",
    pairsFrom: ["January", "August"],
    pairsTo: ["Wet season", "Dry season"],
    file: "A file",
    fileAsked: "Upload your drawing of the river as a PDF.",
  },
  id: {
    test: "Hujan dan sungai",
    reading: "Sungai",
    passage:
      "<h2>Kali Putih</h2><p>Sungai ini berhulu di lereng barat gunung dan mencapai laut setelah 42 km. Pada musim hujan airnya sepuluh kali lebih banyak daripada pada musim kemarau.</p><table><caption>Debit air sungai, dalam meter kubik per detik</caption><thead><tr><th scope=\"col\">Bulan</th><th scope=\"col\">Hulu</th><th scope=\"col\">Muara</th></tr></thead><tbody><tr><th scope=\"row\">Januari</th><td>31</td><td>120</td></tr><tr><th scope=\"row\">Agustus</th><td>4</td><td>12</td></tr></tbody></table>",
    readingAsked: "Berapa debit air di muara pada bulan Agustus?",
    readingOptions: ["4 meter kubik per detik", "12 meter kubik per detik", "31 meter kubik per detik"],
    formula: "Kecepatan",
    formulaAsked: ["Kecepatan adalah", "Tulislah kecepatan dalam meter per detik untuk jarak 12 m dalam 4 s:"],
    picture: "Hujan dalam tiga bulan",
    pictureAlt: "Diagram batang curah hujan bulan Oktober, November, dan Desember: 60, 120, dan 160 milimeter",
    pictureAsked: "Pada bulan apa hujan paling banyak turun?",
    pictureOptions: ["Oktober", "November", "Desember"],
    heard: "Sebuah sinyal",
    heardAsked: "Berapa nada yang Anda dengar?",
    heardOptions: ["Satu", "Dua", "Tidak ada"],
    listen: "Sinyal yang dapat diputar",
    listenText: ["Sinyal itu", "."],
    listenAsked: "Dengarkan sinyal. Anda boleh memutarnya dua kali.",
    listenOptions: ["tinggi", "rendah"],
    spoken: "Jawaban lisan",
    spokenAsked: "Ceritakan tentang sungai di dekat rumah Anda.",
    essay: "Jawaban tertulis",
    essayAsked: "Mengapa air sungai lebih banyak pada bulan Januari? Tulislah dua kalimat.",
    arrange: "Perjalanan air",
    arrangeAsked: "Urutkan perjalanan air.",
    arrangeOptions: ["Air mencapai laut", "Hujan turun di gunung", "Air berkumpul di anak sungai"],
    gaps: "Isilah bagian yang kosong",
    gapsAsked: "Seret kata-kata ke bagian yang kosong.",
    gapsWords: ["berhulu", "jatuh", "mencapai"],
    gapsText: ["Sungai itu ", " di gunung dan ", " laut."],
    pairs: "Bulan dan musim",
    pairsAsked: "Pasangkan setiap bulan dengan musimnya.",
    pairsFrom: ["Januari", "Agustus"],
    pairsTo: ["Musim hujan", "Musim kemarau"],
    file: "Sebuah berkas",
    fileAsked: "Unggah gambar sungai Anda sebagai PDF.",
  },
};

const declared = (identifier, cardinality, type, correct) =>
  `<qti-response-declaration identifier="${identifier}" cardinality="${cardinality}" base-type="${type}">${correct ? `<qti-correct-response>${correct.map((value) => `<qti-value>${value}</qti-value>`).join("")}</qti-correct-response>` : ""}</qti-response-declaration>`;
const choices = (options) => options.map((text, index) => `<qti-simple-choice identifier="${"ABCD"[index]}">${text}</qti-simple-choice>`).join("");
const choice = (asked, options) =>
  `<qti-choice-interaction response-identifier="RESPONSE" max-choices="1"><qti-prompt>${asked}</qti-prompt>${choices(options)}</qti-choice-interaction>`;

/** The items in `language`: the key, the title, what it declares, its body, and the files it needs. */
function items(language) {
  const w = words[language];
  const mathml = (inner) => `<math xmlns="http://www.w3.org/1998/Math/MathML">${inner}</math>`;
  return [
    ["READING", w.reading, declared("RESPONSE", "single", "identifier", ["B"]), `${w.passage}${choice(w.readingAsked, w.readingOptions)}`],
    [
      "FORMULA",
      w.formula,
      declared("RESPONSE", "single", "integer", ["3"]),
      `<p>${w.formulaAsked[0]} ${mathml("<mi>v</mi><mo>=</mo><mfrac><mi>s</mi><mi>t</mi></mfrac>")}.</p><p>${w.formulaAsked[1]} <qti-text-entry-interaction response-identifier="RESPONSE" expected-length="4"/></p>`,
    ],
    ["PICTURE", w.picture, declared("RESPONSE", "single", "identifier", ["C"]), `<p><img src="rain.svg" alt="${w.pictureAlt}" width="320" height="200"/></p>${choice(w.pictureAsked, w.pictureOptions)}`, ["own/rain.svg"]],
    [
      "HEARD",
      w.heard,
      declared("PLAYS", "single", "integer") + declared("RESPONSE", "single", "identifier", ["A"]),
      `<qti-media-interaction response-identifier="PLAYS" autostart="true" max-plays="1"><audio src="tone.wav"/></qti-media-interaction>${choice(w.heardAsked, w.heardOptions)}`,
      ["own/tone.wav"],
    ],
    [
      "LISTEN",
      w.listen,
      declared("PLAYS", "single", "integer") + declared("RESPONSE", "single", "identifier", ["A"]),
      `<qti-media-interaction response-identifier="PLAYS" autostart="false" max-plays="2"><qti-prompt>${w.listenAsked}</qti-prompt><audio src="tone.wav"/></qti-media-interaction><p>${w.listenText[0]} <qti-inline-choice-interaction response-identifier="RESPONSE">${w.listenOptions.map((text, index) => `<qti-inline-choice identifier="${"AB"[index]}">${text}</qti-inline-choice>`).join("")}</qti-inline-choice-interaction>${w.listenText[1]}</p>`,
      ["own/tone.wav"],
    ],
    [
      "SPOKEN",
      w.spoken,
      declared("RESPONSE", "single", "file"),
      `<qti-portable-custom-interaction response-identifier="RESPONSE" module="recording" custom-interaction-type-identifier="urn:provatia:interaction:recording" data-preparation-seconds="5" data-response-seconds="8"><qti-prompt>${w.spokenAsked}</qti-prompt><qti-interaction-modules><qti-interaction-module id="recording" primary-path="modules/recording"/></qti-interaction-modules><qti-interaction-markup/></qti-portable-custom-interaction>`,
      ["own/modules/recording.js"],
    ],
    ["ESSAY", w.essay, declared("RESPONSE", "single", "string"), `<qti-extended-text-interaction response-identifier="RESPONSE" expected-lines="5"><qti-prompt>${w.essayAsked}</qti-prompt></qti-extended-text-interaction>`],
    [
      "ARRANGE",
      w.arrange,
      declared("RESPONSE", "ordered", "identifier", ["B", "C", "A"]),
      `<qti-order-interaction response-identifier="RESPONSE"><qti-prompt>${w.arrangeAsked}</qti-prompt>${choices(w.arrangeOptions)}</qti-order-interaction>`,
    ],
    [
      "GAPS",
      w.gaps,
      declared("RESPONSE", "multiple", "directedPair", ["W1 GAP1", "W3 GAP2"]),
      `<qti-gap-match-interaction response-identifier="RESPONSE"><qti-prompt>${w.gapsAsked}</qti-prompt>${w.gapsWords.map((word, index) => `<qti-gap-text identifier="W${index + 1}" match-max="1">${word}</qti-gap-text>`).join("")}<p>${w.gapsText[0]}<qti-gap identifier="GAP1"/>${w.gapsText[1]}<qti-gap identifier="GAP2"/>${w.gapsText[2]}</p></qti-gap-match-interaction>`,
    ],
    [
      "PAIRS",
      w.pairs,
      declared("RESPONSE", "multiple", "directedPair", ["F1 T1", "F2 T2"]),
      `<qti-match-interaction response-identifier="RESPONSE" max-associations="2"><qti-prompt>${w.pairsAsked}</qti-prompt><qti-simple-match-set>${w.pairsFrom.map((text, index) => `<qti-simple-associable-choice identifier="F${index + 1}" match-max="1">${text}</qti-simple-associable-choice>`).join("")}</qti-simple-match-set><qti-simple-match-set>${w.pairsTo.map((text, index) => `<qti-simple-associable-choice identifier="T${index + 1}" match-max="1">${text}</qti-simple-associable-choice>`).join("")}</qti-simple-match-set></qti-match-interaction>`,
    ],
    ["FILE", w.file, declared("RESPONSE", "single", "file"), `<qti-upload-interaction response-identifier="RESPONSE" type="application/pdf"><qti-prompt>${w.fileAsked}</qti-prompt></qti-upload-interaction>`],
  ];
}

const HEAD = '<?xml version="1.0" encoding="UTF-8"?>\n';
const SCORE = '<qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float"><qti-default-value><qti-value>0</qti-value></qti-default-value></qti-outcome-declaration>';
const resources = [];
const resource = (identifier, type, path, needed) =>
  resources.push(`<resource identifier="${identifier}" type="${type}" href="${path}"><file href="${path}"/>${needed}</resource>`);
const section = (title, references) => `<qti-assessment-section identifier="S1" title="${title}" visible="true">${references}</qti-assessment-section>`;
const reference = (key, path) => `<qti-assessment-item-ref identifier="${key}" href="${path}"/>`;
const SUM = '<qti-outcome-processing><qti-set-outcome-value identifier="SCORE"><qti-sum><qti-test-variables variable-identifier="SCORE"/></qti-sum></qti-set-outcome-value></qti-outcome-processing>';

const own = {};
for (const language of ["en", "id"]) {
  own[language] = items(language).map(([key, title, declarations, body, needed = []]) => {
    const path = `own/${key.toLowerCase()}-${language}.xml`;
    const isScored = declarations.includes("qti-correct-response");
    files.set(
      path,
      Buffer.from(
        `${HEAD}<qti-assessment-item ${NAMESPACE} identifier="places-${key.toLowerCase()}-${language}" title="${title}" adaptive="false" time-dependent="false" xml:lang="${language}">${declarations}${isScored ? SCORE : ""}<qti-item-body>${body}</qti-item-body>${isScored ? '<qti-response-processing template="https://purl.imsglobal.org/spec/qti/v3p0/rptemplates/match_correct.xml"/>' : ""}</qti-assessment-item>\n`,
      ),
    );
    resource(`own-${key.toLowerCase()}-${language}`, "imsqti_item_xmlv3p0", path, needed.map((file) => `<file href="${file}"/>`).join(""));
    return [key, path];
  });
  const test = `places-${language}`;
  files.set(
    `${test}.xml`,
    Buffer.from(
      `${HEAD}<qti-assessment-test ${NAMESPACE} identifier="${test}" title="${words[language].test}" xml:lang="${language}">${SCORE}<qti-time-limits max-time="${seconds}"/><qti-test-part identifier="P1" navigation-mode="nonlinear" submission-mode="simultaneous">${section(words[language].test, own[language].map(([key, path]) => reference(key, path)).join(""))}</qti-test-part>${SUM}</qti-assessment-test>\n`,
    ),
  );
  resource(test, "imsqti_test_xmlv3p0", `${test}.xml`, own[language].map(([key]) => `<dependency identifierref="own-${key.toLowerCase()}-${language}"/>`).join(""));
}
// Every interaction of the sample, and before them what it has not: a sound
// that starts by itself and a spoken answer.
const sampleTest = String(files.get("test.xml"));
const first = own.en.filter(([key]) => ["HEARD", "SPOKEN", "FORMULA"].includes(key));
files.set(
  "every.xml",
  Buffer.from(sampleTest.replace('identifier="sample" title="Every interaction"', 'identifier="every" title="Every interaction and sound"').replace(/(<qti-assessment-section[^>]*>)/, `$1${first.map(([key, path]) => reference(key, path)).join("")}`)),
);
const manifest = String(files.get("imsmanifest.xml"));
const dependencies = manifest.match(/<resource identifier="test"[\s\S]*?<\/resource>/)[0].match(/<dependency[^>]*>/g).join("");
resource("every", "imsqti_test_xmlv3p0", "every.xml", dependencies + first.map(([key]) => `<dependency identifierref="own-${key.toLowerCase()}-en"/>`).join(""));
files.set("imsmanifest.xml", Buffer.from(manifest.replace("</resources>", `${resources.join("\n")}</resources>`)));

const parts = [];
const directory = [];
let offset = 0;
for (const [name, content] of files) {
  const path = Buffer.from(name);
  const common = Buffer.alloc(26);
  common.writeUInt16LE(20, 0);
  common.writeUInt16LE(0x0800, 2);
  common.writeUInt16LE(0x21, 8);
  common.writeUInt32LE(crc32(content), 10);
  common.writeUInt32LE(content.length, 14);
  common.writeUInt32LE(content.length, 18);
  common.writeUInt16LE(path.length, 22);
  const local = Buffer.concat([Buffer.from("PK\x03\x04", "latin1"), common, path, content]);
  const tail = Buffer.alloc(14);
  tail.writeUInt32LE(offset, 10);
  directory.push(Buffer.concat([Buffer.from("PK\x01\x02", "latin1"), Buffer.from([20, 0]), common, tail, path]));
  parts.push(local);
  offset += local.length;
}
const listed = Buffer.concat(directory);
const end = Buffer.alloc(22);
end.write("PK\x05\x06", 0, "latin1");
end.writeUInt16LE(files.size, 8);
end.writeUInt16LE(files.size, 10);
end.writeUInt32LE(listed.length, 12);
end.writeUInt32LE(offset, 16);
writeFileSync(target, Buffer.concat([...parts, listed, end]));
console.log(`${target}: ${files.size} files`);
