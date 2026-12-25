/**
 * The credentials of the CAT engines that select the items of a test's
 * adaptive sections, which the request of a preview or of a publication
 * carries to the kernel, and the screen that asks for them alone holds.
 */
import type { ReactNode } from "react";

import {
  detailsAt,
  errorAt,
  type FieldRules,
  type Refusal,
  RefusedGroup,
} from "../api/refusal.tsx";
import { Button, TextField } from "../components/index.ts";
import type { Strings } from "../locales/locale.ts";
import { useStrings } from "../locales/localization.tsx";
import { useRemoval } from "./form.tsx";

/** The pointer of the credentials of every CAT engine. */
const POINTER = "/cat_engine_credentials";

/** The credentials of a CAT engine, as they are entered. */
export interface CatEngine {
  readonly key: string;
  readonly engine: string;
  readonly clientId: string;
  readonly clientSecret: string;
  readonly tokenEndpoint: string;
}

/** The fields of an engine, each with the member of the request it gives. */
const MEMBERS = [
  ["engine", "engine"],
  ["tokenEndpoint", "token_endpoint"],
  ["clientId", "client_id"],
  ["clientSecret", "client_secret"],
] as const;

/** The members of a request that carry the credentials `engines`. */
export function engineMembers(engines: readonly CatEngine[]): object {
  return engines.length === 0
    ? {}
    : {
        cat_engine_credentials: engines.map((engine) =>
          Object.fromEntries(
            MEMBERS.map(([field, member]) => [member, engine[field]]),
          ),
        ),
      };
}

/** The rule of each field of `engines`, by the pointer the API names it. */
export function engineRules(
  engines: readonly CatEngine[],
  strings: Strings,
): FieldRules {
  const words = strings.catEngines;
  return {
    [POINTER]: words.rule,
    ...Object.fromEntries(
      engines.flatMap((_, index) =>
        MEMBERS.map(([, member]) => [
          `${POINTER}/${String(index)}/${member}`,
          words.engineRule,
        ]),
      ),
    ),
  };
}

/** Whether `refusal` is for an engine whose credentials are missing. */
export function lacksEngines(refusal: Refusal | undefined): boolean {
  return detailsAt(refusal, POINTER).length > 0;
}

/** The fields of `engines`, each shown refused as `refusal` names it. */
export function CatEngineFields({
  engines,
  rules,
  refusal,
  onChange,
}: {
  readonly engines: readonly CatEngine[];
  readonly rules: FieldRules;
  readonly refusal: Refusal | undefined;
  readonly onChange: (engines: readonly CatEngine[]) => void;
}): ReactNode {
  const strings = useStrings();
  const words = strings.catEngines;
  // The API names each engine the credentials lack, by its address.
  const details = detailsAt(refusal, POINTER);
  const [group, onRemoval] = useRemoval<HTMLFieldSetElement>();
  const labels = {
    engine: words.engine,
    tokenEndpoint: words.tokenEndpoint,
    clientId: words.clientId,
    clientSecret: words.clientSecret,
  };
  return (
    <fieldset ref={group} className="staff-group">
      <legend>{words.title}</legend>
      <p>{words.description}</p>
      {details.length === 0 ? null : (
        <RefusedGroup>
          <div>
            <p>{words.rule}</p>
            {details.map((detail) => (
              <p key={detail} lang="en">
                {detail}
              </p>
            ))}
          </div>
        </RefusedGroup>
      )}
      {engines.map((engine, index) => (
        <div key={engine.key} className="staff-filter">
          {MEMBERS.map(([field, member]) => (
            <TextField
              key={field}
              label={labels[field]}
              type={field === "clientSecret" ? "password" : "text"}
              name={`${member}-${String(index)}`}
              autoComplete="off"
              value={engine[field]}
              onChange={(entered) => {
                onChange(
                  engines.map((each) =>
                    each.key === engine.key
                      ? { ...each, [field]: entered }
                      : each,
                  ),
                );
              }}
              {...errorAt(
                refusal,
                rules,
                `${POINTER}/${String(index)}/${member}`,
              )}
            />
          ))}
          <Button
            label={words.removeEngine(engine.engine || String(index + 1))}
            onPress={() => {
              onRemoval(() => {
                onChange(engines.filter(({ key }) => key !== engine.key));
              });
            }}
          >
            {words.remove}
          </Button>
        </div>
      ))}
      <Button
        onPress={() => {
          onChange([
            ...engines,
            {
              key: crypto.randomUUID(),
              engine: "",
              clientId: "",
              clientSecret: "",
              tokenEndpoint: "",
            },
          ]);
        }}
      >
        {words.addEngine}
      </Button>
    </fieldset>
  );
}
