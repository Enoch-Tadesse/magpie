import { StrictMode } from "react";
import { createRoot } from "react-dom/client";

import "@/index.css";
import { followAppearance } from "@/lib/appearance";

import { SettingsPage } from "./SettingsPage";

// The window is shown once the page has rendered, so the theme comes first.
void followAppearance().finally(() =>
  createRoot(document.getElementById("root")!).render(
    <StrictMode>
      <SettingsPage />
    </StrictMode>,
  ),
);
