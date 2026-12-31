import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { App } from "./App";
import { ErrorBoundary } from "./components/ErrorBoundary";
import "./index.css";
import "./theme.css";
import "./operator.css";
import "./wizard.css";

const storedTheme = localStorage.getItem("klar_theme");
if (storedTheme === "light" || storedTheme === "dark") {
  document.documentElement.dataset.theme = storedTheme;
  document.documentElement.classList.toggle("dark", storedTheme !== "light");
}

/**
 * Home Assistant's `hass-subpage` applies `padding-bottom: var(--safe-area-inset-bottom)`
 * outside its `height: calc(... - var(--safe-area-inset-bottom))`, leaving a dead ~34pt bar
 * below `ha-panel-iframe` on iOS. When running same-origin inside `<hass-subpage>`, let the
 * iframe fill the full height and forward the safe-area inset into `--klar-safe-bottom`.
 */
function fitHomeAssistantIframe() {
  try {
    const frame = window.frameElement as HTMLElement | null;
    const subpage = frame?.parentElement;
    if (!frame || subpage?.tagName !== "HASS-SUBPAGE") return;
    const content = subpage.shadowRoot?.querySelector<HTMLElement>(".content");
    if (!content) return;
    const safeBottom = getComputedStyle(subpage).getPropertyValue("--safe-area-inset-bottom").trim();
    if (safeBottom && safeBottom !== "0px") {
      document.documentElement.style.setProperty("--klar-safe-bottom", safeBottom);
    }
    content.style.paddingBottom = "0px";
    content.style.height = "calc(100% - 1px - var(--header-height, 0px) - var(--safe-area-inset-top, 0px))";
    content.style.overflow = "hidden";
  } catch {
    // Cross-origin or standalone — nothing to adjust.
  }
}

fitHomeAssistantIframe();
window.requestAnimationFrame(fitHomeAssistantIframe);
window.addEventListener("resize", fitHomeAssistantIframe);

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <ErrorBoundary>
      <App />
    </ErrorBoundary>
  </StrictMode>,
);
