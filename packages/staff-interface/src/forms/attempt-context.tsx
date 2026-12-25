/**
 * The context an attempt starts with, which its items read: where it is
 * taken, and the values of the context variables the content declares. A
 * preview, an examination, and an entry are given the values alike; where
 * the attempt is taken is stated by a preview alone, since an entry's
 * attempt is taken in its room. A variable is entered with a single value
 * of a base type, or identifiers, such as the subjects a candidate chose,
 * separated by spaces; a value of another form, which a client of the API
 * may have set, is left as it is.
 */
import type { QtiValue } from "@provatia/platform-client";
import { type ReactNode, useState } from "react";

import {
  errorAt,
  type FieldRules,
  type Refusal,
  RefusedGroup,
} from "../api/refusal.tsx";
import { Button, Select, TextField } from "../components/index.ts";
import { enteredDecimal } from "../language/entered-number.ts";
import type { Strings } from "../locales/locale.ts";
import { useStrings } from "../locales/localization.tsx";
import { useRemoval } from "./form.tsx";

/** The pointer of the values of every context variable. */
const VALUES_POINTER = "/context_values";

/** The base types of QTI a context variable is given a value of. */
const BASE_TYPES = [
  "string",
  "integer",
  "float",
  "boolean",
  "identifier",
  "identifiers",
] as const;

/**
 * The base type of a context variable's value, or `identifiers` for a list
 * of identifiers.
 */
type BaseType = (typeof BASE_TYPES)[number];

/** A context variable, as it is entered. */
interface Variable {
  /** Its name as it was read, or one by chance: the same for what is the same. */
  readonly key: string;
  readonly name: string;
  readonly baseType: BaseType;
  readonly value: string;
}

/** The context, as it is entered. */
export interface AttemptContext {
  /** The environment identifier, empty for none. */
  readonly environment: string;
  readonly variables: readonly Variable[];
  /** The names of the variables whose values the fields cannot show. */
  readonly others: readonly string[];
}

/** The members of a request that state a context. */
interface ContextMembers {
  readonly environment_identifier?: string;
  readonly context_values?: Readonly<Record<string, QtiValue>>;
}

/** A context that states nothing. */
export const NO_CONTEXT: AttemptContext = {
  environment: "",
  variables: [],
  others: [],
};

/** Whether `text` names a base type the fields offer. */
function isBaseType(text: string): text is BaseType {
  return BASE_TYPES.some((each) => each === text);
}

/** The value `text` gives a variable of `baseType`, or `text` itself. */
function valueOf(baseType: BaseType, text: string): string | number | boolean {
  switch (baseType) {
    case "integer":
    case "float":
      return enteredDecimal(text);
    case "boolean":
      return text === "true" ? true : text === "false" ? false : text;
    default:
      return text;
  }
}

/** The variable `name` of `value`, if the fields can show the value. */
function variableOf(name: string, value: QtiValue): Variable | undefined {
  const identifiers =
    "list" in value &&
    value.list !== null &&
    Object.keys(value.list).length === 1
      ? value.list["identifier"]
      : undefined;
  if (
    Array.isArray(identifiers) &&
    identifiers.every((each) => typeof each === "string")
  ) {
    return {
      key: name,
      name,
      baseType: "identifiers",
      value: identifiers.join(" "),
    };
  }
  const [held, ...more] =
    "base" in value && value.base !== null ? Object.entries(value.base) : [];
  if (held === undefined || more.length > 0) {
    return undefined;
  }
  const [baseType, given] = held;
  return isBaseType(baseType) &&
    ["string", "number", "boolean"].includes(typeof given)
    ? { key: name, name, baseType, value: String(given) }
    : undefined;
}

/** The context `environment` and `values` state, as the API gives them. */
export function contextOf(
  environment: string | null | undefined,
  values: Readonly<Record<string, QtiValue>> | undefined,
): AttemptContext {
  const entries = Object.entries(values ?? {}).map(
    ([name, value]) => [name, variableOf(name, value)] as const,
  );
  return {
    environment: environment ?? "",
    variables: entries.flatMap(([, variable]) =>
      variable === undefined ? [] : [variable],
    ),
    others: entries.flatMap(([name, variable]) =>
      variable === undefined ? [name] : [],
    ),
  };
}

/**
 * Whether the fields of a context are shown: where the content declares a
 * variable, as `isDeclared` says, or a value is held, which can then be taken
 * out. They stay once the last is, under the focus of who took it out.
 */
export function useContextShown(isDeclared: boolean, isHeld: boolean): boolean {
  const [wasHeld, setWasHeld] = useState(isHeld);
  if (isHeld && !wasHeld) {
    setWasHeld(true);
  }
  return isDeclared || isHeld || wasHeld;
}

/** The variables of `context` the author has entered something of. */
function entered(context: AttemptContext): readonly Variable[] {
  return context.variables.filter(
    ({ name, value }) => name !== "" || value !== "",
  );
}

/** The members of a request that state `context`. */
export function contextMembers(context: AttemptContext): ContextMembers {
  const variables = entered(context);
  return {
    ...(context.environment === ""
      ? {}
      : { environment_identifier: context.environment }),
    ...(variables.length === 0
      ? {}
      : {
          context_values: Object.fromEntries(
            variables.map(({ name, baseType, value }) => [
              name,
              baseType === "identifiers"
                ? {
                    list: { identifier: value.split(/[\s,]+/).filter(Boolean) },
                  }
                : { base: { [baseType]: valueOf(baseType, value) } },
            ]),
          ),
        }),
  };
}

/** The pointer under which the API names the variable `name`. */
function pointerOf(name: string): string {
  // `~` and `/` as a JSON pointer writes them (RFC 6901, section 3).
  return `${VALUES_POINTER}/${name.replaceAll("~", "~0").replaceAll("/", "~1")}`;
}

/**
 * The pointers of the variables of `context` a request cannot carry: one
 * without a name, one named twice, of which it would keep the last, and one
 * named as a value the fields cannot show, which it would replace.
 */
export function contextFaults(context: AttemptContext): readonly string[] {
  const names = entered(context).map(({ name }) => name);
  return names
    .filter(
      (name, index) =>
        name === "" ||
        names.indexOf(name) !== index ||
        context.others.includes(name),
    )
    .map(pointerOf);
}

/** The rule of each field of `context`, by the pointer the API names it. */
export function contextRules(
  context: AttemptContext,
  strings: Strings,
): FieldRules {
  const words = strings.context;
  return {
    "/environment_identifier": words.environmentRule,
    [VALUES_POINTER]: words.variablesRule,
    ...Object.fromEntries(
      context.variables.map(({ name }) => [
        pointerOf(name),
        words.variableRule,
      ]),
    ),
  };
}

/** The fields of `context`, each shown refused as `refusal` names it. */
export function ContextFields({
  context,
  rules,
  refusal,
  onChange,
  hasEnvironment = false,
}: {
  readonly context: AttemptContext;
  readonly rules: FieldRules;
  readonly refusal: Refusal | undefined;
  readonly onChange: (context: AttemptContext) => void;
  /** Whether the environment identifier is entered, as a preview's is. */
  readonly hasEnvironment?: boolean;
}): ReactNode {
  const strings = useStrings();
  const words = strings.context;
  const { variables, others } = context;
  const { errorMessage } = errorAt(refusal, rules, VALUES_POINTER);
  const [group, onRemoval] = useRemoval<HTMLFieldSetElement>();
  const change = (key: string, given: Partial<Variable>) => {
    onChange({
      ...context,
      variables: variables.map((variable) =>
        variable.key === key ? { ...variable, ...given } : variable,
      ),
    });
  };
  return (
    <>
      {hasEnvironment ? (
        <TextField
          label={words.environment}
          description={words.environmentDescription}
          name="environment_identifier"
          autoComplete="off"
          value={context.environment}
          onChange={(environment) => {
            onChange({ ...context, environment });
          }}
          {...errorAt(refusal, rules, "/environment_identifier")}
        />
      ) : null}
      <fieldset ref={group} className="staff-group">
        <legend>{words.variables}</legend>
        <p>{words.variablesDescription}</p>
        {errorMessage === undefined ? null : (
          <RefusedGroup>{errorMessage}</RefusedGroup>
        )}
        {others.length === 0 ? null : <p>{words.others(others.join(", "))}</p>}
        {variables.map((variable, index) => (
          <div key={variable.key} className="staff-filter">
            <TextField
              label={words.variableName}
              name={`variable-${String(index)}`}
              autoComplete="off"
              value={variable.name}
              onChange={(name) => {
                change(variable.key, { name });
              }}
              {...errorAt(refusal, rules, pointerOf(variable.name))}
            />
            <Select<BaseType>
              label={words.variableType}
              value={variable.baseType}
              options={BASE_TYPES.map((baseType) => ({
                value: baseType,
                label: words.baseTypes[baseType],
              }))}
              onChange={(baseType) => {
                change(variable.key, { baseType });
              }}
            />
            <TextField
              label={words.variableValue}
              name={`value-${String(index)}`}
              autoComplete="off"
              value={variable.value}
              onChange={(value) => {
                change(variable.key, { value });
              }}
            />
            <Button
              label={words.removeVariable(variable.name || String(index + 1))}
              onPress={() => {
                onRemoval(() => {
                  onChange({
                    ...context,
                    variables: variables.filter(
                      ({ key }) => key !== variable.key,
                    ),
                  });
                });
              }}
            >
              {words.remove}
            </Button>
          </div>
        ))}
        <Button
          onPress={() => {
            onChange({
              ...context,
              variables: [
                ...variables,
                {
                  key: crypto.randomUUID(),
                  name: "",
                  baseType: "string",
                  value: "",
                },
              ],
            });
          }}
        >
          {words.addVariable}
        </Button>
      </fieldset>
    </>
  );
}
