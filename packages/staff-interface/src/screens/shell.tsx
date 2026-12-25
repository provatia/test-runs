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

import { ActorNames } from "../api/actor-names.tsx";
import { ReadsOfScreen } from "../api/reads.tsx";
import { Icon } from "../components/icon.tsx";
import { localTimeZone } from "../components/index.ts";
import { Drafts } from "../forms/draft-store.tsx";
import { shownLanguage } from "../language/language.ts";
import { accessNeedsStrings } from "../locales/access-needs/strings.ts";
import { candidatesStrings } from "../locales/candidates/strings.ts";
import { csvImportStrings } from "../locales/csv-import/strings.ts";
import { examinationsStrings } from "../locales/examinations/strings.ts";
import { itemBankStrings } from "../locales/item-bank/strings.ts";
import type { Language } from "../locales/locale.ts";
import { useLanguage, useStrings } from "../locales/localization.tsx";
import { settingsStrings } from "../locales/settings/strings.ts";
import { type AreaName, areasOf } from "../navigation/areas.ts";
import { Page } from "../navigation/page.tsx";
import {
  type Part,
  part,
  Parts,
  reloadPage,
  Unavailable,
} from "../navigation/parts.tsx";
import {
  type AreaPath,
  screenAt,
  type ScreenPath,
} from "../navigation/paths.ts";
import { Link, preloadWhenNeared, usePath } from "../navigation/routing.tsx";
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

const Account = part(async () => (await import("./account.tsx")).Account);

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

/** Loads the screens of each area, with the strings it alone shows. */
const AREA_SCREENS: {
  readonly [Area in AreaPath]: (
    language: Language,
  ) => Promise<Screens<PathsOf<Area>>>;
} = {
  "/examinations": async (language) => {
    const [{ examinationsScreens }] = await Promise.all([
      import("./examinations/index.tsx"),
      examinationsStrings.load(language),
      candidatesStrings.load(language),
      accessNeedsStrings.load(language),
    ]);
    return examinationsScreens;
  },
  "/item-bank": async (language) => {
    const [{ itemBankScreens }] = await Promise.all([
      import("./item-bank/index.tsx"),
      itemBankStrings.load(language),
    ]);
    return itemBankScreens;
  },
  "/candidates": async (language) => {
    const [{ candidatesScreens }] = await Promise.all([
      import("./candidates/index.tsx"),
      candidatesStrings.load(language),
      csvImportStrings.load(language),
      // A candidate's results are shown as those of an examination are.
      examinationsStrings.load(language),
      accessNeedsStrings.load(language),
    ]);
    return candidatesScreens;
  },
  "/settings": async (language) => {
    const [{ settingsScreens }] = await Promise.all([
      import("./settings/index.tsx"),
      settingsStrings.load(language),
      csvImportStrings.load(language),
    ]);
    return settingsScreens;
  },
};

/** The screen an area is asked for, with what it is given. */
interface AreaScreen {
  readonly screen: ScreenPath;
  readonly parameters: Readonly<Record<string, string>>;
  readonly me: Me;
  readonly onMeChanged: (me: Me) => void;
}

/** The part that shows the screens `load` loads. */
function areaPart(
  load: (language: Language) => Promise<Readonly<Record<string, unknown>>>,
): Part<AreaScreen> {
  return part(async (language) => {
    // The table gives each path the parameters its screen takes, which the
    // type of one of many paths cannot say.
    const screens = (await load(language)) as Readonly<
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
const AREA_PARTS = Object.fromEntries(
  Object.entries(AREA_SCREENS).map(([path, load]) => [path, areaPart(load)]),
) as Readonly<Record<AreaPath, Part<AreaScreen>>>;

/** The path of the screen `me` is shown at `address`. */
function shownPath(me: Me, address: string): string {
  return address === "/" ? (areasOf(me)[0]?.path ?? ACCOUNT_PATH) : address;
}

/** The part that shows `path` to `me`, if one does. */
function partAt(me: Me, path: string): Part<never> | undefined {
  if (path === ACCOUNT_PATH) {
    return Account;
  }
  const area = areasOf(me).find(
    (each) => path === each.path || path.startsWith(`${each.path}/`),
  );
  return area === undefined ? undefined : AREA_PARTS[area.path];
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

/** The shell of `me`'s staff session. */
export function Shell({
  me,
  ...account
}: AccountProps & { readonly me: Me }): ReactNode {
  const strings = useStrings();
  const language = useLanguage();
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
  const area = areas.find(
    (each) => path === each.path || path.startsWith(`${each.path}/`),
  );
  const Area = area === undefined ? undefined : AREA_PARTS[area.path];
  const isBare =
    found !== undefined && WITHOUT_NAVIGATION.includes(found.screen);

  return (
    <Drafts owner={me.id}>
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
              <nav aria-label={strings.shell.navigation}>
                <ul>
                  {areas.map((each) => (
                    <li key={each.name}>
                      <Link to={each.path} isCurrent={each === area}>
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
          <ActorNames me={me}>
            <main key={path} className="staff-main">
              <Parts
                failed={
                  <Page title={strings.shell.notLoadedTitle}>
                    <Unavailable language={language} onRetry={reloadPage} />
                  </Page>
                }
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
          </ActorNames>
          <IdentityAsking />
          <footer className="staff-footer">
            {strings.shell.timeZone(localTimeZone())}
          </footer>
        </div>
      </Toasts>
    </Drafts>
  );
}
