import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import "./notes.css";
import { NotesApp } from "./NotesApp";

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <NotesApp />
  </StrictMode>,
);
