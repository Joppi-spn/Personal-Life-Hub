import type { AppErrorPayload } from "@/types/ipc";

/** 将 IPC 抛出的统一错误对象转换为可展示的 `{ code, message }`。 */
export function toAppError(error: unknown): AppErrorPayload {
  if (typeof error === "object" && error !== null) {
    const candidate = error as Record<string, unknown>;
    if (typeof candidate.code === "string" && typeof candidate.message === "string") {
      return { code: candidate.code, message: candidate.message };
    }
  }
  if (error instanceof Error) {
    return { code: "UNKNOWN", message: error.message };
  }
  return { code: "UNKNOWN", message: String(error) };
}
