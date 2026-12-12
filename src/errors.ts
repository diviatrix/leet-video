type ErrorHandler = (message: string) => void;

const handlers = new Set<ErrorHandler>();

export const onErrors = (fn: ErrorHandler): (() => void) => {
  handlers.add(fn);
  return () => {
    handlers.delete(fn);
  };
};

export const reportError = (err: unknown): void => {
  const message = err instanceof Error ? `${err.name}: ${err.message}` : String(err);
  handlers.forEach((fn) => fn(message));
};

export const installErrorHandlers = (): void => {
  window.addEventListener("error", (e) => reportError(e.error ?? e.message));
  window.addEventListener("unhandledrejection", (e) => reportError(e.reason));
};
