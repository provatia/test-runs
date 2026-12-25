import "@provatia/tokens/tokens.css";
import { StrictMode } from "react";
import { createRoot } from "react-dom/client";

import { App } from "./app.tsx";
import "./components/components.css";
import "./staff.css";

const root = document.getElementById("root");
if (root === null) {
  throw new Error("the page has no element #root to render into");
}
createRoot(root).render(
  <StrictMode>
    <App />
  </StrictMode>,
);
