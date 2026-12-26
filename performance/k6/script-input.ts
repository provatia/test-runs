/** What a check in Node.js gives the script in k6 that it runs. */
import type { ItemView } from "@provatia/kernel-client";

import type { Operation } from "./budgets.ts";

/** Where a script reads what its check gives it, as JSON, in its container. */
export const INPUT = "/tmp/input.json";

/** The services as k6 reaches them, inside the environment's network. */
export const ADDRESSES = {
  "kernel-1": "http://kernel-1:8080",
  "kernel-2": "http://kernel-2:8080",
  platform: "http://platform:8082",
  "platform-2": "http://platform-2:8082",
} as const;

/** A kernel instance, by its service's name. */
export type Instance = "kernel-1" | "kernel-2";

/** An attempt at an item, as its candidate's browser follows it. */
export interface Attempt extends Pick<ItemView, "item" | "revision"> {
  readonly id: string;
  /** The candidate session token. */
  readonly token: string;
}

/** What `load.ts` drives. */
export interface Load {
  readonly operation: Operation;
  readonly instances: readonly Instance[];
  /** The operations a second over every instance. */
  readonly rate: number;
  readonly seconds: number;
  /** The API credential that starts attempts. */
  readonly credential: string;
  /** A delivery of a generated test, whose items are `I1` to `I<items>`. */
  readonly delivery: string;
  readonly items: number;
  /** One for each virtual user, or none where the operation starts its own. */
  readonly attempts: readonly Attempt[];
}

/** The waiting requests `waiting-requests.ts` holds open. */
export interface Waits {
  readonly service: keyof typeof ADDRESSES;
  /** How long each waits, as its query says. */
  readonly seconds: number;
  readonly requests: readonly {
    readonly path: string;
    readonly bearerToken: string;
  }[];
}

/** The reads `reading.ts` keeps open. */
export interface Reads {
  /** The cookie of the reader's staff session, its name and its value. */
  readonly cookie: string;
  /** The path of each, in the assessment platform's API. */
  readonly paths: readonly string[];
  /** How long each is sent again once answered. */
  readonly seconds: number;
}

/** The room `admission.ts` admits. */
export interface Room {
  readonly examination: string;
  /** The cookie of the invigilator's staff session, its name and its value. */
  readonly cookie: string;
  /** The origin of the platform's public URL. */
  readonly origin: string;
  readonly entryTokens: readonly string[];
  /** When the examination ends every attempt, if the room is followed to its end. */
  readonly endsAt?: string;
  /** Whether the invigilator closes the examination at `endsAt`, which then is no end of its own. */
  readonly closed?: boolean;
}
