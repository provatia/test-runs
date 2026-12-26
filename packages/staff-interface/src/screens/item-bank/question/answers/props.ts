/** What the fields of the answers of every kind are given. */
import type { Faults } from "../faults.ts";
import type { Asked, Place } from "./asked.ts";

/** The properties of what stands below the fields. */
export interface RowsProps {
  readonly draft: Asked;
  /** The place of each field. */
  readonly place: Place;
  /** Whether it gives points of its own, as a part may not. */
  readonly isScored: boolean;
  readonly faults: Faults;
  readonly onChange: (change: Partial<Asked>) => void;
}

/** The properties of the fields themselves. */
export interface AnswersProps extends RowsProps {
  /** Makes the place `id` of the text words like the others again. */
  readonly onUnmark: (id: string) => void;
  /** Takes the row of each place, of which one just made has the focus. */
  readonly rowRef: (row: HTMLElement | null) => void;
}
