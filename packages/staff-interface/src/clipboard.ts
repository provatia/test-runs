/**
 * Puts `text` on the clipboard, and answers whether it is there: a browser
 * may refuse, and has no clipboard for a page that is not secure.
 */
export async function copyText(text: string): Promise<boolean> {
  try {
    await navigator.clipboard.writeText(text);
    return true;
  } catch {
    return false;
  }
}
