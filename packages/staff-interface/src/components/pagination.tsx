/**
 * The pagination of a list of the staff interface: a button to the
 * previous page and one to the next, around the place of the page shown.
 * A list of the API gives a cursor to its next page and no count of its
 * pages, so the control offers no page by its number.
 */
import type { ReactNode } from "react";

import { StepButton } from "./step-button.tsx";

/** The properties of a pagination. */
export interface PaginationProps {
  /** The accessible name of the navigation, which names the list. */
  readonly label: string;
  /** The place of the page shown, such as `Page 2`. */
  readonly pageText: string;
  /** What the button to the previous page shows. */
  readonly previousLabel: string;
  /** What that button does; omitted on the first page. */
  readonly onPrevious?: () => void;
  /** What the button to the next page shows. */
  readonly nextLabel: string;
  /** What that button does; omitted on the last page. */
  readonly onNext?: () => void;
}

/** A pagination. */
export function Pagination({
  label,
  pageText,
  previousLabel,
  onPrevious,
  nextLabel,
  onNext,
}: PaginationProps): ReactNode {
  return (
    <nav className="provatia-pagination" aria-label={label}>
      <StepButton onPress={onPrevious}>{previousLabel}</StepButton>
      <span role="status">{pageText}</span>
      <StepButton onPress={onNext}>{nextLabel}</StepButton>
    </nav>
  );
}
