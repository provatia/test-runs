/**
 * Whether closed examinations are deleted, and after how many days: an
 * administrator gives them a retention, is told which goes first and when,
 * changes it, or keeps them all again (`specs/platform/examinations`
 * "Retention of closed examinations").
 */
import type { ReactNode } from "react";

import { Button } from "../../components/index.ts";
import { shownDate } from "../../language/time.ts";
import { useLanguage } from "../../locales/localization.tsx";
import { settingsStrings } from "../../locales/settings/strings.ts";
import { RetentionScreen } from "./retention-screen.tsx";

/** The settings of closed examinations. */
export function ClosedExaminationSettings(): ReactNode {
  const words = settingsStrings.useStrings().closedExaminations;
  const language = useLanguage();
  return (
    <RetentionScreen
      member="examination_retention_days"
      words={words}
      lead={({
        examination_retention_days: days,
        next_examination_deletion: next,
      }) => (
        <>
          <p>{days === null ? words.kept : words.deleted(days)}</p>
          {next === null ? null : (
            <p>
              <strong>
                {words.next(
                  next.title,
                  shownDate(next.deletes_at, language),
                  next.count - 1,
                )}
              </strong>
            </p>
          )}
          <p>{words.whatGoes}</p>
        </>
      )}
      // Nothing is lost by it, so it is done at once.
      turnOff={(onTurnedOff) => (
        <Button variant="secondary" onPress={onTurnedOff}>
          {words.turnOff}
        </Button>
      )}
    />
  );
}
