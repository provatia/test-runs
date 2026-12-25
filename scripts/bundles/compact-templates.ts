import ts from "typescript";

/**
 * What stands for the text `text` of a template of each tag: a stylesheet
 * without its comments, and both with a space for the layout of the source.
 * A space, since one between two inline elements is shown.
 */
const COMPACTED: Readonly<Record<string, (text: string) => string>> = {
  css: (text) =>
    text.replaceAll(/\/\*[\s\S]*?\*\//g, "").replaceAll(/\s+/g, " "),
  html: (text) => text.replaceAll(/\s*\n\s*/g, " "),
};

/** The module `code` with its `css` and `html` templates compacted. */
export function compactTemplates(code: string): string {
  const source = ts.createSourceFile("module.ts", code, ts.ScriptTarget.Latest);
  const parts: string[] = [];
  let end = 0;
  const visit = (node: ts.Node): void => {
    if (ts.isTaggedTemplateExpression(node) && ts.isIdentifier(node.tag)) {
      const compacted = COMPACTED[node.tag.text];
      const { template } = node;
      const spans = ts.isTemplateExpression(template)
        ? template.templateSpans
        : [];
      const texts = ts.isTemplateExpression(template)
        ? [template.head, ...spans.map(({ literal }) => literal)]
        : [template];
      for (const [index, text] of texts.entries()) {
        const start = text.getStart(source);
        if (compacted !== undefined) {
          parts.push(
            code.slice(end, start),
            compacted(code.slice(start, text.end)),
          );
          end = text.end;
        }
        const span = spans[index];
        if (span !== undefined) {
          visit(span.expression);
        }
      }
      return;
    }
    ts.forEachChild(node, visit);
  };
  visit(source);
  return parts.join("") + code.slice(end);
}

/**
 * A plugin of Vite that takes the layout of the source, and the comments of
 * the styles, out of the templates of a bundle, which its minifier leaves as
 * they are.
 */
export const COMPACT_TEMPLATES = {
  name: "provatia-compact-templates",
  transform: {
    filter: { code: /\b(?:css|html) ?`/ },
    handler: compactTemplates,
  },
};
