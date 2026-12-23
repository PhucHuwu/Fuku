import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { App } from "./App";
import "@fontsource-variable/inter/wght.css";
import "./styles.css";
import { Safe } from "./ui";

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <Safe>
      <App />
    </Safe>
  </StrictMode>,
);
