/**
 * The names of those who act in an organisation, its staff members and its
 * platform credentials, which the API names by their identifiers, and of
 * those it names by a word, such as the operator.
 */
import type {
  PlatformCredential,
  StaffMember,
} from "@provatia/platform-client";
import {
  type ReactNode,
  use,
  useCallback,
  useMemo,
  useSyncExternalStore,
} from "react";

import { isNamed } from "../language/named.ts";
import type { Strings } from "../locales/locale.ts";
import { useStrings } from "../locales/localization.tsx";
import { readEvery } from "./lists.ts";
import { MeContext } from "./staff-session.ts";

/**
 * The name `member` is shown by: their own, or, once it is removed, one that
 * the end of their identifier tells from other former staff members.
 */
export function staffMemberName(
  { id, display_name: name }: Pick<StaffMember, "id" | "display_name">,
  strings: Strings,
): string {
  return name ?? strings.formerStaffMember(id.slice(-4));
}

/** Those who act in the organisation, as the API listed them to `reader`. */
interface Actors {
  readonly reader: string | undefined;
  readonly members: readonly StaffMember[];
  readonly credentials: readonly PlatformCredential[];
}

const NOBODY: Actors = { reader: undefined, members: [], credentials: [] };

/** Who was listed last: the screens of a staff session share it. */
let listed = NOBODY;

/** The listing for `reader`, under way or done, until a name is given. */
let listing:
  { readonly reader: string; readonly done: Promise<void> } | undefined;

async function list(reader: string): Promise<void> {
  const [members, credentials] = await Promise.all([
    readEvery<StaffMember>("/v1/staff-members"),
    readEvery<PlatformCredential>("/v1/platform-credentials"),
  ]);
  if (members.ok && credentials.ok) {
    listed = { reader, members: members.value, credentials: credentials.value };
  } else {
    // The next screen asks again; an actor is shown by its identifier until
    // then.
    listing = undefined;
  }
}

/** Has them listed to `reader`, unless they are. */
function listOnce(reader: string): Promise<void> {
  if (listing?.reader !== reader) {
    listing = { reader, done: list(reader) };
  }
  return listing.done;
}

/**
 * The names by identifier, as far as they are listed: everyone's for an
 * administrator, to whom alone the API lists them, once a screen first shows
 * one, and for another staff member their own.
 */
export function useActorNames(): ReadonlyMap<string, string> {
  const strings = useStrings();
  const me = use(MeContext);
  const reader =
    me?.roles.includes("administrator") === true ? me.id : undefined;
  const { members, credentials } = useSyncExternalStore(
    useCallback(
      (onListed) => {
        if (reader !== undefined) {
          void listOnce(reader).then(onListed);
        }
        return () => undefined;
      },
      [reader],
    ),
    () => (listed.reader === reader ? listed : NOBODY),
  );
  return useMemo(
    () =>
      new Map([
        ...members.map(
          (member) => [member.id, staffMemberName(member, strings)] as const,
        ),
        ...credentials.map(({ id, name }) => [id, name] as const),
        ...(me === undefined ? [] : [[me.id, me.display_name] as const]),
      ]),
    [me, members, credentials, strings],
  );
}

/**
 * Has the names listed again for the next screen that shows one, after this
 * staff member gave one, such as to a staff member they added.
 */
export function renewActorNames(): void {
  listing = undefined;
}

/** How the identifier of a staff member begins. */
const STAFF_MEMBER = "stf_";

/**
 * The name of `actor`: in `names`, in the words of the locale, as a
 * colleague whose name the staff member may not read, or, as a platform
 * credential, by the identifier.
 */
export function ActorName({
  actor,
  names,
}: {
  readonly actor: string;
  readonly names: ReadonlyMap<string, string>;
}): ReactNode {
  const { actors } = useStrings();
  return (
    names.get(actor) ??
    (isNamed(actors, actor) ? (
      actors[actor]
    ) : actor.startsWith(STAFF_MEMBER) ? (
      actors.colleague
    ) : (
      <code>{actor}</code>
    ))
  );
}
