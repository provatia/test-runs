/** The names of the primitive tokens. */
const PRIMITIVES = /--provatia-primitive-[a-z0-9-]+/g;

/**
 * The primitives a page still declares: the player multiplies the font
 * sizes by the size of text a candidate asks for.
 */
const KEPT = "--provatia-primitive-font-size-";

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
        const missing = code
          .match(PRIMITIVES)
          ?.find((name) => !name.startsWith(KEPT));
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
            return name.startsWith(KEPT) ? declaration : "";
          },
        )
        .replaceAll(
          /var\((--provatia-primitive-[a-z0-9-]+)\)/g,
          (reference, name: string) =>
            name.startsWith(KEPT) ? reference : (values.get(name) ?? reference),
        );
    },
  },
};
