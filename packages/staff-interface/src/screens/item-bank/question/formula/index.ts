/** The formula editor, which loads when a formula is first opened. */
import { formulaEditorStrings } from "../../../../locales/formula-editor/strings.ts";
import { part } from "../../../../navigation/parts.tsx";
import type { FormulaEditorProps } from "./formula-editor.tsx";

export const FormulaEditor = part<FormulaEditorProps>(async (language) => {
  const [{ FormulaEditor: Loaded }] = await Promise.all([
    import("./formula-editor.tsx"),
    formulaEditorStrings.load(language),
  ]);
  return Loaded;
});
