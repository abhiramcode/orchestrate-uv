import type { AppError } from "@/lib/ipc";

export type { AppError };

export function isAppError(value: unknown): value is AppError {
  return (
    typeof value === "object" && value !== null && typeof (value as { code?: unknown }).code === "string"
  );
}

/** Plain-language summary plus optional technical detail for ErrorState. */
export function describeError(error: unknown): { summary: string; detail?: string } {
  if (isAppError(error)) {
    switch (error.code) {
      case "uvNotFound":
        return { summary: "uv isn't installed, or the app can't find it." };
      case "uvTooOld":
        return {
          summary: `Your uv version (${error.found}) is older than this app supports (${error.minimum} or newer).`,
        };
      case "uvFailed":
        return {
          summary: `uv reported an error${error.exitCode != null ? ` (exit code ${error.exitCode})` : ""}.`,
          detail: `$ ${error.command}\n\n${error.stderrTail}`,
        };
      case "parseFailed":
        return {
          summary: `The app didn't understand uv's output for ${error.what}. Your uv version may be newer than this app.`,
          detail: error.detail,
        };
      case "invalidInput":
        return { summary: `${error.field}: ${error.reason}` };
      case "notFound":
        return { summary: "A file or folder no longer exists.", detail: error.path };
      case "io":
        return { summary: error.message, detail: error.path ?? undefined };
      case "busy":
        return { summary: `Another operation is already working on ${error.resource}.` };
      case "timeout":
        return {
          summary: `uv took longer than ${error.seconds} seconds and was stopped.`,
          detail: `$ ${error.command}`,
        };
      case "cancelled":
        return { summary: "The operation was cancelled." };
    }
  }
  if (error instanceof Error) return { summary: error.message, detail: error.stack };
  if (typeof error === "string") return { summary: error };
  return { summary: "An unexpected error occurred.", detail: safeStringify(error) };
}

function safeStringify(value: unknown): string | undefined {
  try {
    return JSON.stringify(value, null, 2);
  } catch {
    return undefined;
  }
}
