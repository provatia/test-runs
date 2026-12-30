/** Workbooks as Excel saves them. */
import { writeArchive } from "../../../src/spreadsheets/zip.ts";

/** The namespace of what a workbook holds, as an attribute. */
export const MAIN =
  'xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"';

/**
 * A workbook as Excel saves it, whose first sheet that is shown holds `rows`,
 * with the files `others`.
 */
export function savedWorkbook(
  rows: string,
  others: Readonly<Record<string, string>>,
): Promise<Blob> {
  const relationships =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
  const files = {
    "xl/workbook.xml": `<workbook ${MAIN} xmlns:r="${relationships}"><sheets><sheet name="Pilihan" sheetId="2" state="hidden" r:id="rId2"/><sheet name="X-1" sheetId="7" r:id="rId3"/><sheet name="X-2" sheetId="1" r:id="rId1"/><sheet name="Sheet3" sheetId="3" r:id="rId4"/></sheets></workbook>`,
    "xl/_rels/workbook.xml.rels": `<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Target="worksheets/sheet1.xml"/><Relationship Id="rId2" Target="worksheets/sheet1.xml"/><Relationship Id="rId3" Target="/xl/worksheets/sheet9.xml"/><Relationship Id="rId4" Target="worksheets/sheet3.xml"/></Relationships>`,
    "xl/worksheets/sheet1.xml": `<worksheet ${MAIN}><sheetData><row r="1"><c r="A1"><v>1</v></c></row></sheetData></worksheet>`,
    "xl/worksheets/sheet3.xml": `<worksheet ${MAIN}><sheetData/></worksheet>`,
    "xl/worksheets/sheet9.xml": `<worksheet ${MAIN}><sheetData>${rows}</sheetData></worksheet>`,
    ...others,
  };
  return writeArchive(
    Object.entries(files).map(([path, text]) => ({ path, text: [text] })),
    "",
  );
}
