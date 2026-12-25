/**
 * The parts of the staff interface that load when they are first shown, or
 * before, when a staff member is about to open one: each area, the screens
 * that show the player, and the screen of a sign-in link.
 */
import { Component, type ComponentType, type ReactNode, Suspense } from "react";

import { AwaitedPart } from "../api/reads.tsx";
import { Button, Notice } from "../components/index.ts";
import {
  importedOnce,
  type ImportedOnce,
  PartLoadError,
} from "../locales/imported-once.ts";
import type { Language } from "../locales/locale.ts";
import { useLanguage, useStrings } from "../locales/localization.tsx";

/** What a {@link Parts} shows. */
interface PartsProps {
  /**
   * Gives what is said in place of a part its surroundings, such as a heading;
   * it stands as it is unless given.
   */
  readonly around?: (said: ReactNode) => ReactNode;
  readonly children: ReactNode;
}

/** The error a part was rendered with, if one was. */
interface PartsState {
  readonly error: Error | undefined;
}

/** A part, and how to load it before it is shown. */
export interface Part<Props extends object> {
  (props: Props): ReactNode;
  /**
   * Loads the part, once, with its strings in `language`, and settles when
   * it has or has not loaded.
   */
  readonly preload: (language: Language) => Promise<void>;
}

/**
 * The component `load` imports, within a {@link Parts}: loaded when it is
 * first shown, or by `preload` before. `load` is given the language shown,
 * for the strings that the part alone shows.
 */
export function part<Props extends object>(
  load: (language: Language) => Promise<ComponentType<Props>>,
): Part<Props> {
  let imported: ImportedOnce<ComponentType<Props>> | undefined;
  const inLanguage = (language: Language) =>
    (imported ??= importedOnce(() => load(language)));
  const Shown = (props: Props): ReactNode => {
    const Loaded = inLanguage(useLanguage()).use();
    return <Loaded {...props} />;
  };
  return Object.assign(Shown, {
    preload: async (language: Language) => {
      // A part that does not load says so where it is shown.
      await inLanguage(language)
        .begin()
        .catch(() => undefined);
    },
  });
}

/** Says `why` something is not shown, with a control that loads the page again. */
export function NotShown({
  why,
  retry,
}: {
  readonly why: string;
  /** What the control says. */
  readonly retry: string;
}): ReactNode {
  return (
    <>
      <Notice tone="error">{why}</Notice>
      <Button onPress={() => window.location.reload()}>{retry}</Button>
    </>
  );
}

/** What is said in place of a part that `error` keeps from being shown. */
function Failed({ error }: { readonly error: Error }): ReactNode {
  const { unavailable, problems, retry } = useStrings();
  const isLoadError = error instanceof PartLoadError;
  return (
    <NotShown
      why={isLoadError ? unavailable : problems.internal_error}
      retry={retry}
    />
  );
}

/**
 * Shows `children`, parts of the interface among them: nothing while one
 * loads, which counts as a read of the screen, after which its heading takes
 * the focus as that of any screen does. In place of one that does not load, or
 * that a defect stops, it says so, and the rest of the page stays.
 */
export class Parts extends Component<PartsProps, PartsState> {
  override state: PartsState = { error: undefined };

  static getDerivedStateFromError(error: Error): PartsState {
    return { error };
  }

  override render(): ReactNode {
    const { around, children } = this.props;
    const { error } = this.state;
    if (error === undefined) {
      return <Suspense fallback={<AwaitedPart />}>{children}</Suspense>;
    }
    const said = <Failed error={error} />;
    return around === undefined ? said : around(said);
  }
}
