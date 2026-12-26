/**
 * The content the gallery shows of the shared CSS classes: a sample of each
 * class that `later-shared-css.ts` and `FIRST_SHARED_CSS` declare, read from
 * their rules, so that the gallery's visual tests show every class the item
 * renderer presents.
 */
import { INPUT_WIDTHS, SHARED_CSS } from "../src/content/later-shared-css.ts";
import { FIRST_SHARED_CSS } from "../src/content/shared-css.ts";

/**
 * The comment that opens each section of `SHARED_CSS`, such as `/* 2.3 Margin
 * CSS *\/`: the number of the section of the shared vocabulary whose classes
 * follow it.
 */
const SECTION_HEADING = /\/\* (2\.\d+) [^*]+\*\//g;

/** A class in a selector, such as `.qti-margin-3`. */
const CLASS = /\.(qti-[\w-]+)/g;

/**
 * Markup that shows a class: `sample` gives the markup for the class
 * `name`, which `pattern` matches.
 */
interface Template {
  readonly pattern: RegExp;
  readonly sample: (name: string) => string;
}

/** `content`, the sample of the class `name`, in an inline-block well. */
function inline(name: string, content: string): string {
  return `<div class="qti-well qti-display-inline-block qti-valign-top qti-margin-e-2"><p class="qti-margin-t-0">${name}</p>${content}</div>`;
}

/** `content`, the sample of the class `name`, in a block well. */
function block(name: string, content: string): string {
  return `<div class="qti-well"><p class="qti-margin-t-0">${name}</p>${content}</div>`;
}

/**
 * How each kind of class is shown, the first template whose pattern
 * matches the class applying. Each sample stands in a well, named by its
 * class, with the boxes the class lays out bordered: inline-block wells
 * flow in lines, and a block well takes the width of the item, where the
 * class sizes or places a box against that width.
 */
const TEMPLATES: readonly Template[] = [
  {
    pattern: /^qti-(?:display-[\w-]+|hidden|visually-hidden)$/,
    sample: (name) =>
      inline(
        name,
        `Earth <span class="qti-bordered ${name}">Mars</span><span class="qti-bordered ${name}">Venus</span> Mercury`,
      ),
  },
  {
    // A class of a flex container, or of an item in it: the container and
    // its first item both take the class.
    pattern: /^qti-flex-[\w-]+$/,
    sample: (name) =>
      inline(
        name,
        `<div class="qti-display-flex qti-width-40 qti-bordered ${name}"><span class="qti-bordered ${name}">Mars</span><span class="qti-bordered">Venus</span></div>`,
      ),
  },
  {
    // In a flex container, whose free space an auto margin takes on both
    // axes, before a word that an end margin moves.
    pattern: /^qti-margin-[\w-]+$/,
    sample: (name) =>
      inline(
        name,
        `<div class="qti-display-flex qti-width-48 qti-height-32 qti-bordered"><span class="qti-bordered ${name}">Mars</span><span class="qti-bordered">Venus</span></div>`,
      ),
  },
  {
    pattern: /^qti-padding-[\w-]+$/,
    sample: (name) =>
      inline(
        name,
        `<span class="qti-display-inline-block qti-bordered ${name}">Mars</span>`,
      ),
  },
  {
    pattern: /^qti-align-[\w-]+$/,
    sample: (name) =>
      block(name, `<p class="qti-margin-0 qti-bordered ${name}">Mars</p>`),
  },
  {
    // Beside a box taller than the line, which sets the line's height.
    pattern: /^qti-valign-[\w-]+$/,
    sample: (name) =>
      inline(
        name,
        `<span class="qti-display-inline-block qti-width-2 qti-height-12 qti-bordered"></span> <span class="qti-bordered ${name}">Mars</span> Venus`,
      ),
  },
  {
    // In a column of the greatest height, which a fraction takes a part of.
    pattern: /^qti-height-[\w-]+$/,
    sample: (name) =>
      inline(
        name,
        `<div class="qti-height-96 qti-width-12 qti-bordered"><div class="qti-width-full qti-bordered ${name}"></div></div>`,
      ),
  },
  {
    // In a flex container, whose item shrinks where the item is narrower
    // than the class, so that a narrow screen scrolls nothing horizontally.
    pattern: /^qti-(?:width-[\w-]+|fullwidth)$/,
    sample: (name) =>
      block(
        name,
        `<div class="qti-display-flex"><div class="qti-height-4 qti-bordered ${name}"></div></div>`,
      ),
  },
  {
    pattern: /^qti-text-indent-[\w-]+$/,
    sample: (name) =>
      block(
        name,
        `<p class="qti-margin-0 qti-bordered ${name}">Mars is the fourth planet from the Sun.</p>`,
      ),
  },
  {
    pattern: /^qti-list-style-type-[\w-]+$/,
    sample: (name) =>
      inline(
        name,
        `<ol class="qti-margin-0 ${name}"><li>Mars</li><li>Venus</li><li>Earth</li></ol>`,
      ),
  },
  {
    // A row of two columns of six.
    pattern: /^qti-layout-row$/,
    sample: (name) =>
      block(
        name,
        `<div class="${name}"><div class="qti-layout-col6 qti-bordered">Mars</div><div class="qti-layout-col6 qti-bordered">Venus</div></div>`,
      ),
  },
  {
    pattern: /^qti-layout-col\d+$/,
    sample: (name) =>
      block(
        name,
        `<div class="qti-layout-row"><div class="${name} qti-bordered">Mars</div></div>`,
      ),
  },
  {
    // A column of one, offset, first in its row and after a column of one,
    // where the offset takes the gap between columns too.
    pattern: /^qti-layout-offset\d+$/,
    sample: (name) =>
      block(
        name,
        `<div class="qti-layout-row"><div class="qti-layout-col1 ${name} qti-bordered">Mars</div></div><div class="qti-layout-row"><div class="qti-layout-col1 qti-bordered">Mars</div><div class="qti-layout-col1 ${name} qti-bordered">Venus</div></div>`,
      ),
  },
  {
    pattern: /^qti-(?:underline|italic)$/,
    sample: (name) =>
      inline(name, `Earth <span class="${name}">Mars</span> Venus`),
  },
  {
    pattern: /^qti-writing-mode-[\w-]+$/,
    sample: (name) =>
      inline(
        name,
        `<p class="qti-margin-0 qti-height-24 qti-bordered ${name}">Mars and Venus</p>`,
      ),
  },
  {
    // A float before text, and a box after two floats that it may clear.
    pattern: /^qti-float-(?:left|right|none)$/,
    sample: (name) =>
      inline(
        name,
        `<div class="qti-width-40 qti-bordered"><span class="qti-bordered ${name}">Mars</span> Venus and Earth stand beside it.</div>`,
      ),
  },
  {
    pattern: /^qti-float-clearfix$/,
    sample: (name) =>
      inline(
        name,
        `<div class="qti-width-40 qti-bordered ${name}"><span class="qti-float-left qti-height-12 qti-bordered">Mars</span>Venus</div>`,
      ),
  },
  {
    pattern: /^qti-float-clear-[\w-]+$/,
    sample: (name) =>
      inline(
        name,
        `<div class="qti-width-40 qti-float-clearfix qti-bordered"><span class="qti-float-left qti-height-12 qti-bordered">Mars</span><span class="qti-float-right qti-height-20 qti-bordered">Venus</span><div class="qti-bordered ${name}">Earth</div></div>`,
      ),
  },
  {
    pattern: /^qti-text-orientation-[\w-]+$/,
    sample: (name) =>
      inline(
        name,
        `<p class="qti-margin-0 qti-height-24 qti-writing-mode-vertical-rl qti-bordered"><span class="${name}">MARS</span> 42</p>`,
      ),
  },
  {
    pattern: /^qti-text-combine-upright-[\w-]+$/,
    sample: (name) =>
      inline(
        name,
        `<p class="qti-margin-0 qti-height-24 qti-writing-mode-vertical-rl qti-bordered">Mars <span class="${name}">42</span></p>`,
      ),
  },
  {
    pattern: /^qti-input-width-\d+$/,
    sample: (name) =>
      block(
        name,
        `Mars is the <span class="qti-display-inline-block qti-bordered ${name}">4</span>th planet.`,
      ),
  },
];

/** The classes the selectors of `rules` name, in order, each once. */
function classesOf(rules: string): string[] {
  return [
    ...new Set(Array.from(rules.matchAll(CLASS), ([, name]) => name ?? "")),
  ];
}

/**
 * The classes of each section of the rules `text`, by the number of the
 * section, such as `2.3`.
 */
function sections(text: string): Map<string, string[]> {
  const headings = [...text.matchAll(SECTION_HEADING)];
  return new Map(
    headings.map((heading, index) => [
      heading[1] ?? "",
      classesOf(text.slice(heading.index, headings[index + 1]?.index)),
    ]),
  );
}

/**
 * The samples of `classes`. A class no template matches has no sample, an
 * error that fails the gallery's build and the tests that import it.
 */
function samplesOf(classes: readonly string[]): string {
  return classes
    .map((name) => {
      const template = TEMPLATES.find(({ pattern }) => pattern.test(name));
      if (template === undefined) {
        throw new Error(`no template shows the class ${name}`);
      }
      return template.sample(name);
    })
    .join("");
}

/**
 * The samples of the classes of the section `section` of the shared CSS,
 * such as `2.3`, in the order the modules declare them.
 */
export function sharedCssSamples(section: string): string {
  const classes = [SHARED_CSS, FIRST_SHARED_CSS].flatMap(
    ({ cssText }) => sections(cssText).get(section) ?? [],
  );
  if (classes.length === 0) {
    throw new Error(`the shared CSS has no section ${section}`);
  }
  return samplesOf(classes);
}

/** The samples of the classes of `INPUT_WIDTHS`. */
export function inputWidthSamples(): string {
  return samplesOf(classesOf(INPUT_WIDTHS.cssText));
}
