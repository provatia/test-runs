import { VARIANTS } from "@provatia/tokens";
import "@provatia/tokens/tokens.css";
import type { Preview } from "@storybook/react-vite";
import { type ReactNode, useLayoutEffect } from "react";

import "../src/components/components.css";

/**
 * Shows `children` on the surface of `variant`, as a page of the staff
 * interface shows them. The root element names the variant, so that a dialog,
 * which is rendered at the end of the body, takes it too.
 */
function VariantFrame({
  variant,
  children,
}: {
  readonly variant: string;
  readonly children: ReactNode;
}): ReactNode {
  useLayoutEffect(() => {
    document.documentElement.dataset["provatiaVariant"] = variant;
  }, [variant]);
  return (
    <div
      style={{
        background: "var(--provatia-semantic-color-surface-default)",
        padding: "var(--provatia-semantic-space-inset-region)",
      }}
    >
      {children}
    </div>
  );
}

const PREVIEW: Preview = {
  tags: ["autodocs"],
  globalTypes: {
    variant: {
      description: "Variant of the default theme",
      toolbar: { title: "Variant", items: [...VARIANTS], dynamicTitle: true },
    },
  },
  initialGlobals: { variant: "light" },
  decorators: [
    (Story, { globals }) => (
      <VariantFrame variant={String(globals["variant"])}>
        <Story />
      </VariantFrame>
    ),
  ],
};

export default PREVIEW;
