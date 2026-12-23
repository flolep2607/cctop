import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import "./index.css";
import App from "./App.tsx";

// iOS lays its keyboard over the page and tells only the visual viewport, so
// the height is read from there; the viewport meta covers Android. Not while
// pinched: a zoomed page sees less of itself but has not shrunk. Safari also
// pans the page to reach the field, which nothing here needs once it fits.
const viewport = window.visualViewport;
viewport?.addEventListener("resize", () => {
  if (viewport.scale !== 1) return;
  document.documentElement.style.setProperty("--app-h", viewport.height + "px");
  window.scrollTo(0, 0);
});

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <App />
  </StrictMode>,
);
