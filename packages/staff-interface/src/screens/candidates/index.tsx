/**
 * The candidates area: the candidate records, registering a candidate,
 * importing records from a file, the record of a candidate, and the groups
 * that gather them.
 */
import type { PathsOf, Screens } from "../screens.ts";
import { CandidateRecordScreen } from "./candidate-record.tsx";
import { GroupScreen } from "./group.tsx";
import { Groups } from "./groups.tsx";
import { ImportCandidates } from "./import.tsx";
import { Candidates } from "./list.tsx";
import { RegisterCandidate } from "./register.tsx";

/** The screens of the area. */
export const candidatesScreens: Screens<PathsOf<"/candidates">> = {
  "/candidates": (_, { scopes }) => <Candidates scopes={scopes} />,
  "/candidates/new": (_, { scopes }) =>
    scopes.includes("candidates:write") ? <RegisterCandidate /> : undefined,
  "/candidates/import": (_, { scopes }) =>
    scopes.includes("candidates:write") ? <ImportCandidates /> : undefined,
  "/candidates/groups": (_, { scopes }) => (
    <Groups isWriter={scopes.includes("candidates:write")} />
  ),
  "/candidates/groups/:group": ({ group }, { scopes }) => (
    <GroupScreen id={group} isWriter={scopes.includes("candidates:write")} />
  ),
  "/candidates/:record": ({ record }, { scopes, photos_held }) => (
    <CandidateRecordScreen
      id={record}
      scopes={scopes}
      arePhotosHeld={photos_held}
    />
  ),
};
