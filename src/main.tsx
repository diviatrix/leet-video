import React from "react";
import ReactDOM from "react-dom/client";
import App from "./App";
import { api } from "./api";
import "./styles.css";

// Ошибки UI — в лог приложения (stderr): иначе крах интерфейса «тихий».
function reportError(prefix: string, error: unknown) {
  const message =
    error instanceof Error ? `${prefix}: ${error.stack ?? error.message}` : `${prefix}: ${String(error)}`;
  void api.logError(message).catch(() => {});
}

window.addEventListener("error", (e) => reportError("error", e.error ?? e.message));
window.addEventListener("unhandledrejection", (e) => reportError("unhandledrejection", e.reason));

ReactDOM.createRoot(document.getElementById("root")!).render(
  <React.StrictMode>
    <App />
  </React.StrictMode>,
);
