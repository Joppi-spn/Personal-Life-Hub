use serde::{Deserialize, Serialize};
use sqlx::FromRow;

// 实体与输入模型严格按照《阶段三系统架构设计 v1.0》第 5 章定义。
// 数据库列使用 snake_case；序列化给前端时统一使用 camelCase。

pub const TASK_STATUSES: [&str; 5] = [
    "todo",
    "in_progress",
    "partially_completed",
    "completed",
    "cancelled",
];

pub const CATEGORY_TYPES: [&str; 2] = ["general", "learning"];

pub const PROJECT_STATUSES: [&str; 3] = ["active", "completed", "archived"];

pub const PROJECT_PHASE_STATUSES: [&str; 4] = ["todo", "in_progress", "completed", "archived"];

/// 架构 5.8：新建项目时写入的通用阶段建议。
/// 模板只作为起点，用户可自由增删、改名、排序和修改状态。
pub const DEFAULT_PROJECT_PHASES: [&str; 7] = [
    "项目规划",
    "需求分析",
    "方案设计",
    "开发实现",
    "测试验收",
    "部署交付",
    "维护迭代",
];

pub const RECURRENCE_FREQUENCIES: [&str; 2] = ["daily", "weekly"];

pub const SESSION_STATUSES: [&str; 5] = [
    "running",
    "paused",
    "completed",
    "needs_review",
    "discarded",
];

pub const SEGMENT_TYPES: [&str; 2] = ["focus", "pause"];

pub const REMINDER_STATUSES: [&str; 4] = ["pending", "notified", "cancelled", "missed"];

pub const LEARNING_GOAL_STATUSES: [&str; 4] =
    ["not_started", "in_progress", "completed", "archived"];

pub const LEARNING_MILESTONE_STATUSES: [&str; 3] = ["todo", "in_progress", "completed"];

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
#[serde(rename_all = "camelCase")]
pub struct ActivityCategory {
    pub id: String,
    pub name: String,
    pub category_type: String,
    pub color: Option<String>,
    pub sort_order: i64,
    pub is_archived: bool,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CategoryInput {
    pub name: String,
    pub category_type: String,
    pub color: Option<String>,
    pub sort_order: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
#[serde(rename_all = "camelCase")]
pub struct LearningTopic {
    pub id: String,
    pub name: String,
    pub color: Option<String>,
    pub is_archived: bool,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LearningTopicInput {
    pub name: String,
    pub color: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
#[serde(rename_all = "camelCase")]
pub struct Project {
    pub id: String,
    pub name: String,
    pub description: Option<String>,
    pub status: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectCreateInput {
    pub name: String,
    pub description: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectUpdateInput {
    pub name: String,
    pub description: Option<String>,
    pub status: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
#[serde(rename_all = "camelCase")]
pub struct ProjectPhase {
    pub id: String,
    pub project_id: String,
    pub name: String,
    pub description: Option<String>,
    pub sort_order: i64,
    pub status: String,
    pub started_at: Option<String>,
    pub completed_at: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectPhaseInput {
    pub project_id: String,
    pub name: String,
    pub description: Option<String>,
    /// 未提供时追加到该项目现有阶段末尾。
    pub sort_order: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectPhaseUpdateInput {
    pub name: String,
    pub description: Option<String>,
    pub status: String,
    pub started_at: Option<String>,
    pub completed_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
#[serde(rename_all = "camelCase")]
pub struct Task {
    pub id: String,
    pub title: String,
    pub description: Option<String>,
    pub status: String,
    pub category_id: Option<String>,
    pub learning_topic_id: Option<String>,
    pub project_id: Option<String>,
    pub project_phase_id: Option<String>,
    pub due_date: Option<String>,
    pub scheduled_start_at: Option<String>,
    pub estimated_duration_minutes: Option<i64>,
    pub recurrence_rule_id: Option<String>,
    pub occurrence_date: Option<String>,
    pub sort_order: i64,
    pub created_at: String,
    pub updated_at: String,
    pub completed_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskCreateInput {
    pub title: String,
    pub description: Option<String>,
    pub category_id: Option<String>,
    pub learning_topic_id: Option<String>,
    pub project_id: Option<String>,
    pub project_phase_id: Option<String>,
    pub due_date: Option<String>,
    pub scheduled_start_at: Option<String>,
    pub estimated_duration_minutes: Option<i64>,
    pub recurrence_rule_id: Option<String>,
    pub occurrence_date: Option<String>,
    pub sort_order: Option<i64>,
}

/// 任务更新采用"整体替换可编辑字段"的语义：
/// 可选字段传 `None` 表示清空，未传则视为清空，调用方需提交完整状态。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskUpdateInput {
    pub title: String,
    pub description: Option<String>,
    pub category_id: Option<String>,
    pub learning_topic_id: Option<String>,
    pub project_id: Option<String>,
    pub project_phase_id: Option<String>,
    pub due_date: Option<String>,
    pub scheduled_start_at: Option<String>,
    pub estimated_duration_minutes: Option<i64>,
    pub sort_order: Option<i64>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskListFilter {
    pub status: Option<String>,
    pub category_id: Option<String>,
    pub project_id: Option<String>,
    pub include_completed: Option<bool>,
    /// 日期范围按 `COALESCE(due_date, occurrence_date)` 过滤，格式 YYYY-MM-DD。
    pub from_date: Option<String>,
    pub to_date: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
#[serde(rename_all = "camelCase")]
pub struct RecurrenceRule {
    pub id: String,
    pub title: String,
    pub description: Option<String>,
    pub frequency: String,
    pub weekdays_mask: Option<i64>,
    pub start_date: String,
    pub end_date: Option<String>,
    pub category_id: Option<String>,
    pub learning_topic_id: Option<String>,
    pub project_id: Option<String>,
    pub project_phase_id: Option<String>,
    pub estimated_duration_minutes: Option<i64>,
    pub is_active: bool,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecurrenceRuleInput {
    pub title: String,
    pub description: Option<String>,
    pub frequency: String,
    pub weekdays_mask: Option<i64>,
    pub start_date: String,
    pub end_date: Option<String>,
    pub category_id: Option<String>,
    pub learning_topic_id: Option<String>,
    pub project_id: Option<String>,
    pub project_phase_id: Option<String>,
    pub estimated_duration_minutes: Option<i64>,
    pub is_active: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
#[serde(rename_all = "camelCase")]
pub struct LearningGoal {
    pub id: String,
    pub learning_topic_id: String,
    pub title: String,
    pub description: Option<String>,
    pub start_date: Option<String>,
    pub target_date: Option<String>,
    pub status: String,
    pub completed_at: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LearningGoalInput {
    pub learning_topic_id: String,
    pub title: String,
    pub description: Option<String>,
    pub start_date: Option<String>,
    pub target_date: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LearningGoalUpdateInput {
    pub title: String,
    pub description: Option<String>,
    pub start_date: Option<String>,
    pub target_date: Option<String>,
    pub status: String,
    pub completed_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
#[serde(rename_all = "camelCase")]
pub struct LearningMilestone {
    pub id: String,
    pub learning_goal_id: String,
    pub title: String,
    pub description: Option<String>,
    pub sort_order: i64,
    pub status: String,
    pub completed_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LearningMilestoneInput {
    pub learning_goal_id: String,
    pub title: String,
    pub description: Option<String>,
    /// 未提供时追加到该目标现有里程碑末尾。
    pub sort_order: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LearningMilestoneUpdateInput {
    pub title: String,
    pub description: Option<String>,
    pub sort_order: Option<i64>,
    pub status: String,
    pub completed_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
#[serde(rename_all = "camelCase")]
pub struct TimeSession {
    pub id: String,
    pub title: String,
    pub task_id: Option<String>,
    pub category_id: String,
    pub learning_topic_id: Option<String>,
    pub project_id: Option<String>,
    pub project_phase_id: Option<String>,
    pub status: String,
    pub started_at: String,
    pub ended_at: Option<String>,
    pub recovery_detected_at: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TimeSessionInput {
    pub title: String,
    pub task_id: Option<String>,
    pub category_id: String,
    pub learning_topic_id: Option<String>,
    pub project_id: Option<String>,
    pub project_phase_id: Option<String>,
    /// 未提供时使用当前 UTC 时间。
    pub started_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
#[serde(rename_all = "camelCase")]
pub struct TimeSegment {
    pub id: String,
    pub session_id: String,
    pub segment_type: String,
    pub started_at: String,
    pub ended_at: Option<String>,
    pub pause_reason: Option<String>,
    pub is_provisional: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TimeSegmentInput {
    pub session_id: String,
    pub segment_type: String,
    /// 未提供时使用当前 UTC 时间。
    pub started_at: Option<String>,
    pub pause_reason: Option<String>,
    pub is_provisional: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
#[serde(rename_all = "camelCase")]
pub struct Reminder {
    pub id: String,
    pub task_id: String,
    pub remind_at: String,
    pub status: String,
    pub notified_at: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReminderInput {
    pub task_id: String,
    pub remind_at: String,
}

// ---------------------------------------------------------------------------
// T09 提醒调度：只用于后台扫描与事件通知，不直接落库。
// ---------------------------------------------------------------------------

/// 到期待触发提醒（带任务标题），供调度器发送系统通知。
#[derive(Debug, Clone, FromRow)]
pub struct DueReminder {
    pub id: String,
    pub task_id: String,
    pub task_title: String,
    pub remind_at: String,
}

/// 已成功触发通知的提醒，前端收到事件后刷新提醒列表。
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReminderFired {
    pub id: String,
    pub task_id: String,
    pub task_title: String,
    pub remind_at: String,
    pub notified_at: String,
}

/// 通知调用失败：提醒保持 pending，稍后重试，并把原因反馈给用户。
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReminderFailure {
    pub id: String,
    pub task_id: String,
    pub task_title: String,
    pub remind_at: String,
    pub message: String,
}

/// 一次扫描的结果；空报告表示没有到期提醒。
#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReminderScanReport {
    pub fired: Vec<ReminderFired>,
    pub failed: Vec<ReminderFailure>,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
#[serde(rename_all = "camelCase")]
pub struct SettingEntry {
    pub key: String,
    pub value: String,
    pub updated_at: String,
}

// ---------------------------------------------------------------------------
// T05 首页数据汇总（架构 8.9 / 第 11 章）。展示型 DTO，不落库。
// ---------------------------------------------------------------------------

/// 首页「近期提醒」条目：带上任务标题，点击后可打开对应任务。
#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
#[serde(rename_all = "camelCase")]
pub struct DashboardReminder {
    pub id: String,
    pub task_id: String,
    pub task_title: String,
    pub remind_at: String,
    pub status: String,
}

/// 首页与日程页当天汇总。
///
/// 区域与数据来源遵循架构第 11 章：
/// 今日时间轴、今日待办、下一步、近期待办来自 Tasks；
/// 当前活动来自 running TimeSession；近期提醒来自 pending Reminders；
/// 实际投入只统计已确认的 focus 片段，不使用预计时长冒充实际投入。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DashboardSummary {
    /// 查询的本地日期（YYYY-MM-DD）。
    pub date: String,
    /// 当天时间块：计划开始时间与预计时长完整的任务，按开始时间升序。
    pub timeline: Vec<Task>,
    /// 当天其他待办：截止日期为当天或重复实例发生日期为当天，且没有时间块。
    pub today_items: Vec<Task>,
    /// 近期待办：有截止日期的未完成任务（含已延期，不含当天），按日期升序。
    pub upcoming_due: Vec<Task>,
    /// 下一步：按状态与计划时间选出的最近一项任务，只提供查看入口。
    pub next_step: Option<Task>,
    /// 当前正在运行的活动（全局最多一个 running Session）。
    pub current_session: Option<TimeSession>,
    /// 最近待触发提醒，最多 5 条。
    pub reminders: Vec<DashboardReminder>,
    /// 当天完成的任务数量（按本地日期的 completed_at 统计）。
    pub completed_today: i64,
    /// 当天时间轴的预计总时长（不含已取消任务）。
    pub planned_minutes: i64,
    /// 当天已确认的实际投入分钟数（来自 focus 片段，不含预计时长）。
    pub actual_focus_minutes: i64,
}

// ---------------------------------------------------------------------------
// T08 全局计时器（架构 7 / 8.4）
// ---------------------------------------------------------------------------

/// 开始计时输入。与架构 8.4 的 TimerStartInput 一致。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TimerStartInput {
    pub title: String,
    pub task_id: Option<String>,
    pub category_id: String,
    pub learning_topic_id: Option<String>,
    pub project_id: Option<String>,
    pub project_phase_id: Option<String>,
}

/// 异常中断核对：修正临时 Focus 的实际结束时间，并选择保留、结束或放弃。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecoveryResolutionInput {
    pub session_id: String,
    pub actual_ended_at: String,
    /// `keep_paused` / `finish` / `discard`
    pub resolution: String,
}

/// 计时记录的展示详情：状态、片段与已确认 Focus 累计。
///
/// `focus_seconds` 只累计已结束且非临时的 focus 片段；
/// 运行中的开放 Focus 由前端基于持久化开始时间做展示。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TimerSessionDetail {
    pub session: TimeSession,
    pub segments: Vec<TimeSegment>,
    pub open_segment: Option<TimeSegment>,
    pub focus_seconds: i64,
    pub focus_minutes: i64,
    /// 是否进入正式统计：running / paused / completed 为 true，
    /// needs_review 与 discarded 为 false（架构第 12 章）。
    pub counted: bool,
}

/// 全局计时状态：最多一个运行中，可存在多个暂停与待核对记录。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TimerState {
    pub active_session: Option<TimerSessionDetail>,
    pub paused_sessions: Vec<TimerSessionDetail>,
    pub needs_review_sessions: Vec<TimerSessionDetail>,
}

/// 单个项目或学习方向的累计已确认 Focus。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FocusTotal {
    pub id: String,
    pub focus_seconds: i64,
    pub focus_minutes: i64,
}

/// 项目与学习方向两个维度的累计投入。
/// 同一 focus 片段分别归属各自维度，但不会跨维度相加形成重复总时长。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FocusTotals {
    pub projects: Vec<FocusTotal>,
    pub learning_topics: Vec<FocusTotal>,
}

// ---------------------------------------------------------------------------
// T10 时间统计（架构 8.9 / 第 12 章）。全部从原始 Focus 片段计算，不落统计表。
// ---------------------------------------------------------------------------

pub const STATS_PERIODS: [&str; 3] = ["day", "week", "month"];
pub const STATS_GROUP_BY: [&str; 4] = ["category", "learning_topic", "project", "task"];
pub const STATS_DIMENSIONS: [&str; 4] = ["all", "category", "learning_topic", "project"];

/// 统计查询。`from` / `to` 是本地日期（YYYY-MM-DD，含首尾），`period` 决定时间桶粒度：
/// day 按小时分桶，week / month 按本地日分桶。`group_by` 保留架构字段，
/// 页面需要同时展示三个维度，因此摘要固定返回全部维度，并在响应中回显该值。
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StatsQuery {
    pub period: String,
    pub from: String,
    pub to: String,
    pub group_by: Option<String>,
}

/// 分类明细下钻：`dimension` 为 all / category / learning_topic / project。
/// `group_id` 为空且维度不是 all 时，表示筛选该维度未关联的记录。
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StatsRecordsQuery {
    pub from: String,
    pub to: String,
    pub dimension: String,
    pub group_id: Option<String>,
}

/// 时间序列中的一个桶。日视图 `hour` 为 0..23，周/月视图 `hour` 为 null。
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StatsPoint {
    pub date: String,
    pub hour: Option<u32>,
    pub seconds: i64,
    pub minutes: i64,
}

/// 单个统计维度的分桶。`id` 为空表示未关联（学习方向 / 项目）。
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StatsBucket {
    pub id: Option<String>,
    pub name: String,
    pub color: Option<String>,
    pub seconds: i64,
    pub minutes: i64,
}

/// 统计摘要：总量、计划时长、时间序列、三维分布与上一周期对比。
/// 所有分钟数都由秒数汇总后统一向下取整，避免逐段取整误差。
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StatsSummary {
    pub period: String,
    pub from: String,
    pub to: String,
    pub group_by: String,
    pub total_seconds: i64,
    pub total_minutes: i64,
    /// 计划时长与实际投入分开：只汇总时间块任务的预计时长。
    pub planned_minutes: i64,
    /// 日均实际投入（周 / 月视图使用），同样先汇总秒数再取整。
    pub daily_average_minutes: i64,
    pub series: Vec<StatsPoint>,
    /// 上一周期同粒度序列，供折线图对比；月视图两侧天数可能不同。
    pub previous_series: Vec<StatsPoint>,
    pub categories: Vec<StatsBucket>,
    pub learning_topics: Vec<StatsBucket>,
    pub projects: Vec<StatsBucket>,
    pub previous_from: String,
    pub previous_to: String,
    pub previous_total_seconds: i64,
    pub previous_total_minutes: i64,
    pub delta_seconds: i64,
    pub delta_minutes: i64,
    /// 上一周期为 0 时为 null，前端改为展示绝对变化而不是增长率。
    pub change_rate: Option<f64>,
    pub has_data: bool,
}

/// 下钻查看的原始 Focus 记录。跨日片段返回与查询范围重叠的部分，
/// 数据库中的原始记录保持不变。
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StatsRecord {
    pub segment_id: String,
    pub session_id: String,
    pub session_title: String,
    pub category_id: String,
    pub category_name: Option<String>,
    pub category_color: Option<String>,
    pub learning_topic_id: Option<String>,
    pub learning_topic_name: Option<String>,
    pub project_id: Option<String>,
    pub project_name: Option<String>,
    pub started_at: String,
    pub ended_at: String,
    pub seconds: i64,
    pub minutes: i64,
}

/// 下钻结果：`total_seconds` 与图表中的同一分桶完全一致。
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StatsRecordList {
    pub total_seconds: i64,
    pub total_minutes: i64,
    pub records: Vec<StatsRecord>,
}
