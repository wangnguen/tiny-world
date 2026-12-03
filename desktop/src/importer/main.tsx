import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import "./import.css";
import { ImportApp } from "./ImportApp";

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <ImportApp />
  </StrictMode>,
);
