/**
 * Registering a candidate by name and reference. The form is there again
 * once one is registered, for the next.
 */
import type { CandidateRecord } from "@provatia/platform-client";
import { type ReactNode, useRef, useState } from "react";

import { useOperation } from "../../api/operation.ts";
import { errorAt } from "../../api/refusal.tsx";
import { Button, TextField } from "../../components/index.ts";
import { Form, onceSent } from "../../forms/form.tsx";
import { candidatesStrings } from "../../locales/candidates/strings.ts";
import { useStrings } from "../../locales/localization.tsx";
import { Page } from "../../navigation/page.tsx";
import { Link } from "../../navigation/routing.tsx";
import { useToast } from "../../toast.tsx";

/** The screen. */
export function RegisterCandidate(): ReactNode {
  const strings = useStrings();
  const words = candidatesStrings.useStrings();
  const say = useToast();
  const registering = useOperation();
  const [name, setName] = useState("");
  const [reference, setReference] = useState("");
  const [registered, setRegistered] = useState<CandidateRecord>();
  const fields = useRef<HTMLDivElement>(null);
  const rules = { ...words.rules, ...strings.problems };

  const register = async () => {
    const created = await registering.send<CandidateRecord>(
      "POST",
      "/v1/candidate-records",
      { body: { name, reference } },
    );
    setRegistered(created?.value);
    if (created !== undefined) {
      say(words.registered(created.value.name));
      setName(onceSent(name, ""));
      setReference(onceSent(reference, ""));
      fields.current?.querySelector("input")?.focus();
    }
  };

  return (
    <Page
      title={words.register}
      parent={{ to: "/candidates", title: strings.areas.candidates }}
    >
      {registered === undefined ? null : (
        <p>
          <Link to={`/candidates/${registered.id}`}>{registered.name}</Link>
        </p>
      )}
      <div ref={fields}>
        <Form
          operation={registering}
          rules={rules}
          onSubmit={() => {
            // The operation shows a refusal, and never rejects.
            void register();
          }}
        >
          <TextField
            label={words.name}
            name="name"
            autoComplete="off"
            isRequired
            value={name}
            onChange={setName}
            {...errorAt(registering.refusal, rules, "/name")}
          />
          <TextField
            label={words.reference}
            description={words.referenceDescription}
            name="reference"
            autoComplete="off"
            isRequired
            value={reference}
            onChange={setReference}
            {...errorAt(registering.refusal, rules, "/reference")}
          />
          <Button variant="primary" type="submit">
            {words.submit}
          </Button>
        </Form>
      </div>
    </Page>
  );
}
