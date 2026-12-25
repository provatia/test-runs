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
import { useLanguage } from "../locales/localization.tsx";
import { UNAVAILABLE } from "../locales/unavailable.ts";

/** What a {@link Parts} shows. */
interface PartsProps {
  /** What is shown in place of a part that does not load. */
  readonly failed: ReactNode;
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

/**
 * Shows `children`, parts of the interface among them: nothing while one
 * loads, which counts as a read of the screen, after which its heading takes
 * the focus as that of any screen does; and `failed` in place of one that
 * does not load.
 */
export class Parts extends Component<PartsProps, PartsState> {
  override state: PartsState = { error: undefined };

  static getDerivedStateFromError(error: Error): PartsState {
    return { error };
  }

  override render(): ReactNode {
    const { error } = this.state;
    if (error instanceof PartLoadError) {
      return this.props.failed;
    }
    if (error !== undefined) {
      throw error;
    }
    return (
      <Suspense fallback={<AwaitedPart />}>{this.props.children}</Suspense>
    );
  }
}

/**
 * Says in `language` that the assessment platform did not answer, with a
 * control that calls `onRetry`.
 */
export function Unavailable({
  language,
  onRetry,
}: {
  readonly language: Language;
  readonly onRetry: () => void;
}): ReactNode {
  const { unavailable, retry } = UNAVAILABLE[language];
  return (
    <>
      <Notice tone="error">{unavailable}</Notice>
      <Button onPress={onRetry}>{retry}</Button>
    </>
  );
}

/**
 * Loads the page again, for a part of it that did not load: the files of
 * the page a browser holds are gone once a later release is served.
 */
export function reloadPage(): void {
  window.location.reload();
}
