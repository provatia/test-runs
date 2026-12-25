/**
 * The staff interface: the screen of a sign-in link, or, once the
 * assessment platform says whether the browser holds a staff session, the
 * sign-in screen or the shell, each in the language
 * `specs/platform/staff-interface` "Localisation" decides. A staff session
 * that ends while a screen is open leaves the screen as it is, behind the
 * sign-in screen, for the staff member to return to.
 */
import { type Me, request } from "@provatia/platform-client";
import {
  Activity,
  type ReactNode,
  useCallback,
  useEffect,
  useState,
} from "react";

import { onSessionEnded } from "./api/api.ts";
import { Fetching } from "./api/reads.tsx";
import { type Refusal, RefusalNotice } from "./api/refusal.tsx";
import { Button } from "./components/index.ts";
import { loadLocale, shownLanguage } from "./language/language.ts";
import type { Language, Locale } from "./locales/locale.ts";
import { LocaleContext } from "./locales/localization.tsx";
import { UNAVAILABLE } from "./locales/unavailable.ts";
import { part, Parts, reloadPage, Unavailable } from "./navigation/parts.tsx";
import { usePath } from "./navigation/routing.tsx";
import { preloadFirstScreen, Shell } from "./screens/shell.tsx";
import { SignIn } from "./screens/sign-in.tsx";

/** The paths of the screen of a sign-in link: an invitation's and a reset's. */
const SIGN_IN_LINK_PATHS: readonly string[] = ["/invitation", "/reset"];

const SignInLink = part(
  async () => (await import("./screens/sign-in-link.tsx")).SignInLink,
);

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
    loadLocale(language).then(
      (loaded) => {
        if (isShown) {
          setLocale(loaded);
        }
      },
      () => {
        // The page says so, and why a file does not load is in the
        // browser's console.
        if (isShown) {
          setFailed(language);
        }
      },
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
    const answer = await request<Me>("GET", "/v1/me");
    if (answer.ok) {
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

  const { locale, hasFailed } = useLoadedLocale(language);
  const shown = hasFailed ? language : locale?.language;
  useEffect(() => {
    if (shown !== undefined) {
      document.documentElement.lang = shown;
    }
  }, [shown]);

  const notLoaded = (
    <main className="staff-narrow">
      <Unavailable language={language} onRetry={reloadPage} />
    </main>
  );
  const retry = () => {
    // readSession shows the answer, and request never rejects.
    void readSession();
  };
  if (hasFailed) {
    return notLoaded;
  }
  if (locale === undefined || (isSignInLink && !isLinkLoaded)) {
    return (
      <main className="staff-narrow">
        <Fetching isAwaited text={UNAVAILABLE[language].fetching} />
      </main>
    );
  }
  return (
    <LocaleContext value={locale}>
      {isSignInLink ? (
        <Parts failed={notLoaded}>
          <SignInLink />
        </Parts>
      ) : (
        <>
          {/*
           * What the staff member entered stays with the screens, which do
           * nothing while they are hidden. Another staff member who signs in
           * is given screens of their own.
           */}
          {me === undefined ? null : (
            <Activity mode={instead === undefined ? "visible" : "hidden"}>
              <Shell
                key={me.id}
                me={me}
                onChanged={(changed) => {
                  setSession({ me: changed });
                }}
                onSignedOut={() => {
                  setSession({ instead: "signIn" });
                }}
              />
            </Activity>
          )}
          {instead === "signIn" ? (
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
