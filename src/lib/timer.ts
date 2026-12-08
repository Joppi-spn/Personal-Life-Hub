import type { TimeSessionStatus } from "@/types/ipc";

/** 全局计时器的展示辅助：时长格式化与本地时间输入框转换。 */

function pad(value: number): string {
  return String(value).padStart(2, "0");
}

/** 秒数 → HH:MM:SS；负值按 0 处理，超过 24 小时照常显示。 */
export function formatElapsed(totalSeconds: number): string {
  const seconds = Math.max(0, Math.floor(totalSeconds));
  const hours = Math.floor(seconds / 3600);
  const minutes = Math.floor((seconds % 3600) / 60);
  const rest = seconds % 60;
  return `${pad(hours)}:${pad(minutes)}:${pad(rest)}`;
}

/** UTC RFC 3339 → `datetime-local` 输入值（本地时间，分钟精度）。 */
export function toLocalDateTimeInput(iso: string | null): string {
  if (!iso) return "";
  const parsed = new Date(iso);
  if (Number.isNaN(parsed.getTime())) return "";
  return `${parsed.getFullYear()}-${pad(parsed.getMonth() + 1)}-${pad(parsed.getDate())}T${pad(
    parsed.getHours(),
  )}:${pad(parsed.getMinutes())}`;
}

/** `datetime-local` 输入值 → UTC RFC 3339（秒级），与后端存储格式一致。 */
export function fromLocalDateTimeInput(value: string): string | null {
  if (!value) return null;
  const parsed = new Date(value);
  if (Number.isNaN(parsed.getTime())) return null;
  return parsed.toISOString().replace(/\.\d{3}Z$/, "Z");
}

export const TIMER_STATUS_LABELS: Record<TimeSessionStatus, string> = {
  running: "进行中",
  paused: "已暂停",
  completed: "已结束",
  needs_review: "待核对",
  discarded: "已放弃",
};

export function timerStatusLabel(status: TimeSessionStatus): string {
  return TIMER_STATUS_LABELS[status] ?? status;
}
