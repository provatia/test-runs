/**
 * Fails when a component takes a colour, a size, or a duration from
 * anywhere but a design token (`specs/player/design-system` "Design
 * tokens"), in the stylesheets and the `css` templates of `packages/`, and
 * in the stylesheet of the LTI tool's pages:
 *
 * - a value holds a literal of one, a size of text in per cent, or a custom
 *   property that is no semantic or component token;
 * - a custom property is declared, which `@provatia/tokens` alone does, but one
 *   of its tokens that takes the value of another;
 * - an outline is drawn, the ring of the focus, which its parts `focus`,
 *   `frame`, and `cover` alone draw, but around the words of a highlight being chosen;
 * - an element is given a style anywhere else;
 * - a control, a dialog, or a table of the player or of an interface of the
 *   assessment platform wears no part of `@provatia/tokens`, or a `select`
 *   stands outside the part that draws its chevron: it would look like none
 *   of the others.
 *
 * The modules of `DOCUMENT_STYLES` are left out: their values are those a
 * document states.
 *
 * Usage: `pnpm check-component-styles`, after `pnpm build`.
 */
import {
  type Finding,
  placeOf,
  read,
  report,
  type RepositoryFile,
  repositoryFiles,
  without,
} from "./lib/workspace.ts";

/** A comment of CSS or TypeScript. */
const COMMENT = /\/\*[\s\S]*?\*\//g;

/**
 * The modules of the shared CSS classes of QTI 3, of the lines and alignments
 * that a formula states, of the shape that a picture declares, of the
 * presentation a candidate's PNP document asks for, and of how the words of a
 * pasted document look.
 */
const DOCUMENT_STYLES =
  /\/(?:(?:later-)?shared-css|drawn-mathml|declared-shape|accessibility\/pnp-presentation|question\/looks)\.ts$/;

/** A reference to a semantic or component token; its name is the group. */
const TOKEN = /var\(\s*(--provatia-(?:semantic|component)-[a-z0-9-]+)\s*\)/g;

/** The files that draw the ring of the focus, or one of the same look. */
const RINGS =
  /^packages\/(?:tokens\/src\/parts\/(?:focus|frame|cover)\.css|player-components\/src\/highlights\/highlights\.ts)$/;

/** What one file alone may hold, by the end of its path, and no token gives. */
const HELD_BY_ONE: readonly (readonly [string, string | RegExp])[] = [
  // The frame is as high as the viewport, by which its content sizes itself.
  ["/portable-custom-interaction.ts", "100vh"],
  // The headings that stay in sight have three lines at the most, each as high
  // as the size and the language of its text make it.
  ["/match-interaction.ts", "3lh"],
  // The form of a mark is at most as high, beside an essay that is higher.
  ["/examinations/examinations.css", "100vh"],
  // A popover is at most as high and as wide, within what the bars of a phone's
  // browser leave.
  ["/staff-interface/src/components/popover.css", /\b100dv[hw]\b/g],
  // What stays in place as a page scrolls is as high as the rows that its words
  // need, which `in-place.ts` measures.
  [
    "/staff-interface/src/staff.css",
    /var\(--staff-(?:bar|foot|refusal|sum)(?:, 0%)?\)/g,
  ],
];

/**
 * What a value may not hold once its tokens are taken out. `currentColor` is
 * none of it: it is the token that gives the text its colour.
 */
const LITERAL =
  /#[0-9a-f]{3,8}\b|\b(?:rgb|hsl|hwb|lab|lch|oklab|oklch|color|color-mix|var|env)a?\(|[\d.]+(?:px|r?em|ex|r?ch|cap|r?lh|ic|[sld]?v[wh]|[sld]?v(?:min|max|b|i)|cq\w+|cm|mm|q|in|p[tc]|m?s|deg|rad|turn)\b|\b(?:black|white|gr[ae]y|silver|red|green|blue|yellow|orange|purple)\b/i;

/** A style given outside a stylesheet. */
const STYLE_ELSEWHERE =
  /\bstyle=|\.style\b|\bunsafeCSS\b|setAttribute\(\s*"style"/g;

/** The stylesheets `file` holds: the file, or its `css` templates. */
function stylesheets({ path, text }: RepositoryFile): string {
  if (path.endsWith(".css")) {
    return text;
  }
  // Everything else is blanked, so that a place in the text stays its own.
  let end = 0;
  let found = "";
  for (const { index, 0: template } of text.matchAll(/\bcss`[^`]*`/g)) {
    found +=
      without(/\S+/g, text.slice(end, index)) +
      template.replace("css`", "    ").replace("`", ";");
    end = index + template.length;
  }
  return found;
}

/** An element that a part draws, with its attributes. */
const DRAWN =
  /<(button|select|input|textarea|dialog|table)\b(?:=>|[^<>]|<(?![a-z/]))*/g;

/** The drawn elements that wear no part, by what tells them, each with why. */
const PARTLESS: readonly (readonly [RegExp, string])[] = [
  [/type="range"/, "the browser draws a range, in the accent colour"],
  [/type="file"\s+hidden/, "a button that wears one opens the hidden input"],
  [/\{\.\.\./, "it is given its class with its other attributes"],
];

/** The controls, dialogs, and tables of `file` that wear no part. */
export function partFindings({ path, text }: RepositoryFile): Finding[] {
  // The examples of the comments are a host's own.
  const code = without(COMMENT, text);
  return [
    ...code.matchAll(DRAWN).flatMap(({ index, 0: tag, 1: name = "" }) => {
      const around = code.slice(code.lastIndexOf("<", index - 1), index);
      const message = !/\bclass(?:Name)?=[^=]*?\bprovatia-/.test(tag)
        ? PARTLESS.some(([told]) => told.test(tag))
          ? undefined
          : `the ${name} wears no part of @provatia/tokens`
        : name === "select" && !around.includes("provatia-select")
          ? "the select stands in no provatia-select"
          : undefined;
      return message === undefined
        ? []
        : [{ place: placeOf({ path, text }, index), message }];
    }),
  ];
}

/** The styles of `file` that no token of `tokens` gives. */
export function styleFindings(
  file: RepositoryFile,
  tokens: ReadonlySet<string>,
): Finding[] {
  const css = without(COMMENT, stylesheets(file));
  const [, held = ""] =
    HELD_BY_ONE.find(([path]) => file.path.endsWith(path)) ?? [];
  const declarations = css.matchAll(
    /(?<=[{;]\s*)([a-z-]+)\s*:\s*([^;{}]+)(?=[;}])/g,
  );
  return [
    ...declarations.flatMap(({ index, 1: property = "", 2: value = "" }) => {
      const rest = value
        .replace(TOKEN, (reference, name: string) =>
          tokens.has(name) ? "" : reference,
        )
        .replaceAll(held, "");
      const literal =
        LITERAL.exec(rest)?.[0] ??
        (/^(?:font|font-size|line-height)$/.exec(property) &&
          /(?!0(?:\s|$))[\d.]+%?/.exec(rest)?.[0]);
      const isToken = tokens.has(property) && rest.trim() === "";
      const message = property.startsWith("--")
        ? !isToken && `${property} is declared outside @provatia/tokens`
        : property === "outline" &&
            value.trim() !== "none" &&
            !RINGS.test(file.path)
          ? "outline is drawn outside the parts focus and frame of @provatia/tokens"
          : literal && `${property} holds ${literal}, and no design token`;
      return message ? [{ place: placeOf(file, index), message }] : [];
    }),
    ...file.text.matchAll(STYLE_ELSEWHERE).map(({ index, 0: use }) => ({
      place: placeOf(file, index),
      message: `${use} gives a style outside a stylesheet`,
    })),
  ];
}

if (import.meta.main) {
  const tokens = new Set(
    Array.from(
      read("packages/tokens/dist/tokens.css").matchAll(
        /(--provatia-[a-z0-9-]+):/g,
      ),
      ([, token = ""]) => token,
    ),
  );
  report(
    repositoryFiles(
      /^(?:packages\/[^/]+|crates\/provatia-lti-tool)\/src\/.+\.(?:css|tsx?)$/,
    )
      .filter(({ path }) => !DOCUMENT_STYLES.test(path))
      .flatMap((file) => [
        ...styleFindings(file, tokens),
        ...partFindings(file),
      ]),
  );
}
