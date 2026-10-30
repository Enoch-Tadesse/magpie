import { StrictMode } from "react";
import { createRoot } from "react-dom/client";

import "@/index.css";
import { followAppearance } from "@/lib/appearance";

import { SettingsPage } from "./SettingsPage";

void followAppearance();

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <SettingsPage />
  </StrictMode>,
);
