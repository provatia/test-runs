import { useState } from "react";
import { expect, test } from "vitest";
import { userEvent } from "vitest/browser";

import { Pagination } from "../../src/components/pagination.tsx";
import { showScreen } from "../support.tsx";

/** The pagination of a list of three pages. */
function Entries() {
  const [page, setPage] = useState(1);
  return (
    <Pagination
      label="Pages of entries"
      pageText={`Page ${String(page)}`}
      previousLabel="Previous page"
      {...(page > 1
        ? {
            onPrevious: () => {
              setPage(page - 1);
            },
          }
        : {})}
      nextLabel="Next page"
      {...(page < 3
        ? {
            onNext: () => {
              setPage(page + 1);
            },
          }
        : {})}
    />
  );
}

test("the button pressed keeps the focus on the last page, where it does nothing more", async () => {
  const { host } = showScreen(<Entries />);
  const [previous, next] = host.querySelectorAll("button");
  const status = host.querySelector('[role="status"]');
  expect(previous?.getAttribute("aria-disabled")).toBe("true");
  await userEvent.keyboard("{Tab}{Enter}");
  expect(status?.textContent).toBe("Page 1");
  await userEvent.keyboard("{Tab}{Enter}{Enter}");
  expect(status?.textContent).toBe("Page 3");
  expect(next?.getAttribute("aria-disabled")).toBe("true");
  expect(document.activeElement).toBe(next);
  await userEvent.keyboard("{Enter}");
  expect(status?.textContent).toBe("Page 3");
  await userEvent.keyboard("{Shift>}{Tab}{/Shift} ");
  expect(status?.textContent).toBe("Page 2");
  expect(next?.hasAttribute("aria-disabled")).toBe(false);
});
