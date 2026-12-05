import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
// Global styles load first so component styles can override them.
import "./styles/fonts.css";
import "./styles/tokens.css";
import "./styles/base.css";
import { App } from "./app/App";

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <App />
  </StrictMode>,
);
