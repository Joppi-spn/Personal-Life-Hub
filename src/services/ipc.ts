import { invoke } from "@tauri-apps/api/core";
import type {
  ActivityCategory,
  AppInfo,
  DashboardSummary,
  FocusTotals,
  LearningGoal,
  LearningGoalInput,
  LearningGoalUpdateInput,
  LearningMilestone,
  LearningMilestoneInput,
  LearningMilestoneUpdateInput,
  LearningTopic,
  LearningTopicInput,
  PingResult,
  Project,
  ProjectCreateInput,
  ProjectPhase,
  ProjectPhaseInput,
  ProjectPhaseUpdateInput,
  ProjectStatus,
  ProjectUpdateInput,
  QuickParseResult,
  RecurrenceRule,
  RecurrenceRuleInput,
  RecoveryResolutionInput,
  Reminder,
  ReminderInput,
  ScheduleImportCommitItem,
  SchedulePreview,
  StatsQuery,
  StatsRecordList,
  StatsRecordsQuery,
  StatsSummary,
  Task,
  TaskCreateInput,
  TaskListFilter,
  TaskStatus,
  TaskUpdateInput,
  TimerSessionDetail,
  TimerStartInput,
  TimerState,
} from "@/types/ipc";

/**
 * 前端访问 Rust 的唯一入口。
 * 页面组件不直接调用 invoke，统一经由本服务层，便于后续替换或增加错误处理。
 */

export function isTauriRuntime(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

async function call<T>(command: string, args?: Record<string, unknown>): Promise<T> {
  if (!isTauriRuntime()) {
    throw new Error("当前不在 Tauri 桌面环境中运行，无法调用本地后端。");
  }
  return invoke<T>(command, args);
}

export function ping(name: string): Promise<PingResult> {
  return call<PingResult>("app_ping", { name });
}

export function getAppInfo(): Promise<AppInfo> {
  return call<AppInfo>("get_app_info");
}

export function sendTestNotification(title: string, body: string): Promise<boolean> {
  return call<boolean>("send_test_notification", { title, body });
}

// ---------------------------------------------------------------------------
// T03 任务管理（架构 8.2）
// ---------------------------------------------------------------------------

export function taskCreate(input: TaskCreateInput): Promise<Task> {
  return call<Task>("task_create", { input });
}

export function taskUpdate(id: string, input: TaskUpdateInput): Promise<Task> {
  return call<Task>("task_update", { id, input });
}

export function taskGet(id: string): Promise<Task> {
  return call<Task>("task_get", { id });
}

export function taskList(filter: TaskListFilter): Promise<Task[]> {
  return call<Task[]>("task_list", { filter });
}

export function taskSetStatus(id: string, status: TaskStatus): Promise<Task> {
  return call<Task>("task_set_status", { id, status });
}

export function taskDelete(id: string): Promise<void> {
  return call<void>("task_delete", { id });
}

export function categoryList(includeArchived = false): Promise<ActivityCategory[]> {
  return call<ActivityCategory[]>("category_list", { includeArchived });
}

export function learningTopicList(includeArchived = false): Promise<LearningTopic[]> {
  return call<LearningTopic[]>("learning_topic_list", { includeArchived });
}

// ---------------------------------------------------------------------------
// T07 项目管理（架构 8.5）
// ---------------------------------------------------------------------------

export function projectCreate(input: ProjectCreateInput): Promise<Project> {
  return call<Project>("project_create", { input });
}

export function projectUpdate(id: string, input: ProjectUpdateInput): Promise<Project> {
  return call<Project>("project_update", { id, input });
}

export function projectGet(id: string): Promise<Project> {
  return call<Project>("project_get", { id });
}

/** `status` 传 null 表示读取全部状态（含归档）。 */
export function projectList(status: ProjectStatus | null = null): Promise<Project[]> {
  return call<Project[]>("project_list", { status });
}

export function projectArchive(id: string): Promise<Project> {
  return call<Project>("project_archive", { id });
}

export function projectPhaseCreate(input: ProjectPhaseInput): Promise<ProjectPhase> {
  return call<ProjectPhase>("project_phase_create", { input });
}

export function projectPhaseUpdate(
  id: string,
  input: ProjectPhaseUpdateInput,
): Promise<ProjectPhase> {
  return call<ProjectPhase>("project_phase_update", { id, input });
}

export function projectPhaseDelete(id: string): Promise<void> {
  return call<void>("project_phase_delete", { id });
}

export function projectPhaseReorder(
  projectId: string,
  orderedIds: string[],
): Promise<ProjectPhase[]> {
  return call<ProjectPhase[]>("project_phase_reorder", { projectId, orderedIds });
}

export function projectPhaseList(projectId: string): Promise<ProjectPhase[]> {
  return call<ProjectPhase[]>("project_phase_list", { projectId });
}

// ---------------------------------------------------------------------------
// T07 学习档案（架构 8.6）
// ---------------------------------------------------------------------------

export function learningTopicCreate(input: LearningTopicInput): Promise<LearningTopic> {
  return call<LearningTopic>("learning_topic_create", { input });
}

export function learningTopicUpdate(
  id: string,
  input: LearningTopicInput,
): Promise<LearningTopic> {
  return call<LearningTopic>("learning_topic_update", { id, input });
}

export function learningTopicArchive(id: string): Promise<LearningTopic> {
  return call<LearningTopic>("learning_topic_archive", { id });
}

export function learningGoalCreate(input: LearningGoalInput): Promise<LearningGoal> {
  return call<LearningGoal>("learning_goal_create", { input });
}

export function learningGoalUpdate(
  id: string,
  input: LearningGoalUpdateInput,
): Promise<LearningGoal> {
  return call<LearningGoal>("learning_goal_update", { id, input });
}

export function learningGoalArchive(id: string): Promise<LearningGoal> {
  return call<LearningGoal>("learning_goal_archive", { id });
}

export function learningGoalList(learningTopicId: string): Promise<LearningGoal[]> {
  return call<LearningGoal[]>("learning_goal_list", { learningTopicId });
}

export function learningMilestoneCreate(
  input: LearningMilestoneInput,
): Promise<LearningMilestone> {
  return call<LearningMilestone>("learning_milestone_create", { input });
}

export function learningMilestoneUpdate(
  id: string,
  input: LearningMilestoneUpdateInput,
): Promise<LearningMilestone> {
  return call<LearningMilestone>("learning_milestone_update", { id, input });
}

export function learningMilestoneDelete(id: string): Promise<void> {
  return call<void>("learning_milestone_delete", { id });
}

export function learningMilestoneList(learningGoalId: string): Promise<LearningMilestone[]> {
  return call<LearningMilestone[]>("learning_milestone_list", { learningGoalId });
}

// ---------------------------------------------------------------------------
// T04 重复任务（架构 8.3）：实例由 Rust 在任务日期范围查询时按需生成。
// ---------------------------------------------------------------------------

export function recurrenceCreate(input: RecurrenceRuleInput): Promise<RecurrenceRule> {
  return call<RecurrenceRule>("recurrence_create", { input });
}

export function recurrenceUpdate(
  id: string,
  input: RecurrenceRuleInput,
): Promise<RecurrenceRule> {
  return call<RecurrenceRule>("recurrence_update", { id, input });
}

export function recurrenceList(activeOnly = false): Promise<RecurrenceRule[]> {
  return call<RecurrenceRule[]>("recurrence_list", { activeOnly });
}

export function recurrenceSetActive(id: string, isActive: boolean): Promise<RecurrenceRule> {
  return call<RecurrenceRule>("recurrence_set_active", { id, isActive });
}

// ---------------------------------------------------------------------------
// T05 首页与日程（架构 8.9）
// ---------------------------------------------------------------------------

/** 读取指定本地日期（YYYY-MM-DD）的首页汇总，同时补齐当天的重复实例。 */
export function dashboardGetSummary(date: string): Promise<DashboardSummary> {
  return call<DashboardSummary>("dashboard_get_summary", { date });
}

// ---------------------------------------------------------------------------
// T06 本地快速输入：纯本地规则解析，只返回草稿，不写库。
// ---------------------------------------------------------------------------

/** `baseDate` 传用户电脑本地日期，相对日期以它为基准。 */
export function quickParseInput(text: string, baseDate: string): Promise<QuickParseResult> {
  return call<QuickParseResult>("quick_parse_input", { text, baseDate });
}

// ---------------------------------------------------------------------------
// 粘贴时间表：整段文本本地解析，确认后一次事务保存。
// ---------------------------------------------------------------------------

/** 解析整段日程并标记同一天已存在的时间块；不写数据库。 */
export function scheduleImportPreview(text: string, date: string): Promise<SchedulePreview> {
  return call<SchedulePreview>("schedule_import_preview", { text, date });
}

/** 保存用户勾选并修改后的日程。 */
export function scheduleImportCommit(
  date: string,
  items: ScheduleImportCommitItem[],
): Promise<Task[]> {
  return call<Task[]>("schedule_import_commit", { date, items });
}

// ---------------------------------------------------------------------------
// T08 全局计时器（架构 8.4）
// ---------------------------------------------------------------------------

export function timerStart(input: TimerStartInput): Promise<TimerState> {
  return call<TimerState>("timer_start", { input });
}

export function timerPause(pauseReason: string | null): Promise<TimerState> {
  return call<TimerState>("timer_pause", { pauseReason });
}

export function timerResume(sessionId: string): Promise<TimerState> {
  return call<TimerState>("timer_resume", { sessionId });
}

export function timerStop(sessionId: string): Promise<TimerState> {
  return call<TimerState>("timer_stop", { sessionId });
}

export function timerGetState(): Promise<TimerState> {
  return call<TimerState>("timer_get_state");
}

export function timerResolveRecovery(
  input: RecoveryResolutionInput,
): Promise<TimerState> {
  return call<TimerState>("timer_resolve_recovery", { input });
}

export function timerHistory(limit: number | null = 30): Promise<TimerSessionDetail[]> {
  return call<TimerSessionDetail[]>("timer_history", { limit });
}

export function timerFocusTotals(): Promise<FocusTotals> {
  return call<FocusTotals>("timer_focus_totals");
}

// ---------------------------------------------------------------------------
// T09 提醒（架构 5.11）：通知由 Rust 后台调度发送，前端只负责管理与展示。
// ---------------------------------------------------------------------------

export function reminderCreate(input: ReminderInput): Promise<Reminder> {
  return call<Reminder>("reminder_create", { input });
}

export function reminderListForTask(taskId: string): Promise<Reminder[]> {
  return call<Reminder[]>("reminder_list_for_task", { taskId });
}

export function reminderReschedule(id: string, remindAt: string): Promise<Reminder> {
  return call<Reminder>("reminder_reschedule", { id, remindAt });
}

export function reminderCancel(id: string): Promise<Reminder> {
  return call<Reminder>("reminder_cancel", { id });
}

// ---------------------------------------------------------------------------
// T10 时间统计（架构 8.9 / 第 12 章）
// ---------------------------------------------------------------------------

/** 读取日 / 周 / 月统计摘要，包含上一周期对比与三维分布。 */
export function statsGetSummary(query: StatsQuery): Promise<StatsSummary> {
  return call<StatsSummary>("stats_get_summary", { query });
}

/** 分类明细下钻：返回构成该分桶的原始 Focus 记录。 */
export function statsListRecords(query: StatsRecordsQuery): Promise<StatsRecordList> {
  return call<StatsRecordList>("stats_list_records", { query });
}
