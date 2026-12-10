/** 与 Rust 端 DTO 对应的前端类型定义（字段使用 camelCase）。 */

export interface PingResult {
  message: string;
  appVersion: string;
  timestampMs: number;
}

export interface AppInfo {
  name: string;
  version: string;
  platform: string;
  tauriVersion: string;
}

/** 统一错误对象（架构 8.1）。 */
export interface AppErrorPayload {
  code: string;
  message: string;
}

export type TaskStatus =
  | "todo"
  | "in_progress"
  | "partially_completed"
  | "completed"
  | "cancelled";

export interface Task {
  id: string;
  title: string;
  description: string | null;
  status: TaskStatus;
  categoryId: string | null;
  learningTopicId: string | null;
  projectId: string | null;
  projectPhaseId: string | null;
  dueDate: string | null;
  scheduledStartAt: string | null;
  estimatedDurationMinutes: number | null;
  recurrenceRuleId: string | null;
  occurrenceDate: string | null;
  sortOrder: number;
  createdAt: string;
  updatedAt: string;
  completedAt: string | null;
}

/**
 * 任务表单提交载荷。字段与架构 TaskCreateInput 一一对应；
 * 未填写的可选字段统一传 null，后端按“整体替换”语义处理。
 */
export interface TaskCreateInput {
  title: string;
  description: string | null;
  categoryId: string | null;
  learningTopicId: string | null;
  projectId: string | null;
  projectPhaseId: string | null;
  dueDate: string | null;
  scheduledStartAt: string | null;
  estimatedDurationMinutes: number | null;
  recurrenceRuleId: string | null;
  occurrenceDate: string | null;
  sortOrder: number | null;
}

export interface TaskUpdateInput {
  title: string;
  description: string | null;
  categoryId: string | null;
  learningTopicId: string | null;
  projectId: string | null;
  projectPhaseId: string | null;
  dueDate: string | null;
  scheduledStartAt: string | null;
  estimatedDurationMinutes: number | null;
  sortOrder: number | null;
}

export interface TaskListFilter {
  status?: TaskStatus | null;
  categoryId?: string | null;
  projectId?: string | null;
  includeCompleted?: boolean | null;
  fromDate?: string | null;
  toDate?: string | null;
}

export interface ActivityCategory {
  id: string;
  name: string;
  categoryType: "general" | "learning";
  color: string | null;
  sortOrder: number;
  isArchived: boolean;
  createdAt: string;
  updatedAt: string;
}

export interface LearningTopic {
  id: string;
  name: string;
  color: string | null;
  isArchived: boolean;
  createdAt: string;
  updatedAt: string;
}

export interface LearningTopicInput {
  name: string;
  color: string | null;
}

// ---------------------------------------------------------------------------
// T07 项目管理与学习档案（架构 5.7-5.10 / 8.5-8.6）
// ---------------------------------------------------------------------------

export type ProjectStatus = "active" | "completed" | "archived";

export interface Project {
  id: string;
  name: string;
  description: string | null;
  status: ProjectStatus;
  createdAt: string;
  updatedAt: string;
}

export interface ProjectCreateInput {
  name: string;
  description: string | null;
}

export interface ProjectUpdateInput {
  name: string;
  description: string | null;
  status: ProjectStatus;
}

export type ProjectPhaseStatus = "todo" | "in_progress" | "completed" | "archived";

export interface ProjectPhase {
  id: string;
  projectId: string;
  name: string;
  description: string | null;
  sortOrder: number;
  status: ProjectPhaseStatus;
  startedAt: string | null;
  completedAt: string | null;
  createdAt: string;
  updatedAt: string;
}

export interface ProjectPhaseInput {
  projectId: string;
  name: string;
  description: string | null;
  /** null 表示追加到该项目现有阶段末尾。 */
  sortOrder: number | null;
}

export interface ProjectPhaseUpdateInput {
  name: string;
  description: string | null;
  status: ProjectPhaseStatus;
  startedAt: string | null;
  completedAt: string | null;
}

export type LearningGoalStatus = "not_started" | "in_progress" | "completed" | "archived";

export interface LearningGoal {
  id: string;
  learningTopicId: string;
  title: string;
  description: string | null;
  startDate: string | null;
  targetDate: string | null;
  status: LearningGoalStatus;
  completedAt: string | null;
  createdAt: string;
  updatedAt: string;
}

export interface LearningGoalInput {
  learningTopicId: string;
  title: string;
  description: string | null;
  startDate: string | null;
  targetDate: string | null;
}

export interface LearningGoalUpdateInput {
  title: string;
  description: string | null;
  startDate: string | null;
  targetDate: string | null;
  status: LearningGoalStatus;
  completedAt: string | null;
}

export type LearningMilestoneStatus = "todo" | "in_progress" | "completed";

export interface LearningMilestone {
  id: string;
  learningGoalId: string;
  title: string;
  description: string | null;
  sortOrder: number;
  status: LearningMilestoneStatus;
  completedAt: string | null;
}

export interface LearningMilestoneInput {
  learningGoalId: string;
  title: string;
  description: string | null;
  sortOrder: number | null;
}

export interface LearningMilestoneUpdateInput {
  title: string;
  description: string | null;
  sortOrder: number | null;
  status: LearningMilestoneStatus;
  completedAt: string | null;
}

// ---------------------------------------------------------------------------
// T04 重复任务（架构 5.4 / 8.3）
// ---------------------------------------------------------------------------

export type RecurrenceFrequency = "daily" | "weekly";

export interface RecurrenceRule {
  id: string;
  title: string;
  description: string | null;
  frequency: RecurrenceFrequency;
  weekdaysMask: number | null;
  startDate: string;
  endDate: string | null;
  categoryId: string | null;
  learningTopicId: string | null;
  projectId: string | null;
  projectPhaseId: string | null;
  estimatedDurationMinutes: number | null;
  isActive: boolean;
  createdAt: string;
  updatedAt: string;
}

export interface RecurrenceRuleInput {
  title: string;
  description: string | null;
  frequency: RecurrenceFrequency;
  weekdaysMask: number | null;
  startDate: string;
  endDate: string | null;
  categoryId: string | null;
  learningTopicId: string | null;
  projectId: string | null;
  projectPhaseId: string | null;
  estimatedDurationMinutes: number | null;
  /** null 表示更新时保留规则当前启用状态。 */
  isActive: boolean | null;
}

/** 任务编辑面板的统一提交载荷：普通任务与重复规则分开处理。 */
export type TaskPanelSubmit =
  | { kind: "create-task"; taskInput: TaskCreateInput }
  | { kind: "update-task"; taskId: string; taskInput: TaskUpdateInput }
  | { kind: "create-recurrence"; recurrenceInput: RecurrenceRuleInput }
  | { kind: "update-recurrence"; recurrenceId: string; recurrenceInput: RecurrenceRuleInput };

// ---------------------------------------------------------------------------
// T05 首页与日程（架构 8.9 / 第 11 章）
// ---------------------------------------------------------------------------

export type TimeSessionStatus = "running" | "paused" | "completed" | "needs_review" | "discarded";

export interface TimeSession {
  id: string;
  title: string;
  taskId: string | null;
  categoryId: string;
  learningTopicId: string | null;
  projectId: string | null;
  projectPhaseId: string | null;
  status: TimeSessionStatus;
  startedAt: string;
  endedAt: string | null;
  recoveryDetectedAt: string | null;
  createdAt: string;
  updatedAt: string;
}

export type ReminderStatus = "pending" | "notified" | "cancelled" | "missed";

/** 任务提醒（架构 5.11）。`remindAt` 为 UTC RFC 3339。 */
export interface Reminder {
  id: string;
  taskId: string;
  remindAt: string;
  status: ReminderStatus;
  notifiedAt: string | null;
  createdAt: string;
}

export interface ReminderInput {
  taskId: string;
  remindAt: string;
}

export interface DashboardReminder {
  id: string;
  taskId: string;
  taskTitle: string;
  remindAt: string;
  status: ReminderStatus;
}

/** 首页与日程页当天汇总，字段对应 Rust `DashboardSummary`。 */
export interface DashboardSummary {
  date: string;
  timeline: Task[];
  todayItems: Task[];
  upcomingDue: Task[];
  nextStep: Task | null;
  currentSession: TimeSession | null;
  reminders: DashboardReminder[];
  completedToday: number;
  plannedMinutes: number;
  actualFocusMinutes: number;
}

// ---------------------------------------------------------------------------
// T08 全局计时器（架构 7 / 8.4）
// ---------------------------------------------------------------------------

export type TimeSegmentType = "focus" | "pause";

export interface TimeSegment {
  id: string;
  sessionId: string;
  segmentType: TimeSegmentType;
  startedAt: string;
  endedAt: string | null;
  pauseReason: string | null;
  isProvisional: boolean;
}

export interface TimerStartInput {
  title: string;
  taskId: string | null;
  categoryId: string;
  learningTopicId: string | null;
  projectId: string | null;
  projectPhaseId: string | null;
}

export type RecoveryResolution = "keep_paused" | "finish" | "discard";

export interface RecoveryResolutionInput {
  sessionId: string;
  /** UTC RFC 3339，修正后的临时 Focus 实际结束时间。 */
  actualEndedAt: string;
  resolution: RecoveryResolution;
}

/** 计时记录详情：已确认 Focus 由 Rust 按持久化时间戳计算。 */
export interface TimerSessionDetail {
  session: TimeSession;
  segments: TimeSegment[];
  openSegment: TimeSegment | null;
  focusSeconds: number;
  focusMinutes: number;
  /** needs_review / discarded 为 false，不进入正式统计。 */
  counted: boolean;
}

export interface TimerState {
  activeSession: TimerSessionDetail | null;
  pausedSessions: TimerSessionDetail[];
  needsReviewSessions: TimerSessionDetail[];
}

export interface FocusTotal {
  id: string;
  focusSeconds: number;
  focusMinutes: number;
}

export interface FocusTotals {
  projects: FocusTotal[];
  learningTopics: FocusTotal[];
}

/** 从任务打开计时面板时带入的初始值，只是界面草稿。 */
export interface TimerStartPreset {
  title: string;
  taskId: string | null;
  categoryId: string | null;
  learningTopicId: string | null;
  projectId: string | null;
  projectPhaseId: string | null;
}

// ---------------------------------------------------------------------------
// T06 本地快速输入（架构 8.x / UI/UX 第 7 章）
// ---------------------------------------------------------------------------

/** 本地规则解析结果，字段对应 Rust `QuickParseResult`。只返回草稿，不创建任务。 */
export interface QuickParseResult {
  rawText: string;
  title: string | null;
  date: string | null;
  startTime: string | null;
  durationMinutes: number | null;
  /** 需要用户补充的字段名，例如「开始时间」。 */
  missingFields: string[];
  /** 需要用户修正或确认的问题说明。 */
  warnings: string[];
}

/** 粘贴时间表预览中的一个时间块，字段对应 Rust `ScheduleItem`。 */
export interface ScheduleImportItem {
  startTime: string;
  endTime: string;
  durationMinutes: number;
  title: string;
  note: string;
  lineNumber: number;
  rawLine: string;
  /** 同一天已有标题、开始时间与时长都相同的任务。 */
  duplicate: boolean;
}

/** 疑似时间块但需要用户修正的行。 */
export interface ScheduleImportError {
  lineNumber: number;
  rawLine: string;
  message: string;
}

export interface SchedulePreview {
  date: string;
  items: ScheduleImportItem[];
  errors: ScheduleImportError[];
  totalMinutes: number;
}

/** 用户确认后提交的一项日程：时长由起止时间在 Rust 端重新计算。 */
export interface ScheduleImportCommitItem {
  startTime: string;
  endTime: string;
  title: string;
  note: string | null;
}

/**
 * 快速输入带入统一编辑面板时的初始值。
 * 只是界面层草稿，不写入数据库，也不改变任务字段语义。
 */
export interface TaskPanelDraft {
  rawText: string;
  title: string;
  scheduleDate: string | null;
  scheduleTime: string | null;
  durationMinutes: number | null;
}

// ---------------------------------------------------------------------------
// T10 时间统计（架构 8.9 / 第 12 章）
// ---------------------------------------------------------------------------

export type StatsPeriod = "day" | "week" | "month";
export type StatsDimension = "category" | "learning_topic" | "project";
export type StatsGroupBy = StatsDimension | "task";

export interface StatsQuery {
  period: StatsPeriod;
  /** 本地日期 YYYY-MM-DD，含首尾。 */
  from: string;
  to: string;
  /** 保留架构字段；摘要固定返回三个维度，并在响应中回显该值。 */
  groupBy?: StatsGroupBy | null;
}

export interface StatsRecordsQuery {
  from: string;
  to: string;
  dimension: "all" | StatsDimension;
  /** 为空且维度不是 all 时，筛选该维度未关联的记录。 */
  groupId: string | null;
}

/** 日视图按小时分桶（hour 0..23），周/月视图按本地日分桶（hour 为 null）。 */
export interface StatsPoint {
  date: string;
  hour: number | null;
  seconds: number;
  minutes: number;
}

export interface StatsBucket {
  /** 学习方向 / 项目的未关联分组为 null。 */
  id: string | null;
  name: string;
  color: string | null;
  seconds: number;
  minutes: number;
}

export interface StatsSummary {
  period: StatsPeriod;
  from: string;
  to: string;
  groupBy: StatsGroupBy;
  totalSeconds: number;
  totalMinutes: number;
  /** 计划时长与实际投入分开统计。 */
  plannedMinutes: number;
  dailyAverageMinutes: number;
  series: StatsPoint[];
  previousSeries: StatsPoint[];
  categories: StatsBucket[];
  learningTopics: StatsBucket[];
  projects: StatsBucket[];
  previousFrom: string;
  previousTo: string;
  previousTotalSeconds: number;
  previousTotalMinutes: number;
  deltaSeconds: number;
  deltaMinutes: number;
  /** 上一周期为 0 时为 null，前端显示绝对变化。 */
  changeRate: number | null;
  hasData: boolean;
}

/** 下钻原始记录：时间是当前统计范围裁剪后的重叠部分。 */
export interface StatsRecord {
  segmentId: string;
  sessionId: string;
  sessionTitle: string;
  categoryId: string;
  categoryName: string | null;
  categoryColor: string | null;
  learningTopicId: string | null;
  learningTopicName: string | null;
  projectId: string | null;
  projectName: string | null;
  startedAt: string;
  endedAt: string;
  seconds: number;
  minutes: number;
}

export interface StatsRecordList {
  totalSeconds: number;
  totalMinutes: number;
  records: StatsRecord[];
}
