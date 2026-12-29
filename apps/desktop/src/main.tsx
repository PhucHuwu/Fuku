import "./older";
import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { App } from "./App";
import { language } from "./i18n";
import "@fontsource-variable/inter/wght.css";
import "@fontsource-variable/lexend/wght.css";
import "@fontsource-variable/nunito/wght.css";
import "@fontsource-variable/source-serif-4/wght.css";
import "@fontsource/be-vietnam-pro/400.css";
import "@fontsource/be-vietnam-pro/500.css";
import "@fontsource/be-vietnam-pro/600.css";
import "@fontsource/be-vietnam-pro/700.css";
import { watch } from "./log";
import "./styles.css";
import { focusClicked, isMac } from "./system";
import { Safe } from "./ui";

watch();
if (isMac) document.addEventListener("mousedown", focusClicked);
document.documentElement.lang = language;
createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <Safe>
      <App />
    </Safe>
  </StrictMode>,
);
