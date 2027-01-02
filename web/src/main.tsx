import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { App } from "./App";
import { ErrorBoundary } from "./components/ErrorBoundary";
import "./index.css";
import "./theme.css";
import "./operator.css";

try {
  const storedTheme = localStorage.getItem("klar_theme");
  if (storedTheme === "light" || storedTheme === "dark") {
    document.documentElement.dataset.theme = storedTheme;
    document.documentElement.classList.toggle("dark", storedTheme !== "light");
  }
} catch {
  // Private mode / sandboxed iframe — default dark theme stays active.
}

/**
 * Home Assistant's `hass-subpage` applies `padding-bottom: var(--safe-area-inset-bottom)`
 * outside its `height: calc(... - var(--safe-area-inset-bottom))`, leaving a dead ~34pt bar
 * below `ha-panel-iframe` on iOS, and inherits HA's header background (e.g. purple theme).
 * When running same-origin inside `<hass-subpage>`, let the iframe fill the full height,
 * forward `--safe-area-inset-bottom` into `--klar-safe-bottom`, and match the HA toolbar
 * to Klar's neutral dark/light palette.
 */
function fitHomeAssistantIframe() {
  try {
    const frame = window.frameElement as HTMLElement | null;
    const subpage = frame?.parentElement;
    if (!frame || subpage?.tagName !== "HASS-SUBPAGE") return;
    const light = document.documentElement.dataset.theme === "light";
    subpage.style.setProperty("--app-header-background-color", light ? "#ece5d8" : "#1a1a1a");
    subpage.style.setProperty("--app-header-text-color", light ? "#1a1918" : "#f4efe6");
    subpage.style.setProperty("--sidebar-icon-color", light ? "#1a1918" : "#f4efe6");
    subpage.style.setProperty("--app-header-border-bottom", light ? "1px solid #d6cdbe" : "1px solid #323232");
    const content = subpage.shadowRoot?.querySelector<HTMLElement>(".content");
    if (!content) return;
    const safeBottom = getComputedStyle(subpage).getPropertyValue("--safe-area-inset-bottom").trim();
    if (safeBottom && safeBottom !== "0px") {
      document.documentElement.style.setProperty("--klar-safe-bottom", safeBottom);
    }
    // HA's .toolbar already sits above the iframe and absorbs safe-area-inset-top.
    document.documentElement.style.setProperty("--klar-safe-top", "0px");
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
new MutationObserver(fitHomeAssistantIframe).observe(document.documentElement, {
  attributes: true,
  attributeFilter: ["data-theme"],
});

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <ErrorBoundary>
      <App />
    </ErrorBoundary>
  </StrictMode>,
);
