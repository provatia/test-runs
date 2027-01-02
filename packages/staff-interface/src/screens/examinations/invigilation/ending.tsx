/**
 * Ending the examination of a candidate for misconduct: what it does, asked
 * with the reason before it is done (`specs/platform/staff-interface/invigilation`
 * "Termination confirmed as the measure for misconduct").
 */
import type { ObservedEntry } from "@provatia/platform-client";
import { type ReactNode, useState } from "react";
import { flushSync } from "react-dom";

import { useOperation } from "../../../api/operation.ts";
import { errorAt } from "../../../api/refusal.tsx";
import { Button, Modal, TextField } from "../../../components/index.ts";
import { Form } from "../../../forms/form.tsx";
import { focusHeading } from "../../../heading.ts";
import { useStrings } from "../../../locales/localization.tsx";
import { examinationsStrings } from "../../../locales/part-strings.ts";
import { Link } from "../../../navigation/routing.tsx";
import { useToast } from "../../../toast.tsx";
import { nameOf } from "./observation.ts";
import { Unsaved } from "./unsaved.tsx";

/** The lines the reason starts with. */
const REASON_LINES = 2;

/**
 * The button that ends the examination of the candidate of `entry`, which is
 * at `path` in the API and whose move to another examination is at `move`.
 */
export function EndingButton({
  path,
  move,
  entry,
  onEnded,
}: {
  readonly path: string;
  readonly move: string;
  readonly entry: ObservedEntry;
  readonly onEnded: () => void;
}): ReactNode {
  const { cancel } = useStrings();
  const { invigilation: words, moves } = examinationsStrings.useStrings();
  const say = useToast();
  const name = nameOf(entry);
  const ending = useOperation();
  const [isAsked, setIsAsked] = useState(false);
  const [reason, setReason] = useState("");
  const close = () => setIsAsked(false);
  const end = async () => {
    const ended = await ending.send("POST", `${path}/termination`, {
      body: { reason },
    });
    if (ended !== undefined) {
      flushSync(close);
      // The button that opened the dialog goes with the attempt.
      focusHeading();
      say(words.endedOne(name));
      onEnded();
    }
  };
  return (
    <>
      <Button onPress={() => setIsAsked(true)}>{words.end}</Button>
      {isAsked ? (
        <Modal
          title={words.endTitle(name)}
          question={
            <>
              <p>{words.endConsequences}</p>
              <Unsaved entries={[entry]} isAlone />
              <p>
                {moves.insteadOfEnding}{" "}
                <Link to={move}>{moves.moveInstead}</Link>.
              </p>
            </>
          }
          onCancel={close}
        >
          <Form operation={ending} rules={moves.rules} onSubmit={end}>
            <TextField
              label={moves.reason}
              description={words.endReason}
              name="reason"
              lines={REASON_LINES}
              isRequired
              value={reason}
              onChange={setReason}
              {...errorAt(ending.refusal, moves.rules, "/reason")}
            />
            <div className="provatia-dialog-actions">
              <Button type="submit" variant="primary">
                {words.end}
              </Button>
              <Button onPress={close}>{cancel}</Button>
            </div>
          </Form>
        </Modal>
      ) : null}
    </>
  );
}
