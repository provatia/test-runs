/** The QR code of a two-step verification key, for an authenticator app. */
import { generate } from "lean-qr";
import { toSvgDataURL } from "lean-qr/extras/svg";

/**
 * The image of the QR code of `keyUri`, black on white with a margin of 4
 * modules: the code's own colours, which an authenticator's camera reads
 * whatever the theme's variant.
 */
export function qrCodeImage(keyUri: string): string {
  return toSvgDataURL(generate(keyUri), {
    on: "black",
    off: "white",
    pad: 4,
  });
}
