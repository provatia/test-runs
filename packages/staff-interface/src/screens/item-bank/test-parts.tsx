/** The sections of a test, under the title of their test part where it says more. */
import { Fragment, type ReactNode } from "react";

import { partTitle } from "./sections.ts";

/** What `children` shows of each section of `parts`, the test parts of a test. */
export function TestParts<Section extends { readonly title: string }>({
  parts,
  children,
}: {
  readonly parts: readonly {
    readonly title?: string | undefined;
    readonly sections: readonly Section[];
  }[];
  /** Shows a section, under a heading of the level it is given. */
  readonly children: (section: Section, Heading: "h2" | "h3") => ReactNode;
}): ReactNode {
  return parts.map((part, index) => {
    const title = partTitle(part, parts);
    const sections = part.sections.map((section, place) => (
      <Fragment key={place}>
        {children(section, title === undefined ? "h2" : "h3")}
      </Fragment>
    ));
    return title === undefined ? (
      <Fragment key={index}>{sections}</Fragment>
    ) : (
      <section key={index} className="staff-section">
        <h2>{title}</h2>
        {sections}
      </section>
    );
  });
}
