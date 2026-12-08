import { toLocalDateKey } from "@/lib/task";

/**
 * 本地时钟与「今天」的来源。
 *
 * 正常运行时直接使用系统时间；为验证跨天行为，开发环境可通过
 * `window.__PLH_CLOCK__.set("2026-12-08T00:01:00")` 覆盖当前时刻，
 * 不需要修改 Windows 系统时钟。覆盖只存在于当前窗口内存中。
 */
export const CLOCK_CHANGED_EVENT = "plh:clock-changed";

let clockOverride: Date | null = null;

export function setClockOverride(value: string | null): void {
  if (!value) {
    clockOverride = null;
  } else {
    const parsed = new Date(value);
    clockOverride = Number.isNaN(parsed.getTime()) ? null : parsed;
  }
  window.dispatchEvent(new Event(CLOCK_CHANGED_EVENT));
}

export function nowLocal(): Date {
  return clockOverride ? new Date(clockOverride.getTime()) : new Date();
}

/** 按本地日期返回今天（YYYY-MM-DD），与后端 dashboard_summary 的 `date` 参数一致。 */
export function todayKey(): string {
  return toLocalDateKey(nowLocal());
}

export function isClockOverridden(): boolean {
  return clockOverride !== null;
}
