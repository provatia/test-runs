/**
 * The button that saves a file the API answers with, as the browser saves
 * a download, and beside it that the file is awaited, or why it was refused.
 */
import { type ReactNode, useRef } from "react";

import { useOperation } from "../api/operation.ts";
import { Fetching } from "../api/reads.tsx";
import { type FieldRules, RefusalNotice } from "../api/refusal.tsx";
import { Button, type ButtonVariant } from "../components/index.ts";
import { useStrings } from "../locales/localization.tsx";

/**
 * Saves `content` under the name `name`. The browser finds the content as it
 * parses the address of the link followed (URL Standard, "URL parsing",
 * which sets the URL's blob URL entry), so the address is released at once.
 */
export function saveFile(content: Blob, name: string): void {
  const address = URL.createObjectURL(content);
  const link = document.createElement("a");
  link.href = address;
  link.download = name;
  link.click();
  URL.revokeObjectURL(address);
}

/** The button of `label`. */
export function FileButton({
  label,
  path,
  body,
  made,
  name,
  rules = {},
  variant = "secondary",
}: {
  readonly label: string;
  /** The path of the API that answers with the file. */
  readonly path: string;
  /** What the file is made of, for one a `POST` asks for. */
  readonly body?: object;
  /** Makes the file that is saved, where it is not the answer itself. */
  readonly made?: (answer: Blob) => Promise<Blob>;
  /** The name the file is saved under. */
  readonly name: string;
  /** What each member of `body` must be, by its pointer. */
  readonly rules?: FieldRules;
  readonly variant?: ButtonVariant;
}): ReactNode {
  const strings = useStrings();
  const saving = useOperation();
  const place = useRef<HTMLDivElement>(null);
  const save = async () => {
    const answer = await (body === undefined
      ? saving.sendForFile("GET", path)
      : saving.sendForFile("POST", path, { body }));
    if (answer === undefined) {
      return;
    }
    if (answer.ok) {
      saveFile(
        made === undefined ? answer.value : await made(answer.value),
        name,
      );
    }
    // Whoever has closed the popover it stands in learns of a refusal too.
    place.current?.closest<HTMLElement>("[popover]")?.togglePopover(!answer.ok);
  };
  return (
    <div ref={place} data-stays-open>
      <Button variant={variant} onPress={save}>
        {label}
      </Button>
      <Fetching isAwaited={saving.isPending} text={strings.fetching} />
      <RefusalNotice refusal={saving.refusal} rules={rules} isAlone />
    </div>
  );
}
