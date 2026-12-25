import {
  COMPANION_TOOLS,
  MOONS,
  OPERATIONS,
  OPERATIONS_LINEAR,
  PORTABLE,
  PORTABLE_LINEAR,
  PORTABLE_SIMULTANEOUS,
  SAMPLE,
  SAMPLE_SIMULTANEOUS,
} from "@provatia/kernel-testing/management";
import { kernelTestSetup } from "@provatia/kernel-testing/setup";

/** A PNP document holding `content`, its supports and support sets. */
function pnpDocument(content: string): string {
  return `<access-for-all-pnp xmlns="http://www.imsglobal.org/xsd/qti/qtiv3p0/imsafa3p0pnp_v1p0">${content}</access-for-all-pnp>`;
}

/** A PNP document whose interface language is Indonesian. */
const INDONESIAN_INTERFACE = pnpDocument(
  '<language-of-interface xml:lang="id"/>',
);

export default kernelTestSetup([
  "completion",
  "without-breaks",
  { name: "every-interaction", testPackage: SAMPLE },
  "ending",
  "submission",
  "events",
  "unloadable",
  "replaced",
  "replacing",
  "moved",
  "configured",
  "opened-offline",
  "feedback-again",
  "failed-move",
  "refused-later",
  "theme",
  "themed-variant",
  "unmarked",
  "indonesian",
  "malay",
  { name: "indonesian-interface", pnpDocument: INDONESIAN_INTERFACE },
  {
    name: "indonesian-interface-waiting",
    pnpDocument: INDONESIAN_INTERFACE,
  },
  {
    name: "indonesian-interface-first-words",
    pnpDocument: INDONESIAN_INTERFACE,
  },
  {
    name: "indonesian-interface-slow-opening",
    pnpDocument: INDONESIAN_INTERFACE,
  },
  "indonesian-browser",
  "indonesian-language",
  {
    name: "indonesian-interface-english-host",
    pnpDocument: INDONESIAN_INTERFACE,
  },
  {
    name: "japanese-interface",
    pnpDocument: pnpDocument('<language-of-interface xml:lang="ja"/>'),
  },
  {
    name: "line-reader-active",
    pnpDocument: pnpDocument(
      "<line-reader/><activate-at-initialization-set><line-reader/></activate-at-initialization-set>",
    ),
  },
  {
    name: "magnification-offered",
    pnpDocument: pnpDocument(
      '<magnification><all-content zoom-amount="2"/></magnification><activate-as-option-set><magnification/></activate-as-option-set>',
    ),
  },
  {
    name: "text-appearance-offered",
    pnpDocument: pnpDocument(
      "<text-appearance><font-size>18</font-size><background-color>#000000</background-color></text-appearance><activate-as-option-set><text-appearance/></activate-as-option-set>",
    ),
  },
  {
    name: "magnification-mentioned",
    pnpDocument: pnpDocument(
      '<magnification><all-content zoom-amount="2"/></magnification>',
    ),
  },
  {
    name: "spoken-prohibited",
    pnpDocument: pnpDocument(
      "<spoken><reading-type>computer-read-aloud</reading-type><link-indication>none</link-indication><typing-echo>none</typing-echo></spoken><activate-as-option-set><spoken/></activate-as-option-set><prohibit-set><spoken/></prohibit-set>",
    ),
  },
  "unrequested",
  {
    name: "spoken-screen-reader",
    pnpDocument: pnpDocument(
      "<spoken><reading-type/><link-indication>none</link-indication><typing-echo>none</typing-echo></spoken><activate-at-initialization-set><spoken/></activate-at-initialization-set>",
    ),
  },
  {
    name: "read-aloud-offered",
    pnpDocument: pnpDocument(
      "<spoken><reading-type>computer-read-aloud</reading-type><link-indication>none</link-indication><typing-echo>none</typing-echo></spoken><activate-as-option-set><spoken/></activate-as-option-set>",
    ),
  },
  { name: "tools-declared", testPackage: COMPANION_TOOLS },
  { name: "tools-withdrawn", testPackage: COMPANION_TOOLS },
  { name: "tools-unsupplied", testPackage: COMPANION_TOOLS },
  { name: "tools-spell-checking-unrequested", testPackage: COMPANION_TOOLS },
  { name: "tools-renewed", testPackage: COMPANION_TOOLS },
  {
    name: "tools-spell-checking",
    testPackage: COMPANION_TOOLS,
    pnpDocument: pnpDocument(
      "<spell-checker-on-screen/><activate-at-initialization-set><spell-checker-on-screen/></activate-at-initialization-set>",
    ),
  },
  {
    name: "tools-spell-checking-prohibited",
    testPackage: COMPANION_TOOLS,
    pnpDocument: pnpDocument(
      "<spell-checker-on-screen/><activate-as-option-set><spell-checker-on-screen/></activate-as-option-set><prohibit-set><spell-checker-on-screen/></prohibit-set>",
    ),
  },
  {
    name: "notes-active",
    pnpDocument: pnpDocument(
      "<note-taking-on-screen/><activate-at-initialization-set><note-taking-on-screen/></activate-at-initialization-set>",
    ),
  },
  {
    name: "calculator-assigned",
    pnpDocument: pnpDocument(
      '<calculator-on-screen calculator-type="scientific"/><activate-at-initialization-set><calculator-on-screen/></activate-at-initialization-set>',
    ),
  },
  {
    name: "high-contrast-active",
    pnpDocument: pnpDocument(
      "<high-contrast/><activate-at-initialization-set><high-contrast/></activate-at-initialization-set>",
    ),
  },
  "suspension",
  "connection",
  "shown-again",
  "list",
  "list-elsewhere",
  "flagged",
  "instructions",
  "chosen-labels",
  "checked",
  "part-end",
  "part-held",
  "held",
  "held-end",
  "offline-next",
  "offline-end",
  "minimum-time-end",
  "minimum-time-move",
  { name: "linear-end", testPackage: OPERATIONS_LINEAR },
  "page-last",
  "passed-over",
  "answered-after",
  "default-kept",
  "unreadable",
  "covered",
  { name: "answer-required", testPackage: OPERATIONS_LINEAR },
  "information",
  "closed",
  "components",
  "replaced-renderer",
  "dialogs",
  "unsent",
  {
    name: "dialogs-presented",
    pnpDocument: pnpDocument(
      "<linguistic-guidance/><text-appearance><font-size>18</font-size><font-color>#FFFF00</font-color><background-color>#000000</background-color></text-appearance><activate-at-initialization-set><linguistic-guidance/><text-appearance/></activate-at-initialization-set>",
    ),
  },
  "regions",
  "regions-check",
  "bar",
  {
    name: "tools-before-end",
    pnpDocument: pnpDocument(
      "<text-appearance><font-size>14</font-size></text-appearance><line-reader/><activate-as-option-set><text-appearance/><line-reader/></activate-as-option-set>",
    ),
  },
  { name: "commenting", testPackage: OPERATIONS },
  { name: "commenting-moving-on", testPackage: OPERATIONS },
  { name: "commenting-after-end", testPackage: OPERATIONS },
  { name: "validated", testPackage: OPERATIONS },
  { name: "validated-moving-on", testPackage: OPERATIONS_LINEAR },
  { name: "review-none", testPackage: OPERATIONS, reviewPolicy: "none" },
  {
    name: "review-responses",
    testPackage: OPERATIONS,
    reviewPolicy: "responses",
  },
  {
    name: "review-solutions",
    testPackage: OPERATIONS,
    reviewPolicy: "responses_and_solutions",
  },
  {
    name: "review-supports",
    testPackage: OPERATIONS,
    reviewPolicy: "responses",
    pnpDocument: pnpDocument(
      '<magnification><all-content zoom-amount="2"/></magnification><glossary-on-screen/><activate-at-initialization-set><magnification/><glossary-on-screen/></activate-at-initialization-set>',
    ),
  },
  { name: "portable-responding", testPackage: PORTABLE },
  { name: "portable-done", testPackage: PORTABLE },
  { name: "portable-invalid", testPackage: PORTABLE },
  { name: "portable-invalid-moving-on", testPackage: PORTABLE_LINEAR },
  { name: "portable-invalid-empty", testPackage: PORTABLE_LINEAR },
  { name: "portable-removed", testPackage: PORTABLE },
  { name: "portable-returning", testPackage: PORTABLE },
  { name: "portable-reopened", testPackage: PORTABLE },
  { name: "portable-silent", testPackage: PORTABLE },
  { name: "portable-moved", testPackage: PORTABLE },
  { name: "portable-scored", testPackage: PORTABLE },
  { name: "portable-closed", testPackage: PORTABLE },
  {
    name: "portable-magnification-offered",
    testPackage: PORTABLE,
    pnpDocument: pnpDocument(
      '<magnification><all-content zoom-amount="2"/></magnification><activate-as-option-set><magnification/></activate-as-option-set>',
    ),
  },
  {
    name: "portable-reviewed",
    testPackage: PORTABLE,
    reviewPolicy: "responses",
  },
  { name: "guide-example", testPackage: MOONS },
  { name: "end-attempt", testPackage: SAMPLE },
  { name: "typed-before-moving", testPackage: SAMPLE },
  { name: "typed-after-next", testPackage: SAMPLE },
  { name: "typed-after-closing", testPackage: SAMPLE },
  { name: "typed-after-end", testPackage: SAMPLE },
  { name: "typed-when-removed", testPackage: SAMPLE },
  { name: "closed-while-suspended", testPackage: SAMPLE },
  { name: "ended-while-suspended", testPackage: SAMPLE },
  { name: "file-after-end", testPackage: SAMPLE },
  { name: "file-beside-text", testPackage: SAMPLE },
  { name: "file-left", testPackage: SAMPLE },
  { name: "overtaken-by-the-end", testPackage: SAMPLE },
  { name: "typed-indicated", testPackage: SAMPLE },
  { name: "end-attempt-simultaneous", testPackage: SAMPLE_SIMULTANEOUS },
  { name: "portable-simultaneous", testPackage: PORTABLE_SIMULTANEOUS },
]);
