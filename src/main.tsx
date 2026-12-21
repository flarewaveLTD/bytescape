import { createRoot } from "react-dom/client";
import { App } from "./App";
import { applyTheme, loadStoredTheme, systemTheme } from "./theme";
import "./styles/tokens.css";
import "./styles/app.css";
import "./styles/glass.css";

// The desktop app on macOS draws its own title bar area around the traffic lights.
if (/Electron/.test(navigator.userAgent) && /Mac/.test(navigator.platform)) {
  document.documentElement.dataset.platform = "mac";
}

applyTheme(loadStoredTheme() ?? systemTheme());

const container = document.getElementById("root");
if (!container) throw new Error("Missing #root element");
createRoot(container).render(<App />);
