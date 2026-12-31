/**
 * The frame of every screen of a staff session: the way to the areas the
 * staff member's roles give and to their own account, and the screen of the
 * page's path. One who has a single area is shown no navigation, since
 * there is nowhere else to go.
 */
import type { Me } from "@provatia/platform-client";
import {
  CANDIDATES,
  EXAMINATIONS,
  ITEM_BANK,
  SETTINGS,
} from "@provatia/tokens/icons";
import wordmark from "@provatia/tokens/wordmark.svg";
import { type ReactNode, useEffect } from "react";

import { ReadsOfScreen } from "../api/reads.tsx";
import { MeContext } from "../api/staff-session.ts";
import { Icon } from "../components/icon.tsx";
import { measuredAs } from "../in-place.ts";
import { shownLanguage } from "../language/language.ts";
import type { Language } from "../locales/locale.ts";
import { useLanguage, useStrings } from "../locales/localization.tsx";
import {
  accessNeedsStrings,
  accountStrings,
  candidatesStrings,
  examinationsStrings,
  itemBankStrings,
  listEntryStrings,
  settingsStrings,
} from "../locales/part-strings.ts";
import { type AreaName, areasOf } from "../navigation/areas.ts";
import { Page } from "../navigation/page.tsx";
import { type Part, part, Parts } from "../navigation/parts.tsx";
import {
  type AreaPath,
  screenAt,
  type ScreenPath,
} from "../navigation/paths.ts";
import { Link, preloadWhenNeared, usePath } from "../navigation/routing.tsx";
import { timeZoneName } from "@provatia/player-components/time-zone";
import { Toasts } from "../toast.tsx";
import { IdentityAsking } from "./identity/asking.tsx";
import type { PathsOf, Screens } from "./screens.ts";

/** The icon of each area, by which the bar of a phone is read at a glance. */
const AREA_ICONS: Readonly<Record<AreaName, string>> = {
  examinations: EXAMINATIONS,
  itemBank: ITEM_BANK,
  candidates: CANDIDATES,
  settings: SETTINGS,
};

/** The path of the screen of one's own account. */
const ACCOUNT_PATH = "/account";

/**
 * The screens that leave the navigation out: an invigilator's thumb is to
 * find nothing at the edge of the screen but who needs them, and a marker's
 * eye nothing but the response.
 */
const WITHOUT_NAVIGATION: readonly ScreenPath[] = [
  "/examinations/:examination/invigilation",
  "/examinations/:examination/invigilation/:entry",
  "/examinations/:examination/marking/:item/:taken",
];

const Account = part(async (language) => {
  const [{ Account: Loaded }] = await Promise.all([
    import("./account.tsx"),
    accountStrings.load(language),
  ]);
  return Loaded;
});

/** The screen of a path the staff member has no screen at. */
function NotFound(): ReactNode {
  const strings = useStrings();
  return (
    <Page title={strings.shell.notFoundTitle} lead={strings.shell.notFound}>
      <p>
        <Link to="/">{strings.shell.toStart}</Link>
      </p>
    </Page>
  );
}

/** The screen an area is asked for, with what it is given. */
interface AreaScreen {
  readonly screen: ScreenPath;
  readonly parameters: Readonly<Record<string, string>>;
  readonly me: Me;
  readonly onMeChanged: (me: Me) => void;
}

/**
 * The part that shows the screens of `Area`, which `load` loads, with the
 * `strings` that not every screen shows.
 */
function areaPart<Area extends AreaPath>(
  load: () => Promise<Screens<PathsOf<Area>>>,
  ...strings: {
    readonly load: (language: Language) => Promise<unknown>;
  }[]
): Part<AreaScreen> {
  return part(async (language) => {
    const [loaded] = await Promise.all([
      load(),
      ...strings.map((each) => each.load(language)),
    ]);
    // The table gives each path the parameters its screen takes, which the
    // type of one of many paths cannot say.
    const screens = loaded as Readonly<
      Record<
        string,
        (
          parameters: Readonly<Record<string, string>>,
          me: Me,
          onMeChanged: (me: Me) => void,
        ) => ReactNode
      >
    >;
    return ({ screen, parameters, me, onMeChanged }: AreaScreen) =>
      screens[screen]?.(parameters, me, onMeChanged) ?? <NotFound />;
  });
}

/**
 * Each area, loaded when a screen of it is first shown, or when its link is
 * pointed at or focused.
 */
const AREA_PARTS: Readonly<Record<AreaPath, Part<AreaScreen>>> = {
  "/examinations": areaPart<"/examinations">(
    async () => (await import("./examinations/index.tsx")).examinationsScreens,
    examinationsStrings,
    candidatesStrings,
    listEntryStrings,
    accessNeedsStrings,
  ),
  "/item-bank": areaPart<"/item-bank">(
    async () => (await import("./item-bank/index.tsx")).itemBankScreens,
    itemBankStrings,
  ),
  "/candidates": areaPart<"/candidates">(
    async () => (await import("./candidates/index.tsx")).candidatesScreens,
    candidatesStrings,
    listEntryStrings,
    // A candidate's results are shown as those of an examination are.
    examinationsStrings,
    accessNeedsStrings,
  ),
  "/settings": areaPart<"/settings">(
    async () => (await import("./settings/index.tsx")).settingsScreens,
    settingsStrings,
    listEntryStrings,
    // It leads to one's own account, and says what that is for.
    accountStrings,
  ),
};

/** The path of the screen `me` is shown at `address`. */
function shownPath(me: Me, address: string): string {
  return address === "/" ? (areasOf(me)[0]?.path ?? ACCOUNT_PATH) : address;
}

/** The area of `me` whose screen is at `path`, if one is. */
function areaAt(me: Me, path: string): AreaPath | undefined {
  return areasOf(me).find((each) => `${path}/`.startsWith(`${each.path}/`))
    ?.path;
}

/** The part that shows `path` to `me`, if one does. */
function partAt(me: Me, path: string): Part<never> | undefined {
  const area = areaAt(me, path);
  return path === ACCOUNT_PATH ? Account : area && AREA_PARTS[area];
}

/**
 * Loads the part of the screen `me` is first shown at `address`, so that the
 * screen is shown once it is there, and settles whether it loads or not.
 */
export async function preloadFirstScreen(
  me: Me,
  address: string,
): Promise<void> {
  await partAt(me, shownPath(me, address))?.preload(
    shownLanguage(me.locale, navigator.languages),
  );
}

/** What the shell gives the screen of one's own account. */
interface AccountProps {
  /**
   * Is given the staff member after a change of their language, or of what
   * their organisation holds.
   */
  readonly onChanged: (me: Me) => void;
  /** Is called once the staff session has ended. */
  readonly onSignedOut: () => void;
}

const barRef = measuredAs("--staff-bar");

/** The shell of `me`'s staff session. */
export function Shell({
  me,
  ...account
}: AccountProps & { readonly me: Me }): ReactNode {
  const strings = useStrings();
  const zone = timeZoneName(useLanguage());
  const areas = areasOf(me);
  const address = usePath();
  const path = shownPath(me, address);
  useEffect(
    () =>
      preloadWhenNeared((nearedPath, nearedLanguage) => {
        void partAt(me, nearedPath)?.preload(nearedLanguage);
      }),
    [me],
  );
  const found = screenAt(path);
  const area = areaAt(me, path);
  const Area = area && AREA_PARTS[area];
  const isBare =
    found !== undefined && WITHOUT_NAVIGATION.includes(found.screen);

  return (
    <Toasts>
      <div className="staff-shell" data-bare={isBare ? true : undefined}>
        <header className="staff-header">
          <Link to="/">
            <img
              className="staff-wordmark"
              src={wordmark}
              alt={strings.product}
            />
          </Link>
          {areas.length < 2 || isBare ? null : (
            <nav ref={barRef} aria-label={strings.shell.navigation}>
              <ul>
                {areas.map((each) => (
                  <li key={each.name}>
                    <Link to={each.path} isCurrent={each.path === area}>
                      <Icon path={AREA_ICONS[each.name]} />
                      {strings.areas[each.name]}
                    </Link>
                  </li>
                ))}
              </ul>
            </nav>
          )}
          <Link to={ACCOUNT_PATH} isCurrent={path === ACCOUNT_PATH}>
            {me.display_name}
          </Link>
        </header>
        <MeContext value={me}>
          <main key={path} className="staff-main">
            <Parts
              around={(said) => (
                <Page title={strings.shell.notLoadedTitle}>{said}</Page>
              )}
            >
              {path === ACCOUNT_PATH ? (
                <Account me={me} {...account} />
              ) : found === undefined || Area === undefined ? (
                <NotFound />
              ) : (
                <Area
                  screen={found.screen}
                  parameters={found.parameters}
                  me={me}
                  onMeChanged={account.onChanged}
                />
              )}
            </Parts>
            <ReadsOfScreen />
          </main>
        </MeContext>
        <IdentityAsking />
        <footer className="staff-footer">{strings.shell.timeZone(zone)}</footer>
      </div>
    </Toasts>
  );
}
