/** The dialog that asks a staff member for their password and a code. */
import { type ReactNode, useState } from "react";

import { useOperation } from "../../api/operation.ts";
import { Button, Modal, TextField } from "../../components/index.ts";
import { CodeField } from "../../forms/code-field.tsx";
import { Form, onceSent } from "../../forms/form.tsx";
import { useStrings } from "../../locales/localization.tsx";

/** The dialog; `onAnswered` is told whether they confirmed or left it. */
export function IdentityQuestion({
  act,
  onAnswered,
}: {
  /** What they are about to do, where it has a name. */
  readonly act: string | undefined;
  readonly onAnswered: (isConfirmed: boolean) => void;
}): ReactNode {
  const strings = useStrings();
  const words = strings.identity;
  const confirming = useOperation();
  const [password, setPassword] = useState("");
  const [code, setCode] = useState("");
  const [missing, setMissing] = useState<object>();
  const errorOf = (value: string, errorMessage: string) =>
    missing !== undefined && value === "" ? { errorMessage } : {};

  const confirm = async (entered: string) => {
    const confirmed = await confirming.send<undefined>(
      "POST",
      "/v1/me/confirmation",
      { body: { password, code: entered } },
    );
    if (confirmed === undefined) {
      // A code is accepted once, so the next attempt takes another.
      setCode(onceSent(entered, ""));
    } else {
      onAnswered(true);
    }
  };

  return (
    <Modal
      title={act ?? words.title}
      onCancel={() => {
        onAnswered(false);
      }}
    >
      <p>{words.purpose}</p>
      <Form
        operation={confirming}
        missing={missing}
        onSubmit={() => {
          // The platform would count what is empty as a wrong password.
          const isWhole = password !== "" && code !== "";
          setMissing(isWhole ? undefined : {});
          if (isWhole) {
            // The operation shows a refusal, and never rejects.
            void confirm(code);
          }
        }}
      >
        <TextField
          label={strings.signIn.password}
          type="password"
          name="password"
          autoComplete="current-password"
          isRequired
          value={password}
          onChange={setPassword}
          {...errorOf(password, strings.signIn.missingPassword)}
        />
        <CodeField
          value={code}
          onChange={setCode}
          onWhole={(whole) => {
            if (password !== "") {
              // The operation shows a refusal, and never rejects.
              void confirm(whole);
            }
          }}
          {...errorOf(code, strings.signIn.missingCode)}
        />
        <div className="provatia-dialog-actions">
          <Button variant="primary" type="submit">
            {words.confirm}
          </Button>
          <Button
            onPress={() => {
              onAnswered(false);
            }}
          >
            {strings.cancel}
          </Button>
        </div>
      </Form>
    </Modal>
  );
}
