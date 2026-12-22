import { createRoot } from "react-dom/client";
import { App } from "./App";
import { applyTheme, loadStoredTheme, systemTheme } from "./theme";
import "./styles/tokens.css";
import "./styles/app.css";
import "./styles/look.css";
import "./styles/ask-ai.css";

// On a Mac the app draws its own title bar, around the window buttons.
if (/Mac/.test(navigator.platform)) {
  document.documentElement.dataset.platform = "mac";
}

applyTheme(loadStoredTheme() ?? systemTheme());

const container = document.getElementById("root");
if (!container) throw new Error("Missing #root element");
createRoot(container).render(<App />);
