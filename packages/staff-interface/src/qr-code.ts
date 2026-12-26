/** The QR codes of the staff interface: of a two-step verification key, and of the link on a slip. */
import { generate } from "lean-qr";
import { toSvgDataURL } from "lean-qr/extras/svg";

/**
 * The image of the QR code of `address`, black on white, the code's own
 * colours, which a camera reads whatever the theme's variant.
 */
export function qrCodeImage(address: string): string {
  return toSvgDataURL(generate(address), { on: "black", off: "white" });
}
