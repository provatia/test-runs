/**
 * Each page of the candidate interface in each of its states and in each
 * language: its strings, its headings, the rules of WCAG 2.2 level AA in each
 * variant, its layout, on a narrow screen too, and that no voice of the
 * language reads what staff wrote.
 */
import { expect, test } from "@playwright/test";
import { checkScreen } from "@provatia/platform-testing/screen-check";
import {
  ENGLISH as PLAYER_ENGLISH,
  ENGLISH_LATER as PLAYER_ENGLISH_LATER,
  INDONESIAN as PLAYER_INDONESIAN,
  INDONESIAN_LATER as PLAYER_INDONESIAN_LATER,
} from "@provatia/player-components/locales";

import {
  AWAITING_INTERVIEW,
  COMMENTED,
  CUT_LABEL,
  MOVED_TO,
  REPORT,
  WAITING,
} from "./stand-in.ts";
import { DATA, saidIn, show, statesIn, WORDS } from "./states.ts";

/** What staff and authors wrote of what the pages show, each by itself. */
const WRITTEN = [
  WAITING.examination_title,
  WAITING.organization_name,
  WAITING.name,
  MOVED_TO,
  CUT_LABEL,
  REPORT.organization_name,
  ...AWAITING_INTERVIEW.outcomes.map(({ label = "" }) => label),
  ...(COMMENTED.marker_comments ?? []).flatMap(({ comments }) => comments),
];

/**
 * Those of `written` that the page shows as a text of their own without saying
 * that nobody knows its language, so that the voice of the page reads them.
 */
function saidInAVoice(written: readonly string[]): string[] {
  const found: string[] = [];
  const visit = (scope: ParentNode & Node) => {
    const nodes = document.createTreeWalker(
      scope,
      NodeFilter.SHOW_ELEMENT | NodeFilter.SHOW_TEXT,
    );
    for (let node = nodes.nextNode(); node !== null; node = nodes.nextNode()) {
      if (node instanceof Text) {
        const text = node.data.trim();
        const told = node.parentElement?.closest("[lang]");
        if (written.includes(text) && told?.getAttribute("lang") !== "") {
          found.push(text);
        }
      } else if (node instanceof Element && node.shadowRoot !== null) {
        visit(node.shadowRoot);
      }
    }
  };
  visit(document.body);
  return found;
}

/** The words of the player, by language. */
const PLAYER_WORDS = {
  en: { ...PLAYER_ENGLISH.strings, later: PLAYER_ENGLISH_LATER },
  id: { ...PLAYER_INDONESIAN.strings, later: PLAYER_INDONESIAN_LATER },
};

// A viewport that holds every page, as axe-core leaves undecided the contrast
// of text that its bottom edge cuts.
test.use({ viewport: { width: 1280, height: 1600 } });

for (const language of ["en", "id"] as const) {
  const words = WORDS[language];

  test.describe(language, () => {
    // platform/candidate-interface#Before the access code
    test.use({ locale: language });

    for (const name of Object.keys({ ...statesIn(words), ...saidIn(words) })) {
      test(name, async ({ page }) => {
        await show(page, name, words);
        await checkScreen(
          page,
          { ...words, player: PLAYER_WORDS[language] },
          DATA,
        );
        // platform/candidate-interface#Title in a language not stated
        // platform/candidate-interface#Labels of the outcomes
        expect(await page.evaluate(saidInAVoice, WRITTEN)).toEqual([]);
      });
    }
  });
}
