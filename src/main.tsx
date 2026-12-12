import React from "react";
import ReactDOM from "react-dom/client";
import App from "./App";
import { api } from "./api";
import { installErrorHandlers, reportError } from "./errors";
import "./styles.css";

installErrorHandlers();
window.addEventListener("error", (e) => {
  void api.logError(String(e.error ?? e.message)).catch((err) => reportError(err));
});
window.addEventListener("unhandledrejection", (e) => {
  void api.logError(String(e.reason)).catch((err) => reportError(err));
});

ReactDOM.createRoot(document.getElementById("root")!).render(
  <React.StrictMode>
    <App />
  </React.StrictMode>,
);
