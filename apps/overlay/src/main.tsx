import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { App } from "./App.tsx";
import "./styles/theme.css";
import "./styles/overlay.css";
import "./styles/question.css";
import "./styles/round.css";
import "./styles/people.css";

const root = document.getElementById("root");
if (root === null) {
  throw new Error("Overlay root element #root is missing from index.html");
}
createRoot(root).render(
  <StrictMode>
    <App />
  </StrictMode>,
);
