/**
 * The staff member's own staff sessions, each with the browser it is in, and
 * the end of those that are not the one in use.
 */
import type {
  EndedStaffSessions,
  OwnStaffSession,
} from "@provatia/platform-client";
import { type ReactNode, useCallback } from "react";

import { useEvery } from "../api/loading.ts";
import { useOperation } from "../api/operation.ts";
import { RefusalNotice } from "../api/refusal.tsx";
import { Button, headingAfter, Row, Rows } from "../components/index.ts";
import { shownMoment } from "../language/time.ts";
import type { Strings } from "../locales/locale.ts";
import { useLanguage, useStrings } from "../locales/localization.tsx";
import { useToast } from "../toast.tsx";
import { browserOf } from "./browser-name.ts";

/** What `session` is called: its browser and system, as far as known. */
function nameOf(
  { user_agent: header }: OwnStaffSession,
  words: Strings["ownSessions"],
): string {
  const { browser, system } = browserOf(header);
  return browser === undefined
    ? (system ?? words.unknown)
    : system === undefined
      ? browser
      : words.browserOn(browser, system);
}

/** The section of one's own staff sessions. */
export function OwnSessions(): ReactNode {
  const words = useStrings().ownSessions;
  const language = useLanguage();
  const say = useToast();
  const sessions = useEvery<OwnStaffSession>("/v1/me/staff-sessions");
  const { entries, reload } = sessions;
  const { send, refusal } = useOperation({ isOfRows: true });

  const end = useCallback(
    async (id: string, name: string) => {
      const focusAfter = headingAfter();
      const ended = await send("DELETE", `/v1/me/staff-sessions/${id}`, {
        act: words.endTitle(name),
      });
      if (ended !== undefined) {
        say(words.ended(1));
        reload();
        focusAfter({ preventScroll: true });
      }
    },
    [send, say, reload, words],
  );
  const endOthers = async () => {
    const focusAfter = headingAfter();
    const ended = await send<EndedStaffSessions>(
      "POST",
      "/v1/me/staff-sessions/end-others",
      { act: words.endOthersTitle },
    );
    if (ended !== undefined) {
      say(words.ended(ended.value.ended));
      reload();
      focusAfter({ preventScroll: true });
    }
  };

  return (
    <section className="staff-section">
      <h2>{words.heading}</h2>
      <p>{words.purpose}</p>
      <RefusalNotice refusal={sessions.refusal ?? refusal} isOfRows />
      <Rows
        label={words.heading}
        rows={entries.toSorted(
          (one, other) => Number(other.current) - Number(one.current),
        )}
        rowKey={({ id }) => id}
      >
        {(session) => {
          const name = nameOf(session, words);
          return (
            <Row
              title={name}
              {...(session.current
                ? { value: words.current }
                : {
                    actions: (
                      <Button
                        label={words.endOf(name)}
                        onPress={() => {
                          // The operation shows a refusal, and never rejects.
                          void end(session.id, name);
                        }}
                      >
                        {words.end}
                      </Button>
                    ),
                  })}
            >
              {words.times(
                shownMoment(session.started_at, language),
                shownMoment(session.last_request_at, language),
              )}
            </Row>
          );
        }}
      </Rows>
      {entries.length < 2 ? null : (
        <div className="staff-actions">
          <Button
            onPress={() => {
              // The operation shows a refusal, and never rejects.
              void endOthers();
            }}
          >
            {words.endOthers}
          </Button>
        </div>
      )}
    </section>
  );
}
