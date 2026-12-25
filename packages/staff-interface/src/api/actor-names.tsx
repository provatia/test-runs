/**
 * The names of those who act in an organisation, its staff members and its
 * platform credentials, which the API names by their identifiers, and of
 * those it names by a word, such as the operator.
 */
import type {
  Me,
  PlatformCredential,
  StaffMember,
} from "@provatia/platform-client";
import {
  createContext,
  type ReactNode,
  use,
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useState,
} from "react";

import type { Strings } from "../locales/locale.ts";
import { useStrings } from "../locales/localization.tsx";
import { readEvery } from "./loading.ts";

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

/** The names of a staff session. */
interface Store {
  /** The names by identifier, as far as they are read. */
  readonly names: ReadonlyMap<string, string>;
  /** Has them read, unless they are. */
  readonly read: () => void;
  /** Has them read again when they are next needed. */
  readonly renew: () => void;
}

/** The names of the screens beneath it. */
const StoreContext = createContext<Store>({
  names: new Map(),
  read: () => undefined,
  renew: () => undefined,
});

/**
 * Holds the names for the staff session of `me`, read once a screen first
 * shows one: every one for an administrator, to whom alone the API lists
 * them, and for another staff member their own. One whose reading is
 * refused is read again for the next screen.
 */
export function ActorNames({
  me,
  children,
}: {
  readonly me: Me;
  readonly children: ReactNode;
}): ReactNode {
  const strings = useStrings();
  const [members, setMembers] = useState<readonly StaffMember[]>([]);
  const [credentials, setCredentials] = useState<readonly PlatformCredential[]>(
    [],
  );
  const [isNeeded, setIsNeeded] = useState(false);
  const isRead = useRef(false);
  const isAdministrator = me.roles.includes("administrator");
  useEffect(() => {
    if (!isNeeded || !isAdministrator || isRead.current) {
      return;
    }
    const reading = new AbortController();
    const { signal } = reading;
    const readNames = async () => {
      const [staff, issued] = await Promise.all([
        readEvery<StaffMember>("/v1/staff-members", { signal }),
        readEvery<PlatformCredential>("/v1/platform-credentials", { signal }),
      ]);
      if (signal.aborted) {
        return;
      }
      setIsNeeded(false);
      if (staff.ok && issued.ok) {
        isRead.current = true;
        setMembers(staff.value);
        setCredentials(issued.value);
      }
    };
    // readEvery never rejects, so neither does this; an actor whose name is
    // not read is shown by its identifier.
    void readNames();
    return () => {
      reading.abort();
    };
  }, [isNeeded, isAdministrator]);
  const read = useCallback(() => {
    if (!isRead.current) {
      setIsNeeded(true);
    }
  }, []);
  const renew = useCallback(() => {
    isRead.current = false;
  }, []);
  const store = useMemo(
    () => ({
      names: new Map([
        ...members.map(
          (member) => [member.id, staffMemberName(member, strings)] as const,
        ),
        ...credentials.map(({ id, name }) => [id, name] as const),
        [me.id, me.display_name],
      ]),
      read,
      renew,
    }),
    [me, members, credentials, strings, read, renew],
  );
  return <StoreContext value={store}>{children}</StoreContext>;
}

/**
 * The names by identifier, as far as they are read, which this has read for
 * the screen that calls it.
 */
export function useActorNames(): ReadonlyMap<string, string> {
  const { names, read } = use(StoreContext);
  useEffect(read, [read]);
  return names;
}

/**
 * Has the names read again for the next screen that shows one, after this
 * staff member gave one, such as to a staff member they added.
 */
export function useRenewActorNames(): () => void {
  return use(StoreContext).renew;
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
    (Object.hasOwn(actors, actor) ? (
      actors[actor as keyof typeof actors]
    ) : actor.startsWith(STAFF_MEMBER) ? (
      actors.colleague
    ) : (
      <code>{actor}</code>
    ))
  );
}
