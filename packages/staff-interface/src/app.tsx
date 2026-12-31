/**
 * The staff interface: the screen of a sign-in link, or, once the assessment
 * platform says whether the browser holds a staff session, the sign-in screen
 * or the shell, each in the language
 * `specs/platform/staff-interface/accessibility` "Localisation" decides. A
 * staff session that ends while a screen is open leaves the screen as it is,
 * behind the sign-in screen, for the staff member to return to.
 */
import { type Answer, type Me, request } from "@provatia/platform-client";
import {
  Activity,
  type ReactNode,
  useCallback,
  useEffect,
  useState,
} from "react";

import { endSession, fetchAgain, onSessionEnded, sendFor } from "./api/api.ts";
import { Fetching } from "./api/reads.tsx";
import { type Refusal, RefusalNotice } from "./api/refusal.tsx";
import { isHolder } from "./api/staff-session.ts";
import { Button } from "./components/index.ts";
import { Drafts, keepDraftsOf } from "./forms/draft-store.tsx";
import { loadLocale, shownLanguage } from "./language/language.ts";
import type { Language, Locale } from "./locales/locale.ts";
import { LocaleContext } from "./locales/localization.tsx";
import { accountStrings } from "./locales/part-strings.ts";
import { UNAVAILABLE } from "./locales/unavailable.ts";
import { keepScreensOf } from "./navigation/kept.ts";
import { NotShown, part, Parts } from "./navigation/parts.tsx";
import { usePath } from "./navigation/routing.tsx";
import { preloadFirstScreen, Shell } from "./screens/shell.tsx";
import { SignIn } from "./screens/sign-in.tsx";
import { Toasts } from "./toast.tsx";
import { listenTo } from "./window-events.ts";

/** The paths of the screen of a sign-in link: an invitation's and a reset's. */
const SIGN_IN_LINK_PATHS: readonly string[] = ["/invitation", "/reset"];

const SignInLink = part(async (language) => {
  const [{ SignInLink: Loaded }] = await Promise.all([
    import("./screens/sign-in-link.tsx"),
    accountStrings.load(language),
  ]);
  return Loaded;
});

/** What the staff interface knows of the browser's staff session. */
interface Session {
  /** Whose screens are held, also once their staff session has ended. */
  readonly me?: Me;
  /**
   * What is shown instead of the screens, until the assessment platform has
   * said whose they are; its refusal to say it, but for want of a session.
   */
  readonly instead?: "reading" | "signIn" | Refusal;
}

/** Asks whose staff session the browser holds. */
function readMe(): Promise<Answer<Me>> {
  return request("GET", "/v1/me", { fetch: fetchAgain });
}

/**
 * The locale of `language`, once it has loaded: the one shown before stays
 * until then. `hasFailed` is whether it did not load.
 */
function useLoadedLocale(language: Language): {
  readonly locale: Locale | undefined;
  readonly hasFailed: boolean;
} {
  const [locale, setLocale] = useState<Locale>();
  const [failed, setFailed] = useState<Language>();
  useEffect(() => {
    let isShown = true;
    /**
     * Has the page drawn in `language` by `change`, once it states it: Firefox
     * has a screen reader say what is drawn in the language stated then.
     */
    const draw = (change: () => void) => {
      if (isShown) {
        document.documentElement.lang = language;
        change();
      }
    };
    loadLocale(language).then(
      (loaded) => draw(() => setLocale(loaded)),
      // The page says so, and why a file does not load is in the browser's
      // console.
      () => draw(() => setFailed(language)),
    );
    return () => {
      isShown = false;
    };
  }, [language]);
  return { locale, hasFailed: failed === language };
}

/** The staff interface. */
export function App(): ReactNode {
  const path = usePath();
  const isSignInLink = SIGN_IN_LINK_PATHS.includes(path);
  const [session, setSession] = useState<Session>({ instead: "reading" });
  const { me, instead } = session;
  const language = shownLanguage(me?.locale ?? null, navigator.languages);
  // The screen of a sign-in link is shown with its code.
  const [isLinkLoaded, setIsLinkLoaded] = useState(false);
  useEffect(() => {
    if (isSignInLink) {
      void SignInLink.preload(language).then(() => {
        setIsLinkLoaded(true);
      });
    }
  }, [isSignInLink, language]);

  const readSession = useCallback(async () => {
    const answer = await readMe();
    if (answer.ok) {
      keepDraftsOf(answer.value.id);
      sendFor(answer.value.id);
      keepScreensOf(answer.value.id);
      // The first screen is shown with its code, as reading the session
      // went on until it came.
      await preloadFirstScreen(answer.value, window.location.pathname);
    }
    setSession((held) =>
      answer.ok
        ? { me: answer.value }
        : {
            ...held,
            instead: answer.status === 401 ? "signIn" : answer,
          },
    );
  }, []);

  useEffect(() => {
    if (!isSignInLink) {
      // readSession shows the answer, and request never rejects.
      void readSession();
    }
  }, [isSignInLink, readSession]);

  useEffect(
    () =>
      onSessionEnded(() => {
        setSession((held) =>
          held.me === undefined ? held : { ...held, instead: "signIn" },
        );
      }),
    [],
  );
  // What was done in another tab holds in this one.
  const isEnded = instead === "signIn";
  useEffect(() => {
    if (me === undefined) {
      return undefined;
    }
    if (!isEnded) {
      return listenTo(["storage", "focus"], () => {
        if (!isHolder(me.id)) {
          endSession();
        }
      });
    }
    return listenTo(["focus"], () => {
      // request never rejects.
      void readMe().then((answer) => {
        if (answer.ok && answer.value.id === me.id) {
          setSession({ me: answer.value });
        }
      });
    });
  }, [me, isEnded]);

  const { locale, hasFailed } = useLoadedLocale(language);

  const retry = () => {
    // readSession shows the answer, and request never rejects.
    void readSession();
  };
  const words = UNAVAILABLE[language];
  const notLoaded = (
    <main className="staff-narrow">
      <NotShown why={words.unavailable} retry={words.retry} />
    </main>
  );
  if (locale === undefined || (isSignInLink && !isLinkLoaded)) {
    return hasFailed ? (
      notLoaded
    ) : (
      <main className="staff-narrow" lang={language}>
        <Fetching isAwaited text={words.fetching} />
      </main>
    );
  }
  return (
    <LocaleContext value={locale}>
      {isSignInLink ? (
        <Parts around={(said) => <main className="staff-narrow">{said}</main>}>
          <Toasts>
            <SignInLink />
          </Toasts>
        </Parts>
      ) : (
        <>
          {/*
           * What the staff member entered stays with the screens, which do
           * nothing while they are hidden. Another staff member who signs in
           * is given screens of their own.
           */}
          {me === undefined ? null : (
            <Drafts key={me.id} owner={me.id}>
              <Activity
                mode={
                  instead === undefined && !hasFailed ? "visible" : "hidden"
                }
              >
                <Shell
                  me={me}
                  onChanged={(changed) => setSession({ me: changed })}
                  onSignedOut={() => setSession({ instead: "signIn" })}
                />
              </Activity>
            </Drafts>
          )}
          {hasFailed ? (
            notLoaded
          ) : instead === "signIn" ? (
            <SignIn
              {...(me === undefined ? {} : { endedFor: me.email_address })}
              onSignedIn={retry}
            />
          ) : instead === undefined ? null : (
            <main className="staff-narrow">
              {instead === "reading" ? (
                <Fetching isAwaited text={locale.strings.fetching} />
              ) : (
                <>
                  <RefusalNotice refusal={instead} />
                  <Button onPress={retry}>{locale.strings.retry}</Button>
                </>
              )}
            </main>
          )}
        </>
      )}
    </LocaleContext>
  );
}
