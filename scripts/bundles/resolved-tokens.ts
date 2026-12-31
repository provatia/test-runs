/** The names of the primitive tokens. */
const PRIMITIVES = /--provatia-primitive-[a-z0-9-]+/g;

/**
 * The primitives a page still declares: the font sizes and the line heights
 * that the player multiplies by what a candidate asks for.
 */
const KEPT = new Set(
  [
    "size-14",
    "size-16",
    "size-24",
    "size-28",
    "line-height-tight",
    "line-height-snug",
    "line-height-normal",
    "line-height-loose",
  ].map((name) => `--provatia-primitive-font-${name}`),
);

/**
 * A plugin of Vite that writes the value of each primitive token of
 * `tokens.css` where a token refers to it, and leaves the primitive out: a
 * page that no host themes reads none by its name, and they are a fifth of
 * its compressed stylesheet. A module that names one left out fails the
 * build.
 */
export const RESOLVED_TOKENS = {
  name: "provatia-resolved-tokens",
  enforce: "pre" as const,
  transform: {
    filter: { code: /--provatia-primitive-/ },
    handler(code: string, id: string) {
      if (id.endsWith("/tokens/dist/built-stylesheet.js")) {
        return undefined;
      }
      if (!id.endsWith("/tokens/dist/tokens.css")) {
        const missing = code.match(PRIMITIVES)?.find((name) => !KEPT.has(name));
        if (missing !== undefined) {
          throw new Error(
            `${id} names ${missing}, which the page does not declare`,
          );
        }
        return undefined;
      }
      const values = new Map<string, string>();
      return code
        .replaceAll(
          /\s*(--provatia-primitive-[a-z0-9-]+):\s*([^;]+);/g,
          (declaration, name: string, value: string) => {
            values.set(name, value);
            return KEPT.has(name) ? declaration : "";
          },
        )
        .replaceAll(
          /var\((--provatia-primitive-[a-z0-9-]+)\)/g,
          (reference, name: string) =>
            KEPT.has(name) ? reference : (values.get(name) ?? reference),
        );
    },
  },
};
