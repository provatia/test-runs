/**
 * What the lookup page says of a number that names no report, as of one whose
 * examination was deleted (`specs/platform/score-reports` "Number that names no
 * report"). The address in a report's QR code holds its signed statement after
 * the `#`. It is verified here in the browser, and is sent nowhere: the keys
 * are asked for by the organisation that it names.
 */
import type { Answer, ReportKeySet } from "@provatia/platform-client";

import type { Language } from "../locales/locale.ts";
import { NOT_FOUND_STRINGS } from "../locales/not-found.ts";
import type { IssuedReport } from "./report-values.ts";

/** What is said of the number, or of the statement of its report. */
export interface NotFound {
  readonly kind: "unknown" | "stated";
  readonly said: (language: Language) => string;
  /** What the statement holds, where the organisation signed it. */
  readonly report?: IssuedReport;
}

/** The payload of a statement. */
type Payload = Omit<IssuedReport, "state" | "organization_name"> & {
  readonly organization: string;
};

/** The parts of a JSON Web Signature. */
interface Signature {
  readonly kid: string;
  readonly payload: Payload;
  readonly input: string;
  readonly bytes: Uint8Array<ArrayBuffer>;
}

const UNKNOWN: NotFound = {
  kind: "unknown",
  said: (language) => NOT_FOUND_STRINGS[language].unknown,
};

/** The bytes that `part` of a signature holds in base64url. */
function bytesOf(part: string): Uint8Array<ArrayBuffer> {
  const binary = atob(part.replaceAll("-", "+").replaceAll("_", "/"));
  return Uint8Array.from(binary, (byte) => byte.charCodeAt(0));
}

/** The JSON that `part` of a signature holds. */
function jsonOf(part: string): unknown {
  return JSON.parse(new TextDecoder().decode(bytesOf(part)));
}

/**
 * The signature that `statement` is in its compact serialisation (RFC 7515,
 * section 7.1), if it is whole and of the report `number`.
 */
function signatureOf(number: string, statement: string): Signature | undefined {
  const [header = "", body = "", signature = ""] = statement.split(".");
  try {
    const { kid } = jsonOf(header) as Signature;
    const payload = jsonOf(body) as Payload;
    const bytes = bytesOf(signature);
    // An Ed25519 signature has 64 bytes (RFC 8032, section 5.1.6).
    return payload.number === number && bytes.length === 64
      ? { kid, payload, input: `${header}.${body}`, bytes }
      : undefined;
  } catch {
    return undefined;
  }
}

/** Whether the public key `x` verifies `signature`. */
async function verifies(
  { input, bytes }: Signature,
  x: string,
): Promise<boolean> {
  const { subtle } = crypto;
  const key = await subtle.importKey("raw", bytesOf(x), "Ed25519", false, [
    "verify",
  ]);
  return subtle.verify("Ed25519", key, bytes, new TextEncoder().encode(input));
}

/**
 * What is said of `number`, which names no report, where the address of the
 * page holds `hash`, by the keys of an organisation, which `readKeys` reads;
 * `undefined` where they cannot be read.
 *
 * The statement says nothing where it is of another report or cut off, its
 * organisation is removed, or the browser has no Ed25519, as Chrome before 137
 * and Safari before 17.
 */
export async function notFound(
  number: string,
  hash: string,
  readKeys: (organization: string) => Promise<Answer<ReportKeySet>>,
): Promise<NotFound | undefined> {
  const signature = signatureOf(number, hash.slice(1));
  if (signature === undefined) {
    return UNKNOWN;
  }
  const { kid, payload } = signature;
  const read = await readKeys(payload.organization);
  if (!read.ok) {
    return read.status === 404 ? UNKNOWN : undefined;
  }
  const { organization_name, keys } = read.value;
  const stated = (finding: "signed" | "notSigned" | "otherKey"): NotFound => ({
    kind: "stated",
    said: (language) => NOT_FOUND_STRINGS[language][finding](organization_name),
  });
  const key = keys.find((published) => published.kid === kid);
  if (key === undefined) {
    return stated("otherKey");
  }
  try {
    return (await verifies(signature, key.x))
      ? {
          ...stated("signed"),
          report: { ...payload, state: "issued", organization_name },
        }
      : stated("notSigned");
  } catch {
    return UNKNOWN;
  }
}
