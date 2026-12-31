/**
 * What the page of a draft says where the papers of its candidates are not
 * worth the same, and the score out of 100 that it offers to who may give it
 * (`specs/platform/staff-interface/examinations` "Papers of unequal worth
 * before the publication").
 */
import type {
  AssembledTest,
  Examination,
  ExaminationInFull,
  Test,
} from "@provatia/platform-client";
import { type ReactNode, useRef } from "react";

import type { Operation, Read } from "../../api/operation.ts";
import { Button } from "../../components/index.ts";
import { UnequalPapers } from "../../forms/unequal-papers.tsx";
import { useStrings } from "../../locales/localization.tsx";
import { useNavigate } from "../../navigation/routing.tsx";

/**
 * The notice of the draft `examination`, read as `read`: nothing when every
 * paper is worth the same. One who `evens` them, as an author who may change
 * the examination, has the next version of the test scored out of 100 and
 * given to the draft, or, where that would leave out a later version or turn
 * points to pass into a share of 100, is led to the change of the test.
 */
export function UnequalPapersNotice({
  examination,
  read,
  evening,
  evens,
  onEvened,
}: {
  readonly examination: ExaminationInFull;
  readonly read: Read;
  /** Evens them, and is held by the page, which this notice may leave. */
  readonly evening: Operation;
  readonly evens: boolean;
  /** Is told once the draft offers the version scored out of 100. */
  readonly onEvened: () => void;
}): ReactNode {
  const { unequalPapers: words } = useStrings();
  const navigate = useNavigate();
  // What the presses before have done, from which the next goes on: one that
  // began again would take the version stored for that of a colleague. What
  // was done of another test, which the draft had before, counts no more.
  const done = useRef<{ test?: string; body?: object; version?: number }>({});
  const { id, test, test_version: offered, paper_points: points } = examination;
  if (points === undefined) {
    return null;
  }
  const even = async () => {
    if (done.current.test !== test) {
      done.current = { test };
    }
    const { current: begun } = done;
    if (begun.body === undefined) {
      const held = await evening.send<AssembledTest>(
        "GET",
        `/v1/tests/${test}/assembly`,
      );
      if (held === undefined) {
        return;
      }
      const { assembly, version: latest } = held.value;
      if (latest !== offered || assembly.pass_score !== undefined) {
        navigate(`/item-bank/${test}/revision`);
        return;
      }
      begun.body = { ...assembly, score_scale: "out_of_100" };
    }
    if (begun.version === undefined) {
      const stored = await evening.send<Test>(
        "POST",
        `/v1/tests/${test}/versions`,
        { body: begun.body },
      );
      if (stored === undefined) {
        return;
      }
      begun.version = stored.value.version;
    }
    const given = await evening.send<Examination>(
      "PATCH",
      `/v1/examinations/${id}`,
      {
        body: { test_version: begun.version },
        mediaType: "application/merge-patch+json",
        changes: read,
      },
    );
    if (given !== undefined) {
      onEvened();
    }
  };
  return (
    <UnequalPapers points={points}>
      {evens ? <Button onPress={even}>{words.even}</Button> : null}
    </UnequalPapers>
  );
}
