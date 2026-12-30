/**
 * The candidates area: the candidate records, registering a candidate,
 * importing records from a file, storing the photos of many, the record of a
 * candidate, and the groups that gather them.
 */
import type { PathsOf, Screens } from "../screens.ts";
import { CandidateRecordScreen } from "./candidate-record.tsx";
import { GroupScreen } from "./group.tsx";
import { Groups } from "./groups.tsx";
import { ImportCandidates } from "./import.tsx";
import { Candidates } from "./list.tsx";
import { CandidatePhotos } from "./photos.tsx";
import { RegisterCandidate } from "./register.tsx";

/** The screens of the area. */
export const candidatesScreens: Screens<PathsOf<"/candidates">> = {
  "/candidates": (_, { scopes, photos_held }) => (
    <Candidates scopes={scopes} arePhotosHeld={photos_held} />
  ),
  "/candidates/new": (_, { scopes }) =>
    scopes.includes("candidates:write") ? <RegisterCandidate /> : undefined,
  "/candidates/import": (_, { scopes }) =>
    scopes.includes("candidates:write") ? <ImportCandidates /> : undefined,
  "/candidates/photos": (_, { scopes, photos_held }) =>
    photos_held && scopes.includes("candidates:write") ? (
      <CandidatePhotos />
    ) : undefined,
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
