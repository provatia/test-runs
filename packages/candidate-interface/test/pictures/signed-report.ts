/** A report whose examination is deleted: what its QR code still holds. */
import { generateKeyPairSync, sign } from "node:crypto";
import type { ReportKeySet } from "@provatia/platform-client";
import { type Answers, refusal } from "@provatia/platform-testing/stand-in";

import { REPORT } from "./stand-in.ts";

const ORGANIZATION = "org_0190a7e2a1b47c3d8e9f0a1b2c3d4e5f";
const KID = "0190a7e2-a1b4-7c3d-8e9f-0a1b2c3d4e5f";

const { publicKey, privateKey } = generateKeyPairSync("ed25519");
const { x = "" } = publicKey.export({ format: "jwk" });

function part(value: unknown): string {
  return Buffer.from(JSON.stringify(value)).toString("base64url");
}

/** The address that the QR code of the report holds, with its statement. */
export function addressOfReport(): string {
  const held = {
    ...REPORT,
    organization: ORGANIZATION,
    state: undefined,
    organization_name: undefined,
  };
  const input = `${part({ alg: "Ed25519", kid: KID })}.${part(held)}`;
  const signature = sign(null, Buffer.from(input), privateKey);
  return `/reports/${REPORT.number}#${input}.${signature.toString("base64url")}`;
}

/** The answers once no report has the number, and the organisation's keys. */
export const NOT_KEPT: Answers = {
  [`GET /v1/reports/${REPORT.number}`]: refusal(404, "not_found"),
  [`GET /v1/report-keys/${ORGANIZATION}`]: {
    organization_name: REPORT.organization_name,
    keys: [
      { kty: "OKP", crv: "Ed25519", alg: "Ed25519", use: "sig", kid: KID, x },
    ],
  } satisfies ReportKeySet,
};
