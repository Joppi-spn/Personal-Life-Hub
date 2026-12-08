import type { RecurrenceRule, Task, TaskStatus } from "@/types/ipc";

/**
 * 任务展示层工具：类型判定、状态文案、日期时间转换。
 * 只做展示与表单转换，不复制后端业务规则。
 */

export interface StatusMeta {
  label: string;
  className: string;
  /** 已延期是根据截止日期动态派生的展示状态，不持久化。 */
  derived?: boolean;
}

const ACTIVE_STATUSES: TaskStatus[] = ["todo", "in_progress", "partially_completed"];

export const TASK_STATUS_FILTER_OPTIONS: { value: "all" | TaskStatus | "overdue"; label: string }[] = [
  { value: "all", label: "全部状态" },
  { value: "todo", label: "待办" },
  { value: "in_progress", label: "进行中" },
  { value: "partially_completed", label: "部分完成" },
  { value: "overdue", label: "已延期" },
  { value: "completed", label: "已完成" },
  { value: "cancelled", label: "已取消" },
];

export function toLocalDateKey(date: Date = new Date()): string {
  const offsetMs = date.getTimezoneOffset() * 60_000;
  return new Date(date.getTime() - offsetMs).toISOString().slice(0, 10);
}

/** 在本地日期键上加减天数，用于重复实例查询窗口。 */
export function addDays(dateKey: string, days: number): string {
  const [year, month, day] = dateKey.split("-").map(Number);
  const date = new Date(year, month - 1, day);
  date.setDate(date.getDate() + days);
  return toLocalDateKey(date);
}

/**
 * 页面查询重复实例的日期窗口：覆盖昨天到未来一周。
 * 查询该范围会触发 Rust 按需补齐实例；完整任务列表仍由无日期条件的查询读取。
 */
export function recurrenceWindow(today: string = toLocalDateKey()): {
  fromDate: string;
  toDate: string;
} {
  return { fromDate: addDays(today, -1), toDate: addDays(today, 7) };
}

/** 周一至周日位掩码：bit0=周一 … bit6=周日（与后端一致）。 */
export const WEEKDAY_OPTIONS: { value: number; label: string }[] = [
  { value: 0, label: "周一" },
  { value: 1, label: "周二" },
  { value: 2, label: "周三" },
  { value: 3, label: "周四" },
  { value: 4, label: "周五" },
  { value: 5, label: "周六" },
  { value: 6, label: "周日" },
];

export function encodeWeekdaysMask(days: number[]): number {
  return days.reduce((mask, day) => mask | (1 << day), 0);
}

export function decodeWeekdaysMask(mask: number | null): number[] {
  if (!mask) return [];
  return WEEKDAY_OPTIONS.filter((option) => (mask & (1 << option.value)) !== 0).map(
    (option) => option.value,
  );
}

/** 重复规则展示文案，例如“每天”“每周一、周三”。 */
export function formatRecurrence(
  rule: Pick<RecurrenceRule, "frequency" | "weekdaysMask"> | null,
): string {
  if (!rule) return "重复规则";
  if (rule.frequency === "daily") return "每天";

  const labels = decodeWeekdaysMask(rule.weekdaysMask).map((day) =>
    WEEKDAY_OPTIONS[day].label.replace(/^周/, ""),
  );
  return labels.length > 0 ? `每周${labels.join("、")}` : "每周";
}

export function isActiveStatus(status: TaskStatus): boolean {
  return ACTIVE_STATUSES.includes(status);
}

export function isOverdue(task: Task, today: string = toLocalDateKey()): boolean {
  return (
    isActiveStatus(task.status) &&
    task.dueDate !== null &&
    task.dueDate < today
  );
}

/** Inbox：没有截止日期、没有时间块、也不是重复实例。 */
export function isInboxTask(task: Task): boolean {
  return (
    task.dueDate === null &&
    task.scheduledStartAt === null &&
    task.occurrenceDate === null
  );
}

export function describeTaskType(task: Task): string {
  const hasDue = task.dueDate !== null;
  const hasSchedule = task.scheduledStartAt !== null && task.estimatedDurationMinutes !== null;

  if (hasDue && hasSchedule) return "截止日期 + 时间块";
  if (hasDue) return "截止日期任务";
  if (hasSchedule) return "时间块任务";
  return "Inbox 任务";
}

export function taskStatusMeta(task: Task, today: string = toLocalDateKey()): StatusMeta {
  if (isOverdue(task, today)) {
    return { label: "已延期", className: "bg-destructive/10 text-destructive", derived: true };
  }

  switch (task.status) {
    case "in_progress":
      return { label: "进行中", className: "bg-primary/10 text-primary" };
    case "partially_completed":
      return { label: "部分完成", className: "bg-warning/15 text-warning" };
    case "completed":
      return { label: "已完成", className: "bg-success/15 text-success" };
    case "cancelled":
      return { label: "已取消", className: "bg-muted text-muted-foreground" };
    case "todo":
    default:
      return { label: "待办", className: "bg-muted text-muted-foreground" };
  }
}

function pad(value: number): string {
  return String(value).padStart(2, "0");
}

/** UTC RFC 3339 → 本地日期与时间，用于表单回填。 */
export function parseScheduledLocal(iso: string | null): { date: string; time: string } {
  if (!iso) return { date: "", time: "" };
  const parsed = new Date(iso);
  if (Number.isNaN(parsed.getTime())) return { date: "", time: "" };
  return {
    date: toLocalDateKey(parsed),
    time: `${pad(parsed.getHours())}:${pad(parsed.getMinutes())}`,
  };
}

/** 本地执行日期 + 开始时间 → UTC RFC 3339（秒级），与后端存储格式一致。 */
export function composeScheduledUtc(dateKey: string, time: string): string {
  const [year, month, day] = dateKey.split("-").map(Number);
  const [hours, minutes] = time.split(":").map(Number);
  const local = new Date(year, month - 1, day, hours, minutes, 0, 0);
  return local.toISOString().replace(/\.\d{3}Z$/, "Z");
}

export function formatDueDate(dueDate: string): string {
  const [year, month, day] = dueDate.split("-").map(Number);
  const currentYear = new Date().getFullYear();
  return year === currentYear ? `${month}月${day}日` : `${year}年${month}月${day}日`;
}

export function formatScheduled(iso: string): string {
  const { date, time } = parseScheduledLocal(iso);
  if (!date) return "时间无效";
  return `${formatDueDate(date)} ${time}`;
}

export function formatMinutes(total: number): string {
  const hours = Math.floor(total / 60);
  const minutes = total % 60;
  if (hours === 0) return `${minutes} 分钟`;
  if (minutes === 0) return `${hours} 小时`;
  return `${hours} 小时 ${minutes} 分钟`;
}

export function formatTimestamp(iso: string | null): string {
  if (!iso) return "—";
  const parsed = new Date(iso);
  if (Number.isNaN(parsed.getTime())) return "—";
  const date = toLocalDateKey(parsed);
  return `${date} ${pad(parsed.getHours())}:${pad(parsed.getMinutes())}`;
}

// ---------------------------------------------------------------------------
// T05 首页与日程展示
// ---------------------------------------------------------------------------

const WEEKDAY_NAMES = ["周日", "周一", "周二", "周三", "周四", "周五", "周六"];

/** 日期标题，例如「2026年12月7日 周一」。 */
export function formatDateLabel(dateKey: string): string {
  const [year, month, day] = dateKey.split("-").map(Number);
  const date = new Date(year, month - 1, day);
  if (Number.isNaN(date.getTime())) return dateKey;
  return `${year}年${month}月${day}日 ${WEEKDAY_NAMES[date.getDay()]}`;
}

/** UTC 时间戳 → 本地时钟 HH:mm。 */
export function formatClockTime(iso: string): string {
  const parsed = new Date(iso);
  if (Number.isNaN(parsed.getTime())) return "—";
  return `${pad(parsed.getHours())}:${pad(parsed.getMinutes())}`;
}

/** 时间块区间，例如「09:00 – 10:30」。 */
export function formatTimeRange(iso: string, durationMinutes: number): string {
  const start = new Date(iso);
  if (Number.isNaN(start.getTime())) return "时间无效";
  const end = new Date(start.getTime() + durationMinutes * 60_000);
  return `${pad(start.getHours())}:${pad(start.getMinutes())} – ${pad(end.getHours())}:${pad(end.getMinutes())}`;
}

/** 提醒等时刻的本地展示，例如「12月7日 09:00」。 */
export function formatDateTime(iso: string): string {
  const parsed = new Date(iso);
  if (Number.isNaN(parsed.getTime())) return "—";
  return `${formatDueDate(toLocalDateKey(parsed))} ${pad(parsed.getHours())}:${pad(parsed.getMinutes())}`;
}
