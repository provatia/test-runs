/**
 * The quit password of an examination taken in Safe Exam Browser, which the
 * invigilator types on a candidate's computer. It is asked for at a press,
 * since the audit trail names who reads it, and leaves the screen at the
 * next, since others may see the screen.
 */
import type { QuitPassword as Read } from "@provatia/platform-client";
import { type ReactNode, useState } from "react";

import { useOperation } from "../../api/operation.ts";
import { RefusalNotice } from "../../api/refusal.tsx";
import { Button } from "../../components/index.ts";
import { examinationsStrings } from "../../locales/part-strings.ts";

/** The quit password of the examination `id`. */
export function QuitPassword({ id }: { readonly id: string }): ReactNode {
  const words = examinationsStrings.useStrings().quitPassword;
  const reading = useOperation();
  const [password, setPassword] = useState<string>();
  const show = async () => {
    const read = await reading.send<Read>(
      "GET",
      `/v1/examinations/${id}/safe-exam-browser-quit-password`,
    );
    setPassword(read?.value.quit_password);
  };
  return (
    <div className="staff-step">
      <p>{words.description}</p>
      <Button
        onPress={async () => {
          if (password === undefined) {
            await show();
          } else {
            setPassword(undefined);
          }
        }}
      >
        {password === undefined ? words.show : words.hide}
      </Button>
      <RefusalNotice
        refusal={reading.refusal}
        rules={{ no_quit_password: words.lost }}
      />
      <p role="status">
        {password === undefined ? null : <code>{password}</code>}
      </p>
    </div>
  );
}
