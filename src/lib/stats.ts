import {
  addDays,
  formatClockTime,
  formatDateLabel,
  formatDateTime,
  formatDueDate,
  formatMinutes,
  toLocalDateKey,
} from "@/lib/task";
import type {
  StatsBucket,
  StatsDimension,
  StatsPeriod,
  StatsPoint,
  StatsSummary,
} from "@/types/ipc";

/** 统计页展示层工具：本地周期边界、对比文案与时长格式。 */

export interface PeriodRange {
  from: string;
  to: string;
}

export const STATS_PERIOD_OPTIONS: { value: StatsPeriod; label: string }[] = [
  { value: "day", label: "日" },
  { value: "week", label: "周" },
  { value: "month", label: "月" },
];

export const STATS_DIMENSION_OPTIONS: { value: StatsDimension; label: string }[] = [
  { value: "category", label: "活动分类" },
  { value: "learning_topic", label: "学习方向" },
  { value: "project", label: "项目" },
];

function pad(value: number): string {
  return String(value).padStart(2, "0");
}

/** 本地周期边界：日 = 当天；周 = 周一至周日；月 = 自然月。 */
export function periodRange(period: StatsPeriod, anchor: string): PeriodRange {
  if (period === "day") {
    return { from: anchor, to: anchor };
  }

  const [year, month] = anchor.split("-").map(Number);

  if (period === "week") {
    const date = new Date(year, month - 1, Number(anchor.slice(8, 10)));
    const offsetToMonday = (date.getDay() + 6) % 7;
    const from = addDays(anchor, -offsetToMonday);
    return { from, to: addDays(from, 6) };
  }

  const first = `${year}-${pad(month)}-01`;
  const lastDay = new Date(year, month, 0).getDate();
  return { from: first, to: `${year}-${pad(month)}-${pad(lastDay)}` };
}

/** 按周期前后移动锚点日期，用于上一周期 / 下一周期。 */
export function shiftAnchor(period: StatsPeriod, anchor: string, direction: 1 | -1): string {
  if (period === "day") return addDays(anchor, direction);
  if (period === "week") return addDays(anchor, direction * 7);

  const [year, month] = anchor.split("-").map(Number);
  return toLocalDateKey(new Date(year, month - 1 + direction, 1));
}

export function periodLabel(period: StatsPeriod, from: string, to: string, anchor: string): string {
  if (period === "day") return formatDateLabel(anchor);
  if (period === "week") return `${formatDueDate(from)} – ${formatDueDate(to)}`;

  const [year, month] = from.split("-").map(Number);
  return `${year}年${month}月`;
}

export function dimensionBuckets(summary: StatsSummary, dimension: StatsDimension): StatsBucket[] {
  switch (dimension) {
    case "learning_topic":
      return summary.learningTopics;
    case "project":
      return summary.projects;
    case "category":
    default:
      return summary.categories;
  }
}

/** 分桶占比，按秒计算，避免分钟取整后百分比失真。 */
export function bucketShare(bucket: StatsBucket, totalSeconds: number): number {
  if (totalSeconds <= 0) return 0;
  return (bucket.seconds / totalSeconds) * 100;
}

/** 原始记录使用秒级展示，便于与图表和手算结果逐项核对。 */
export function formatDuration(seconds: number): string {
  if (seconds <= 0) return "0 秒";
  const minutes = Math.floor(seconds / 60);
  const rest = seconds % 60;
  if (minutes === 0) return `${rest} 秒`;
  if (rest === 0) return `${minutes} 分钟`;
  return `${minutes} 分钟 ${rest} 秒`;
}

export interface ComparisonText {
  headline: string;
  detail: string;
  tone: "up" | "down" | "flat";
}

/** 上一周期为 0 时不显示增长率，只显示绝对变化。 */
export function comparisonText(summary: StatsSummary): ComparisonText {
  const current = summary.totalMinutes;
  const previous = summary.previousTotalMinutes;
  const delta = summary.deltaMinutes;

  if (previous === 0 && current === 0) {
    return {
      headline: "与上一周期持平",
      detail: "两个周期都没有已确认投入",
      tone: "flat",
    };
  }

  if (previous === 0) {
    return {
      headline: `+${formatMinutes(delta)}`,
      detail: `上一周期为 0，本次为绝对变化（${summary.previousFrom} 至 ${summary.previousTo}）`,
      tone: "up",
    };
  }

  if (delta === 0) {
    return {
      headline: "与上一周期持平",
      detail: `上一周期 ${formatMinutes(previous)}`,
      tone: "flat",
    };
  }

  const percent = summary.changeRate === null ? null : summary.changeRate * 100;
  const percentText =
    percent === null
      ? ""
      : `（${delta > 0 ? "+" : "-"}${Math.abs(percent).toFixed(Number.isInteger(percent) ? 0 : 1)}%）`;

  return {
    headline: `${delta > 0 ? "+" : "-"}${formatMinutes(Math.abs(delta))}`,
    detail: `上一周期 ${formatMinutes(previous)}${percentText}`,
    tone: delta > 0 ? "up" : "down",
  };
}

/** 图表横轴：日视图显示小时，周/月视图显示月-日。 */
export function chartLabel(point: StatsPoint): string {
  if (point.hour !== null) return `${pad(point.hour)}:00`;
  const [, month, day] = point.date.split("-");
  return `${month}/${day}`;
}

/** 原始记录的时间范围；跨日时两端都带上日期。 */
export function formatRecordRange(startedAt: string, endedAt: string): string {
  const startDate = toLocalDateKey(new Date(startedAt));
  const endDate = toLocalDateKey(new Date(endedAt));
  const startText = formatDateTime(startedAt);
  const endText =
    startDate === endDate ? formatClockTime(endedAt) : formatDateTime(endedAt);
  return `${startText} – ${endText}`;
}

/** 图表配色。主题色从 CSS 变量读取，环形图优先使用分类自定义颜色。 */
export function chartPalette(): string[] {
  const fallback = [
    "#7958d6",
    "#9b7fe6",
    "#3d9a6a",
    "#d99a35",
    "#d95757",
    "#6b8fd9",
    "#c77fd9",
    "#8d899b",
  ];

  if (typeof window === "undefined") return fallback;

  const styles = getComputedStyle(document.documentElement);
  const read = (name: string, index: number) => {
    const value = styles.getPropertyValue(name).trim();
    return value || fallback[index];
  };

  return [
    read("--primary", 0),
    fallback[1],
    read("--success", 2),
    read("--warning", 3),
    read("--destructive", 4),
    fallback[5],
    fallback[6],
    read("--muted-foreground", 7),
  ];
}
