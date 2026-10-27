import { StrictMode } from "react";
import { createRoot } from "react-dom/client";

import "@/index.css";
import { followAppearance } from "@/lib/appearance";

import { Panel } from "./Panel";

void followAppearance();

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <Panel />
  </StrictMode>,
);
