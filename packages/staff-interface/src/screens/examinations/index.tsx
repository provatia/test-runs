/**
 * The examinations area: the examinations held, creating one, and
 * everything of one: its settings, its candidates, its access codes, its
 * room, its marking, and its results.
 */
import "./examinations.css";
import type { Language } from "../../locales/locale.ts";
import { part } from "../../navigation/parts.tsx";
import { screenAt } from "../../navigation/paths.ts";
import { preloadWhenNeared } from "../../navigation/routing.tsx";
import type { PathsOf, Screens } from "../screens.ts";
import { AbsentCandidates } from "./absent.tsx";
import { AccessCodeScreen } from "./access-codes.tsx";
import { CandidateOfExamination } from "./candidate.tsx";
import { ExaminationCandidates } from "./candidates.tsx";
import { ChangeExamination } from "./change.tsx";
import { CohortScores } from "./cohort-scores.tsx";
import { ExaminationScreen } from "./examination.tsx";
import { InvigilatedEntry } from "./invigilation/entry.tsx";
import { IncidentOfSeveral } from "./invigilation/incident-of-several.tsx";
import { MoveEntryScreen } from "./invigilation/move.tsx";
import { MoveCandidatesScreen } from "./invigilation/move-several.tsx";
import { Invigilation } from "./invigilation/screen.tsx";
import { Examinations } from "./list.tsx";
import { ExaminationsToMarkScreen } from "./marking/examinations.tsx";
import { MarkersScreen } from "./marking/markers.tsx";
import { Progress } from "./marking/progress.tsx";
import { NewExamination } from "./new.tsx";
import { ReportScreen } from "./report.tsx";
import { ExaminationResults } from "./results/examination-results.tsx";
import { Rescoring } from "./results/rescoring.tsx";
import { RescoringChanges } from "./results/rescoring-changes.tsx";
import { WithdrawalScreen } from "./results/withdrawal.tsx";
import { RoomDivision } from "./rooms/division.tsx";
import { RoomsScreen } from "./rooms/list.tsx";
import { RoomScreen } from "./rooms/room.tsx";
import { TimesOfRooms } from "./rooms/several.tsx";

/** A taken response, which loads the player's item renderer. */
const TakenResponseScreen = part(
  async () =>
    (await import("./marking/taken-response.tsx")).TakenResponseScreen,
);

/** The result of an attempt and the correction of a score, which load it. */
const AttemptResult = part(
  async () => (await import("./results/attempt-result.tsx")).AttemptResult,
);
const CorrectionScreen = part(
  async () => (await import("./results/correction.tsx")).CorrectionScreen,
);

/** The screens of the area that load the player, by their paths. */
const LOADING_THE_PLAYER = new Map<
  string,
  (language: Language) => Promise<void>
>([
  [
    "/examinations/:examination/marking/:item/:taken",
    TakenResponseScreen.preload,
  ],
  ["/examinations/:examination/results/:attempt", AttemptResult.preload],
  [
    "/examinations/:examination/results/:attempt/:scored",
    CorrectionScreen.preload,
  ],
]);

preloadWhenNeared((path, language) => {
  void LOADING_THE_PLAYER.get(screenAt(path)?.screen ?? "")?.(language);
});

export const examinationsScreens: Screens<PathsOf<"/examinations">> = {
  "/examinations": (_, { scopes }) =>
    scopes.includes("examinations:read") ? (
      <Examinations scopes={scopes} />
    ) : (
      <ExaminationsToMarkScreen />
    ),
  "/examinations/new": (_, { scopes }, onMeChanged) =>
    scopes.includes("examinations:write") ? (
      <NewExamination scopes={scopes} onMeChanged={onMeChanged} />
    ) : undefined,
  "/examinations/:examination": ({ examination }, me) =>
    me.scopes.includes("examinations:read") ? (
      <ExaminationScreen id={examination} me={me} />
    ) : undefined,
  "/examinations/:examination/settings": (
    { examination },
    { roles, scopes },
  ) =>
    scopes.includes("examinations:write") ? (
      <ChangeExamination
        id={examination}
        scopes={scopes}
        choosesMarkers={roles.includes("administrator")}
      />
    ) : undefined,
  "/examinations/:examination/markers": ({ examination }, { roles }) =>
    roles.includes("administrator") ? (
      <MarkersScreen id={examination} />
    ) : undefined,
  "/examinations/:examination/cohort-scores": ({ examination }, me) =>
    me.scopes.includes("results:read") ||
    (me.scopes.includes("examinations:write") &&
      me.scopes.includes("content:read")) ? (
      <CohortScores id={examination} me={me} />
    ) : undefined,
  "/examinations/:examination/candidates": ({ examination }, me) =>
    me.scopes.includes("examinations:read") &&
    me.scopes.includes("candidates:read") ? (
      <ExaminationCandidates id={examination} me={me} />
    ) : undefined,
  "/examinations/:examination/candidates/:entry": (
    { examination, entry },
    { scopes },
  ) =>
    scopes.includes("examinations:read") &&
    scopes.includes("candidates:read") ? (
      <CandidateOfExamination
        key={entry}
        id={examination}
        entry={entry}
        scopes={scopes}
      />
    ) : undefined,
  "/examinations/:examination/absent": ({ examination }, me) =>
    me.scopes.includes("entries:write") &&
    me.scopes.includes("candidates:read") ? (
      <AbsentCandidates id={examination} me={me} />
    ) : undefined,
  "/examinations/:examination/rooms": ({ examination }, me) =>
    me.scopes.includes("examinations:write") ? (
      <RoomsScreen id={examination} me={me} />
    ) : undefined,
  "/examinations/:examination/rooms/:room": ({ examination, room }, me) =>
    me.scopes.includes("examinations:write") ? (
      <RoomScreen key={room} id={examination} name={room} me={me} />
    ) : undefined,
  "/examinations/:examination/room-times": ({ examination }, { scopes }) =>
    scopes.includes("examinations:write") ? (
      <TimesOfRooms id={examination} />
    ) : undefined,
  "/examinations/:examination/room-division": ({ examination }, { scopes }) =>
    scopes.includes("entries:write") ? (
      <RoomDivision id={examination} />
    ) : undefined,
  "/examinations/:examination/access-codes": ({ examination }, me) =>
    me.scopes.includes("entries:write") ? (
      <AccessCodeScreen id={examination} me={me} />
    ) : undefined,
  "/examinations/:examination/invigilation": ({ examination }, me) =>
    me.scopes.includes("invigilation:read") ? (
      <Invigilation id={examination} me={me} arePhotosHeld={me.photos_held} />
    ) : undefined,
  "/examinations/:examination/invigilation/incident": (
    { examination },
    { scopes },
  ) =>
    scopes.includes("invigilation:write") ? (
      <IncidentOfSeveral id={examination} />
    ) : undefined,
  "/examinations/:examination/invigilation/move": ({ examination }, me) =>
    me.scopes.includes("entries:write") &&
    me.scopes.includes("invigilation:read") ? (
      <MoveCandidatesScreen id={examination} me={me} />
    ) : undefined,
  "/examinations/:examination/invigilation/:entry": (
    { examination, entry },
    me,
  ) =>
    me.scopes.includes("invigilation:read") ? (
      <InvigilatedEntry id={examination} entry={entry} me={me} />
    ) : undefined,
  "/examinations/:examination/invigilation/:entry/move": (
    { examination, entry },
    me,
  ) =>
    me.scopes.includes("entries:write") &&
    me.scopes.includes("invigilation:read") ? (
      <MoveEntryScreen id={examination} entry={entry} me={me} />
    ) : undefined,
  "/examinations/:examination/report": ({ examination }, { scopes }) =>
    scopes.includes("invigilation:read") ? (
      <ReportScreen
        id={examination}
        maySign={scopes.includes("invigilation:write")}
      />
    ) : undefined,
  "/examinations/:examination/marking": ({ examination }, { roles, scopes }) =>
    scopes.includes("marks:write") ? (
      <Progress
        id={examination}
        readsExaminations={scopes.includes("examinations:read")}
        isAdministrator={roles.includes("administrator")}
      />
    ) : undefined,
  "/examinations/:examination/marking/:item/:taken": (
    { examination, item, taken },
    { scopes },
  ) =>
    scopes.includes("marks:write") ? (
      <TakenResponseScreen
        examination={examination}
        item={item}
        response={taken}
      />
    ) : undefined,
  "/examinations/:examination/results": ({ examination }, { scopes }) =>
    scopes.includes("results:read") ? (
      <ExaminationResults id={examination} scopes={scopes} />
    ) : undefined,
  "/examinations/:examination/results/rescoring": (
    { examination },
    { scopes },
  ) =>
    scopes.includes("results:write") ? (
      <Rescoring id={examination} scopes={scopes} />
    ) : undefined,
  "/examinations/:examination/results/rescoring/changes": (
    { examination },
    { scopes },
  ) =>
    scopes.includes("results:read") ? (
      <RescoringChanges id={examination} />
    ) : undefined,
  "/examinations/:examination/results/:attempt": (
    { examination, attempt },
    { scopes },
  ) =>
    scopes.includes("results:read") ? (
      <AttemptResult examination={examination} id={attempt} scopes={scopes} />
    ) : undefined,
  "/examinations/:examination/results/:attempt/withdrawal": (
    { examination, attempt },
    { scopes },
  ) =>
    scopes.includes("results:read") && scopes.includes("results:release") ? (
      <WithdrawalScreen examination={examination} attempt={attempt} />
    ) : undefined,
  "/examinations/:examination/results/:attempt/termination": (
    { examination, attempt },
    { scopes },
  ) =>
    scopes.includes("results:read") && scopes.includes("results:release") ? (
      <WithdrawalScreen
        examination={examination}
        attempt={attempt}
        verdict="termination-lifting"
      />
    ) : undefined,
  "/examinations/:examination/results/:attempt/hold": (
    { examination, attempt },
    { scopes },
  ) =>
    scopes.includes("results:read") && scopes.includes("results:release") ? (
      <WithdrawalScreen
        examination={examination}
        attempt={attempt}
        verdict="hold"
      />
    ) : undefined,
  "/examinations/:examination/results/:attempt/:scored": (
    { examination, attempt, scored },
    { scopes },
  ) =>
    scopes.includes("marks:read") && scopes.includes("results:write") ? (
      <CorrectionScreen
        examination={examination}
        attempt={attempt}
        response={scored}
      />
    ) : undefined,
};
